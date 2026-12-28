//! A layout: everything that can be edited, and how it is written as TOML.

use crate::keyboard::{COLS, KEYS, RGB_LEDS, ROWS};
use crate::keycodes::{self, Action, KC_NO, KC_TRNS, Keycode, Language};
use serde::{Deserialize, Serialize};

/// As many as the firmware has room for.
pub const MAX_LAYERS: usize = 16;
/// Longest USB text, in UTF-16 units.
pub const MAX_USB_TEXT: usize = 31;
const FORMAT: u32 = 1;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layout {
    /// Version of the file format.
    #[serde(default = "format_version")]
    pub format: u32,
    pub name: String,
    pub keyboard: String,
    /// Language set in Windows. Only affects what is drawn on the keycaps.
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub usb: Usb,
    #[serde(default)]
    pub flash: Flash,
    #[serde(default)]
    pub keys: KeyBehaviour,
    #[serde(default)]
    pub mouse: Mouse,
    #[serde(default)]
    pub underglow: Underglow,
    #[serde(default)]
    pub indicators: Indicators,
    /// Underglow colours while a lock is on.
    #[serde(default)]
    pub lock_colors: LockColors,
    #[serde(rename = "layer")]
    pub layers: Vec<Layer>,
}

fn format_version() -> u32 {
    FORMAT
}

/// What the keyboard tells the computer about itself.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Usb {
    pub product: String,
    pub manufacturer: String,
    pub serial: String,
    #[serde(with = "hex_u16")]
    pub vendor_id: u16,
    #[serde(with = "hex_u16")]
    pub product_id: u16,
    /// Binary-coded decimal: 0x0123 is version 1.23.
    #[serde(with = "hex_u16")]
    pub device_version: u16,
    pub max_power_ma: u16,
    pub polling_interval_ms: u8,
    /// Whether a key press may wake the computer.
    pub remote_wakeup: bool,
}

impl Default for Usb {
    fn default() -> Self {
        Self {
            product: "XD75".into(),
            manufacturer: "xiudi".into(),
            serial: "0".into(),
            vendor_id: 0xCDCD,
            product_id: 0x7575,
            device_version: 0x0001,
            max_power_ma: 500,
            polling_interval_ms: 10,
            remote_wakeup: true,
        }
    }
}

/// How to reach the keyboard in flash mode, and what to do besides writing.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Flash {
    #[serde(with = "hex_u16")]
    pub bootloader_vendor_id: u16,
    #[serde(with = "hex_u16")]
    pub bootloader_product_id: u16,
    pub backup: bool,
    pub verify: bool,
    /// Start the keyboard afterwards, instead of staying in flash mode.
    pub restart: bool,
}

impl Default for Flash {
    fn default() -> Self {
        Self { bootloader_vendor_id: 0x03EB, bootloader_product_id: 0x2FF4, backup: false, verify: true, restart: true }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBehaviour {
    pub debounce_ms: u8,
    /// How long a tap/hold key must be down to count as held.
    pub tapping_term_ms: u16,
    /// Taps that turn a "hold or tap" layer key on.
    pub taps_to_toggle: u8,
    pub nkro: bool,
    /// Both Shift keys and a letter control the keyboard itself.
    pub command: bool,
    pub lights_off_in_sleep: bool,
}

impl Default for KeyBehaviour {
    fn default() -> Self {
        Self { debounce_ms: 10, tapping_term_ms: 200, taps_to_toggle: 5, nkro: false, command: true, lights_off_in_sleep: true }
    }
}

/// Pointer movement of the mouse keys, in QMK's units.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mouse {
    pub delay_ms: u16,
    pub interval_ms: u8,
    pub max_speed: u8,
    pub time_to_max: u8,
    pub wheel_max_speed: u8,
    pub wheel_time_to_max: u8,
}

impl Default for Mouse {
    fn default() -> Self {
        Self { delay_ms: 300, interval_ms: 50, max_speed: 10, time_to_max: 20, wheel_max_speed: 8, wheel_time_to_max: 40 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    Static,
    Breathing,
    Rainbow,
    Swirl,
    Snake,
    Knight,
    Christmas,
    Gradient,
    RgbTest,
    Alternating,
}

impl Effect {
    pub const ALL: [Self; 10] = [
        Self::Static, Self::Breathing, Self::Rainbow, Self::Swirl, Self::Snake,
        Self::Knight, Self::Christmas, Self::Gradient, Self::RgbTest, Self::Alternating,
    ];

    pub fn name(self) -> &'static str {
        self.info().0
    }

    /// How many speeds or patterns there are.
    pub fn variants(self) -> u8 {
        self.info().2
    }

    /// The number that QMK knows the effect and variant by.
    pub fn mode(self, variant: u8) -> u8 {
        let (_, first, count) = self.info();
        first + variant.clamp(1, count) - 1
    }

    /// Whether the effect uses the hue that is set.
    pub fn uses_hue(self) -> bool {
        !matches!(self, Self::Rainbow | Self::Swirl | Self::Christmas | Self::RgbTest)
    }

    fn info(self) -> (&'static str, u8, u8) {
        match self {
            Self::Static => ("Static", 1, 1),
            Self::Breathing => ("Breathing", 2, 4),
            Self::Rainbow => ("Rainbow", 6, 3),
            Self::Swirl => ("Rainbow swirl", 9, 6),
            Self::Snake => ("Snake", 15, 6),
            Self::Knight => ("Knight Rider", 21, 3),
            Self::Christmas => ("Christmas", 24, 1),
            Self::Gradient => ("Gradient", 25, 10),
            Self::RgbTest => ("RGB test", 35, 1),
            Self::Alternating => ("Alternating", 36, 1),
        }
    }

    pub fn variant_name(self, variant: u8) -> String {
        let speed = |v: u8| ["slow", "medium", "fast"][(v as usize).min(2)];
        let i = variant.clamp(1, self.variants()) - 1;
        match self {
            Self::Breathing => ["Slow", "Medium", "Fast", "Very fast"][i as usize].to_owned(),
            Self::Rainbow | Self::Knight => ["Slow", "Medium", "Fast"][i as usize].to_owned(),
            Self::Swirl | Self::Snake => format!("{}, {}", if i % 2 == 0 { "Forward" } else { "Backward" }, speed(i / 2)),
            Self::Gradient => format!("{}°, {}", [360, 240, 180, 120, 90][i as usize / 2], if i % 2 == 0 { "up" } else { "down" }),
            _ => String::new(),
        }
    }
}

/// The colour or effect that the RGB LEDs show when no layer or lock sets them.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Underglow {
    pub enabled: bool,
    pub effect: Effect,
    /// Speed or pattern, counted from 1.
    pub variant: u8,
    /// Degrees, 0 to 359.
    pub hue: u16,
    pub saturation: u8,
    pub brightness: u8,
}

impl Default for Underglow {
    fn default() -> Self {
        Self { enabled: true, effect: Effect::Static, variant: 1, hue: 210, saturation: 255, brightness: 200 }
    }
}

/// When a single-colour light is on. Any one of the reasons is enough.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Indicator {
    pub always: bool,
    pub num_lock: bool,
    pub caps_lock: bool,
    pub scroll_lock: bool,
    /// On when it would be off, and the other way around.
    pub invert: bool,
    #[serde(with = "layer_list")]
    pub layers: u16,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Indicators {
    pub caps: Indicator,
    pub left: Indicator,
    pub middle: Indicator,
    pub backlight: Indicator,
}

impl Default for Indicators {
    fn default() -> Self {
        Self {
            caps: Indicator { caps_lock: true, ..Default::default() },
            left: Indicator { layers: 1 << 1, ..Default::default() },
            middle: Indicator { layers: 1 << 2, ..Default::default() },
            backlight: Indicator::default(),
        }
    }
}

impl Indicators {
    /// In the order of the firmware and [`crate::keyboard::INDICATOR_NAMES`].
    pub fn all(&self) -> [&Indicator; 4] {
        [&self.caps, &self.left, &self.middle, &self.backlight]
    }

    pub fn all_mut(&mut self) -> [&mut Indicator; 4] {
        [&mut self.caps, &mut self.left, &mut self.middle, &mut self.backlight]
    }
}

pub type Rgb = [u8; 3];
/// A colour for each RGB LED, or `None` to leave the LED as it is.
pub type Colors = [Option<Rgb>; RGB_LEDS];

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LockColors {
    #[serde(with = "color_list")]
    pub num: Colors,
    #[serde(with = "color_list")]
    pub caps: Colors,
    #[serde(with = "color_list")]
    pub scroll: Colors,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    /// Underglow colours while the layer is active.
    #[serde(default, with = "color_list")]
    pub colors: Colors,
    #[serde(with = "key_rows")]
    pub keys: [Keycode; KEYS],
}

impl Layer {
    pub fn new(name: &str, key: Keycode) -> Self {
        Self { name: name.into(), colors: Colors::default(), keys: [key; KEYS] }
    }
}

impl Layout {
    /// A plain US-style layout to start from.
    pub fn new(name: &str, keyboard: &str) -> Self {
        let rows = |rows: [&str; ROWS]| key_rows::parse(&rows).expect("built-in layout");
        Self::with_layers(name, keyboard, Language::Us, vec![
            Layer {
                keys: rows([
                    "KC_ESC KC_1 KC_2 KC_3 KC_4 KC_5 KC_6 KC_7 KC_8 KC_9 KC_0 KC_MINS KC_EQL KC_BSPC KC_DEL",
                    "KC_TAB KC_Q KC_W KC_E KC_R KC_T KC_Y KC_U KC_I KC_O KC_P KC_LBRC KC_RBRC KC_BSLS KC_PGUP",
                    "KC_LCTL KC_A KC_S KC_D KC_F KC_G KC_H KC_J KC_K KC_L KC_SCLN KC_QUOT KC_ENT KC_ENT KC_PGDN",
                    "KC_LSFT KC_Z KC_X KC_C KC_V KC_B KC_N KC_M KC_COMM KC_DOT KC_SLSH KC_RSFT KC_HOME KC_UP KC_END",
                    "KC_CAPS KC_LGUI KC_LALT MO(1) KC_SPC KC_SPC KC_SPC KC_SPC MO(1) KC_RALT KC_RGUI KC_GRV KC_LEFT KC_DOWN KC_RGHT",
                ]),
                ..Layer::new("Base", KC_NO)
            },
            Layer {
                keys: rows([
                    "KC_TRNS KC_F1 KC_F2 KC_F3 KC_F4 KC_F5 KC_F6 KC_F7 KC_F8 KC_F9 KC_F10 KC_F11 KC_F12 KC_INS KC_PSCR",
                    "KC_TRNS RGB_TOG RGB_MOD RGB_HUI RGB_SAI RGB_VAI KC_TRNS KC_P7 KC_P8 KC_P9 KC_PSLS KC_TRNS KC_TRNS RESET KC_VOLU",
                    "KC_TRNS KC_TRNS RGB_RMOD RGB_HUD RGB_SAD RGB_VAD KC_TRNS KC_P4 KC_P5 KC_P6 KC_PAST KC_TRNS KC_TRNS KC_TRNS KC_VOLD",
                    "KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_P1 KC_P2 KC_P3 KC_PMNS KC_TRNS KC_TRNS KC_TRNS KC_MUTE",
                    "KC_NLCK KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_TRNS KC_P0 KC_P0 KC_PDOT KC_PENT KC_PPLS KC_TRNS KC_MPRV KC_MPLY KC_MNXT",
                ]),
                ..Layer::new("Fn", KC_TRNS)
            },
        ])
    }

    /// The layout from the author's QMK fork, `keymaps/dumheter/keymap.c`.
    pub fn dumheter(name: &str) -> Self {
        let layer = |name: &str, rows: [&str; ROWS]| Layer { keys: key_rows::parse(&rows).expect("built-in layout"), ..Layer::new(name, KC_NO) };
        let nav = "KC_BSLS KC_GRV KC_VOLD";
        Self::with_layers(name, "xd75", Language::Swedish, vec![
            layer("Colemak", [
                "KC_ESC KC_1 KC_2 KC_3 KC_4 KC_5 KC_6 KC_7 KC_8 KC_9 KC_0 KC_MINS KC_MPRV KC_MNXT KC_MPLY",
                "KC_TAB KC_Q KC_W KC_F KC_P KC_G KC_J KC_L KC_U KC_Y KC_SCLN KC_LBRC KC_RBRC KC_EQL KC_VOLU",
                &format!("KC_LCTL KC_A KC_R KC_S KC_T KC_D KC_H KC_N KC_E KC_I KC_O KC_QUOT {nav}"),
                "KC_LSFT KC_Z KC_X KC_C KC_V KC_B KC_K KC_M KC_COMM KC_DOT KC_SLSH KC_RSFT KC_HOME KC_UP KC_END",
                "KC_NUBS KC_LGUI KC_LALT MO(1) KC_SPC KC_BSPC KC_LALT KC_ENT KC_RALT KC_RGUI KC_DEL TG(2) KC_LEFT KC_DOWN KC_RGHT",
            ]),
            layer("Fn", [
                "KC_ESC KC_F1 KC_F2 KC_F3 KC_F4 KC_F5 KC_F6 KC_F7 KC_F8 KC_F9 KC_F10 KC_NLCK LSFT(KC_7) LSFT(KC_BSLS) KC_SLSH",
                "KC_TAB KC_TRNS KC_TRNS KC_TRNS KC_TRNS RGB_HUD RGB_HUI RALT(KC_7) KC_UP RALT(KC_0) KC_F11 KC_P7 KC_P8 KC_P9 KC_MINS",
                "KC_LCTL KC_TRNS KC_TRNS RALT(KC_7) RALT(KC_0) RGB_SAD RGB_SAI KC_LEFT KC_DOWN KC_RGHT KC_F12 KC_P4 KC_P5 KC_P6 KC_MINS",
                "KC_LSFT KC_TRNS KC_TRNS RALT(KC_8) RALT(KC_9) RGB_VAD RGB_VAI RALT(KC_8) KC_BSLS RALT(KC_9) KC_PSCR KC_P1 KC_P2 KC_P3 KC_PENT",
                "KC_TRNS KC_LGUI KC_LALT KC_TRNS RGB_TOG RGB_RMOD RGB_MOD KC_TRNS KC_RALT KC_INS RESET KC_P0 KC_P0 KC_PDOT KC_PENT",
            ]),
            layer("Qwerty", [
                "KC_ESC KC_1 KC_2 KC_3 KC_4 KC_5 KC_6 KC_7 KC_8 KC_9 KC_0 KC_MINS KC_MPRV KC_MNXT KC_MPLY",
                "KC_TAB KC_Q KC_W KC_E KC_R KC_T KC_Y KC_U KC_I KC_O KC_P KC_LBRC KC_RBRC KC_EQL KC_VOLU",
                &format!("KC_LCTL KC_A KC_S KC_D KC_F KC_G KC_H KC_J KC_K KC_L KC_SCLN KC_QUOT {nav}"),
                "KC_LSFT KC_Z KC_X KC_C KC_V KC_B KC_N KC_M KC_COMM KC_DOT KC_SLSH KC_RSFT KC_HOME KC_UP KC_END",
                "KC_LCTL KC_TRNS KC_LALT KC_TRNS KC_SPC KC_BSPC KC_LALT KC_ENT KC_RALT KC_RGUI KC_DEL KC_TRNS KC_LEFT KC_DOWN KC_RGHT",
            ]),
        ])
    }

    fn with_layers(name: &str, keyboard: &str, language: Language, layers: Vec<Layer>) -> Self {
        Self {
            format: FORMAT,
            name: name.into(),
            keyboard: keyboard.into(),
            language,
            usb: Usb::default(),
            flash: Flash::default(),
            keys: KeyBehaviour::default(),
            mouse: Mouse::default(),
            underglow: Underglow::default(),
            indicators: Indicators::default(),
            lock_colors: LockColors::default(),
            layers,
        }
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let layout: Self = toml::from_str(text).map_err(|e| e.to_string().trim().to_owned())?;
        layout.check()?;
        Ok(layout)
    }

    pub fn to_toml(&self) -> String {
        // Only values that TOML cannot hold make this fail, and there are none.
        toml::to_string(self).expect("layouts can be written as TOML")
    }

    /// Whether the layout can be turned into firmware.
    pub fn check(&self) -> Result<(), String> {
        if self.format > FORMAT {
            return Err(format!("the file has format {}, which needs a newer version of this app", self.format));
        }
        if crate::keyboard::find(&self.keyboard).is_none() {
            return Err(format!("unknown keyboard \"{}\"", self.keyboard));
        }
        if !(1..=MAX_LAYERS).contains(&self.layers.len()) {
            return Err(format!("there are {} layers, but there must be 1 to {MAX_LAYERS}", self.layers.len()));
        }
        for (what, text) in [("product name", &self.usb.product), ("manufacturer", &self.usb.manufacturer), ("serial number", &self.usb.serial)] {
            if text.encode_utf16().count() > MAX_USB_TEXT {
                return Err(format!("the USB {what} is longer than {MAX_USB_TEXT} characters"));
            }
        }
        if self.usb.max_power_ma > 500 {
            return Err("USB devices may ask for at most 500 mA".into());
        }
        if self.usb.polling_interval_ms == 0 {
            return Err("the USB polling interval must be at least 1 ms".into());
        }
        Ok(())
    }

    /// Things that work, but that the user probably did not mean.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (i, layer) in self.layers.iter().enumerate() {
            let missing = layer.keys.iter().filter(|k| Action::decode(**k).layer().is_some_and(|l| l as usize >= self.layers.len())).count();
            if missing > 0 {
                out.push(format!("{missing} key(s) on layer \"{}\" switch to a layer that does not exist", layer.name));
            }
            if i > 0 && !self.is_reachable(i) {
                out.push(format!("No key leads to layer \"{}\"", layer.name));
            }
        }
        out
    }

    fn is_reachable(&self, target: usize) -> bool {
        let mut seen = vec![false; self.layers.len()];
        let mut queue = vec![0];
        while let Some(i) = queue.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let next = self.layers[i].keys.iter().filter_map(|k| Action::decode(*k).layer()).map(usize::from);
            queue.extend(next.filter(|l| *l < seen.len()));
        }
        seen[target]
    }

    pub fn layer_name(&self, index: u8) -> String {
        self.layers.get(index as usize).map_or_else(|| format!("? {index}"), |l| l.name.clone())
    }

    /// What a key does when `active` layers are on: the highest one that is not
    /// transparent there decides. Also returns that layer.
    pub fn resolve(&self, active: u16, key: usize) -> (usize, Keycode) {
        (0..self.layers.len())
            .rev()
            .filter(|i| active >> i & 1 != 0)
            .map(|i| (i, self.layers[i].keys[key]))
            .find(|(_, code)| *code != KC_TRNS)
            .unwrap_or((0, KC_TRNS))
    }

    /// Adds a transparent layer, or a copy of another one. Returns its index.
    pub fn add_layer(&mut self, name: &str, copy_of: Option<usize>) -> Option<usize> {
        if self.layers.len() >= MAX_LAYERS {
            return None;
        }
        let mut layer = copy_of.and_then(|i| self.layers.get(i)).cloned().unwrap_or_else(|| Layer::new("", KC_TRNS));
        layer.name = name.into();
        self.layers.push(layer);
        Some(self.layers.len() - 1)
    }

    /// Removes a layer. Keys that led to it do nothing afterwards.
    pub fn remove_layer(&mut self, index: usize) {
        if self.layers.len() < 2 || index >= self.layers.len() {
            return;
        }
        self.layers.remove(index);
        self.renumber(|l| match l.cmp(&index) {
            std::cmp::Ordering::Less => Some(l),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(l - 1),
        });
    }

    /// Swaps two layers. Keys and lights keep following the same layer.
    pub fn swap_layers(&mut self, a: usize, b: usize) {
        self.layers.swap(a, b);
        self.renumber(|l| Some(if l == a { b } else if l == b { a } else { l }));
    }

    fn renumber(&mut self, new_index: impl Fn(usize) -> Option<usize>) {
        for code in self.layers.iter_mut().flat_map(|l| &mut l.keys) {
            let action = Action::decode(*code);
            let Some(layer) = action.layer() else { continue };
            *code = match (new_index(layer as usize), action) {
                (Some(new), _) => action.with_layer(new as u8).encode(),
                // Keep the tap half of a tap/hold key.
                (None, Action::LayerTap { key, .. }) => key as Keycode,
                (None, _) => KC_NO,
            };
        }
        for indicator in self.indicators.all_mut() {
            indicator.layers = (0..16).filter(|l| indicator.layers >> l & 1 != 0).filter_map(&new_index).fold(0, |all, l| all | 1 << l);
        }
    }

    /// The keycodes that put the keyboard in flash mode, as (layer, row, column).
    pub fn reset_key(&self) -> Option<(usize, usize, usize)> {
        self.layers.iter().enumerate().find_map(|(l, layer)| {
            let i = layer.keys.iter().position(|k| *k == keycodes::RESET)?;
            Some((l, i / COLS, i % COLS))
        })
    }
}

pub fn parse_hex_u16(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")).unwrap_or(text);
    if digits.starts_with('+') { None } else { u16::from_str_radix(digits, 16).ok() }
}

mod hex_u16 {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(value: &u16, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("0x{value:04X}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
        let text = String::deserialize(d)?;
        super::parse_hex_u16(&text).ok_or_else(|| D::Error::custom(format!("\"{text}\" is not a number like \"0x1234\"")))
    }
}

mod layer_list {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(mask: &u16, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq((0u8..16).filter(|l| mask >> l & 1 != 0))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
        Vec::<u8>::deserialize(d)?.into_iter().try_fold(0, |mask, layer| {
            if layer < 16 { Ok(mask | 1 << layer) } else { Err(D::Error::custom(format!("{layer} is not a layer number"))) }
        })
    }
}

mod color_list {
    use super::{Colors, RGB_LEDS, Rgb};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(colors: &Colors, s: S) -> Result<S::Ok, S::Error> {
        if colors.iter().all(Option::is_none) {
            return s.collect_seq(std::iter::empty::<&str>());
        }
        s.collect_seq(colors.iter().map(|c| c.map_or(String::new(), |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Colors, D::Error> {
        let list = Vec::<String>::deserialize(d)?;
        if list.len() > RGB_LEDS {
            return Err(D::Error::custom(format!("there are {} colours, but only {RGB_LEDS} LEDs", list.len())));
        }
        let mut colors = Colors::default();
        for (slot, text) in colors.iter_mut().zip(&list) {
            if !text.is_empty() {
                *slot = Some(parse(text).ok_or_else(|| D::Error::custom(format!("\"{text}\" is not a colour like \"#FF8000\"")))?);
            }
        }
        Ok(colors)
    }

    fn parse(text: &str) -> Option<Rgb> {
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let value = u32::from_str_radix(digits, 16).ok()?;
        Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
    }
}

mod key_rows {
    use super::{COLS, KEYS, Keycode, ROWS, keycodes};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    /// One string per row, padded so that the columns line up in the file.
    pub fn serialize<S: Serializer>(keys: &[Keycode; KEYS], s: S) -> Result<S::Ok, S::Error> {
        let names: Vec<String> = keys.iter().map(|k| keycodes::format(*k)).collect();
        let widths: Vec<usize> = (0..COLS).map(|c| (0..ROWS).map(|r| names[r * COLS + c].len()).max().unwrap_or(0)).collect();
        let rows: Vec<String> = names
            .chunks(COLS)
            .map(|row| row.iter().zip(&widths).map(|(name, w)| format!("{name:w$}")).collect::<Vec<_>>().join(" ").trim_end().to_owned())
            .collect();
        rows.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[Keycode; KEYS], D::Error> {
        parse(&Vec::<String>::deserialize(d)?).map_err(D::Error::custom)
    }

    pub fn parse(rows: &[impl AsRef<str>]) -> Result<[Keycode; KEYS], String> {
        if rows.len() != ROWS {
            return Err(format!("a layer has {} rows, but the keyboard has {ROWS}", rows.len()));
        }
        let mut keys = [0; KEYS];
        for (r, row) in rows.iter().enumerate() {
            let names: Vec<&str> = row.as_ref().split_whitespace().collect();
            if names.len() != COLS {
                return Err(format!("row {} has {} keys, but the keyboard has {COLS}", r + 1, names.len()));
            }
            for (c, name) in names.iter().enumerate() {
                keys[r * COLS + c] = keycodes::parse(name).map_err(|e| format!("row {}, key {}: {e}", r + 1, c + 1))?;
            }
        }
        Ok(keys)
    }
}
