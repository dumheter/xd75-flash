/* Layout of the config block that the app patches into the firmware image.
 * GPL-2.0-or-later.
 *
 * Mirrored by src/firmware.rs. Bump XDCFG_VERSION when anything here moves.
 */
#pragma once
#include <stdint.h>

#define XDCFG_ADDR       0x6400
#define XDCFG_VERSION    1
#define XDCFG_MAX_LAYERS 16
#define XDCFG_STRING     64 /* USB string descriptor: 2 byte header + 31 UTF-16 units */
#define XDCFG_RGB_LEDS   6
#define XDCFG_INDICATORS 4

enum xdcfg_flags {
    XDF_NKRO      = 1 << 0, /* N-key rollover on by default */
    XDF_COMMAND   = 1 << 1, /* both shifts = QMK command mode */
    XDF_SLEEP_OFF = 1 << 2, /* all LEDs off while the computer sleeps */
};

enum xdcfg_locks { XDL_NUM = 1 << 0, XDL_CAPS = 1 << 1, XDL_SCROLL = 1 << 2 };
enum xdcfg_ind_flags { XDI_ALWAYS = 1 << 0, XDI_INVERT = 1 << 1 };

typedef struct {
    uint16_t layers; /* lit while any of these layers is active */
    uint8_t  locks;  /* lit while any of these locks is on */
    uint8_t  flags;
} xd_indicator_t;

typedef struct {
    uint8_t mask; /* which LEDs this overlay sets */
    uint8_t rgb[XDCFG_RGB_LEDS][3];
} xd_overlay_t;

typedef struct {
    char     magic[4]; /* "XD75" */
    uint8_t  version;
    uint8_t  layer_count;
    uint8_t  flags;
    uint8_t  debounce_ms;
    uint16_t tapping_term;
    uint8_t  tapping_toggle;
    uint8_t  mk_delay; /* unit: 10 ms */
    uint8_t  mk_interval;
    uint8_t  mk_max_speed;
    uint8_t  mk_time_to_max;
    uint8_t  mk_wheel_max_speed;
    uint8_t  mk_wheel_time_to_max;
    uint8_t  rgb_enable;
    uint8_t  rgb_mode;
    uint16_t rgb_hue;
    uint8_t  rgb_sat;
    uint8_t  rgb_val;
    uint8_t  reserved;
    uint32_t config_id;         /* a new value resets the saved settings in EEPROM */
    uint16_t device_descriptor; /* flash addresses, so the app can patch them */
    uint16_t config_descriptor;
    uint8_t  strings[3][XDCFG_STRING]; /* manufacturer, product, serial */
    xd_indicator_t indicators[XDCFG_INDICATORS]; /* caps, gp100, gp103, keycaps */
    xd_overlay_t   lock_rgb[3];                  /* num, caps, scroll */
    xd_overlay_t   layer_rgb[XDCFG_MAX_LAYERS];
    uint16_t       keymap[XDCFG_MAX_LAYERS][5][15];
} __attribute__((packed)) xdcfg_t;
