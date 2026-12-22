//! What a pedal made of blocks promises: the same rules as the native ones,
//! whatever is in its file.

use boreal_blocks::{BLOCKS, BlockPedal, MAX_OUT, Pedal, TICK};
use boreal_dsp::Mono;
use boreal_dsp::ember::{Ember, EmberSettings};
use boreal_dsp::testkit::{
    assert_clean, noise, process_in_blocks, rms_db, run_no_alloc, silence, sine,
};
use serde_json::{Value as Json, json};

const SR: f32 = 48_000.0;
const FILES: [(&str, &str); 9] = [
    ("press", include_str!("../../../pedals/press/pedal.json")),
    ("howl", include_str!("../../../pedals/howl/pedal.json")),
    ("delve", include_str!("../../../pedals/delve/pedal.json")),
    ("ember", include_str!("../../../pedals/ember/pedal.json")),
    ("anvil", include_str!("../../../pedals/anvil/pedal.json")),
    ("burr", include_str!("../../../pedals/burr/pedal.json")),
    ("tide", include_str!("../../../pedals/tide/pedal.json")),
    ("orbit", include_str!("../../../pedals/orbit/pedal.json")),
    ("wake", include_str!("../../../pedals/wake/pedal.json")),
];

fn pedal(name: &str) -> Pedal {
    let file = FILES.iter().find(|f| f.0 == name).unwrap().1;
    Pedal::parse(file).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn circuit(blocks: Json) -> Result<Pedal, boreal_blocks::Error> {
    let file = json!({
        "knobs": [{"id": "a", "default": 5}],
        "sound": {"version": 1, "circuit": blocks},
    });
    Pedal::parse(&file.to_string())
}

fn player(p: &Pedal, sr: f32) -> BlockPedal {
    let mut b = BlockPedal::new(p);
    b.prepare(sr, 64);
    b
}

/// The reason the format can be trusted: the pedal the author knows, rebuilt
/// from seven blocks, is the same.
#[test]
fn ember_in_blocks_is_ember() {
    let p = pedal("ember");
    let input = noise(1, -12.0, 24_000);
    for (drive, tone, level) in [(0.0, 5.0, 5.0), (5.0, 2.0, 7.0), (10.0, 10.0, 5.0)] {
        let mut native = Ember::new();
        native.set(&EmberSettings { drive, tone, level });
        native.prepare(SR, 64);
        let mut blocks = BlockPedal::new(&p);
        for (i, v) in [drive, tone, level].into_iter().enumerate() {
            blocks.set(i, v);
        }
        blocks.prepare(SR, 64);
        assert_eq!(native.latency(), blocks.latency());
        let a = process_in_blocks(&mut native, &input, 64);
        let b = process_in_blocks(&mut blocks, &input, 64);
        let d: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
        let r = rms_db(&d) - rms_db(&a);
        assert!(r < -100.0, "drive {drive}: {r:.1} dB");
    }
}

#[test]
fn the_sound_does_not_depend_on_the_block_size() {
    let input = noise(2, -12.0, 6_000);
    for (name, _) in FILES {
        let p = pedal(name);
        let whole = process_in_blocks(&mut player(&p, SR), &input, 6_000);
        for block in [1, 7, TICK, 100] {
            assert!(
                process_in_blocks(&mut player(&p, SR), &input, block) == whole,
                "{name}, blocks of {block}"
            );
        }
    }
}

#[test]
fn every_knob_at_every_end_stays_clean_at_every_rate() {
    for (name, _) in FILES {
        let p = pedal(name);
        let n = p.knobs.len() + p.trims.len();
        for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for ends in 0..1u32 << n {
                let mut b = BlockPedal::new(&p);
                for i in 0..n {
                    b.set(i, if ends >> i & 1 == 1 { 10.0 } else { 0.0 });
                }
                b.prepare(sr, 64);
                let mut x = noise(u64::from(ends), -6.0, 1_024);
                x.extend(silence(512));
                let y = process_in_blocks(&mut b, &x, 64);
                assert_clean(&y);
                assert!(y.iter().all(|v| v.abs() <= MAX_OUT));
            }
        }
    }
}

#[test]
fn turning_a_knob_does_not_click() {
    let input = sine(SR, 220.0, -12.0, 1.0);
    // The largest step between samples, knobs still, against one knob thrown
    // from end to end every 100 ms.
    let step = |y: &[f32]| {
        y.windows(3)
            .skip(4_800)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f32::max)
    };
    for (name, _) in FILES {
        let p = pedal(name);
        for i in 0..p.knobs.len() + p.trims.len() {
            let still = [0.0, 10.0].map(|v| {
                let mut b = player(&p, SR);
                b.set(i, v);
                step(&process_in_blocks(&mut b, &input, 64))
            });
            let mut b = player(&p, SR);
            let mut y = input.clone();
            for (k, c) in y.chunks_mut(4_800).enumerate() {
                b.set(i, if k % 2 == 0 { 0.0 } else { 10.0 });
                b.process(c);
            }
            let (moving, still) = (step(&y), still[0].max(still[1]));
            assert!(
                moving < 1.6 * still + 0.004,
                "{name}, knob {i}: {moving} / {still}"
            );
        }
    }
}

/// Clipping makes harmonics; what falls back below them is the fault of the
/// maker of the blocks.
#[test]
fn clipping_blocks_do_not_alias() {
    let hz = 1_244.5;
    let input = sine(SR, hz, -12.0, 1.0);
    for name in ["ember", "anvil", "burr"] {
        let y = process_in_blocks(&mut player(&pedal(name), SR), &input, 64);
        let y = &y[SR as usize / 2..][..16_384];
        let mut plan = realfft::RealFftPlanner::<f64>::new();
        let fft = plan.plan_fft_forward(y.len());
        // Blackman-Harris: its sides are 92 dB down.
        let mut x: Vec<f64> = y
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let t = std::f64::consts::TAU * i as f64 / y.len() as f64;
                f64::from(v)
                    * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos()
                        - 0.01168 * (3.0 * t).cos())
            })
            .collect();
        let mut out = fft.make_output_vec();
        fft.process(&mut x, &mut out).unwrap();
        let bin = f64::from(SR) / y.len() as f64;
        let (mut sound, mut alias) = (0.0, 0.0);
        for (k, c) in out.iter().enumerate().skip(12) {
            let f = k as f64 * bin;
            let near = (f / f64::from(hz)).round() * f64::from(hz);
            let e = c.norm_sqr();
            if (f - near).abs() < 6.0 * bin {
                sound += e;
            } else if f < 16_000.0 {
                alias += e;
            }
        }
        let db = 10.0 * (alias / sound).log10();
        println!("{name}: {db:.1} dB");
        assert!(db < -60.0, "{name}: {db:.1} dB");
    }
}

#[test]
fn playing_and_turning_knobs_never_allocates() {
    for (name, _) in FILES {
        let mut b = player(&pedal(name), SR);
        let mut x = noise(4, -12.0, 4_096);
        run_no_alloc(|| {
            for (k, c) in x.chunks_mut(64).enumerate() {
                b.set(k % 4, (k % 11) as f32);
                b.process(c);
            }
        });
    }
}

#[test]
fn four_clipping_stages_cost_no_more_latency_than_one() {
    let stage = |i: usize| json!({"id": format!("c{i}"), "block": "clip"});
    let one = circuit(json!([stage(0)])).unwrap();
    let four = circuit(json!([stage(0), stage(1), stage(2), stage(3)])).unwrap();
    assert_eq!(player(&one, SR).latency(), player(&four, SR).latency());
    // And the clean sound around them is in line: an even mix of the two at a
    // low level doubles it.
    let p = circuit(json!([
        {"id": "c", "block": "clip"},
        {"id": "m", "block": "mix", "in": ["input", "c"]},
    ]))
    .unwrap();
    let x = sine(SR, 1_000.0, -60.0, 0.2);
    let y = process_in_blocks(&mut player(&p, SR), &x, 64);
    let gain = rms_db(&y[2_400..]) - rms_db(&x[2_400..]);
    assert!((gain - 6.02).abs() < 0.05, "{gain}");
}

#[test]
fn a_wrong_file_says_where_it_is_wrong() {
    let bad = |blocks: Json, wanted: &str| {
        let e = circuit(blocks).unwrap_err().to_string();
        assert!(e.contains(wanted), "`{e}` should say `{wanted}`");
    };
    bad(json!([]), "gives a sound");
    bad(
        json!([{"id": "x", "block": "exec"}]),
        "no block named `exec`",
    );
    bad(
        json!([{"id": "g", "block": "gain", "dB": 3}]),
        "unknown field `dB`",
    );
    bad(
        json!([{"id": "g", "block": "gain", "db": 300}]),
        "outside -80 to 80",
    );
    bad(
        json!([{"id": "g", "block": "gain", "db": "3"}]),
        "should be a number",
    );
    bad(
        json!([{"id": "g", "block": "gain", "in": "g"}]),
        "no sound named `g` above",
    );
    bad(
        json!([{"id": "g", "block": "gain", "in": "h"}, {"id": "h", "block": "gain"}]),
        "no sound named `h` above",
    );
    bad(
        json!([{"id": "g", "block": "gain", "db": {"knob": "z", "from": 0, "to": 1}}]),
        "no knob or trim named `z`",
    );
    bad(
        json!([{"id": "f", "block": "filter", "freq": {"knob": "a", "from": 100, "to": 900, "taper": "log"}}]),
        "unknown taper",
    );
    bad(
        json!([{"id": "c", "block": "clip", "points": [[0, 0], [0, 1]]}]),
        "from left to right",
    );
    bad(
        json!(
            (0..3)
                .map(|i| json!({"id": format!("d{i}"), "block": "delay", "ms": 2000}))
                .collect::<Vec<_>>()
        ),
        "of delay in all",
    );
    bad(
        json!(
            (0..33)
                .map(|i| json!({"id": format!("g{i}"), "block": "gain"}))
                .collect::<Vec<_>>()
        ),
        "32 at most",
    );
    bad(
        json!(
            (0..20)
                .map(|i| json!({"id": format!("c{i}"), "block": "clip"}))
                .collect::<Vec<_>>()
        ),
        "too much work",
    );
    assert!(
        Pedal::parse(&" ".repeat(70_000))
            .unwrap_err()
            .what
            .contains("larger")
    );
    assert!(
        Pedal::parse(r#"{"sound":{"version":2,"circuit":[]}}"#)
            .unwrap_err()
            .what
            .contains("more recent")
    );
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll(1_001) as f32 / 1_000.0
    }
}

/// Any circuit the format allows: thousands of absurd ones, knobs thrown
/// about, a loud signal. None may crash, ring on for ever as a number that is
/// not one, or come out louder than the limit.
#[test]
fn absurd_circuits_stay_harmless() {
    let mut d = Dice(0x5EED);
    let mut played = 0;
    for _ in 0..3_000 {
        let mut blocks: Vec<Json> = Vec::new();
        let (mut sounds, mut signals) = (vec!["input".to_owned()], Vec::<String>::new());
        for i in 0..1 + d.roll(12) {
            let spec = &BLOCKS[d.roll(BLOCKS.len())];
            let id = format!("b{i}");
            let mut o = serde_json::Map::new();
            o.insert("id".into(), json!(id));
            o.insert("block".into(), json!(spec.name));
            let inputs = match spec.name {
                "mix" => 1 + d.roll(4),
                "blend" => 2,
                "lfo" => 0,
                _ => 1,
            };
            if inputs > 0 {
                let list: Vec<_> = (0..inputs)
                    .map(|_| sounds[d.roll(sounds.len())].clone())
                    .collect();
                o.insert("in".into(), json!(list));
            }
            for (name, choices) in spec.options {
                o.insert((*name).into(), json!(choices[d.roll(choices.len())]));
            }
            for p in spec.params {
                let mut v = json!({"knob": "a", "from": d.between(p.min, p.max), "to": d.between(p.min, p.max)});
                if !signals.is_empty() && d.roll(2) == 0 {
                    let span = if p.unit == "Hz" { 10.0 } else { p.max - p.min };
                    v["mod"] = json!({"by": signals[d.roll(signals.len())], "amount": d.between(-span, span)});
                }
                o.insert(
                    p.name.into(),
                    if p.name == "levels" {
                        json!(vec![v; inputs])
                    } else {
                        v
                    },
                );
            }
            blocks.push(Json::Object(o));
            if spec.control {
                &mut signals
            } else {
                &mut sounds
            }
            .push(id);
        }
        // Slope 6 on a peak, too long a delay...: refused, which is fine.
        let Ok(p) = circuit(json!(blocks)) else {
            continue;
        };
        played += 1;
        let mut b = player(&p, [44_100.0, 48_000.0, 96_000.0][d.roll(3)]);
        let mut x = noise(d.0, 6.0, 1_500);
        x.extend(silence(500));
        for c in x.chunks_mut(100) {
            b.set(0, d.between(0.0, 10.0));
            b.process(c);
        }
        assert_clean(&x);
        assert!(x.iter().all(|v| v.abs() <= MAX_OUT));
    }
    println!("{played} circuits played");
    assert!(played > 1_500);
}

/// Bytes changed at random in a real file: refused or played, never a crash.
#[test]
fn damaged_files_never_crash() {
    let mut d = Dice(77);
    for _ in 0..4_000 {
        let mut bytes = FILES[d.roll(FILES.len())].1.as_bytes().to_vec();
        for _ in 0..1 + d.roll(4) {
            let at = d.roll(bytes.len());
            bytes[at] = b" 0123456789-.e\"{}[],:abn"[d.roll(24)];
        }
        if let Ok(p) = Pedal::parse(&String::from_utf8_lossy(&bytes)) {
            let mut x = noise(5, 0.0, 200);
            player(&p, SR).process(&mut x);
            assert_clean(&x);
        }
    }
}
