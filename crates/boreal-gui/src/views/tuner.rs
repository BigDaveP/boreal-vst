//! The TN-1 open in full (rules R34 and R42): the big pedal over the scene
//! darkened to 60 %, its lights from [`Lights`], the plug in the chosen
//! output jack, and its buttons and jacks. The window's position comes
//! from the manifest (`tn1_big`, its box centred in the window). The top
//! bar's display is left out of the shade: it shows the new A4 while the
//! tuner is open (rule R40).

use super::Scene;
use crate::tuner_logic::{Lights, Press, TunerOutput};
use egui::{Color32, Id, Mesh, Painter, Rect, Sense, Shape, pos2, vec2};

/// The big view's object in the manifest.
pub const OBJECT: &str = "tn1_big";

/// The scene under the open tuner: 60 % black over it.
pub const SHADE: Color32 = Color32::from_black_alpha(153);

/// High brightness (rule R42): each lit light's halo, this many times as
/// large, under it…
pub const BRIGHT_HALO: f32 = 1.6;
/// …at this opacity; and each unlit light shows its lit sprite this faintly.
const BRIGHT_HALO_TINT: Color32 = Color32::from_rgba_premultiplied(110, 110, 110, 110);
const BRIGHT_UNLIT_TINT: Color32 = Color32::from_rgba_premultiplied(36, 36, 36, 36);

/// What a click on the open tuner asks for. STREAM / CENT is not a click:
/// it acts on release or after a long press ([`Shown::meter`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Mode,
    PitchDown,
    PitchUp,
    /// A click on an output jack: the cable goes there.
    Jack(TunerOutput),
    /// Its pedal, or anywhere outside it.
    Close,
}

/// The buttons and jacks, by zone.
const ZONES: [(&str, Click); 6] = [
    ("mode", Click::Mode),
    ("pitch_down", Click::PitchDown),
    ("pitch_up", Click::PitchUp),
    ("jack_output", Click::Jack(TunerOutput::Output)),
    ("jack_bypass", Click::Jack(TunerOutput::Bypass)),
    ("pedal", Click::Close),
];

/// How the big pedal looks this frame.
#[derive(Clone, Copy, Debug)]
pub struct Look<'a> {
    pub lights: &'a Lights,
    /// The jack its plug is in.
    pub output: TunerOutput,
    /// High brightness.
    pub bright: bool,
}

impl Look<'_> {
    /// Whether the big pedal's lamp `name` is lit; the plug is in the jack
    /// of `output`.
    fn lit(&self, name: &str) -> bool {
        match name {
            "plug_output" => self.output == TunerOutput::Output,
            "plug_bypass" => self.output == TunerOutput::Bypass,
            _ => lit(name, self.lights),
        }
    }
}

/// What the open tuner took this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub click: Option<Click>,
    /// The press on STREAM / CENT.
    pub meter: Press,
}

/// The 7-segment display's segments for `glyph`: bit 0 is segment `a`
/// (top), then `b` (top right), `c`, `d` (bottom), `e`, `f` (top left) and
/// bit 6 `g` (middle). The letters A to G (B and D as lower case `b` and
/// `d`, `b` as `B`) and the digits (the A4's); anything else is dark.
pub fn segments(glyph: char) -> u8 {
    const A: u8 = 1;
    const B: u8 = 1 << 1;
    const C: u8 = 1 << 2;
    const D: u8 = 1 << 3;
    const E: u8 = 1 << 4;
    const F: u8 = 1 << 5;
    const G: u8 = 1 << 6;
    match glyph {
        'A' => A | B | C | E | F | G,
        'B' | 'b' => C | D | E | F | G,
        'C' => A | D | E | F,
        'D' => B | C | D | E | G,
        'E' => A | D | E | F | G,
        'F' => A | E | F | G,
        'G' => A | C | D | E | F,
        '0' => A | B | C | D | E | F,
        '1' => B | C,
        '2' => A | B | D | E | G,
        '3' => A | B | C | D | G,
        '4' => B | C | F | G,
        '5' => A | C | D | F | G,
        '6' => A | C | D | E | F | G,
        '7' => A | B | C,
        '8' => A | B | C | D | E | F | G,
        '9' => A | B | C | D | F | G,
        _ => 0,
    }
}

/// Whether `lights` light the TN-1's lamp `name`, on the big pedal and on
/// the small one. CHECK always is: a pedal that is off paints none.
pub(super) fn lit(name: &str, lights: &Lights) -> bool {
    match name {
        "check" => true,
        "flat_arrow" => lights.flat_arrow,
        "sharp_arrow" => lights.sharp_arrow,
        "sharp" => lights.sharp,
        _ => {
            if let Some(led) = name.strip_prefix("led_") {
                led.parse::<i8>().is_ok_and(|i| lights.leds.contains(&i))
            } else if let Some(seg) = name.strip_prefix("seg_") {
                match seg.as_bytes() {
                    [s @ b'a'..=b'g'] => lights.glyph.map_or(0, segments) >> (s - b'a') & 1 == 1,
                    _ => false,
                }
            } else {
                false
            }
        }
    }
}

/// The open tuner, painted over the scene with `scene.ui` on a layer above
/// it, so that nothing below takes a click. Returns the click of this
/// frame, if any, and the press on STREAM / CENT.
pub fn show(scene: &Scene, look: &Look) -> Shown {
    let window = scene.painter.clip_rect();
    let big = scene.object(OBJECT);
    let body = scene
        .assets
        .image(&big.object.image)
        .map_or(Rect::NOTHING, |image| {
            Rect::from_min_size(big.at, image.size)
        });

    // Back to front: a click outside the body closes, one on the body away
    // from its buttons does nothing.
    let ui = scene.ui;
    let outside = ui.interact(
        window,
        Id::unique("tn1_big_outside"),
        Sense::click_and_drag(),
    );
    ui.interact(body, Id::unique("tn1_big_body"), Sense::click_and_drag());
    let mut click = outside.clicked().then_some(Click::Close);
    for (zone, what) in ZONES {
        if big.clicked(zone) {
            click = Some(what);
        }
    }
    let meter = big.press("stream_cent");

    let bar = scene.object("topbar");
    let display = bar.object.vfd.as_ref().map(|vfd| {
        let [x, y, w, h] = vfd.rect;
        Rect::from_min_size(bar.at + egui::vec2(x, y), egui::vec2(w, h))
    });
    shade(scene.painter, window, display);
    big.body();
    if look.bright {
        // The lights only, not the plugs.
        for lamp in big
            .object
            .lamps
            .iter()
            .filter(|l| !l.name.starts_with("plug_"))
        {
            let center = big.at + vec2(lamp.cx, lamp.cy);
            let (zoom, tint) = if look.lit(&lamp.name) {
                (BRIGHT_HALO, BRIGHT_HALO_TINT)
            } else {
                (1.0, BRIGHT_UNLIT_TINT)
            };
            scene
                .assets
                .paint_centred_with(scene.painter, &lamp.on, center, zoom, tint);
        }
    }
    big.lamps(|name| look.lit(name));
    Shown { click, meter }
}

/// [`SHADE`] over `window`, except over `hole`: four quads around it, in
/// one mesh with no anti-aliased edges, so no seam shows where they meet.
fn shade(painter: &Painter, window: Rect, hole: Option<Rect>) {
    let mut mesh = Mesh::default();
    let mut quad = |r: Rect| {
        if r.is_positive() {
            mesh.add_colored_rect(r, SHADE);
        }
    };
    match hole
        .map(|h| h.intersect(window))
        .filter(|h| h.is_positive())
    {
        None => quad(window),
        Some(h) => {
            let (l, r, t, b) = (window.left(), window.right(), window.top(), window.bottom());
            quad(Rect::from_min_max(pos2(l, t), pos2(r, h.top())));
            quad(Rect::from_min_max(pos2(l, h.bottom()), pos2(r, b)));
            quad(Rect::from_min_max(
                pos2(l, h.top()),
                pos2(h.left(), h.bottom()),
            ));
            quad(Rect::from_min_max(
                pos2(h.right(), h.top()),
                pos2(r, h.bottom()),
            ));
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Manifest;

    #[test]
    fn seven_segments() {
        assert_eq!(segments('8'), 0x7f);
        assert_eq!(segments('1'), 0b000_0110);
        assert_eq!(segments('E'), 0b111_1001);
        assert_eq!(segments('#'), 0);
        // Every glyph the tuner shows lights something, and each its own.
        let glyphs: Vec<char> = ('A'..='G').chain('0'..='9').collect();
        for (i, &a) in glyphs.iter().enumerate() {
            assert_ne!(segments(a), 0, "{a}");
            for &b in &glyphs[i + 1..] {
                assert_ne!(segments(a), segments(b), "{a} and {b}");
            }
        }
    }

    /// The digits, which the pedal still shows after a PITCH click (the
    /// A4's last one, 0 to 9), as drawn by hand.
    #[test]
    fn digit_shapes() {
        // Three rows each: top, upper sides and middle, lower sides and
        // bottom.
        for (digit, drawn) in [
            ('0', [" _ ", "| |", "|_|"]),
            ('1', ["   ", "  |", "  |"]),
            ('2', [" _ ", " _|", "|_ "]),
            ('3', [" _ ", " _|", " _|"]),
            ('4', ["   ", "|_|", "  |"]),
            ('5', [" _ ", "|_ ", " _|"]),
            ('6', [" _ ", "|_ ", "|_|"]),
            ('7', [" _ ", "  |", "  |"]),
            ('8', [" _ ", "|_|", "|_|"]),
            ('9', [" _ ", "|_|", " _|"]),
        ] {
            // Segments a to g, by row and column.
            let at = [(0, 1), (1, 2), (2, 2), (2, 1), (2, 0), (1, 0), (1, 1)];
            for (i, (row, col)) in at.into_iter().enumerate() {
                let want = drawn[row].as_bytes()[col] != b' ';
                let lit = segments(digit) >> i & 1 == 1;
                assert_eq!(lit, want, "{digit}, segment {i}");
            }
        }
    }

    #[test]
    fn every_lamp_answers() {
        let lights = Lights {
            leds: vec![-10, 0, 10],
            flat_arrow: true,
            sharp_arrow: false,
            glyph: Some('1'),
            sharp: true,
            reading: None,
        };
        let look = |output| Look {
            lights: &lights,
            output,
            bright: false,
        };
        let bypass = look(TunerOutput::Bypass);
        let lamps = &Manifest::embedded().objects[OBJECT].lamps;
        let on: Vec<&str> = lamps
            .iter()
            .map(|l| l.name.as_str())
            .filter(|n| bypass.lit(n))
            .collect();
        assert_eq!(
            on,
            [
                "check",
                "flat_arrow",
                "led_-10",
                "led_0",
                "led_10",
                "seg_b",
                "seg_c",
                "sharp",
                "plug_bypass"
            ]
        );
        assert!(!lit("led_x", &lights));
        assert!(!lit("seg_h", &lights));
        assert!(look(TunerOutput::Output).lit("plug_output"));
        assert!(!look(TunerOutput::Output).lit("plug_bypass"));
    }
}
