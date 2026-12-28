use xd75_flash::keyboard::COLS;
use xd75_flash::keycodes::{self, Action, KEYS, Language, format, legend, parse};
use xd75_flash::layout::{Layout, MAX_LAYERS};

#[test]
fn numbers_match_the_compiler() {
    let mut known = 0;
    for line in include_str!("data/qmk_keycodes.txt").lines().filter(|l| !l.starts_with('#')) {
        let (name, code) = line.rsplit_once(" 0x").unwrap();
        let code = u16::from_str_radix(code, 16).unwrap();
        // QMK's own action functions and error codes, which make no sense here.
        let unsupported = name.strip_prefix("KC_FN").is_some_and(|n| n.parse::<u8>().is_ok())
            || ["KC_ROLL_OVER", "KC_POST_FAIL", "KC_UNDEFINED", "RGB_SPI", "RGB_SPD"].contains(&name);
        match parse(name) {
            Ok(parsed) => assert_eq!(parsed, code, "{name}"),
            Err(e) => assert!(unsupported, "{e}"),
        }
        known += !unsupported as usize;
    }
    assert!(known > 350, "only {known} names checked");
    let text = include_str!("data/qmk_keycodes.txt");
    for key in KEYS {
        assert!(text.contains(&format!("{} 0x{:04X}\n", key.name, key.code)), "{} is not checked", key.name);
    }
}

#[test]
fn every_number_survives_a_file() {
    for code in 0..=u16::MAX {
        let text = format(code);
        assert!(!text.contains(char::is_whitespace), "{text}");
        assert_eq!(parse(&text), Ok(code), "{text}");
        assert_eq!(Action::decode(code).encode(), code, "{text}");
    }
}

#[test]
fn readable_names() {
    for text in ["KC_A", "MO(1)", "TG(2)", "LT(3,KC_SPC)", "LCTL_T(KC_ESC)", "MT(MOD_LCTL|MOD_LSFT,KC_A)", "LCTL(LALT(KC_DEL))", "RALT(KC_7)", "OSM(MOD_LSFT)"] {
        assert_eq!(format(parse(text).unwrap()), text);
    }
    assert_eq!(parse(" lctl( kc_c ) "), Ok(0x0106));
    assert_eq!(format(parse("ALGR(KC_7)").unwrap()), "RALT(KC_7)");
    for bad in ["", "KC_", "MO", "MO(16)", "MO(x)", "LT(1)", "LT(1,MO(2))", "LCTL(MO(1))", "KC_A)", "MO(1", "FOO(KC_A)", "0x", "0x12345", "ö", "(", "MT(,KC_A)"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn swedish_legends() {
    let layer = |l: u8| format!("Layer {l}").to_string();
    let show = |name: &str| legend(parse(name).unwrap(), Language::Swedish, &layer);
    assert_eq!(show("KC_SCLN").main, "Ö");
    let seven = show("KC_7");
    assert_eq!((seven.main.as_str(), seven.shift, seven.altgr), ("7", "/", "{"));
    assert_eq!(show("ALGR(KC_7)").main, "{");
    assert_eq!(show("LSFT(KC_7)").main, "/");
    assert_eq!((show("LCTL(KC_C)").main, show("LCTL(KC_C)").note), ("C".into(), "Ctrl".into()));
    for language in Language::ALL {
        for (text, code) in language.symbols() {
            assert_eq!(legend(code, language, &layer).main, text);
        }
    }
    assert!(keycodes::describe(parse("ALGR(KC_7)").unwrap(), Language::Swedish, &layer).contains("AltGr"));
}

#[test]
fn built_in_layout_equals_the_qmk_keymap() {
    let layout = Layout::dumheter("dumheter");
    let rows: Vec<Vec<u16>> = include_str!("data/dumheter_keymap.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split(' ').map(|k| u16::from_str_radix(k, 16).unwrap()).collect())
        .collect();
    assert_eq!(rows.len(), 15);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(layout.layers[i / 5].keys[i % 5 * COLS..][..COLS], row[..], "layer {}, row {}", i / 5, i % 5);
    }
}

#[test]
fn moving_and_removing_layers_keeps_keys_right() {
    let mut layout = Layout::dumheter("test");
    let mo1 = parse("MO(1)").unwrap();
    let at = layout.layers[0].keys.iter().position(|k| *k == mo1).unwrap();
    layout.layers[0].keys[0] = parse("LT(1,KC_ESC)").unwrap();
    layout.swap_layers(1, 2);
    assert_eq!(format(layout.layers[0].keys[at]), "MO(2)");
    assert_eq!(layout.layers[2].name, "Fn");
    assert_eq!((layout.indicators.left.layers, layout.indicators.middle.layers), (1 << 2, 1 << 1));
    layout.remove_layer(1); // Qwerty
    assert_eq!(format(layout.layers[0].keys[at]), "MO(1)");
    assert!(layout.layers[0].keys.iter().all(|k| !format(*k).starts_with("TG")));
    assert_eq!((layout.indicators.left.layers, layout.indicators.middle.layers), (1 << 1, 0));
    layout.remove_layer(1);
    assert_eq!(format(layout.layers[0].keys[0]), "KC_ESC");
    layout.remove_layer(0);
    assert_eq!(layout.layers.len(), 1, "one layer always stays");
    while layout.add_layer("more", None).is_some() {}
    assert_eq!(layout.layers.len(), MAX_LAYERS);
}

#[test]
fn layouts_survive_a_file() {
    let mut layout = Layout::dumheter("Ünïcode \"name\"");
    layout.layers[2].colors[3] = Some([1, 2, 255]);
    layout.lock_colors.caps = [Some([255, 0, 0]); 6];
    layout.indicators.backlight.layers = 0b101;
    layout.layers[0].keys[5] = 0xBEEF;
    let text = layout.to_toml();
    assert_eq!(Layout::from_toml(&text).unwrap(), layout, "{text}");
    // A file with only what is needed gets defaults for the rest.
    let layer = text[text.find("[[layer]]").unwrap()..].split("\n\n").next().unwrap().to_owned();
    let small = Layout::from_toml(&format!("name = \"a\"\nkeyboard = \"xd75\"\n{layer}")).unwrap();
    assert_eq!(small.usb, layout.usb);
    let broken = text.replace("KC_TAB", "KC_TABB");
    assert!(Layout::from_toml(&broken).unwrap_err().contains("KC_TABB"));
}
