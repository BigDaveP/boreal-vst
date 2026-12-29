//! `cargo xtask art [--check]`: the plugin's images.
//!
//! `tools/art/export.py` writes SVG layers (text already outlined) and
//! `manifest.json`; this rasterises every SVG at 1x and 2x with resvg and puts
//! the result in `crates/boreal-gui/assets/gen/`. With `--check`, nothing is
//! written: the tree is regenerated in a temporary folder and compared byte
//! for byte with the committed one.
//!
//! The installers' images (`export.py` writes them in `installer/`)
//! are rasterised at 1x into `installer/assets/`: one `.bmp` per Inno Setup
//! wizard size, a multi-size `boreal.ico`, and the same icon for macOS
//! (`boreal.icns`) and Linux (`icon-<size>.png`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use resvg::tiny_skia::Pixmap;

type Tree = BTreeMap<String, Vec<u8>>;

const SCALES: [u32; 2] = [1, 2];

pub fn run(check: bool) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask is not inside the workspace")?
        .to_path_buf();
    let gen_dir = root.join("crates/boreal-gui/assets/gen");
    let installer_dir = root.join("installer/assets");
    let scratch = std::env::temp_dir().join(format!("boreal-art-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    let result = build(&root, &scratch).and_then(|(fresh, installer)| {
        if check {
            compare(
                &fresh,
                &read_tree(&gen_dir)?,
                "crates/boreal-gui/assets/gen",
            )?;
            compare(&installer, &read_tree(&installer_dir)?, "installer/assets")
        } else {
            write_tree(&gen_dir, &fresh)?;
            write_tree(&installer_dir, &installer)
        }
    });
    let _ = fs::remove_dir_all(&scratch);
    result
}

/// Runs the exporter and rasterises its SVGs. Returns the whole `gen/` tree
/// and the installer's `assets/` tree.
fn build(root: &Path, scratch: &Path) -> Result<(Tree, Tree), String> {
    let svg_dir = scratch.join("export");
    export(root, &svg_dir)?;

    let mut tree = Tree::new();
    let mut svgs: Vec<PathBuf> = fs::read_dir(&svg_dir)
        .map_err(|e| format!("{}: {e}", svg_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "svg"))
        .collect();
    svgs.sort();
    if svgs.is_empty() {
        return Err("export.py wrote no SVG".into());
    }
    for path in svgs {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("bad file name")?;
        let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for scale in SCALES {
            let png = rasterize(stem, &data, scale)?;
            tree.insert(format!("{stem}@{scale}x.png"), png);
        }
    }
    for rel in [
        "manifest.json",
        "fonts/Archivo-Regular.ttf",
        "fonts/Archivo-Medium.ttf",
        "fonts/Archivo-SemiBold.ttf",
        "fonts/Archivo-Bold.ttf",
        "fonts/Archivo-ExpandedBlack.ttf",
    ] {
        let data = fs::read(svg_dir.join(rel))
            .map_err(|e| format!("export.py did not write {rel}: {e}"))?;
        tree.insert(rel.to_string(), data);
    }
    Ok((tree, installer_assets(&svg_dir.join("installer"))?))
}

/// The installer's images: `wizard-*.svg` become 24-bit BMPs over white,
/// `icon-<size>.svg` become the entries of `boreal.ico` and `boreal.icns`,
/// and the PNGs of Linux's icon theme.
fn installer_assets(dir: &Path) -> Result<Tree, String> {
    let mut svgs: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "svg"))
        .collect();
    svgs.sort();
    let mut tree = Tree::new();
    let mut icons: Vec<(u32, Pixmap)> = Vec::new();
    for path in svgs {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("bad file name")?
            .to_string();
        let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let pixmap = render(&stem, &data, 1)?;
        if let Some(size) = stem.strip_prefix("icon-") {
            let size: u32 = size.parse().map_err(|_| format!("bad icon name {stem}"))?;
            if pixmap.width() != size || pixmap.height() != size {
                return Err(format!("{stem}.svg is not {size} x {size}"));
            }
            icons.push((size, pixmap));
        } else if stem.starts_with("wizard-") {
            tree.insert(format!("{stem}.bmp"), encode_bmp(&pixmap));
        } else {
            return Err(format!("unexpected installer image {stem}.svg"));
        }
    }
    if icons.is_empty() {
        return Err("export.py wrote no installer icon".into());
    }
    let small: Vec<(u32, Pixmap)> = icons.iter().filter(|(s, _)| *s <= 256).cloned().collect();
    tree.insert("boreal.ico".to_string(), encode_ico(&small)?);
    tree.insert("boreal.icns".to_string(), encode_icns(&icons)?);
    for (size, pixmap) in &icons {
        if LINUX_ICONS.contains(size) {
            tree.insert(format!("icon-{size}.png"), png(pixmap)?);
        }
    }
    Ok(tree)
}

/// The sizes of the freedesktop icon theme that the Linux packages install.
const LINUX_ICONS: [u32; 5] = [48, 64, 128, 256, 512];

/// The images of an ICNS that hold a PNG: their type, and their size in
/// pixels. The `@2x` ones share their pixels with the size above.
const ICNS: [(&[u8; 4], u32); 8] = [
    (b"ic11", 32),   // 16 @2x
    (b"ic12", 64),   // 32 @2x
    (b"ic07", 128),  // 128
    (b"ic13", 256),  // 128 @2x
    (b"ic08", 256),  // 256
    (b"ic14", 512),  // 256 @2x
    (b"ic09", 512),  // 512
    (b"ic10", 1024), // 512 @2x
];

fn png(pixmap: &Pixmap) -> Result<Vec<u8>, String> {
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// The macOS icon: a header, then each PNG after its type and length.
fn encode_icns(icons: &[(u32, Pixmap)]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    for (kind, size) in ICNS {
        let (_, pixmap) = icons
            .iter()
            .find(|(s, _)| *s == size)
            .ok_or(format!("no icon of {size} px for macOS"))?;
        let data = png(pixmap)?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// A 24-bit BMP, composited over white (Inno Setup's wizard images have no
/// alpha). Rows go bottom to top, each padded to 4 bytes.
fn encode_bmp(pixmap: &Pixmap) -> Vec<u8> {
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    let stride = (w * 3).div_ceil(4) * 4;
    let image_size = stride * h;
    let mut out = Vec::with_capacity(54 + image_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + image_size) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]); // reserved
    out.extend_from_slice(&54u32.to_le_bytes()); // pixel data offset
    out.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes()); // positive: bottom-up
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes()); // 72 dpi
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&[0; 8]); // palette: none
    let pixels = pixmap.pixels();
    for y in (0..h).rev() {
        let mut row = Vec::with_capacity(stride);
        for p in &pixels[y * w..(y + 1) * w] {
            // premultiplied: over white is colour + (255 - alpha)
            let over = |c: u8| c.saturating_add(255 - p.alpha());
            row.extend_from_slice(&[over(p.blue()), over(p.green()), over(p.red())]);
        }
        row.resize(stride, 0);
        out.extend_from_slice(&row);
    }
    out
}

/// An ICO whose entries are 32-bit bitmaps (DIB, with an empty AND mask), the
/// form every Windows version and Inno Setup's resource compiler accept.
fn encode_ico(icons: &[(u32, Pixmap)]) -> Result<Vec<u8>, String> {
    let mut icons: Vec<&(u32, Pixmap)> = icons.iter().collect();
    icons.sort_by_key(|(size, _)| *size);
    let mut dibs = Vec::new();
    for (size, pixmap) in &icons {
        let n = *size as usize;
        let mask_stride = n.div_ceil(32) * 4;
        let mut dib = Vec::with_capacity(40 + n * n * 4 + mask_stride * n);
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(n as i32).to_le_bytes());
        dib.extend_from_slice(&((2 * n) as i32).to_le_bytes()); // colour + mask
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&((n * n * 4 + mask_stride * n) as u32).to_le_bytes());
        dib.extend_from_slice(&[0; 16]); // resolution, palette
        let pixels = pixmap.pixels();
        for y in (0..n).rev() {
            for p in &pixels[y * n..(y + 1) * n] {
                let c = p.demultiply();
                dib.extend_from_slice(&[c.blue(), c.green(), c.red(), c.alpha()]);
            }
        }
        dib.resize(dib.len() + mask_stride * n, 0);
        dibs.push(dib);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]); // reserved, type 1 = icon
    out.extend_from_slice(&(icons.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * icons.len();
    for ((size, _), dib) in icons.iter().zip(&dibs) {
        if *size > 256 {
            return Err(format!("icon size {size} is above 256"));
        }
        let b = (*size % 256) as u8; // 256 is stored as 0
        out.extend_from_slice(&[b, b, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += dib.len();
    }
    for dib in dibs {
        out.extend_from_slice(&dib);
    }
    Ok(out)
}

fn export(root: &Path, out: &Path) -> Result<(), String> {
    python(&root.join("tools/art/export.py"), &[], || {
        let _ = fs::remove_dir_all(out); // nothing left over from a failed attempt
        vec![out.into()]
    })
    .map(|_| ())
}

/// Runs a script with Python 3, under whichever name the platform uses
/// (`PYTHON` overrides). A candidate that runs but fails is not the end: on
/// Windows, `python3` can be the Microsoft Store stub, which exits with an
/// error instead of running the script. Every failure is reported if no
/// candidate succeeds. `args` is called before each attempt; `verdicts` are the
/// exit codes, besides 0, that are an answer of the script and not a failure.
pub fn python(
    script: &Path,
    verdicts: &[i32],
    args: impl Fn() -> Vec<PathBuf>,
) -> Result<i32, String> {
    let mut candidates: Vec<String> = std::env::var("PYTHON").into_iter().collect();
    candidates.extend(["python3".to_string(), "python".to_string()]);
    let mut failures = Vec::new();
    for python in &candidates {
        match Command::new(python).arg(script).args(args()).status() {
            Ok(status) if status.success() => return Ok(0),
            Ok(status) if status.code().is_some_and(|c| verdicts.contains(&c)) => {
                return Ok(status.code().unwrap_or_default());
            }
            Ok(status) => failures.push(format!("{python} {} failed: {status}", script.display())),
            Err(_) => continue, // not installed under this name
        }
    }
    if failures.is_empty() {
        Err("python 3 not found (tried $PYTHON, python3, python); `pip install -r tools/art/requirements.txt`".into())
    } else {
        Err(failures.join("\n"))
    }
}

pub fn rasterize(name: &str, svg: &[u8], scale: u32) -> Result<Vec<u8>, String> {
    render(name, svg, scale)?
        .encode_png()
        .map_err(|e| format!("{name}.svg: {e}"))
}

fn render(name: &str, svg: &[u8], scale: u32) -> Result<Pixmap, String> {
    let text = std::str::from_utf8(svg).map_err(|e| format!("{name}.svg: {e}"))?;
    // Text must already be outlines, and the design tokens resolved.
    for forbidden in ["<text", "var("] {
        if text.contains(forbidden) {
            return Err(format!(
                "{name}.svg contains `{forbidden}`: text must be outlined and tokens resolved"
            ));
        }
    }
    let tree = resvg::usvg::Tree::from_data(
        svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .map_err(|e| format!("{name}.svg: {e}"))?;
    let size = tree.size();
    let w = (size.width() * scale as f32).ceil() as u32;
    let h = (size.height() * scale as f32).ceil() as u32;
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(w, h).ok_or(format!("{name}.svg: empty image"))?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

fn read_tree(dir: &Path) -> Result<Tree, String> {
    fn walk(base: &Path, dir: &Path, out: &mut Tree) -> Result<(), String> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(()); // a missing folder is an empty tree
        };
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                walk(base, &path, out)?;
            } else {
                let rel = path.strip_prefix(base).map_err(|e| e.to_string())?;
                let rel = rel.to_string_lossy().replace('\\', "/");
                out.insert(
                    rel,
                    fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                );
            }
        }
        Ok(())
    }
    let mut out = Tree::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

/// Replaces the contents of `dir` with `tree` (so files that are gone vanish).
fn write_tree(dir: &Path, tree: &Tree) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for (rel, data) in tree {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().ok_or("bad path")?).map_err(|e| e.to_string())?;
        fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("wrote {} files to {}", tree.len(), dir.display());
    Ok(())
}

fn compare(fresh: &Tree, committed: &Tree, dir: &str) -> Result<(), String> {
    let mut problems = Vec::new();
    for (rel, data) in fresh {
        match committed.get(rel) {
            None => problems.push(format!("missing from the repository: {rel}")),
            Some(old) if old != data => problems.push(format!("differs: {rel}")),
            Some(_) => {}
        }
    }
    for rel in committed.keys().filter(|r| !fresh.contains_key(*r)) {
        problems.push(format!("no longer generated: {rel}"));
    }
    if problems.is_empty() {
        println!("art is up to date ({} files)", fresh.len());
        Ok(())
    } else {
        Err(format!(
            "{dir} is stale; run `cargo xtask art`:\n  {}",
            problems.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="6"><rect width="10" height="6" fill="#f00"/></svg>"##;

    fn png_size(png: &[u8]) -> (u32, u32) {
        // IHDR: width and height are big-endian u32 at bytes 16..24.
        let n = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
        (n(16), n(20))
    }

    #[test]
    fn rasterizes_at_both_scales() {
        assert_eq!(
            png_size(&rasterize("s", SQUARE.as_bytes(), 1).unwrap()),
            (10, 6)
        );
        assert_eq!(
            png_size(&rasterize("s", SQUARE.as_bytes(), 2).unwrap()),
            (20, 12)
        );
    }

    #[test]
    fn same_input_gives_the_same_bytes() {
        assert_eq!(
            rasterize("s", SQUARE.as_bytes(), 2),
            rasterize("s", SQUARE.as_bytes(), 2)
        );
    }

    #[test]
    fn refuses_text_and_unresolved_tokens() {
        let with_text = SQUARE.replace("<rect", "<text>A</text><rect");
        assert!(
            rasterize("t", with_text.as_bytes(), 1)
                .unwrap_err()
                .contains("<text")
        );
        let with_var = SQUARE.replace("#f00", "var(--ember-500)");
        assert!(
            rasterize("v", with_var.as_bytes(), 1)
                .unwrap_err()
                .contains("var(")
        );
    }

    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
    }
    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
    }

    fn red(w: u32, h: u32) -> Pixmap {
        let mut p = Pixmap::new(w, h).unwrap();
        p.fill(resvg::tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        p
    }

    #[test]
    fn bmp_has_the_wizard_size_and_padded_rows() {
        // 55 wide: 165 bytes a row, padded to 168.
        let bmp = encode_bmp(&red(55, 55));
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(u32_at(&bmp, 18), 55);
        assert_eq!(u32_at(&bmp, 22), 55);
        assert_eq!(u16_at(&bmp, 28), 24);
        assert_eq!(bmp.len(), 54 + 168 * 55);
        assert_eq!(u32_at(&bmp, 2) as usize, bmp.len());
        assert_eq!(&bmp[54..57], &[0, 0, 255]); // blue, green, red
    }

    #[test]
    fn transparent_bmp_pixels_become_white() {
        let bmp = encode_bmp(&Pixmap::new(2, 2).unwrap());
        assert_eq!(&bmp[54..57], &[255, 255, 255]);
    }

    #[test]
    fn ico_lists_every_size_from_16_to_256() {
        let sizes = [16u32, 24, 32, 48, 64, 128, 256];
        let icons: Vec<(u32, Pixmap)> = sizes.iter().map(|&s| (s, red(s, s))).collect();
        let ico = encode_ico(&icons).unwrap();
        assert_eq!(u16_at(&ico, 2), 1);
        assert_eq!(u16_at(&ico, 4) as usize, sizes.len());
        for (i, size) in sizes.iter().enumerate() {
            let e = 6 + 16 * i;
            assert_eq!(ico[e] as u32, size % 256, "width of entry {i}");
            assert_eq!(ico[e + 1] as u32, size % 256, "height of entry {i}");
            let (len, offset) = (u32_at(&ico, e + 8) as usize, u32_at(&ico, e + 12) as usize);
            assert_eq!(u32_at(&ico, offset + 4), *size); // DIB width
            assert_eq!(u32_at(&ico, offset + 8), 2 * size); // colour + mask
            assert!(offset + len <= ico.len());
        }
        let last = 6 + 16 * (sizes.len() - 1);
        assert_eq!(
            u32_at(&ico, last + 8) as usize + u32_at(&ico, last + 12) as usize,
            ico.len()
        );
    }

    #[test]
    fn icns_holds_a_png_of_every_size() {
        let icons: Vec<(u32, Pixmap)> = [32u32, 64, 128, 256, 512, 1024]
            .iter()
            .map(|&s| (s, red(s, s)))
            .collect();
        let icns = encode_icns(&icons).unwrap();
        let len = |at: usize| u32::from_be_bytes(icns[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(len(4), icns.len());
        let mut at = 8;
        for (kind, size) in ICNS {
            assert_eq!(&icns[at..at + 4], kind);
            assert_eq!(&icns[at + 8..at + 16], b"\x89PNG\r\n\x1a\n");
            // The width, first field of the PNG's header.
            assert_eq!(len(at + 24), size as usize);
            at += len(at + 4);
        }
        assert_eq!(at, icns.len());
        assert!(encode_icns(&icons[1..]).is_err());
    }

    #[test]
    fn compare_reports_every_kind_of_difference() {
        let tree = |items: &[(&str, &[u8])]| -> Tree {
            items
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_vec()))
                .collect()
        };
        let fresh = tree(&[("same", b"1"), ("changed", b"2"), ("new", b"3")]);
        let committed = tree(&[("same", b"1"), ("changed", b"x"), ("gone", b"4")]);
        let err = compare(&fresh, &committed, "gen").unwrap_err();
        assert!(err.contains("differs: changed"));
        assert!(err.contains("missing from the repository: new"));
        assert!(err.contains("no longer generated: gone"));
        assert!(!err.contains("same"));
        assert!(compare(&fresh, &fresh, "gen").is_ok());
    }
}
