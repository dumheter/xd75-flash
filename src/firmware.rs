//! Turns a layout into a firmware image, by filling in the settings block of
//! the prebuilt firmware. `firmware/xdcfg.h` describes the block.

use crate::keyboard::RGB_LEDS;
use crate::layout::{Colors, Layout, MAX_LAYERS, Rgb};

/// Room for the application. The bootloader has the 4 KB above.
pub const APP_SIZE: usize = 0x7000;

/// Compiled from the QMK fork and `firmware/` by `firmware/build.ps1`.
static BASE: &[u8] = include_bytes!("../firmware/xd75-base.bin");

const BLOCK: usize = 0x6400;
const VERSION: u8 = 1;
const POINTERS: usize = 28;
const STRINGS: usize = 32;
const STRING_SIZE: usize = 64;
const INDICATORS: usize = STRINGS + 3 * STRING_SIZE;
const LOCK_COLORS: usize = INDICATORS + 4 * 4;
const COLORS_SIZE: usize = 1 + 3 * RGB_LEDS;
const LAYER_COLORS: usize = LOCK_COLORS + 3 * COLORS_SIZE;
const KEYMAP: usize = LAYER_COLORS + MAX_LAYERS * COLORS_SIZE;

/// The brightness curve that QMK applies to underglow colours. Layer and lock
/// colours get the same one, so that equal colours look equal.
#[rustfmt::skip]
const CIE1931: [u8; 256] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 5, 5, 5,
    5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 10, 10,
    10, 10, 11, 11, 11, 12, 12, 12, 13, 13, 13, 14, 14, 15, 15, 15, 16, 16, 17, 17,
    17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 24, 25, 25, 26, 26, 27,
    28, 28, 29, 29, 30, 31, 31, 32, 32, 33, 34, 34, 35, 36, 37, 37, 38, 39, 39, 40,
    41, 42, 43, 43, 44, 45, 46, 47, 47, 48, 49, 50, 51, 52, 53, 54, 54, 55, 56, 57,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 70, 71, 72, 73, 74, 75, 76, 77, 79,
    80, 81, 82, 83, 85, 86, 87, 88, 90, 91, 92, 94, 95, 96, 98, 99, 100, 102, 103, 105,
    106, 108, 109, 110, 112, 113, 115, 116, 118, 120, 121, 123, 124, 126, 128, 129, 131, 132, 134, 136,
    138, 139, 141, 143, 145, 146, 148, 150, 152, 154, 155, 157, 159, 161, 163, 165, 167, 169, 171, 173,
    175, 177, 179, 181, 183, 185, 187, 189, 191, 193, 196, 198, 200, 202, 204, 207, 209, 211, 214, 216,
    218, 220, 223, 225, 228, 230, 232, 235, 237, 240, 242, 245, 247, 250, 252, 255,
];

pub fn gamma([r, g, b]: Rgb) -> Rgb {
    [r, g, b].map(|v| CIE1931[v as usize])
}

/// Builds the image for a layout. The keyboard takes the underglow and rollover
/// settings from the layout when `config_id` differs from the last one it ran,
/// and otherwise keeps what was changed with keys.
pub fn build(layout: &Layout, config_id: u32) -> Result<Vec<u8>, String> {
    layout.check()?;
    let mut image = BASE.to_vec();
    let block = &mut image[BLOCK..];
    if &block[..4] != b"XD75" || block[4] != VERSION {
        return Err("the built-in firmware does not match this app".into());
    }
    let word = |block: &[u8], at: usize| u16::from_le_bytes([block[at], block[at + 1]]) as usize;
    let device = word(block, POINTERS);
    let config = word(block, POINTERS + 2);

    let keys = &layout.keys;
    block[5] = layout.layers.len() as u8;
    block[6] = keys.nkro as u8 | (keys.command as u8) << 1 | (keys.lights_off_in_sleep as u8) << 2;
    block[7] = keys.debounce_ms;
    block[8..10].copy_from_slice(&keys.tapping_term_ms.to_le_bytes());
    block[10] = keys.taps_to_toggle;

    let mouse = &layout.mouse;
    let delay = (mouse.delay_ms / 10).min(255) as u8;
    block[11..17].copy_from_slice(&[delay, mouse.interval_ms, mouse.max_speed, mouse.time_to_max, mouse.wheel_max_speed, mouse.wheel_time_to_max]);

    let glow = &layout.underglow;
    block[17] = glow.enabled as u8;
    block[18] = glow.effect.mode(glow.variant);
    block[19..21].copy_from_slice(&(glow.hue % 360).to_le_bytes());
    block[21] = glow.saturation;
    block[22] = glow.brightness;
    block[24..28].copy_from_slice(&config_id.to_le_bytes());

    let usb = &layout.usb;
    for (i, text) in [&usb.manufacturer, &usb.product, &usb.serial].into_iter().enumerate() {
        let units: Vec<u16> = text.encode_utf16().collect();
        let at = STRINGS + i * STRING_SIZE;
        block[at] = 2 + 2 * units.len() as u8;
        block[at + 1] = 3; // string descriptor
        for (j, unit) in units.iter().enumerate() {
            block[at + 2 + 2 * j..][..2].copy_from_slice(&unit.to_le_bytes());
        }
    }

    for (i, light) in layout.indicators.all().into_iter().enumerate() {
        let at = INDICATORS + 4 * i;
        block[at..at + 2].copy_from_slice(&light.layers.to_le_bytes());
        block[at + 2] = light.num_lock as u8 | (light.caps_lock as u8) << 1 | (light.scroll_lock as u8) << 2;
        block[at + 3] = light.always as u8 | (light.invert as u8) << 1;
    }

    let mut put_colors = |at: usize, colors: &Colors| {
        for (i, color) in colors.iter().enumerate() {
            if let Some(color) = color {
                block[at] |= 1 << i;
                block[at + 1 + 3 * i..][..3].copy_from_slice(&gamma(*color));
            }
        }
    };
    for (i, colors) in [&layout.lock_colors.num, &layout.lock_colors.caps, &layout.lock_colors.scroll].into_iter().enumerate() {
        put_colors(LOCK_COLORS + i * COLORS_SIZE, colors);
    }
    for (i, layer) in layout.layers.iter().enumerate() {
        put_colors(LAYER_COLORS + i * COLORS_SIZE, &layer.colors);
    }

    let codes = layout.layers.iter().flat_map(|l| l.keys);
    for (slot, code) in block[KEYMAP..].chunks_exact_mut(2).zip(codes) {
        slot.copy_from_slice(&code.to_le_bytes());
    }

    patch_descriptors(&mut image, device, config, layout)?;
    Ok(image)
}

fn patch_descriptors(image: &mut [u8], device: usize, config: usize, layout: &Layout) -> Result<(), String> {
    let bad = || "the USB descriptors of the built-in firmware are not where they should be".to_owned();
    let usb = &layout.usb;

    let device = image.get_mut(device..device + 18).filter(|d| d[..2] == [18, 1]).ok_or_else(bad)?;
    device[8..10].copy_from_slice(&usb.vendor_id.to_le_bytes());
    device[10..12].copy_from_slice(&usb.product_id.to_le_bytes());
    device[12..14].copy_from_slice(&usb.device_version.to_le_bytes());
    for (i, text) in [&usb.manufacturer, &usb.product, &usb.serial].into_iter().enumerate() {
        device[14 + i] = if text.is_empty() { 0 } else { i as u8 + 1 };
    }

    let header = image.get(config..config + 9).filter(|d| d[..2] == [9, 2]).ok_or_else(bad)?;
    let total = u16::from_le_bytes([header[2], header[3]]) as usize;
    let mut rest = image.get_mut(config..config + total).ok_or_else(bad)?;
    rest[7] = 0x80 | (usb.remote_wakeup as u8) << 5;
    rest[8] = (usb.max_power_ma / 2) as u8;
    while !rest.is_empty() {
        let len = rest[0] as usize;
        if len < 2 || len > rest.len() {
            return Err(bad());
        }
        let (descriptor, tail) = rest.split_at_mut(len);
        if descriptor[1] == 5 && len >= 7 {
            descriptor[6] = usb.polling_interval_ms;
        }
        rest = tail;
    }
    Ok(())
}

/// Reads an Intel HEX file. Gaps become 0xFF, like erased flash.
pub fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    let mut image = Vec::new();
    let mut base = 0usize;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let bad = |what: &str| format!("line {}: {what}", i + 1);
        let digits = line.strip_prefix(':').filter(|d| d.is_ascii()).ok_or_else(|| bad("not an Intel HEX record"))?;
        let bytes = digits
            .as_bytes()
            .chunks(2)
            .map(|pair| std::str::from_utf8(pair).ok().filter(|p| p.len() == 2 && !p.starts_with('+')).and_then(|p| u8::from_str_radix(p, 16).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(|| bad("not hexadecimal"))?;
        if bytes.len() < 5 || bytes.len() != bytes[0] as usize + 5 {
            return Err(bad("wrong length"));
        }
        if bytes.iter().fold(0u8, |sum, b| sum.wrapping_add(*b)) != 0 {
            return Err(bad("wrong checksum"));
        }
        let data = &bytes[4..bytes.len() - 1];
        let segment = || <[u8; 2]>::try_from(data).map(|d| u16::from_be_bytes(d) as usize).map_err(|_| bad("wrong length"));
        match bytes[3] {
            0 => {
                let start = base + u16::from_be_bytes([bytes[1], bytes[2]]) as usize;
                let end = start + data.len();
                if end > 0x8000 {
                    return Err(bad("the address is outside the keyboard's memory"));
                }
                if image.len() < end {
                    image.resize(end, 0xFF);
                }
                image[start..end].copy_from_slice(data);
            }
            1 => return if image.is_empty() { Err("the file has no data".into()) } else { Ok(image) },
            2 => base = segment()? << 4,
            4 => base = segment()? << 16,
            3 | 5 => {} // start address, which the chip ignores
            _ => return Err(bad("unknown record type")),
        }
    }
    Err("the file ends too early".into())
}

/// Whether an image may be written to the keyboard.
pub fn check_image(image: &[u8]) -> Result<(), String> {
    if image.len() > APP_SIZE && image[APP_SIZE..].iter().any(|b| *b != 0xFF) {
        return Err(format!("the firmware is {} bytes, but the keyboard has room for {APP_SIZE}. The rest is reserved for the bootloader", image.len()));
    }
    if image.iter().all(|b| *b == 0xFF) {
        return Err("the firmware is empty".into());
    }
    Ok(())
}

pub fn to_hex(image: &[u8]) -> String {
    let mut out = String::new();
    let mut record = |address: u16, kind: u8, data: &[u8]| {
        let [hi, lo] = address.to_be_bytes();
        let mut bytes = vec![data.len() as u8, hi, lo, kind];
        bytes.extend(data);
        bytes.push(bytes.iter().fold(0u8, |sum, b| sum.wrapping_sub(*b)));
        out.push(':');
        for byte in bytes {
            out.push_str(&format!("{byte:02X}"));
        }
        out.push('\n');
    };
    for (i, chunk) in image.chunks(16).enumerate() {
        if chunk.iter().any(|b| *b != 0xFF) {
            record((i * 16) as u16, 0, chunk);
        }
    }
    record(0, 1, &[]);
    out
}
