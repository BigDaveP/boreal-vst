//! The VFD's 5 × 7 dot font against the reference table of the art scripts.
//!
//! `fixtures/vfd_font.json` is `gear2.FONT` dumped from Python. Regenerate
//! it after changing the table there, from the repository root:
//!
//! ```text
//! python3 -c "import json, sys; sys.path.insert(0, 'tools/art'); import gear2; \
//! json.dump(gear2.FONT, open('crates/boreal-gui/tests/fixtures/vfd_font.json', 'w', \
//! encoding='utf-8'), ensure_ascii=False, indent=0, sort_keys=True)"
//! ```

use boreal_gui::vfd::{COLS, ROWS, glyph, lit_dots};
use std::collections::BTreeMap;

/// The Python table: each glyph is 7 space-separated rows of 5 `0`/`1`.
fn reference() -> BTreeMap<char, Vec<String>> {
    let json = include_str!("fixtures/vfd_font.json");
    let table: BTreeMap<String, String> = serde_json::from_str(json).unwrap();
    table
        .into_iter()
        .map(|(k, v)| {
            let mut chars = k.chars();
            let c = chars.next().unwrap();
            assert!(chars.next().is_none(), "key {k:?}");
            (c, v.split_whitespace().map(str::to_owned).collect())
        })
        .collect()
}

/// A Rust glyph in the Python notation.
fn rows_of(c: char) -> Vec<String> {
    let rows = glyph(c).unwrap_or_else(|| panic!("no glyph for {c:?}"));
    rows.iter()
        .map(|&bits| {
            assert!(bits >> COLS == 0, "{c:?}: row wider than {COLS} dots");
            (0..COLS)
                .map(|col| {
                    if bits >> (COLS - 1 - col) & 1 == 1 {
                        '1'
                    } else {
                        '0'
                    }
                })
                .collect()
        })
        .collect()
}

#[test]
fn vfd_font_covers_charset() {
    let charset = ('A'..='Z').chain('0'..='9').chain([' ', '.', '-', '/']);
    for c in charset {
        let rows = rows_of(c);
        assert_eq!(rows.len(), ROWS, "{c:?}");
        assert!(rows.iter().all(|r| r.len() == COLS), "{c:?}");
    }

    // Every glyph of the reference, with the same dots.
    let reference = reference();
    for (&c, rows) in &reference {
        assert_eq!(&rows_of(c), rows, "glyph {c:?} differs from gear2.FONT");
    }
    // Lower case is drawn upper case, as in Python.
    assert_eq!(glyph('a'), glyph('A'));

    let python_init: usize = "INIT"
        .chars()
        .map(|c| {
            reference[&c]
                .iter()
                .map(|r| r.matches('1').count())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(lit_dots("INIT"), python_init);
}

#[test]
fn unknown_characters_are_blank() {
    assert_eq!(lit_dots("~"), 0);
    assert_eq!(lit_dots("I~I"), 2 * lit_dots("I"));
}
