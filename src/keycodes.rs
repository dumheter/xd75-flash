//! QMK keycodes: names, numbers, and what to print on the keycaps.
//!
//! The numbers are those of the QMK version in `firmware/`. `tests/keycodes.rs`
//! checks them against a list printed by the compiler.

use std::fmt::Write;

pub type Keycode = u16;

pub const KC_NO: Keycode = 0x0000;
pub const KC_TRNS: Keycode = 0x0001;
pub const RESET: Keycode = 0x5C00;

pub const MOD_CTRL: u8 = 1;
pub const MOD_SHIFT: u8 = 2;
pub const MOD_ALT: u8 = 4;
pub const MOD_GUI: u8 = 8;
/// Makes the modifiers right-hand ones.
pub const MOD_RIGHT: u8 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Special,
    Letter,
    Punctuation,
    Function,
    Navigation,
    Numpad,
    Modifier,
    Media,
    Mouse,
    Lights,
    Keyboard,
    International,
}

pub struct Key {
    pub code: Keycode,
    /// The QMK name, as written to layout files.
    pub name: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub group: Group,
}

macro_rules! keys {
    ($($group:ident { $($code:literal $name:literal $label:literal $description:literal,)* })*) => {
        /// Every key without arguments.
        pub const KEYS: &[Key] = &[$($(
            Key { code: $code, name: $name, label: $label, description: $description, group: Group::$group },
        )*)*];
    };
}

keys! {
    Special {
        0x0000 "KC_NO" "" "Nothing: the key does nothing",
        0x0001 "KC_TRNS" "▽" "Transparent: use the key from the layer below",
    }
    Letter {
        0x0004 "KC_A" "A" "A", 0x0005 "KC_B" "B" "B", 0x0006 "KC_C" "C" "C", 0x0007 "KC_D" "D" "D",
        0x0008 "KC_E" "E" "E", 0x0009 "KC_F" "F" "F", 0x000A "KC_G" "G" "G", 0x000B "KC_H" "H" "H",
        0x000C "KC_I" "I" "I", 0x000D "KC_J" "J" "J", 0x000E "KC_K" "K" "K", 0x000F "KC_L" "L" "L",
        0x0010 "KC_M" "M" "M", 0x0011 "KC_N" "N" "N", 0x0012 "KC_O" "O" "O", 0x0013 "KC_P" "P" "P",
        0x0014 "KC_Q" "Q" "Q", 0x0015 "KC_R" "R" "R", 0x0016 "KC_S" "S" "S", 0x0017 "KC_T" "T" "T",
        0x0018 "KC_U" "U" "U", 0x0019 "KC_V" "V" "V", 0x001A "KC_W" "W" "W", 0x001B "KC_X" "X" "X",
        0x001C "KC_Y" "Y" "Y", 0x001D "KC_Z" "Z" "Z",
        0x001E "KC_1" "1" "1", 0x001F "KC_2" "2" "2", 0x0020 "KC_3" "3" "3", 0x0021 "KC_4" "4" "4",
        0x0022 "KC_5" "5" "5", 0x0023 "KC_6" "6" "6", 0x0024 "KC_7" "7" "7", 0x0025 "KC_8" "8" "8",
        0x0026 "KC_9" "9" "9", 0x0027 "KC_0" "0" "0",
    }
    Punctuation {
        0x0028 "KC_ENT" "Enter" "Enter",
        0x0029 "KC_ESC" "Esc" "Escape",
        0x002A "KC_BSPC" "Bksp" "Backspace",
        0x002B "KC_TAB" "Tab" "Tab",
        0x002C "KC_SPC" "Space" "Space",
        0x002D "KC_MINS" "-" "Right of 0",
        0x002E "KC_EQL" "=" "Two right of 0",
        0x002F "KC_LBRC" "[" "Right of P",
        0x0030 "KC_RBRC" "]" "Two right of P",
        0x0031 "KC_BSLS" "\\" "Next to Enter",
        0x0032 "KC_NUHS" "#" "Next to Enter on ISO keyboards",
        0x0033 "KC_SCLN" ";" "Right of L",
        0x0034 "KC_QUOT" "'" "Two right of L",
        0x0035 "KC_GRV" "`" "Left of 1",
        0x0036 "KC_COMM" "," "Comma",
        0x0037 "KC_DOT" "." "Full stop",
        0x0038 "KC_SLSH" "/" "Two right of comma",
        0x0064 "KC_NUBS" "<" "Between left Shift and Z on ISO keyboards",
        0x5C16 "GRAVE_ESC" "Esc `" "Escape, or the key left of 1 while Shift or Win is held",
    }
    Function {
        0x003A "KC_F1" "F1" "F1", 0x003B "KC_F2" "F2" "F2", 0x003C "KC_F3" "F3" "F3",
        0x003D "KC_F4" "F4" "F4", 0x003E "KC_F5" "F5" "F5", 0x003F "KC_F6" "F6" "F6",
        0x0040 "KC_F7" "F7" "F7", 0x0041 "KC_F8" "F8" "F8", 0x0042 "KC_F9" "F9" "F9",
        0x0043 "KC_F10" "F10" "F10", 0x0044 "KC_F11" "F11" "F11", 0x0045 "KC_F12" "F12" "F12",
        0x0068 "KC_F13" "F13" "F13", 0x0069 "KC_F14" "F14" "F14", 0x006A "KC_F15" "F15" "F15",
        0x006B "KC_F16" "F16" "F16", 0x006C "KC_F17" "F17" "F17", 0x006D "KC_F18" "F18" "F18",
        0x006E "KC_F19" "F19" "F19", 0x006F "KC_F20" "F20" "F20", 0x0070 "KC_F21" "F21" "F21",
        0x0071 "KC_F22" "F22" "F22", 0x0072 "KC_F23" "F23" "F23", 0x0073 "KC_F24" "F24" "F24",
    }
    Navigation {
        0x0050 "KC_LEFT" "←" "Left arrow",
        0x0051 "KC_DOWN" "↓" "Down arrow",
        0x0052 "KC_UP" "↑" "Up arrow",
        0x004F "KC_RGHT" "→" "Right arrow",
        0x004A "KC_HOME" "Home" "Home",
        0x004D "KC_END" "End" "End",
        0x004B "KC_PGUP" "PgUp" "Page up",
        0x004E "KC_PGDN" "PgDn" "Page down",
        0x0049 "KC_INS" "Ins" "Insert",
        0x004C "KC_DEL" "Del" "Delete",
        0x0046 "KC_PSCR" "PrtSc" "Print screen",
        0x0047 "KC_SLCK" "Scroll Lock" "Scroll Lock",
        0x0048 "KC_PAUS" "Pause" "Pause / Break",
        0x0039 "KC_CAPS" "Caps Lock" "Caps Lock",
        0x0065 "KC_APP" "Menu" "Context menu",
    }
    Numpad {
        0x0053 "KC_NLCK" "Num Lock" "Num Lock",
        0x0054 "KC_PSLS" "Num /" "Numpad divide",
        0x0055 "KC_PAST" "Num *" "Numpad multiply",
        0x0056 "KC_PMNS" "Num -" "Numpad minus",
        0x0057 "KC_PPLS" "Num +" "Numpad plus",
        0x0058 "KC_PENT" "Num Enter" "Numpad Enter",
        0x0059 "KC_P1" "Num 1" "Numpad 1", 0x005A "KC_P2" "Num 2" "Numpad 2",
        0x005B "KC_P3" "Num 3" "Numpad 3", 0x005C "KC_P4" "Num 4" "Numpad 4",
        0x005D "KC_P5" "Num 5" "Numpad 5", 0x005E "KC_P6" "Num 6" "Numpad 6",
        0x005F "KC_P7" "Num 7" "Numpad 7", 0x0060 "KC_P8" "Num 8" "Numpad 8",
        0x0061 "KC_P9" "Num 9" "Numpad 9", 0x0062 "KC_P0" "Num 0" "Numpad 0",
        0x0063 "KC_PDOT" "Num ." "Numpad decimal point",
        0x0067 "KC_PEQL" "Num =" "Numpad equals",
        0x0085 "KC_PCMM" "Num ," "Numpad comma",
    }
    Modifier {
        0x00E0 "KC_LCTL" "Ctrl" "Left Ctrl",
        0x00E1 "KC_LSFT" "Shift" "Left Shift",
        0x00E2 "KC_LALT" "Alt" "Left Alt",
        0x00E3 "KC_LGUI" "Win" "Left Windows key",
        0x00E4 "KC_RCTL" "R Ctrl" "Right Ctrl",
        0x00E5 "KC_RSFT" "R Shift" "Right Shift",
        0x00E6 "KC_RALT" "AltGr" "Right Alt / AltGr",
        0x00E7 "KC_RGUI" "R Win" "Right Windows key",
        0x5CD6 "KC_LSPO" "Shift (" "Left Shift when held, ( when tapped (US layout)",
        0x5CD7 "KC_RSPC" "Shift )" "Right Shift when held, ) when tapped (US layout)",
        0x5CD8 "KC_SFTENT" "Shift Ent" "Right Shift when held, Enter when tapped",
    }
    Media {
        0x00A8 "KC_MUTE" "Mute" "Mute sound",
        0x00AA "KC_VOLD" "Vol -" "Volume down",
        0x00A9 "KC_VOLU" "Vol +" "Volume up",
        0x00AC "KC_MPRV" "Prev" "Previous track",
        0x00AE "KC_MPLY" "Play" "Play / pause",
        0x00AB "KC_MNXT" "Next" "Next track",
        0x00AD "KC_MSTP" "Stop" "Stop playback",
        0x00BC "KC_MRWD" "Rewind" "Rewind",
        0x00BB "KC_MFFD" "Fast Fwd" "Fast forward",
        0x00AF "KC_MSEL" "Media" "Open the media player",
        0x00B0 "KC_EJCT" "Eject" "Eject",
        0x00BE "KC_BRID" "Bright -" "Screen brightness down",
        0x00BD "KC_BRIU" "Bright +" "Screen brightness up",
        0x00B1 "KC_MAIL" "Mail" "Open the mail app",
        0x00B2 "KC_CALC" "Calc" "Open the calculator",
        0x00B3 "KC_MYCM" "Files" "Open the file manager",
        0x00B4 "KC_WSCH" "Search" "Search",
        0x00B5 "KC_WHOM" "Web Home" "Browser home page",
        0x00B6 "KC_WBAK" "Back" "Browser back",
        0x00B7 "KC_WFWD" "Fwd" "Browser forward",
        0x00B8 "KC_WSTP" "Web Stop" "Browser stop",
        0x00B9 "KC_WREF" "Reload" "Browser reload",
        0x00BA "KC_WFAV" "Favs" "Browser favourites",
        0x00A6 "KC_SLEP" "Sleep" "Put the computer to sleep",
        0x00A7 "KC_WAKE" "Wake" "Wake the computer",
        0x00A5 "KC_PWR" "Power" "Shut the computer down",
    }
    Mouse {
        0x00F0 "KC_MS_U" "Mouse ↑" "Move the pointer up",
        0x00F1 "KC_MS_D" "Mouse ↓" "Move the pointer down",
        0x00F2 "KC_MS_L" "Mouse ←" "Move the pointer left",
        0x00F3 "KC_MS_R" "Mouse →" "Move the pointer right",
        0x00F4 "KC_BTN1" "Left Click" "Left mouse button",
        0x00F5 "KC_BTN2" "Right Click" "Right mouse button",
        0x00F6 "KC_BTN3" "Mid Click" "Middle mouse button",
        0x00F7 "KC_BTN4" "Mouse Back" "Mouse button 4",
        0x00F8 "KC_BTN5" "Mouse Fwd" "Mouse button 5",
        0x00F9 "KC_WH_U" "Wheel ↑" "Scroll up",
        0x00FA "KC_WH_D" "Wheel ↓" "Scroll down",
        0x00FB "KC_WH_L" "Wheel ←" "Scroll left",
        0x00FC "KC_WH_R" "Wheel →" "Scroll right",
        0x00FD "KC_ACL0" "Mouse Slow" "Slow pointer while held",
        0x00FE "KC_ACL1" "Mouse Mid" "Medium pointer speed while held",
        0x00FF "KC_ACL2" "Mouse Fast" "Fast pointer while held",
    }
    Lights {
        0x5CC2 "RGB_TOG" "RGB On/Off" "Turn the underglow on or off",
        0x5CC3 "RGB_MOD" "RGB Mode +" "Next underglow effect",
        0x5CC4 "RGB_RMOD" "RGB Mode -" "Previous underglow effect",
        0x5CC5 "RGB_HUI" "Hue +" "Next underglow hue",
        0x5CC6 "RGB_HUD" "Hue -" "Previous underglow hue",
        0x5CC7 "RGB_SAI" "Sat +" "More saturated underglow",
        0x5CC8 "RGB_SAD" "Sat -" "Less saturated underglow",
        0x5CC9 "RGB_VAI" "Bright +" "Brighter underglow",
        0x5CCA "RGB_VAD" "Bright -" "Dimmer underglow",
        0x5CCD "RGB_M_P" "RGB Static" "Static underglow",
        0x5CCE "RGB_M_B" "RGB Breathe" "Breathing underglow; press again for other speeds",
        0x5CCF "RGB_M_R" "RGB Rainbow" "Rainbow underglow; press again for other speeds",
        0x5CD0 "RGB_M_SW" "RGB Swirl" "Swirling rainbow; press again for other variants",
        0x5CD1 "RGB_M_SN" "RGB Snake" "Snake; press again for other variants",
        0x5CD2 "RGB_M_K" "RGB Knight" "Knight Rider; press again for other speeds",
        0x5CD3 "RGB_M_X" "RGB Xmas" "Christmas colours",
        0x5CD4 "RGB_M_G" "RGB Gradient" "Static gradient; press again for other variants",
        0x5CD5 "RGB_M_T" "RGB Test" "Red, green, blue test",
    }
    Keyboard {
        0x5C00 "RESET" "Flash Mode" "Put the keyboard in flash mode",
        0x5CDD "EEPROM_RESET" "Clear Saved" "Forget underglow and rollover changes made with keys. Takes effect when plugged in again",
        0x5C14 "MAGIC_TOGGLE_NKRO" "NKRO" "Turn N-key rollover on or off",
        0x5C06 "MAGIC_NO_GUI" "Win Off" "Disable the Windows keys",
        0x5C0F "MAGIC_UNNO_GUI" "Win On" "Enable the Windows keys",
        0x5C15 "MAGIC_TOGGLE_ALT_GUI" "Alt/Win Swap" "Swap Alt and Win, or swap them back",
        0x5C0A "MAGIC_SWAP_ALT_GUI" "Alt/Win Mac" "Swap Alt and Win",
        0x5C13 "MAGIC_UNSWAP_ALT_GUI" "Alt/Win PC" "Do not swap Alt and Win",
        0x5C02 "MAGIC_SWAP_CONTROL_CAPSLOCK" "Ctrl/Caps Swap" "Swap Ctrl and Caps Lock",
        0x5C0B "MAGIC_UNSWAP_CONTROL_CAPSLOCK" "Ctrl/Caps Norm" "Do not swap Ctrl and Caps Lock",
        0x5C03 "MAGIC_CAPSLOCK_TO_CONTROL" "Caps is Ctrl" "Make Caps Lock a Ctrl key",
        0x5C0C "MAGIC_UNCAPSLOCK_TO_CONTROL" "Caps is Caps" "Make Caps Lock a Caps Lock key again",
        0x5C07 "MAGIC_SWAP_GRAVE_ESC" "Esc/` Swap" "Swap Escape and the key left of 1",
        0x5C10 "MAGIC_UNSWAP_GRAVE_ESC" "Esc/` Norm" "Do not swap Escape and the key left of 1",
        0x5C08 "MAGIC_SWAP_BACKSLASH_BACKSPACE" "\\/Bksp Swap" "Swap backslash and Backspace",
        0x5C11 "MAGIC_UNSWAP_BACKSLASH_BACKSPACE" "\\/Bksp Norm" "Do not swap backslash and Backspace",
        0x5C09 "MAGIC_HOST_NKRO" "NKRO On" "Turn N-key rollover on",
        0x5C12 "MAGIC_UNHOST_NKRO" "NKRO Off" "Turn N-key rollover off",
    }
    International {
        0x0074 "KC_EXEC" "Exec" "Execute", 0x0075 "KC_HELP" "Help" "Help",
        0x0076 "KC_MENU" "Menu (HID)" "Menu key of the HID standard. Windows uses Menu instead",
        0x0077 "KC_SLCT" "Select" "Select", 0x0078 "KC_STOP" "Stop (HID)" "Stop",
        0x0079 "KC_AGIN" "Again" "Again", 0x007A "KC_UNDO" "Undo" "Undo key. For Windows, use Ctrl+Z",
        0x007B "KC_CUT" "Cut" "Cut key. For Windows, use Ctrl+X",
        0x007C "KC_COPY" "Copy" "Copy key. For Windows, use Ctrl+C",
        0x007D "KC_PSTE" "Paste" "Paste key. For Windows, use Ctrl+V",
        0x007E "KC_FIND" "Find" "Find key. For Windows, use Ctrl+F",
        0x0066 "KC_POWER" "Power (HID)" "Power key of the HID standard",
        0x007F "KC__MUTE" "Mute (HID)" "Mute key of the HID standard",
        0x0080 "KC__VOLUP" "Vol + (HID)" "Volume up key of the HID standard",
        0x0081 "KC__VOLDOWN" "Vol - (HID)" "Volume down key of the HID standard",
        0x0082 "KC_LCAP" "Lock Caps" "Locking Caps Lock", 0x0083 "KC_LNUM" "Lock Num" "Locking Num Lock",
        0x0084 "KC_LSCR" "Lock Scroll" "Locking Scroll Lock",
        0x0086 "KC_KP_EQUAL_AS400" "Num = AS400" "Numpad equals of AS/400 keyboards",
        0x0087 "KC_RO" "ろ" "Japanese Ro / International 1", 0x0088 "KC_KANA" "かな" "Japanese Kana / International 2",
        0x0089 "KC_JYEN" "¥" "Japanese Yen / International 3", 0x008A "KC_HENK" "変換" "Japanese Henkan / International 4",
        0x008B "KC_MHEN" "無変換" "Japanese Muhenkan / International 5",
        0x008C "KC_INT6" "Int 6" "International 6", 0x008D "KC_INT7" "Int 7" "International 7",
        0x008E "KC_INT8" "Int 8" "International 8", 0x008F "KC_INT9" "Int 9" "International 9",
        0x0090 "KC_HAEN" "한/영" "Korean Hangul/English / Language 1", 0x0091 "KC_HANJ" "한자" "Korean Hanja / Language 2",
        0x0092 "KC_LANG3" "Lang 3" "Language 3", 0x0093 "KC_LANG4" "Lang 4" "Language 4",
        0x0094 "KC_LANG5" "Lang 5" "Language 5", 0x0095 "KC_LANG6" "Lang 6" "Language 6",
        0x0096 "KC_LANG7" "Lang 7" "Language 7", 0x0097 "KC_LANG8" "Lang 8" "Language 8",
        0x0098 "KC_LANG9" "Lang 9" "Language 9",
        0x0099 "KC_ERAS" "Erase" "Alternate erase", 0x009A "KC_SYSREQ" "SysReq" "System request",
        0x009B "KC_CANCEL" "Cancel" "Cancel", 0x009C "KC_CLR" "Clear" "Clear", 0x009D "KC_PRIOR" "Prior" "Prior",
        0x009E "KC_RETURN" "Return" "Return", 0x009F "KC_SEPARATOR" "Separator" "Separator",
        0x00A0 "KC_OUT" "Out" "Out", 0x00A1 "KC_OPER" "Oper" "Oper",
        0x00A2 "KC_CLEAR_AGAIN" "Clear Again" "Clear / again", 0x00A3 "KC_CRSEL" "CrSel" "CrSel", 0x00A4 "KC_EXSEL" "ExSel" "ExSel",
    }
}

/// Other names that QMK accepts for the keys above.
const ALIASES: &[(&str, &str)] = &[
    ("XXXXXXX", "KC_NO"), ("_______", "KC_TRNS"), ("KC_TRANSPARENT", "KC_TRNS"),
    ("KC_ENTER", "KC_ENT"), ("KC_ESCAPE", "KC_ESC"), ("KC_BSPACE", "KC_BSPC"), ("KC_SPACE", "KC_SPC"),
    ("KC_MINUS", "KC_MINS"), ("KC_EQUAL", "KC_EQL"), ("KC_LBRACKET", "KC_LBRC"), ("KC_RBRACKET", "KC_RBRC"),
    ("KC_BSLASH", "KC_BSLS"), ("KC_NONUS_HASH", "KC_NUHS"), ("KC_SCOLON", "KC_SCLN"), ("KC_QUOTE", "KC_QUOT"),
    ("KC_GRAVE", "KC_GRV"), ("KC_ZKHK", "KC_GRV"), ("KC_COMMA", "KC_COMM"), ("KC_SLASH", "KC_SLSH"),
    ("KC_NONUS_BSLASH", "KC_NUBS"), ("KC_GESC", "GRAVE_ESC"),
    ("KC_CAPSLOCK", "KC_CAPS"), ("KC_CLCK", "KC_CAPS"), ("KC_SCROLLLOCK", "KC_SLCK"), ("KC_BRMD", "KC_SLCK"),
    ("KC_NUMLOCK", "KC_NLCK"), ("KC_LOCKING_CAPS", "KC_LCAP"), ("KC_LOCKING_NUM", "KC_LNUM"), ("KC_LOCKING_SCROLL", "KC_LSCR"),
    ("KC_PSCREEN", "KC_PSCR"), ("KC_PAUSE", "KC_PAUS"), ("KC_BRK", "KC_PAUS"), ("KC_BRMU", "KC_PAUS"),
    ("KC_INSERT", "KC_INS"), ("KC_DELETE", "KC_DEL"), ("KC_DELT", "KC_DEL"), ("KC_PGDOWN", "KC_PGDN"), ("KC_RIGHT", "KC_RGHT"),
    ("KC_APPLICATION", "KC_APP"), ("KC_EXECUTE", "KC_EXEC"), ("KC_SELECT", "KC_SLCT"), ("KC_AGAIN", "KC_AGIN"),
    ("KC_PASTE", "KC_PSTE"), ("KC_ALT_ERASE", "KC_ERAS"), ("KC_CLEAR", "KC_CLR"),
    ("KC_KP_SLASH", "KC_PSLS"), ("KC_KP_ASTERISK", "KC_PAST"), ("KC_KP_MINUS", "KC_PMNS"), ("KC_KP_PLUS", "KC_PPLS"),
    ("KC_KP_ENTER", "KC_PENT"), ("KC_KP_1", "KC_P1"), ("KC_KP_2", "KC_P2"), ("KC_KP_3", "KC_P3"), ("KC_KP_4", "KC_P4"),
    ("KC_KP_5", "KC_P5"), ("KC_KP_6", "KC_P6"), ("KC_KP_7", "KC_P7"), ("KC_KP_8", "KC_P8"), ("KC_KP_9", "KC_P9"),
    ("KC_KP_0", "KC_P0"), ("KC_KP_DOT", "KC_PDOT"), ("KC_KP_EQUAL", "KC_PEQL"), ("KC_KP_COMMA", "KC_PCMM"),
    ("KC_INT1", "KC_RO"), ("KC_INT2", "KC_KANA"), ("KC_INT3", "KC_JYEN"), ("KC_INT4", "KC_HENK"), ("KC_INT5", "KC_MHEN"),
    ("KC_LANG1", "KC_HAEN"), ("KC_LANG2", "KC_HANJ"),
    ("KC_LCTRL", "KC_LCTL"), ("KC_LSHIFT", "KC_LSFT"), ("KC_LCMD", "KC_LGUI"), ("KC_LWIN", "KC_LGUI"),
    ("KC_RCTRL", "KC_RCTL"), ("KC_RSHIFT", "KC_RSFT"), ("KC_ALGR", "KC_RALT"), ("KC_RCMD", "KC_RGUI"), ("KC_RWIN", "KC_RGUI"),
    ("KC_SYSTEM_POWER", "KC_PWR"), ("KC_SYSTEM_SLEEP", "KC_SLEP"), ("KC_SYSTEM_WAKE", "KC_WAKE"),
    ("KC_AUDIO_MUTE", "KC_MUTE"), ("KC_AUDIO_VOL_UP", "KC_VOLU"), ("KC_AUDIO_VOL_DOWN", "KC_VOLD"),
    ("KC_MEDIA_NEXT_TRACK", "KC_MNXT"), ("KC_MEDIA_PREV_TRACK", "KC_MPRV"), ("KC_MEDIA_STOP", "KC_MSTP"),
    ("KC_MEDIA_PLAY_PAUSE", "KC_MPLY"), ("KC_MEDIA_SELECT", "KC_MSEL"), ("KC_MEDIA_EJECT", "KC_EJCT"),
    ("KC_CALCULATOR", "KC_CALC"), ("KC_MY_COMPUTER", "KC_MYCM"), ("KC_WWW_SEARCH", "KC_WSCH"), ("KC_WWW_HOME", "KC_WHOM"),
    ("KC_WWW_BACK", "KC_WBAK"), ("KC_WWW_FORWARD", "KC_WFWD"), ("KC_WWW_STOP", "KC_WSTP"), ("KC_WWW_REFRESH", "KC_WREF"),
    ("KC_WWW_FAVORITES", "KC_WFAV"), ("KC_MEDIA_FAST_FORWARD", "KC_MFFD"), ("KC_MEDIA_REWIND", "KC_MRWD"),
    ("KC_BRIGHTNESS_UP", "KC_BRIU"), ("KC_BRIGHTNESS_DOWN", "KC_BRID"),
    ("KC_MS_UP", "KC_MS_U"), ("KC_MS_DOWN", "KC_MS_D"), ("KC_MS_LEFT", "KC_MS_L"), ("KC_MS_RIGHT", "KC_MS_R"),
    ("KC_MS_BTN1", "KC_BTN1"), ("KC_MS_BTN2", "KC_BTN2"), ("KC_MS_BTN3", "KC_BTN3"), ("KC_MS_BTN4", "KC_BTN4"), ("KC_MS_BTN5", "KC_BTN5"),
    ("KC_MS_WH_UP", "KC_WH_U"), ("KC_MS_WH_DOWN", "KC_WH_D"), ("KC_MS_WH_LEFT", "KC_WH_L"), ("KC_MS_WH_RIGHT", "KC_WH_R"),
    ("KC_MS_ACCEL0", "KC_ACL0"), ("KC_MS_ACCEL1", "KC_ACL1"), ("KC_MS_ACCEL2", "KC_ACL2"),
    ("RGB_MODE_FORWARD", "RGB_MOD"), ("RGB_MODE_REVERSE", "RGB_RMOD"), ("EEP_RST", "EEPROM_RESET"),
    ("AG_SWAP", "MAGIC_SWAP_ALT_GUI"), ("AG_NORM", "MAGIC_UNSWAP_ALT_GUI"), ("AG_TOGG", "MAGIC_TOGGLE_ALT_GUI"),
];

/// US names for shifted keys, such as `KC_EXLM` for Shift+1.
const SHIFTED: &[(&str, Keycode)] = &[
    ("KC_TILD", 0x35), ("KC_EXLM", 0x1E), ("KC_AT", 0x1F), ("KC_HASH", 0x20), ("KC_DLR", 0x21), ("KC_PERC", 0x22),
    ("KC_CIRC", 0x23), ("KC_AMPR", 0x24), ("KC_ASTR", 0x25), ("KC_LPRN", 0x26), ("KC_RPRN", 0x27), ("KC_UNDS", 0x2D),
    ("KC_PLUS", 0x2E), ("KC_LCBR", 0x2F), ("KC_RCBR", 0x30), ("KC_LABK", 0x36), ("KC_RABK", 0x37), ("KC_LT", 0x36),
    ("KC_GT", 0x37), ("KC_COLN", 0x33), ("KC_PIPE", 0x31), ("KC_QUES", 0x38), ("KC_DQT", 0x34), ("KC_DQUO", 0x34),
];

pub fn key(code: Keycode) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

/// A keycode taken apart, for the ones that take arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// A key from [`KEYS`].
    Plain(Keycode),
    /// A key pressed together with modifiers.
    Modified { mods: u8, key: u8 },
    /// Layer while held, key when tapped.
    LayerTap { layer: u8, key: u8 },
    /// Modifiers while held, key when tapped.
    ModTap { mods: u8, key: u8 },
    /// `MO`: layer while held.
    Momentary(u8),
    /// `TG`: layer on or off.
    Toggle(u8),
    /// `TO`: only this layer.
    To(u8),
    /// `DF`: new base layer.
    Default(u8),
    /// `OSL`: layer for the next key.
    OneShotLayer(u8),
    /// `TT`: layer while held, or toggled with several taps.
    TapToggle(u8),
    /// `OSM`: modifiers for the next key.
    OneShotMod(u8),
    /// `LM`: layer with modifiers while held.
    LayerMod { layer: u8, mods: u8 },
    /// Some other number, which the editor passes on as it is.
    Raw(Keycode),
}

impl Action {
    pub fn decode(code: Keycode) -> Self {
        let low = code as u8;
        let mods = (code >> 8) as u8 & 0x1F;
        match code {
            0x0100..=0x1FFF if mods & 0x0F != 0 => Self::Modified { mods, key: low },
            0x4000..=0x4FFF => Self::LayerTap { layer: mods & 0x0F, key: low },
            0x5010..=0x501F => Self::To(low & 0x0F),
            0x5100..=0x510F => Self::Momentary(low),
            0x5200..=0x520F => Self::Default(low),
            0x5300..=0x530F => Self::Toggle(low),
            0x5400..=0x540F => Self::OneShotLayer(low),
            0x5500..=0x551F if low & 0x0F != 0 => Self::OneShotMod(low),
            0x5800..=0x580F => Self::TapToggle(low),
            0x5900..=0x59FF if low & 0x0F != 0 => Self::LayerMod { layer: low >> 4, mods: low & 0x0F },
            0x6000..=0x7FFF if mods & 0x0F != 0 => Self::ModTap { mods, key: low },
            _ if key(code).is_some() => Self::Plain(code),
            _ => Self::Raw(code),
        }
    }

    pub fn encode(self) -> Keycode {
        match self {
            Self::Plain(code) | Self::Raw(code) => code,
            Self::Modified { mods, key } => (mods as u16) << 8 | key as u16,
            Self::LayerTap { layer, key } => 0x4000 | (layer as u16 & 0x0F) << 8 | key as u16,
            Self::ModTap { mods, key } => 0x6000 | (mods as u16 & 0x1F) << 8 | key as u16,
            Self::To(layer) => 0x5010 | layer as u16 & 0x0F,
            Self::Momentary(layer) => 0x5100 | layer as u16,
            Self::Default(layer) => 0x5200 | layer as u16,
            Self::Toggle(layer) => 0x5300 | layer as u16,
            Self::OneShotLayer(layer) => 0x5400 | layer as u16,
            Self::OneShotMod(mods) => 0x5500 | mods as u16,
            Self::TapToggle(layer) => 0x5800 | layer as u16,
            Self::LayerMod { layer, mods } => 0x5900 | (layer as u16 & 0x0F) << 4 | mods as u16 & 0x0F,
        }
    }

    /// The layer that the key switches to, if any.
    pub fn layer(self) -> Option<u8> {
        match self {
            Self::LayerTap { layer, .. } | Self::LayerMod { layer, .. } => Some(layer),
            Self::To(l) | Self::Momentary(l) | Self::Default(l) | Self::Toggle(l) | Self::OneShotLayer(l) | Self::TapToggle(l) => Some(l),
            _ => None,
        }
    }

    pub fn with_layer(self, new: u8) -> Self {
        match self {
            Self::LayerTap { key, .. } => Self::LayerTap { layer: new, key },
            Self::LayerMod { mods, .. } => Self::LayerMod { layer: new, mods },
            Self::To(_) => Self::To(new),
            Self::Momentary(_) => Self::Momentary(new),
            Self::Default(_) => Self::Default(new),
            Self::Toggle(_) => Self::Toggle(new),
            Self::OneShotLayer(_) => Self::OneShotLayer(new),
            Self::TapToggle(_) => Self::TapToggle(new),
            other => other,
        }
    }
}

const MODS: [(u8, &str); 4] = [(MOD_CTRL, "CTL"), (MOD_SHIFT, "SFT"), (MOD_ALT, "ALT"), (MOD_GUI, "GUI")];

fn mod_names(mods: u8) -> impl Iterator<Item = String> {
    let side = if mods & MOD_RIGHT != 0 { 'R' } else { 'L' };
    MODS.into_iter().filter(move |(bit, _)| mods & bit != 0).map(move |(_, name)| format!("{side}{name}"))
}

/// The QMK expression for a keycode, such as `KC_A` or `LT(1,KC_SPC)`.
pub fn format(code: Keycode) -> String {
    fn basic(code: u8) -> String {
        key(code as Keycode).map_or_else(|| format!("0x{code:02X}"), |k| k.name.to_owned())
    }
    fn mod_list(mods: u8) -> String {
        mod_names(mods).map(|m| format!("MOD_{m}")).collect::<Vec<_>>().join("|")
    }
    match Action::decode(code) {
        Action::Plain(code) => key(code).map_or_else(String::new, |k| k.name.to_owned()),
        Action::Raw(code) => format!("0x{code:04X}"),
        Action::Modified { mods, key } => mod_names(mods).collect::<Vec<_>>().iter().rev().fold(basic(key), |inner, m| format!("{m}({inner})")),
        Action::ModTap { mods, key } if (mods & 0x0F).is_power_of_two() => {
            format!("{}_T({})", mod_names(mods).next().unwrap_or_default(), basic(key))
        }
        Action::ModTap { mods, key } => format!("MT({},{})", mod_list(mods), basic(key)),
        Action::LayerTap { layer, key } => format!("LT({layer},{})", basic(key)),
        Action::Momentary(l) => format!("MO({l})"),
        Action::Toggle(l) => format!("TG({l})"),
        Action::To(l) => format!("TO({l})"),
        Action::Default(l) => format!("DF({l})"),
        Action::OneShotLayer(l) => format!("OSL({l})"),
        Action::TapToggle(l) => format!("TT({l})"),
        Action::OneShotMod(mods) => format!("OSM({})", mod_list(mods)),
        Action::LayerMod { layer, mods } => format!("LM({layer},{})", mod_list(mods)),
    }
}

/// Reads a QMK expression, such as `KC_A` or `LCTL(KC_C)`.
pub fn parse(text: &str) -> Result<Keycode, String> {
    let text = text.trim();
    let (name, args) = match text.split_once('(') {
        Some((name, rest)) => {
            let inner = rest.strip_suffix(')').ok_or_else(|| format!("\"{text}\" lacks a closing parenthesis"))?;
            (name.trim(), Some(inner))
        }
        None => (text, None),
    };
    let upper = name.to_ascii_uppercase();
    let unknown = || format!("unknown key \"{text}\"");

    let Some(args) = args else {
        if let Some(hex) = upper.strip_prefix("0X") {
            return Keycode::from_str_radix(hex, 16).map_err(|_| unknown());
        }
        let canonical = ALIASES.iter().find(|(alias, _)| *alias == upper).map_or(upper.as_str(), |(_, name)| name);
        return KEYS
            .iter()
            .find(|k| k.name == canonical)
            .map(|k| k.code)
            .or_else(|| SHIFTED.iter().find(|(n, _)| *n == canonical).map(|(_, code)| 0x0200 | code))
            .ok_or_else(unknown);
    };

    let layer = |text: &str, max: u8| match text.trim().parse::<u8>() {
        Ok(layer) if layer <= max => Ok(layer),
        _ => Err(format!("\"{}\" is not a layer number", text.trim())),
    };
    let basic = |text: &str| match parse(text)? {
        code @ 0..=0xFF => Ok(code as u8),
        _ => Err(format!("\"{}\" cannot be used inside {upper}()", text.trim())),
    };
    let mods = |text: &str| {
        text.split('|').try_fold(0, |all, name| {
            let name = name.trim().to_ascii_uppercase();
            let bits = match name.strip_prefix("MOD_") {
                Some("HYPR") => 0x0F,
                Some("MEH") => 0x07,
                Some(name) => one_mod(name).ok_or_else(|| format!("unknown modifier \"MOD_{name}\""))?,
                None => return Err(format!("unknown modifier \"{name}\"")),
            };
            Ok::<u8, String>(all | bits)
        })
    };
    let two = || args.split_once(',').ok_or_else(|| format!("{upper}() needs two arguments"));

    let action = match upper.as_str() {
        "MO" => Action::Momentary(layer(args, 15)?),
        "TG" => Action::Toggle(layer(args, 15)?),
        "TO" => Action::To(layer(args, 15)?),
        "DF" => Action::Default(layer(args, 15)?),
        "OSL" => Action::OneShotLayer(layer(args, 15)?),
        "TT" => Action::TapToggle(layer(args, 15)?),
        "OSM" => Action::OneShotMod(mods(args)?),
        "LT" => two().and_then(|(l, k)| Ok(Action::LayerTap { layer: layer(l, 15)?, key: basic(k)? }))?,
        "LM" => two().and_then(|(l, m)| Ok(Action::LayerMod { layer: layer(l, 15)?, mods: mods(m)? & 0x0F }))?,
        "MT" => two().and_then(|(m, k)| Ok(Action::ModTap { mods: mods(m)?, key: basic(k)? }))?,
        _ => {
            if let Some(mods) = upper.strip_suffix("_T").and_then(mod_wrapper) {
                Action::ModTap { mods, key: basic(args)? }
            } else if let Some(mods) = mod_wrapper(&upper) {
                match parse(args)? {
                    inner @ 0..=0x1FFF => Action::Raw((mods as u16) << 8 | inner),
                    _ => return Err(format!("\"{}\" cannot be used inside {upper}()", args.trim())),
                }
            } else {
                return Err(unknown());
            }
        }
    };
    Ok(action.encode())
}

fn one_mod(name: &str) -> Option<u8> {
    let (side, name) = name.split_at_checked(1)?;
    let bit = MODS.iter().find(|(_, n)| *n == name)?.0;
    match side {
        "L" => Some(bit),
        "R" => Some(bit | MOD_RIGHT),
        _ => None,
    }
}

fn mod_wrapper(name: &str) -> Option<u8> {
    Some(match name {
        "C" | "CTL" => MOD_CTRL,
        "S" | "SFT" => MOD_SHIFT,
        "A" | "ALT" => MOD_ALT,
        "G" | "GUI" | "LCMD" | "LWIN" | "CMD" | "WIN" => MOD_GUI,
        "RCMD" | "RWIN" => MOD_GUI | MOD_RIGHT,
        "ALGR" => MOD_ALT | MOD_RIGHT,
        "HYPR" | "ALL" => 0x0F,
        "MEH" => MOD_CTRL | MOD_SHIFT | MOD_ALT,
        "LCAG" => MOD_CTRL | MOD_ALT | MOD_GUI,
        "SGUI" | "SCMD" | "SWIN" => MOD_SHIFT | MOD_GUI,
        "LCA" => MOD_CTRL | MOD_ALT,
        "C_S" => MOD_CTRL | MOD_SHIFT,
        _ => return one_mod(name),
    })
}

/// The keyboard language set in Windows. It decides which characters the keys
/// type, so it only matters for what the editor prints on the keycaps.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Us,
    Swedish,
    Norwegian,
}

/// Key code, then the characters it types alone, with Shift and with AltGr.
type CharKey = (u8, &'static str, &'static str, &'static str);

const US: &[CharKey] = &[
    (0x1E, "1", "!", ""), (0x1F, "2", "@", ""), (0x20, "3", "#", ""), (0x21, "4", "$", ""), (0x22, "5", "%", ""),
    (0x23, "6", "^", ""), (0x24, "7", "&", ""), (0x25, "8", "*", ""), (0x26, "9", "(", ""), (0x27, "0", ")", ""),
    (0x2D, "-", "_", ""), (0x2E, "=", "+", ""), (0x2F, "[", "{", ""), (0x30, "]", "}", ""), (0x31, "\\", "|", ""),
    (0x33, ";", ":", ""), (0x34, "'", "\"", ""), (0x35, "`", "~", ""), (0x36, ",", "<", ""), (0x37, ".", ">", ""),
    (0x38, "/", "?", ""),
];
const SWEDISH: &[CharKey] = &[
    (0x1E, "1", "!", ""), (0x1F, "2", "\"", "@"), (0x20, "3", "#", "£"), (0x21, "4", "¤", "$"), (0x22, "5", "%", "€"),
    (0x23, "6", "&", ""), (0x24, "7", "/", "{"), (0x25, "8", "(", "["), (0x26, "9", ")", "]"), (0x27, "0", "=", "}"),
    (0x2D, "+", "?", "\\"), (0x2E, "´", "`", ""), (0x2F, "Å", "", ""), (0x30, "¨", "^", "~"), (0x31, "'", "*", ""),
    (0x32, "'", "*", ""), (0x33, "Ö", "", ""), (0x34, "Ä", "", ""), (0x35, "§", "½", ""), (0x36, ",", ";", ""),
    (0x37, ".", ":", ""), (0x38, "-", "_", ""), (0x64, "<", ">", "|"),
];
const NORWEGIAN: &[CharKey] = &[
    (0x1E, "1", "!", ""), (0x1F, "2", "\"", "@"), (0x20, "3", "#", "£"), (0x21, "4", "¤", "$"), (0x22, "5", "%", "€"),
    (0x23, "6", "&", ""), (0x24, "7", "/", "{"), (0x25, "8", "(", "["), (0x26, "9", ")", "]"), (0x27, "0", "=", "}"),
    (0x2D, "+", "?", ""), (0x2E, "\\", "`", "´"), (0x2F, "Å", "", ""), (0x30, "¨", "^", "~"), (0x31, "'", "*", ""),
    (0x32, "'", "*", ""), (0x33, "Ø", "", ""), (0x34, "Æ", "", ""), (0x35, "|", "§", ""), (0x36, ",", ";", ""),
    (0x37, ".", ":", ""), (0x38, "-", "_", ""), (0x64, "<", ">", ""),
];

impl Language {
    pub const ALL: [Self; 3] = [Self::Us, Self::Swedish, Self::Norwegian];

    pub fn name(self) -> &'static str {
        match self {
            Self::Us => "US English",
            Self::Swedish => "Swedish",
            Self::Norwegian => "Norwegian",
        }
    }

    fn table(self) -> &'static [CharKey] {
        match self {
            Self::Us => US,
            Self::Swedish => SWEDISH,
            Self::Norwegian => NORWEGIAN,
        }
    }

    fn char_key(self, code: u8) -> Option<&'static CharKey> {
        self.table().iter().find(|k| k.0 == code)
    }

    /// Characters that need Shift or AltGr, with the keycode that types them.
    pub fn symbols(self) -> Vec<(&'static str, Keycode)> {
        let table = self.table();
        // Swedish and Norwegian have ' and * on two keys: keep the first.
        let mut symbols: Vec<(&str, Keycode)> = Vec::new();
        for (mods, pick) in [(MOD_SHIFT, 2), (MOD_ALT | MOD_RIGHT, 3)] {
            for k in table {
                let text = if pick == 2 { k.2 } else { k.3 };
                if !text.is_empty() && symbols.iter().all(|(t, _)| *t != text) {
                    symbols.push((text, Action::Modified { mods, key: k.0 }.encode()));
                }
            }
        }
        symbols
    }
}

/// What to print on a keycap.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Legend {
    pub main: String,
    /// Characters typed with Shift and with AltGr.
    pub shift: &'static str,
    pub altgr: &'static str,
    /// What holding the key does, or how a layer key works.
    pub note: String,
}

/// Modifiers for people: "Ctrl+Shift".
pub fn mods_label(mods: u8) -> String {
    if mods & 0x1F == MOD_ALT | MOD_RIGHT {
        return "AltGr".to_owned();
    }
    let mut out = if mods & MOD_RIGHT != 0 { "R ".to_owned() } else { String::new() };
    let names = [(MOD_CTRL, "Ctrl"), (MOD_SHIFT, "Shift"), (MOD_ALT, "Alt"), (MOD_GUI, "Win")];
    for (i, (_, name)) in names.into_iter().filter(|(bit, _)| mods & bit != 0).enumerate() {
        let _ = write!(out, "{}{name}", if i > 0 { "+" } else { "" });
    }
    out
}

pub fn legend(code: Keycode, language: Language, layer_name: &dyn Fn(u8) -> String) -> Legend {
    let basic = |code: u8| match language.char_key(code) {
        Some(&(_, main, shift, altgr)) => Legend { main: main.to_owned(), shift, altgr, note: String::new() },
        None => Legend { main: key(code as Keycode).map_or_else(|| format!("0x{code:02X}"), |k| k.label.to_owned()), ..Default::default() },
    };
    let layer = |l: u8, note: &str| Legend { main: layer_name(l), note: note.to_owned(), ..Default::default() };
    match Action::decode(code) {
        Action::Plain(code @ 0..=0xFF) => basic(code as u8),
        Action::Plain(code) => Legend { main: key(code).map_or("", |k| k.label).to_owned(), ..Default::default() },
        Action::Raw(code) => Legend { main: format!("0x{code:04X}"), ..Default::default() },
        Action::Modified { mods, key } => {
            let typed = language.char_key(key).map_or("", |k| match mods {
                m if m & 0x0F == MOD_SHIFT => k.2,
                m if m == MOD_ALT | MOD_RIGHT || m == MOD_ALT | MOD_CTRL => k.3,
                _ => "",
            });
            if typed.is_empty() {
                Legend { main: basic(key).main, note: mods_label(mods), ..Default::default() }
            } else {
                Legend { main: typed.to_owned(), ..Default::default() }
            }
        }
        Action::ModTap { mods, key } => Legend { note: format!("hold {}", mods_label(mods)), ..basic(key) },
        Action::LayerTap { layer, key } => Legend { note: format!("hold {}", layer_name(layer)), ..basic(key) },
        Action::Momentary(l) => layer(l, "hold"),
        Action::Toggle(l) => layer(l, "on/off"),
        Action::To(l) => layer(l, "go to"),
        Action::Default(l) => layer(l, "base"),
        Action::OneShotLayer(l) => layer(l, "next key"),
        Action::TapToggle(l) => layer(l, "hold/taps"),
        Action::OneShotMod(mods) => Legend { main: mods_label(mods), note: "next key".to_owned(), ..Default::default() },
        Action::LayerMod { layer: l, mods } => layer(l, &format!("+{}", mods_label(mods))),
    }
}

/// A sentence that explains the key, for tooltips.
pub fn describe(code: Keycode, language: Language, layer_name: &dyn Fn(u8) -> String) -> String {
    let plain = |code: u8| {
        let l = legend(code as Keycode, language, layer_name);
        match key(code as Keycode) {
            Some(k) if k.group != Group::Punctuation || l.main == k.label => k.description.to_owned(),
            _ => l.main,
        }
    };
    match Action::decode(code) {
        Action::Plain(code @ 2..=0xFF) => {
            let l = legend(code, language, layer_name);
            let mut out = if l.shift.is_empty() { plain(code as u8) } else { l.main };
            for (with, text) in [("Shift", l.shift), ("AltGr", l.altgr)] {
                if !text.is_empty() {
                    let _ = write!(out, ", {with}: {text}");
                }
            }
            out
        }
        Action::Plain(code) => key(code).map_or("", |k| k.description).to_owned(),
        Action::Raw(_) => "A keycode that this editor does not know".to_owned(),
        Action::Modified { mods, key } => {
            let typed = legend(code, language, layer_name);
            let combo = format!("{}+{}", mods_label(mods), plain(key));
            if typed.note.is_empty() { format!("{} ({combo})", typed.main) } else { combo }
        }
        Action::ModTap { mods, key } => format!("{} when held, {} when tapped", mods_label(mods), plain(key)),
        Action::LayerTap { layer, key } => format!("Layer {} when held, {} when tapped", layer_name(layer), plain(key)),
        Action::Momentary(l) => format!("Layer {} while held", layer_name(l)),
        Action::Toggle(l) => format!("Turn layer {} on or off", layer_name(l)),
        Action::To(l) => format!("Switch to layer {} and turn the others off", layer_name(l)),
        Action::Default(l) => format!("Use {} as the base layer until unplugged", layer_name(l)),
        Action::OneShotLayer(l) => format!("Layer {} for the next key only", layer_name(l)),
        Action::TapToggle(l) => format!("Layer {} while held, or on/off with several taps", layer_name(l)),
        Action::OneShotMod(mods) => format!("{} for the next key only", mods_label(mods)),
        Action::LayerMod { layer, mods } => format!("Layer {} with {} while held", layer_name(layer), mods_label(mods)),
    }
}
