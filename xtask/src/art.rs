//! `cargo xtask art [--check]`: the plugin's images.
//!
//! `tools/art/export.py` writes SVG layers (text already outlined) and
//! `manifest.json`; this rasterises every SVG at 1x and 2x with resvg and puts
//! the result in `crates/boreal-gui/assets/gen/`. With `--check`, nothing is
//! written: the tree is regenerated in a temporary folder and compared byte
//! for byte with the committed one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Tree = BTreeMap<String, Vec<u8>>;

const SCALES: [u32; 2] = [1, 2];

pub fn run(check: bool) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask is not inside the workspace")?
        .to_path_buf();
    let gen_dir = root.join("crates/boreal-gui/assets/gen");
    let scratch = std::env::temp_dir().join(format!("boreal-art-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    let result = build(&root, &scratch).and_then(|fresh| {
        if check {
            compare(&fresh, &read_tree(&gen_dir)?)
        } else {
            write_tree(&gen_dir, &fresh)
        }
    });
    let _ = fs::remove_dir_all(&scratch);
    result
}

/// Runs the exporter and rasterises its SVGs. Returns the whole `gen/` tree.
fn build(root: &Path, scratch: &Path) -> Result<Tree, String> {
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
        "fonts/Archivo-ExpandedBlack.ttf",
    ] {
        let data = fs::read(svg_dir.join(rel))
            .map_err(|e| format!("export.py did not write {rel}: {e}"))?;
        tree.insert(rel.to_string(), data);
    }
    Ok(tree)
}

/// Python 3 under whichever name the platform uses (`PYTHON` overrides).
/// A candidate that runs but fails is not the end: on Windows, `python3` can be
/// the Microsoft Store stub, which exits with an error instead of running the
/// script. Every failure is reported if no candidate succeeds.
fn export(root: &Path, out: &Path) -> Result<(), String> {
    let script = root.join("tools/art/export.py");
    let mut candidates: Vec<String> = std::env::var("PYTHON").into_iter().collect();
    candidates.extend(["python3".to_string(), "python".to_string()]);
    let mut failures = Vec::new();
    for python in &candidates {
        let _ = fs::remove_dir_all(out); // nothing left over from a failed attempt
        match Command::new(python).arg(&script).arg(out).status() {
            Ok(status) if status.success() => return Ok(()),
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

fn rasterize(name: &str, svg: &[u8], scale: u32) -> Result<Vec<u8>, String> {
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
    pixmap.encode_png().map_err(|e| format!("{name}.svg: {e}"))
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

fn compare(fresh: &Tree, committed: &Tree) -> Result<(), String> {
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
            "crates/boreal-gui/assets/gen is stale; run `cargo xtask art`:\n  {}",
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
        let err = compare(&fresh, &committed).unwrap_err();
        assert!(err.contains("differs: changed"));
        assert!(err.contains("missing from the repository: new"));
        assert!(err.contains("no longer generated: gone"));
        assert!(!err.contains("same"));
        assert!(compare(&fresh, &fresh).is_ok());
    }
}
