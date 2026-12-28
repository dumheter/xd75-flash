/* XD75 Flash base firmware - compile-time configuration.
 * GPL-2.0-or-later, like the QMK firmware it extends.
 *
 * Force-included after keyboards/xd75/config.h. Settings that the app edits are
 * mapped to variables here, and loaded from the config block at boot (app.c).
 */
#pragma once

/* The stock XD75 config turns one-shot keys off; the editor offers them. */
#undef NO_ACTION_ONESHOT

/* Our app.c supplies rgblight_set(), so that layer and lock colours can be
 * drawn on top of the running underglow effect. */
#define RGBLIGHT_CUSTOM_DRIVER

#ifndef __ASSEMBLER__
#include <stdint.h>
#include <stdbool.h>
/* Plain identifiers, so that "#if TAPPING_TERM >= 500" in QMK still parses. */
extern uint16_t xd_tapping_term;
extern uint8_t  xd_tapping_toggle;
bool xd_command_combo(void);
#endif
#define TAPPING_TERM   xd_tapping_term
#define TAPPING_TOGGLE xd_tapping_toggle
#define IS_COMMAND()   xd_command_combo()
