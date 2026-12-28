//! The keyboards that the editor knows. So far, that is the XD75.

pub const ROWS: usize = 5;
pub const COLS: usize = 15;
pub const KEYS: usize = ROWS * COLS;
pub const RGB_LEDS: usize = 6;
pub const INDICATORS: usize = 4;

pub struct Keyboard {
    /// As written to layout files.
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
}

pub const KEYBOARDS: &[Keyboard] = &[Keyboard { id: "xd75", name: "XD75", summary: "15 × 5 grid, all keys 1 unit, 6 RGB LEDs" }];

pub fn find(id: &str) -> Option<&'static Keyboard> {
    KEYBOARDS.iter().find(|k| k.id == id)
}

/// The colour of a keycap.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Cap {
    #[default]
    Cream,
    Gray,
    Orange,
    Coral,
    Mint,
}

/// The cap that a key has on the keyboard that this was made for.
pub fn cap(key: usize) -> Cap {
    match (key / COLS, key % COLS) {
        (0..=3, 0) | (0..=2, 14) | (3, 11 | 13) => Cap::Gray,
        (0..=3, _) | (_, 0) => Cap::Cream,
        (_, 1) => Cap::Orange,
        (_, 3 | 11) => Cap::Coral,
        (_, 6 | 7) => Cap::Mint,
        _ => Cap::Gray,
    }
}

/// Whether the key has a bump on that keyboard, to find it by touch: under the
/// index fingers, and under the thumbs.
pub fn has_bump(key: usize) -> bool {
    matches!((key / COLS, key % COLS), (2 | 4, 4 | 7))
}

/// Name and explanation of each single-colour light, in firmware order.
pub const INDICATOR_NAMES: [(&str, &str); INDICATORS] = [
    ("Caps LED", "The light marked CAPS on the circuit board"),
    ("Left LED", "The top left light, marked GP100 on the circuit board"),
    ("Middle LED", "The top middle light, marked GP103 on the circuit board"),
    ("Key backlight", "The lights inside the key switches, if yours has them. They share one wire, so they are all on or all off"),
];
