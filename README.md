# xd75-flash

Edit the layout of an XD75 keyboard and put it on the keyboard, on Windows.
One exe, no other programs and no compiler needed.

![The key editor](docs/keys.png)

## Use

Start `xd75-flash.exe`. The first time, it creates the layout `dumheter`, which has the same keys
as the QMK keymap with that name.

- **Keys**: click a key on the keyboard, then click what it should do. Keys can also be dragged.
  Pick the layer to edit on the left. A key can do one thing when tapped and another when held.
- **Lights**: the colour and effect of the 6 RGB LEDs, and other colours while a layer or a lock
  (Num, Caps, Scroll) is on. Also when each single-colour light is on: Caps, left, middle and the
  key backlight.
- **USB and flashing**: the name, manufacturer, IDs and other things that the keyboard tells the
  computer, and how it is flashed.
- **Settings**: debounce, tap or hold time, N-key rollover, mouse keys.

Every layout is a TOML file next to the exe, saved as you edit. You can copy, share and edit these
files; the app notices changes when you go back to it.

![The light editor](docs/lights.png)

## Flash

1. Click **Flash keyboard**.
2. Press the reset button on the keyboard. The app notices and does the rest.
   If the keyboard already has a Flash Mode key, that works too.
3. The first time, Windows has no driver for the keyboard's flash mode. Click **Install driver** and
   answer Yes when Windows asks for permission. It uses WinUSB, which comes with Windows.
   If that fails, [Zadig](https://zadig.akeo.ie) can install WinUSB for "ATm32U4DFU" instead.

If flashing is interrupted, the keyboard stays in flash mode, or gets back to it with the reset
button. Flash again. The part of the chip that handles flashing is never written.

The bootloader that the XD75 comes with refuses to hand out the firmware that is on it, so the old
firmware cannot be saved first. To be able to go back, keep its .hex file: **More > Flash another
.hex file** flashes any firmware for the ATmega32U4.

## Build

    cargo build --release

The result is `target/release/xd75-flash.exe`.

    cargo test

The tests run the firmware in an ATmega32U4 emulator (`tests/emulator`). Those that flash need
Atmel's bootloader, from the QMK fork in `../qmk_firmware`, and are skipped without it.

### How it works

`firmware/` holds the keyboard's program. It is QMK with a small application that reads the keys,
layers, lights and settings from a block of data, instead of having them compiled in. The compiled
image, `firmware/xd75-base.bin`, is inside the exe. To flash, the app fills in that block and the USB
descriptors (`src/firmware.rs`), and sends the result with Atmel's DFU protocol (`src/dfu.rs`) through
WinUSB (`src/usb.rs`).

Only changes to `firmware/` need a compiler: see `firmware/build.ps1`.

## Licence

GPL-2.0-or-later, as the firmware contains QMK code.
