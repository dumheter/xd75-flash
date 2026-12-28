/* XD75 Flash base firmware.
 *
 * Copyright 2026 Christoffer Gustafsson
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 2 of the License, or
 * (at your option) any later version.
 *
 * QMK "keymap" whose keys, LEDs and USB strings are all read from one block in
 * flash. The app fills that block in, so no compiler is needed to change them.
 */
#include <string.h>
#include "xd75.h"
#include "usb_descriptor.h"
#include "mousekey.h"
#include "debounce.h"
#include "ws2812.h"
#include "xdcfg.h"

extern const USB_Descriptor_Device_t PROGMEM        DeviceDescriptor;
extern const USB_Descriptor_Configuration_t PROGMEM ConfigurationDescriptor;
extern keymap_config_t   keymap_config;
extern rgblight_config_t rgblight_config;

const xdcfg_t __attribute__((section(".xdcfg"), used)) xdcfg = {
    .magic             = {'X', 'D', '7', '5'},
    .version           = XDCFG_VERSION,
    .device_descriptor = (uint16_t)&DeviceDescriptor,
    .config_descriptor = (uint16_t)&ConfigurationDescriptor,
};

#define CFG8(field)  pgm_read_byte(&xdcfg.field)
#define CFG16(field) pgm_read_word(&xdcfg.field)
#define CFG32(field) pgm_read_dword(&xdcfg.field)

/* Keycode numbers that src/keycodes.rs relies on. */
_Static_assert(RESET == 0x5C00 && MAGIC_TOGGLE_NKRO == 0x5C14 && GRAVE_ESC == 0x5C16, "keycodes moved");
_Static_assert(RGB_TOG == XD_RGB_TOG && RGB_MODE_RGBTEST == XD_RGB_TOG + 19, "keycodes moved");
_Static_assert(KC_LSPO == XD_RGB_TOG + 20 && KC_SFTENT == XD_RGB_TOG + 22, "keycodes moved");
_Static_assert(RGBLIGHT_MODES == 36, "RGB modes moved");

/* QMK's default lookup, which we replace, refers to this table. */
const uint16_t PROGMEM keymaps[1][MATRIX_ROWS][MATRIX_COLS] = {};

uint16_t xd_tapping_term   = 200;
uint8_t  xd_tapping_toggle = 5;

static uint8_t debounce_ms;
static uint8_t cfg_flags;
static bool    asleep;
static bool    leds_dirty = true;

/* ---- keys ---------------------------------------------------------------- */

uint16_t keymap_key_to_keycode(uint8_t layer, keypos_t key) {
    if (layer >= CFG8(layer_count) || key.row >= MATRIX_ROWS || key.col >= MATRIX_COLS) return KC_TRNS;
    return CFG16(keymap[layer][key.row][key.col]);
}

bool xd_command_combo(void) {
    return (cfg_flags & XDF_COMMAND) && get_mods() == (MOD_BIT(KC_LSHIFT) | MOD_BIT(KC_RSHIFT));
}

/* Same algorithm as quantum/debounce.c, with the delay chosen at run time. */
static bool debouncing;

void debounce_init(uint8_t num_rows) {}

void debounce(matrix_row_t raw[], matrix_row_t cooked[], uint8_t num_rows, bool changed) {
    static uint16_t since;
    if (changed) {
        debouncing = true;
        since      = timer_read();
    }
    if (debouncing && (!debounce_ms || timer_elapsed(since) > debounce_ms)) {
        memcpy(cooked, raw, num_rows * sizeof(matrix_row_t));
        debouncing = false;
    }
}

bool debounce_active(void) { return debouncing; }

/* ---- LEDs ---------------------------------------------------------------- */

static uint16_t active_layers(void) {
    uint16_t layers = (uint16_t)(layer_state | default_layer_state);
    return layers ? layers : 1;
}

static uint8_t active_locks(void) { return host_keyboard_leds() & (XDL_NUM | XDL_CAPS | XDL_SCROLL); }

static void apply_overlay(LED_TYPE *leds, const xd_overlay_t *overlay) {
    uint8_t mask = pgm_read_byte(&overlay->mask);
    for (uint8_t i = 0; i < RGBLED_NUM; i++, mask >>= 1) {
        if (!(mask & 1)) continue;
        leds[i].r = pgm_read_byte(&overlay->rgb[i][0]);
        leds[i].g = pgm_read_byte(&overlay->rgb[i][1]);
        leds[i].b = pgm_read_byte(&overlay->rgb[i][2]);
    }
}

/* Called by rgblight for every frame, and by us when a layer or lock changes. */
void rgblight_set(void) {
    LED_TYPE out[RGBLED_NUM];
    memset(out, 0, sizeof(out));

    if (!asleep) {
        uint16_t layers = active_layers();
        if (rgblight_config.enable) {
            memcpy(out, led, sizeof(out));
        } else {
            /* RGB_TOG turns off the underglow, base layer colours included, but
             * leaves the colours that tell you a layer or lock is on. */
            layers &= ~(uint16_t)(default_layer_state ? default_layer_state : 1);
        }
        for (uint8_t i = 0; i < XDCFG_MAX_LAYERS; i++) {
            if (layers & ((uint16_t)1 << i)) apply_overlay(out, &xdcfg.layer_rgb[i]);
        }
        uint8_t locks = active_locks();
        for (uint8_t i = 0; i < 3; i++) {
            if (locks & (1 << i)) apply_overlay(out, &xdcfg.lock_rgb[i]);
        }
    }
    ws2812_setleds(out, RGBLED_NUM);
}

static bool indicator_on(uint8_t i) {
    if (asleep) return false;
    uint8_t flags = CFG8(indicators[i].flags);
    bool    on    = (flags & XDI_ALWAYS) || (CFG16(indicators[i].layers) & active_layers()) || (CFG8(indicators[i].locks) & active_locks());
    return (flags & XDI_INVERT) ? !on : on;
}

static void refresh_leds(void) {
    if (indicator_on(0)) capslock_led_on(); else capslock_led_off();
    if (indicator_on(1)) gp100_led_on(); else gp100_led_off();
    if (indicator_on(2)) gp103_led_on(); else gp103_led_off();
    if (indicator_on(3)) keycaps_led_on(); else keycaps_led_off();
    rgblight_set();
}

void matrix_scan_user(void) {
    static uint16_t last_layers;
    static uint8_t  last_locks;
    uint16_t layers = active_layers();
    uint8_t  locks  = active_locks();
    if (leds_dirty || layers != last_layers || locks != last_locks) {
        leds_dirty  = false;
        last_layers = layers;
        last_locks  = locks;
        refresh_leds();
    }
}

void suspend_power_down_user(void) {
    if (!asleep && (cfg_flags & XDF_SLEEP_OFF)) {
        asleep = true;
        refresh_leds();
    }
}

void suspend_wakeup_init_user(void) {
    asleep     = false;
    leds_dirty = true;
}

/* ---- start-up ------------------------------------------------------------ */

void matrix_init_user(void) {
    cfg_flags            = CFG8(flags);
    debounce_ms          = CFG8(debounce_ms);
    xd_tapping_term      = CFG16(tapping_term);
    xd_tapping_toggle    = CFG8(tapping_toggle);
    mk_delay             = CFG8(mk_delay);
    mk_interval          = CFG8(mk_interval);
    mk_max_speed         = CFG8(mk_max_speed);
    mk_time_to_max       = CFG8(mk_time_to_max);
    mk_wheel_max_speed   = CFG8(mk_wheel_max_speed);
    mk_wheel_time_to_max = CFG8(mk_wheel_time_to_max);

    /* RGB and rollover settings live in EEPROM, because keys can change them.
     * Start from the layout's own values the first time it runs. */
    uint32_t id = CFG32(config_id);
    if (eeconfig_read_user() != id) {
        eeconfig_init();
        keymap_config.raw  = 0;
        keymap_config.nkro = (cfg_flags & XDF_NKRO) != 0;
        eeconfig_update_keymap(keymap_config.raw);
        rgblight_config.enable = CFG8(rgb_enable);
        rgblight_config.mode   = CFG8(rgb_mode);
        rgblight_config.hue    = CFG16(rgb_hue);
        rgblight_config.sat    = CFG8(rgb_sat);
        rgblight_config.val    = CFG8(rgb_val);
        eeconfig_update_rgblight(rgblight_config.raw);
        eeconfig_update_user(id);
    }
}

/* ---- USB ----------------------------------------------------------------- */

uint16_t __real_get_usb_descriptor(const uint16_t wValue, const uint16_t wIndex, const void **const DescriptorAddress);

/* The linker sends LUFA's descriptor requests here (--wrap). */
uint16_t __wrap_get_usb_descriptor(const uint16_t wValue, const uint16_t wIndex, const void **const DescriptorAddress) {
    uint8_t index = (wValue & 0xFF) - 1;
    if ((wValue >> 8) == DTYPE_String && index < 3) {
        *DescriptorAddress = &xdcfg.strings[index];
        return CFG8(strings[index][0]);
    }
    return __real_get_usb_descriptor(wValue, wIndex, DescriptorAddress);
}
