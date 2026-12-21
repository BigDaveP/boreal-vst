//! The static scene: generated images against the manifest, texture scale,
//! and the window drawn without a host.

use boreal_gui::assets::{Manifest, texture_scale_for};
use boreal_gui::bridge::FakeBridge;
use boreal_gui::{BorealUi, Shared, UserSettings};
use egui::vec2;
use egui_kittest::Harness;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn gen_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/gen")
}

/// Width and height of a PNG, from its header.
fn png_size(path: &Path) -> (u32, u32) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let info = reader.info();
    (info.width, info.height)
}

#[test]
fn manifest_matches_files() {
    let json = std::fs::read_to_string(gen_dir().join("manifest.json")).unwrap();
    let manifest = Manifest::parse(&json).unwrap();
    assert!(!manifest.images.is_empty() && !manifest.filmstrips.is_empty());

    let sizes = manifest
        .images
        .iter()
        .map(|(name, i)| (name, (i.w, i.h)))
        .chain(manifest.filmstrips.iter().map(|(name, f)| {
            assert_eq!(f.frames, 128, "{name}");
            (name, (f.cell[0], f.cell[1] * f.frames))
        }));
    for (name, (w, h)) in sizes {
        for scale in [1, 2] {
            let path = gen_dir().join(format!("{name}@{scale}x.png"));
            assert!(path.is_file(), "missing {}", path.display());
            assert_eq!(
                png_size(&path),
                (w * scale, h * scale),
                "{}",
                path.display()
            );
        }
    }
}

#[test]
fn texture_scale_for_ppp() {
    assert_eq!(texture_scale_for(0.75), 1);
    assert_eq!(texture_scale_for(1.0), 1);
    assert_eq!(texture_scale_for(1.25), 2);
    assert_eq!(texture_scale_for(2.25), 2);
}

/// Some settings away from zero, so lamps and knobs show.
fn bridge() -> FakeBridge {
    FakeBridge::new(&[
        ("out_volume", 0.75, 0.75),
        ("clamp_on", 1.0, 1.0),
        ("clamp_thresh", 0.35, 0.35),
        ("clamp_decay", 0.4, 0.4),
        ("ember_on", 1.0, 0.0),
        ("ember_drive", 0.3, 0.5),
        ("ember_tone", 0.6, 0.5),
        ("ember_level", 0.5, 0.5),
        ("a_forge_channel", 0.5, 0.0),
        ("a_forge_c2_gain", 0.55, 0.5),
        ("a_forge_c2_bass", 0.5, 0.5),
        ("a_forge_c2_mid", 0.45, 0.5),
        ("a_forge_c2_treble", 0.6, 0.5),
        ("a_forge_c2_presence", 0.5, 0.5),
        ("a_forge_c2_master", 0.4, 0.5),
        ("a_forge_resonance", 0.5, 0.5),
        ("a_forge_geq_on", 1.0, 0.0),
        ("a_forge_geq_80", 0.5, 0.5),
        ("a_forge_geq_240", 0.6, 0.5),
        ("a_forge_geq_750", 0.4, 0.5),
        ("a_forge_geq_2200", 0.5, 0.5),
        ("a_forge_geq_6600", 0.65, 0.5),
    ])
}

fn boreal() -> BorealUi {
    BorealUi::new(
        Box::new(bridge()),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"))
}

fn harness(boreal: BorealUi, ppp: f32) -> Harness<'static, BorealUi> {
    Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(ppp)
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal)
}

/// The host closes and reopens the window: a new egui context each time,
/// the textures released in between.
#[test]
fn ui_survives_close_and_reopen() {
    for _ in 0..3 {
        let mut h = harness(boreal(), 1.0);
        h.run_steps(3);
        assert_eq!(h.state().texture_scale(), Some(1));
        h.state_mut().release_textures();
        assert_eq!(h.state().texture_scale(), None);
        drop(h);
    }

    // One interface kept across openings, as the editor does.
    let mut kept = Some(boreal());
    for _ in 0..3 {
        let mut h = harness(kept.take().unwrap(), 1.0);
        h.run_steps(3);
        h.state_mut().release_textures();
        kept = Some(h.into_state());
    }
}

/// The 2x images from 1.25 pixels per point up; reloaded when the scale
/// changes while the window is open.
#[test]
fn textures_follow_the_scale() {
    let mut h = harness(boreal(), 1.0);
    h.run_steps(1);
    assert_eq!(h.state().texture_scale(), Some(1));
    h.set_pixels_per_point(1.25);
    h.run_steps(1);
    assert_eq!(h.state().texture_scale(), Some(2));
    h.set_pixels_per_point(0.75);
    h.run_steps(1);
    assert_eq!(h.state().texture_scale(), Some(1));
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_window_at_rest() {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal());
    h.run_steps(2);
    h.snapshot("snapshot_window_at_rest");
}
