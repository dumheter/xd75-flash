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

/// Whether the key has a blue cap on the keyboard that this was made for.
pub fn is_accent(row: usize, col: usize) -> bool {
    match row {
        0 => col == 0 || col == COLS - 1,
        2 | 3 => (6..=8).contains(&col),
        4 => true,
        _ => false,
    }
}

/// Name and explanation of each single-colour light, in firmware order.
pub const INDICATOR_NAMES: [(&str, &str); INDICATORS] = [
    ("Caps LED", "The light marked CAPS on the circuit board"),
    ("Left LED", "The top left light, marked GP100 on the circuit board"),
    ("Middle LED", "The top middle light, marked GP103 on the circuit board"),
    ("Key backlight", "The lights inside the key switches, if yours has them. They share one wire, so they are all on or all off"),
];
