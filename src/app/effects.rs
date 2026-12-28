//! What the six RGB LEDs show, for the preview. Follows `rgblight.c` of QMK
//! and `firmware/app.c`.

use crate::keyboard::RGB_LEDS;
use crate::layout::{Colors, Effect, Layout, Rgb, Underglow};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Locks {
    pub num: bool,
    pub caps: bool,
    pub scroll: bool,
}

/// Colours at `time` seconds, with the given layers and locks on.
pub fn leds(layout: &Layout, active: u16, locks: Locks, time: f64) -> [Rgb; RGB_LEDS] {
    let mut out = if layout.underglow.enabled { underglow(&layout.underglow, time) } else { Default::default() };
    // Turning off the underglow includes the colours of the base layer.
    let active = if layout.underglow.enabled { active } else { active & !1 };
    let layers = layout.layers.iter().enumerate().filter(|(i, _)| active >> i & 1 != 0).map(|(_, l)| &l.colors);
    let lock_colors = &layout.lock_colors;
    let locks = [(locks.num, &lock_colors.num), (locks.caps, &lock_colors.caps), (locks.scroll, &lock_colors.scroll)];
    for colors in layers.chain(locks.into_iter().filter(|(on, _)| *on).map(|(_, c)| c)) {
        overlay(&mut out, colors);
    }
    out
}

fn overlay(out: &mut [Rgb; RGB_LEDS], colors: &Colors) {
    for (led, color) in out.iter_mut().zip(colors) {
        if let Some(color) = color {
            *led = *color;
        }
    }
}

/// Whether each single-colour light is on.
pub fn indicators(layout: &Layout, active: u16, locks: Locks) -> [bool; 4] {
    layout.indicators.all().map(|i| {
        let on = i.always || i.layers & active != 0 || i.num_lock && locks.num || i.caps_lock && locks.caps || i.scroll_lock && locks.scroll;
        on != i.invert
    })
}

pub fn is_animated(glow: &Underglow) -> bool {
    glow.enabled && !matches!(glow.effect, Effect::Static | Effect::Gradient)
}

pub fn hsv(hue: u16, saturation: u8, value: u8) -> Rgb {
    let (h, s, v) = ((hue % 360) as f32 / 60.0, saturation as f32 / 255.0, value as f32 / 255.0);
    let channel = |n: f32| {
        let k = (n + h) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

fn underglow(glow: &Underglow, time: f64) -> [Rgb; RGB_LEDS] {
    let Underglow { effect, hue, saturation, brightness, .. } = *glow;
    let variant = glow.variant.clamp(1, effect.variants()) as usize - 1;
    let ms = (time * 1000.0) as u64;
    let step = |interval: u64, count: usize| (ms / interval) as usize % count;
    let own = |value: u8| hsv(hue, saturation, value);
    let each = |f: &dyn Fn(usize) -> Rgb| std::array::from_fn(f);
    match effect {
        Effect::Static => [own(brightness); RGB_LEDS],
        Effect::Breathing => {
            let at = step([30, 20, 10, 5][variant], 256) as f32 / 255.0;
            let e = std::f32::consts::E;
            let level = ((at * std::f32::consts::PI).sin().exp() - 1.85 / e) * (255.0 / (e - 1.0 / e));
            [own(level as u8); RGB_LEDS]
        }
        Effect::Rainbow => [hsv(step([120, 60, 30][variant], 360) as u16, saturation, brightness); RGB_LEDS],
        Effect::Swirl => {
            let turn = step([100, 50, 20][variant / 2], 360);
            let turn = if variant % 2 == 1 { turn } else { 360 - turn };
            each(&|i| hsv((360 / RGB_LEDS * i + turn) as u16, saturation, brightness))
        }
        Effect::Snake => {
            let t = step([100, 50, 20][variant / 2], RGB_LEDS);
            each(&|i| {
                // Distance behind the head. One way, QMK cuts the tail off at
                // the last LED; the other way, it wraps around.
                let head = (RGB_LEDS - t) % RGB_LEDS;
                let behind = if variant % 2 == 1 { (t + RGB_LEDS - i) % RGB_LEDS } else { i.checked_sub(head).unwrap_or(RGB_LEDS) };
                own(if behind < 4 { (brightness as usize * (4 - behind) / 4) as u8 } else { 0 })
            })
        }
        Effect::Knight => {
            // Three lit LEDs that run off both ends.
            let at = step([127, 63, 31][variant], 2 * (RGB_LEDS + 1)) as i32;
            let end = RGB_LEDS as i32 + 1;
            let low = if at < end { at - 2 } else { 2 * end - at - 2 };
            each(&|i| own(if (low..low + 3).contains(&(i as i32)) { brightness } else { 0 }))
        }
        Effect::Christmas => each(&|i| hsv(((i / 2 + step(1000, 2)) % 2 * 120) as u16, saturation, brightness)),
        Effect::Gradient => {
            let range = [360, 240, 180, 120, 90][variant / 2];
            each(&|i| {
                let offset = range / RGB_LEDS * i;
                let turned = if variant % 2 == 0 { hue as usize + offset } else { hue as usize + 360 - offset };
                hsv(turned as u16, saturation, brightness)
            })
        }
        Effect::RgbTest => [[[255, 0, 0], [0, 255, 0], [0, 0, 255]][step(1024, 3)]; RGB_LEDS],
        Effect::Alternating => each(&|i| own(if (i < RGB_LEDS / 2) == (step(500, 2) == 1) { brightness } else { 0 })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_matches_the_usual_colours() {
        assert_eq!(hsv(0, 255, 255), [255, 0, 0]);
        assert_eq!(hsv(60, 255, 255), [255, 255, 0]);
        assert_eq!(hsv(120, 255, 255), [0, 255, 0]);
        assert_eq!(hsv(240, 255, 255), [0, 0, 255]);
        assert_eq!(hsv(200, 0, 100), [100, 100, 100]);
    }

    #[test]
    fn layers_and_locks_cover_the_underglow() {
        let mut layout = Layout::new("test", "xd75");
        layout.underglow = Underglow { hue: 0, brightness: 255, ..Default::default() };
        layout.layers[0].colors[0] = Some([1, 1, 1]);
        layout.layers[1].colors[1] = Some([2, 2, 2]);
        layout.lock_colors.caps[1] = Some([3, 3, 3]);
        let caps = Locks { caps: true, ..Default::default() };
        assert_eq!(leds(&layout, 1, Locks::default(), 0.0)[..3], [[1, 1, 1], [255, 0, 0], [255, 0, 0]]);
        assert_eq!(leds(&layout, 3, Locks::default(), 0.0)[1], [2, 2, 2]);
        assert_eq!(leds(&layout, 3, caps, 0.0)[1], [3, 3, 3]);
        layout.underglow.enabled = false;
        assert_eq!(leds(&layout, 3, Locks::default(), 0.0)[..3], [[0, 0, 0], [2, 2, 2], [0, 0, 0]]);
    }

    #[test]
    fn every_effect_lights_up() {
        for effect in Effect::ALL {
            for variant in 1..=effect.variants() {
                let glow = Underglow { effect, variant, ..Default::default() };
                assert!((0..200).any(|t| underglow(&glow, t as f64 * 0.05).iter().any(|c| *c != [0, 0, 0])), "{effect:?} {variant}");
            }
        }
    }
}
