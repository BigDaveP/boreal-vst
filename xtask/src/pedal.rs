//! `cargo xtask pedal <folder>...`: checks pedals against the standard
//! (`docs/standard/pedales.md`) and draws their faces.
//!
//! `tools/pedal/pedal.py` reads `pedal.json`, prints the rules it breaks and
//! draws the face; this turns it into `target/pedals/<id>.png`. Then the
//! `standard` example of `boreal-blocks` measures the sound, and plays the
//! pedal into `target/pedals/<id>.wav`: without it, then with it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::art::{python, rasterize};

/// Exit code of the script when the pedal breaks a rule.
const BROKEN: i32 = 3;

pub fn run(folders: &[String]) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask is not inside the workspace")?;
    let out = root.join("target/pedals");
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut broken = 0;
    for folder in folders {
        // From the folder's real name, so that `.` works too.
        let path = fs::canonicalize(folder).map_err(|e| format!("{folder}: {e}"))?;
        let id = path
            .file_name()
            .ok_or(format!("{folder} has no name"))?
            .to_string_lossy()
            .into_owned();
        println!("{id}");
        let wav = out.join(format!("{id}.wav"));
        let _ = fs::remove_file(&wav);
        // The sound is measured even when the sheet is wrong: one run says it all.
        let sheet = check(root, &path, &id, &out)?;
        let sound = measure(root, &path, &out)?;
        if sheet {
            println!("  face: target/pedals/{id}.png");
        }
        if wav.exists() {
            println!("  sound: target/pedals/{id}.wav");
        }
        broken += usize::from(!(sheet && sound));
    }
    match broken {
        0 => Ok(()),
        n => Err(format!("{n} pedal(s) break the standard")),
    }
}

/// Whether the pedal follows the standard; if so, its face is drawn.
fn check(root: &Path, folder: &Path, id: &str, out: &Path) -> Result<bool, String> {
    let svg = out.join(format!("{id}.svg"));
    let png = out.join(format!("{id}.png"));
    // A face from an earlier run must not pass for this one's.
    for old in [&svg, &png] {
        let _ = fs::remove_file(old);
    }
    let script = root.join("tools/pedal/pedal.py");
    let args = || -> Vec<PathBuf> { vec![folder.into(), svg.clone()] };
    if python(&script, &[BROKEN], args)? == BROKEN {
        return Ok(false);
    }
    let drawing = fs::read(&svg).map_err(|e| format!("{}: {e}", svg.display()))?;
    fs::write(&png, rasterize(id, &drawing, 2)?).map_err(|e| format!("{}: {e}", png.display()))?;
    Ok(true)
}

/// Whether the sound follows the standard. A release build: the processor load
/// is one of the rules.
fn measure(root: &Path, folder: &Path, out: &Path) -> Result<bool, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(root)
        .args(["run", "--release", "--quiet", "--package", "boreal-blocks"])
        .args(["--example", "standard", "--", "--out"])
        .args([out, folder])
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    match status.code() {
        Some(0) => Ok(true),
        Some(BROKEN) => Ok(false),
        _ => Err(format!("the measure of the sound failed: {status}")),
    }
}
