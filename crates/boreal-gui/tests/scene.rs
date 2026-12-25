//! The static scene: generated images against the manifest, texture scale,
//! and the window drawn without a host.

use boreal_gui::assets::{Manifest, texture_scale_for};
use boreal_gui::bridge::FakeBridge;
use boreal_gui::views::{self, knob_zone, slider_zone};
use boreal_gui::{BorealUi, Shared, UserSettings};
use egui::{Rect, pos2, vec2};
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

/// The TN-1: on the floor (150 px wide, with every light but the plugs,
/// which the cables layer draws) and its big view, with a sprite for every
/// light it shows and its buttons.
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
    assert_eq!((body.w, body.h), (150, 265));
    let big = &manifest.objects["tn1_big"];
    let lamps = |o: &boreal_gui::assets::Object| -> Vec<String> {
        let names = o.lamps.iter().map(|l| l.name.clone());
        names.filter(|n| !n.starts_with("plug_")).collect()
    };
    assert_eq!(lamps(floor), lamps(big));
    assert_eq!(lamps(floor).len(), floor.lamps.len(), "no plug");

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

fn zone(o: &boreal_gui::assets::Object, name: &str) -> Rect {
    let hit = o
        .hits
        .iter()
        .find(|h| h.name == name)
        .unwrap_or_else(|| panic!("no zone {name}"));
    let [x, y, w, h] = hit.rect;
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Where an object's image goes in the window.
fn placed(name: &str) -> Rect {
    let manifest = Manifest::embedded();
    let o = &manifest.objects[name];
    let i = manifest.images[&o.image];
    Rect::from_min_size(pos2(o.x, o.y), vec2(i.w as f32, i.h as f32))
}

/// Every zone of an object that takes the pointer, in the window: click
/// zones, knobs and sliders.
fn controls(name: &str) -> Vec<(String, Rect)> {
    let manifest = Manifest::embedded();
    let o = &manifest.objects[name];
    let hits = o.hits.iter().map(|h| (h.name.clone(), zone(o, &h.name)));
    let knobs = o.knobs.iter().map(|k| {
        let [w, h] = manifest.filmstrips[&k.filmstrip].cell;
        (k.label.clone(), knob_zone(k, vec2(w as f32, h as f32)))
    });
    let sliders = o.sliders.iter().map(|s| {
        let cap = manifest.images[&s.cap];
        let zone = slider_zone(s, vec2(cap.w as f32, cap.h as f32));
        (s.label.clone(), zone)
    });
    hits.chain(knobs)
        .chain(sliders)
        .map(|(label, r)| (format!("{name} {label}"), r.translate(o.origin())))
        .collect()
}

/// Top bar, floor, stage: one above the other down the whole window, no
/// rack, each object in its own.
#[test]
fn window_zones() {
    let full = |top: f32, bottom: f32| Rect::from_x_y_ranges(0.0..=1200.0, top..=bottom);
    let (bar, floor, stage) = (full(0.0, 56.0), full(56.0, 430.0), full(430.0, 870.0));
    assert_eq!(placed("topbar"), bar);
    assert_eq!(placed("floor"), floor);
    assert_eq!(placed("stage"), stage);
    assert!(!Manifest::embedded().objects.contains_key("rack"));
    assert!(!views::OBJECTS.contains(&"rack"));
    for (name, x) in [("tn1", 86.0), ("clamp", 305.0), ("ember", 524.0)] {
        let r = placed(name);
        assert!(floor.contains_rect(r), "{name}: {r:?}");
        assert_eq!(r, Rect::from_min_size(pos2(x, 112.0), vec2(150.0, 265.0)));
    }
    let (head, cab) = (placed("forge_a"), placed("cab_a"));
    for (name, r) in [("forge_a", head), ("cab_a", cab)] {
        assert!(stage.contains_rect(r), "{name} is whole: {r:?}");
    }
    assert!(cab.right() < head.left(), "side by side");
    assert!((cab.bottom() - head.bottom()).abs() <= 2.0, "on the ground");
    for name in ["live_tuner", "vu_in", "vu_out"] {
        assert!(bar.contains_rect(placed(name)), "{name}");
    }
}

/// A press never lands on two objects' controls.
#[test]
fn controls_do_not_overlap() {
    let all: Vec<_> = views::OBJECTS.iter().map(|n| (n, controls(n))).collect();
    assert!(all.iter().map(|(_, c)| c.len()).sum::<usize>() > 25);
    for (i, (_, a)) in all.iter().enumerate() {
        for (_, b) in &all[i + 1..] {
            for (la, ra) in a {
                for (lb, rb) in b {
                    assert!(!ra.intersects(*rb), "{la} {ra:?} and {lb} {rb:?}");
                }
            }
        }
    }
}

/// Every amp stands where FORGE does, with its jack in the same place, and
/// its own controls are apart too.
#[test]
fn every_amp_takes_the_same_place() {
    let objects = &Manifest::embedded().objects;
    for name in views::AMPS_OFF {
        assert_eq!(placed(name), placed("forge_a"));
        assert_eq!(objects[*name].input, objects["forge_a"].input);
        let c = controls(name);
        assert!(c.len() >= 9, "{c:?}");
        for (i, (la, a)) in c.iter().enumerate() {
            for (lb, b) in &c[i + 1..] {
                assert!(!a.intersects(*b), "{la} {a:?} and {lb} {b:?}");
            }
        }
    }
}

/// No cable passes over a knob, a slider or a button, wherever the TN-1's
/// cable is, and the last one gets to the amp.
#[test]
fn cable_clears_the_controls() {
    let mut zones = Vec::new();
    for name in [
        "tn1",
        "clamp",
        "ember",
        "forge_a",
        "rampart_a",
        "regent_a",
        "sovereign_a",
    ] {
        for (label, r) in controls(name) {
            // The plugs are in the TN-1's jacks, and enter the sides of the
            // two treadles.
            if label.contains("jack_") {
                continue;
            }
            let side = matches!(label.as_str(), "tn1 pedal" | "clamp treadle");
            zones.push((label, if side { r.shrink(6.0) } else { r }));
        }
    }
    assert!(zones.len() > 20, "{zones:?}");
    let input = Manifest::embedded().objects["forge_a"].input.unwrap();
    let jack = placed("forge_a").min + vec2(input[0], input[1]);
    let mut starts = Vec::new();
    for bypass in [false, true] {
        let mut h = harness(boreal(), 1.0);
        h.state()
            .shared()
            .tuner_bypass
            .store(bypass, std::sync::atomic::Ordering::Relaxed);
        h.run_steps(2);
        let cables: Vec<_> = h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::CubicBezier(c) if c.stroke.width > 6.0 => Some(c),
                _ => None,
            })
            .collect();
        for c in &cables {
            for k in 0..=100 {
                let at = c.sample(k as f32 / 100.0);
                for (label, r) in &zones {
                    let r = r.expand(c.stroke.width / 2.0 - 1.0);
                    assert!(!r.contains(at), "a cable over {label} at {at:?}");
                }
            }
        }
        assert!(
            cables.iter().any(|c| c.points[3] == jack),
            "no cable to the amp"
        );
        // The TN-1's leaves from the side of its box.
        let out = cables
            .iter()
            .map(|c| c.points[0])
            .filter(|p| (240.0..270.0).contains(&p.x) && p.y < 430.0);
        starts.push(out.map(|p| p.y as i32).max().unwrap());
    }
    assert!(starts[1] > starts[0] + 30, "{starts:?}");
}

/// The TN-1's two outputs (rule R42), on the floor and in its big view:
/// OUTPUT above BYPASS, right of the box, apart from each other and from
/// the pedal.
#[test]
fn tn1_jack_zones() {
    let manifest = Manifest::embedded();
    for (name, face_w) in [("tn1", 150.0), ("tn1_big", 440.0)] {
        let o = &manifest.objects[name];
        let (out, byp, pedal) = (
            zone(o, "jack_output"),
            zone(o, "jack_bypass"),
            zone(o, "pedal"),
        );
        assert!(!out.intersects(byp), "{name}: {out:?} {byp:?}");
        assert!(out.bottom() < byp.top(), "{name}: OUTPUT above BYPASS");
        for z in [out, byp] {
            // The small one's pedal zone is its whole box: they share an edge.
            assert!(z.left() >= pedal.right(), "{name}: {z:?} on the pedal");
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
        assert_eq!((p.2, p.3), (150, 265));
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
        ("a_mic_x", 0.32, 0.32),
        ("a_mic_y", 0.32, 0.32),
        ("a_mic_distance", 2.5 / 30.0, 2.5 / 30.0),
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

/// SOVEREIGN's second input: the cable goes to it, clear of the first one,
/// which can still be clicked, and of the knobs.
#[test]
fn cable_reaches_the_second_input() {
    let bridge = FakeBridge::new(&[("a_model", 1.0, 0.0), ("a_sovereign_input", 0.0, 1.0)]);
    let boreal = BorealUi::new(
        Box::new(bridge),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = harness(boreal, 1.0);
    h.run_steps(2);
    let zones = controls("sovereign_a");
    let zone = |name: &str| {
        let found = zones.iter().find(|(label, _)| label.ends_with(name));
        found.unwrap_or_else(|| panic!("{name} in {zones:?}")).1
    };
    let jack = zone("jack_2").center();
    let cable = h.output().shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::CubicBezier(c) if c.stroke.width > 6.0 && c.points[3].distance(jack) < 0.5 => {
            Some(c.clone())
        }
        _ => None,
    });
    let cable = cable.expect("no cable to the second input");
    for k in 0..=100 {
        let at = cable.sample(k as f32 / 100.0);
        for (label, r) in zones.iter().filter(|(label, _)| !label.ends_with("jack_2")) {
            let r = r.expand(cable.stroke.width / 2.0 - 1.0);
            assert!(!r.contains(at), "the cable over {label} at {at:?}");
        }
    }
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

/// The window at rest at a zoom of `ppp`, against its reference.
#[cfg(feature = "snapshots")]
fn snapshot_at(ppp: f32, name: &str) {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(ppp)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal());
    h.run_steps(2);
    h.snapshot(name);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_window_at_rest() {
    snapshot_at(1.0, "snapshot_window_at_rest");
}

/// The smallest and the largest zoom.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_window_75() {
    snapshot_at(0.75, "snapshot_window_75");
}

#[cfg(feature = "snapshots")]
fn snapshot_amp(entries: &[(&'static str, f32, f32)], name: &str) {
    let boreal = BorealUi::new(
        Box::new(FakeBridge::new(entries)),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    h.snapshot(name);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_rampart() {
    let entries = [
        ("a_model", 1.0 / 3.0, 0.0),
        ("a_rampart_channel", 1.0, 1.0),
        ("a_mic_x", 0.32, 0.32),
        ("a_mic_y", 0.32, 0.32),
        ("a_rampart_crunch", 1.0, 1.0),
        ("a_rampart_rhythm_pre", 0.6, 0.6),
        ("a_rampart_rhythm_post", 0.5, 0.5),
        ("a_rampart_lead_pre", 0.6, 0.6),
        ("a_rampart_lead_post", 0.5, 0.5),
        ("a_rampart_low", 0.5, 0.5),
        ("a_rampart_mid", 0.35, 0.5),
        ("a_rampart_high", 0.65, 0.5),
        ("a_rampart_resonance", 0.5, 0.5),
        ("a_rampart_presence", 0.5, 0.5),
    ];
    snapshot_amp(&entries, "snapshot_rampart");
}

/// REGENT with two of its knobs out.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_regent() {
    let entries = [
        ("a_model", 2.0 / 3.0, 0.0),
        ("a_mic_x", 0.32, 0.32),
        ("a_mic_y", 0.32, 0.32),
        ("a_regent_lead_on", 1.0, 1.0),
        ("a_regent_volume", 0.7, 0.7),
        ("a_regent_treble", 0.7, 0.7),
        ("a_regent_bass", 0.2, 0.2),
        ("a_regent_middle", 0.4, 0.4),
        ("a_regent_master", 0.4, 0.4),
        ("a_regent_lead_drive", 0.65, 0.65),
        ("a_regent_lead_master", 0.5, 0.5),
        ("a_regent_presence", 0.5, 0.5),
        ("a_regent_bright", 0.0, 0.0),
        ("a_regent_shift", 1.0, 0.0),
        ("a_regent_deep", 1.0, 0.0),
        ("a_regent_geq_on", 1.0, 1.0),
        ("a_regent_geq_80", 0.71, 0.71),
        ("a_regent_geq_240", 0.5, 0.5),
        ("a_regent_geq_750", 0.29, 0.29),
        ("a_regent_geq_2200", 0.6, 0.6),
        ("a_regent_geq_6600", 0.71, 0.71),
    ];
    snapshot_amp(&entries, "snapshot_regent");
}

/// SOVEREIGN with the guitar in its second input.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_sovereign() {
    let entries = [
        ("a_model", 1.0, 0.0),
        ("a_mic_x", 0.32, 0.32),
        ("a_mic_y", 0.32, 0.32),
        ("a_sovereign_input", 0.0, 1.0),
        ("a_sovereign_gain", 0.7, 0.7),
        ("a_sovereign_master", 0.5, 0.5),
        ("a_sovereign_bass", 0.5, 0.5),
        ("a_sovereign_middle", 0.6, 0.6),
        ("a_sovereign_treble", 0.6, 0.6),
        ("a_sovereign_presence", 0.5, 0.5),
    ];
    snapshot_amp(&entries, "snapshot_sovereign");
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_window_150() {
    snapshot_at(1.5, "snapshot_window_150");
}
