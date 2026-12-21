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

/// The TN-1: on the floor (at rest, its CHECK LED lit when it is open) and
/// its big view, with a sprite for every light it shows and its buttons.
#[test]
fn tn1_in_the_manifest() {
    let json = std::fs::read_to_string(gen_dir().join("manifest.json")).unwrap();
    let manifest = Manifest::parse(&json).unwrap();
    for name in ["tn1", "tn1_big"] {
        let o = &manifest.objects[name];
        for image in manifest.images_of(o) {
            assert!(manifest.images.contains_key(image), "{name}: {image}");
            for scale in [1, 2] {
                let path = gen_dir().join(format!("{image}@{scale}x.png"));
                assert!(path.is_file(), "missing {}", path.display());
            }
        }
        assert!(o.hits.iter().any(|h| h.name == "pedal"), "{name}");
        assert!(
            o.lamps.iter().all(|l| l.off.is_none()),
            "{name}: lit sprites only"
        );
    }

    let floor = &manifest.objects["tn1"];
    let body = manifest.images[&floor.image];
    assert_eq!((body.w, body.h), (100, 177));
    let lamps: Vec<&str> = floor.lamps.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(lamps, ["check"]);

    let big = &manifest.objects["tn1_big"];
    let body = manifest.images[&big.image];
    // The 440 × 778 face and, to its right, its two bare output jacks.
    assert_eq!(body.h, 778);
    assert!((450..=480).contains(&body.w), "{}", body.w);
    let names: Vec<&str> = big.lamps.iter().map(|l| l.name.as_str()).collect();
    let leds: Vec<String> = (-10..=10).map(|i| format!("led_{i}")).collect();
    let in_order: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| n.starts_with("led_"))
        .collect();
    assert_eq!(in_order, leds, "the 21 LEDs, left to right");
    for name in [
        "check",
        "flat_arrow",
        "sharp_arrow",
        "sharp",
        "seg_a",
        "seg_b",
        "seg_c",
        "seg_d",
        "seg_e",
        "seg_f",
        "seg_g",
        "plug_output",
        "plug_bypass",
    ] {
        assert!(names.contains(&name), "tn1_big: {name}");
    }
    // The plugs' cables run out of the window's bottom.
    for lamp in big.lamps.iter().filter(|l| l.name.starts_with("plug_")) {
        let sprite = manifest.images[&lamp.on];
        let bottom = big.origin().y + lamp.cy + sprite.h as f32 / 2.0;
        assert!(bottom >= 870.0, "{}: {bottom}", lamp.name);
    }
    let xs: Vec<f32> = big
        .lamps
        .iter()
        .filter(|l| l.name.starts_with("led_"))
        .map(|l| l.cx)
        .collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    for zone in ["stream_cent", "mode", "pitch_down", "pitch_up", "pedal"] {
        assert!(big.hits.iter().any(|h| h.name == zone), "tn1_big: {zone}");
    }
    // The 14 modes printed on the scale, each under one of the 21 LEDs.
    let raw: serde_json::Value = serde_json::from_str(&json).unwrap();
    let modes = raw["objects"]["tn1_big"]["modes"].as_array().unwrap();
    assert_eq!(modes.len(), 14);
    let at: Vec<i64> = modes.iter().map(|m| m["led"].as_i64().unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    assert!(at.iter().all(|i| (-10..=10).contains(i)));
}

fn zone(o: &boreal_gui::assets::Object, name: &str) -> egui::Rect {
    let hit = o
        .hits
        .iter()
        .find(|h| h.name == name)
        .unwrap_or_else(|| panic!("no zone {name}"));
    let [x, y, w, h] = hit.rect;
    egui::Rect::from_min_size(egui::pos2(x, y), vec2(w, h))
}

/// The TN-1's two outputs (rule R42), on the floor and in its big view:
/// OUTPUT above BYPASS, right of the box, apart from each other and from
/// the pedal.
#[test]
fn tn1_jack_zones() {
    let manifest = Manifest::embedded();
    for (name, face_w) in [("tn1", 100.0), ("tn1_big", 440.0)] {
        let o = &manifest.objects[name];
        let (out, byp, pedal) = (
            zone(o, "jack_output"),
            zone(o, "jack_bypass"),
            zone(o, "pedal"),
        );
        assert!(!out.intersects(byp), "{name}: {out:?} {byp:?}");
        assert!(out.bottom() < byp.top(), "{name}: OUTPUT above BYPASS");
        for z in [out, byp] {
            assert!(!z.intersects(pedal), "{name}: {z:?} on the pedal");
            assert!(z.left() >= face_w - 0.5, "{name}: {z:?} on the box");
        }
    }
    // On the floor, they stay clear of CLAMP's zones.
    let tn1 = &manifest.objects["tn1"];
    let clamp = &manifest.objects["clamp"];
    for jack in ["jack_output", "jack_bypass"] {
        let z = zone(tn1, jack).translate(vec2(tn1.x, tn1.y));
        for hit in &clamp.hits {
            let c = zone(clamp, &hit.name).translate(vec2(clamp.x, clamp.y));
            assert!(!z.intersects(c), "{jack} and clamp {}", hit.name);
        }
        assert!(z.right() < clamp.x, "{jack}: {z:?}");
    }
}

/// The cables layer in two versions, the TN-1's cable in OUTPUT or in
/// BYPASS: the same size and place, 1x and 2x.
#[test]
fn cable_variants() {
    let manifest = Manifest::embedded();
    let (a, b) = (
        &manifest.objects["floor_cables"],
        &manifest.objects["floor_cables_bypass"],
    );
    assert_eq!(
        (a.image.as_str(), b.image.as_str()),
        ("floor_cables", "floor_cables_bypass")
    );
    assert_eq!((a.x, a.y), (b.x, b.y));
    let (ia, ib) = (manifest.images[&a.image], manifest.images[&b.image]);
    assert_eq!((ia.w, ia.h), (ib.w, ib.h));
    for scale in [1, 2] {
        for image in ["floor_cables", "floor_cables_bypass"] {
            let path = gen_dir().join(format!("{image}@{scale}x.png"));
            assert_eq!(png_size(&path), (ia.w * scale, ia.h * scale), "{image}");
        }
    }
    let bytes = |image: &str| std::fs::read(gen_dir().join(format!("{image}@1x.png"))).unwrap();
    assert_ne!(bytes("floor_cables"), bytes("floor_cables_bypass"));
}

/// On the floor, left to right: TN-1, CLAMP, EMBER, apart.
#[test]
fn floor_order() {
    let manifest = Manifest::embedded();
    let span = |name: &str| {
        let o = &manifest.objects[name];
        let i = manifest.images[&o.image];
        (o.x, o.x + i.w as f32, i.w, i.h)
    };
    let pedals = ["tn1", "clamp", "ember"].map(span);
    for (a, b) in pedals.iter().zip(&pedals[1..]) {
        assert!(a.1 < b.0, "{pedals:?}");
    }
    for p in pedals {
        assert_eq!((p.2, p.3), (100, 177));
    }
    // The tuner pedal is part of the scene, at the head of the board.
    let order = boreal_gui::views::OBJECTS;
    let pos = |n: &str| order.iter().position(|o| *o == n).unwrap();
    assert!(pos("floor") < pos("tn1") && pos("tn1") < pos("clamp"));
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
