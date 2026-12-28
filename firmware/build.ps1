<#
Rebuilds firmware/xd75-base.bin, the image that the app embeds and patches.

You only need this after changing the firmware sources. It needs:
  - the QMK fork, https://github.com/dumheter/qmk_firmware (branch dumheter)
  - avr-gcc 7.3 for Windows, https://downloads.arduino.cc/tools/avr-gcc-7.3.0-atmel3.6.1-arduino7-i686-w64-mingw32.zip
#>
param(
    [string]$Qmk = "$PSScriptRoot/../../qmk_firmware",
    [string]$AvrBin = "$PSScriptRoot/../.toolchain/avr-gcc/avr/bin"
)
$ErrorActionPreference = 'Stop'
$Qmk = (Resolve-Path $Qmk).Path -replace '\\', '/'
$AvrBin = (Resolve-Path $AvrBin).Path -replace '\\', '/'
$here = $PSScriptRoot -replace '\\', '/'
$out = "$here/build"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory $out | Out-Null
New-Item -ItemType File "$out/version.h" | Out-Null # QMK normally generates this one

$sources = @(
    "$here/app.c"
    "keyboards/xd75/xd75.c"
    'quantum.c', 'keymap_common.c', 'keycode_config.c', 'matrix.c', 'rgblight.c', 'led_tables.c' | ForEach-Object { "quantum/$_" }
    'drivers/avr/ws2812.c'
    'host.c', 'keyboard.c', 'action.c', 'action_tapping.c', 'action_macro.c', 'action_layer.c', 'action_util.c',
    'print.c', 'debug.c', 'util.c', 'eeconfig.c', 'report.c', 'bootmagic.c', 'mousekey.c', 'command.c',
    'avr/suspend.c', 'avr/timer.c', 'avr/bootloader.c', 'avr/xprintf.S' | ForEach-Object { "tmk_core/common/$_" }
    'lufa/lufa.c', 'usb_descriptor.c', 'lufa/outputselect.c' | ForEach-Object { "tmk_core/protocol/$_" }
    'Device_AVR8.c', 'EndpointStream_AVR8.c', 'Endpoint_AVR8.c', 'Host_AVR8.c', 'PipeStream_AVR8.c', 'Pipe_AVR8.c',
    'USBController_AVR8.c', 'USBInterrupt_AVR8.c' | ForEach-Object { "lib/lufa/LUFA/Drivers/USB/Core/AVR8/$_" }
    'ConfigDescriptors.c', 'DeviceStandardReq.c', 'Events.c', 'HostStandardReq.c', 'USBTask.c' | ForEach-Object { "lib/lufa/LUFA/Drivers/USB/Core/$_" }
)

$includes = @($here, $out) + ('.', 'keyboards/xd75', 'quantum', 'quantum/audio', 'quantum/keymap_extras', 'quantum/process_keycode', 'drivers', 'drivers/avr',
    'tmk_core', 'tmk_core/common', 'tmk_core/protocol', 'tmk_core/protocol/lufa', 'lib/lufa' | ForEach-Object { "$Qmk/$_" })

$defines = 'F_CPU=16000000UL', 'F_USB=16000000UL', 'ARCH=ARCH_AVR8', 'INTERRUPT_CONTROL_ENDPOINT', 'BOOTLOADER_SIZE=4096',
    'PROTOCOL_LUFA', 'USB_DEVICE_ONLY', 'USE_FLASH_DESCRIPTORS',
    'USE_STATIC_OPTIONS=(USB_DEVICE_OPT_FULLSPEED | USB_OPT_REG_ENABLED | USB_OPT_AUTO_PLL)',
    'FIXED_CONTROL_ENDPOINT_SIZE=8', 'FIXED_NUM_CONFIGURATIONS=1',
    'RGBLIGHT_ENABLE', 'USE_CIE1931_CURVE', 'USE_LED_BREATHING_TABLE',
    'BOOTMAGIC_ENABLE', 'MOUSEKEY_ENABLE', 'MOUSE_ENABLE', 'MOUSE_SHARED_EP', 'EXTRAKEY_ENABLE', 'NKRO_ENABLE',
    'SHARED_EP_ENABLE', 'COMMAND_ENABLE', 'NO_PRINT', 'NO_DEBUG',
    'QMK_KEYBOARD="xd75"', 'QMK_KEYBOARD_H="xd75.h"', 'QMK_KEYBOARD_CONFIG_H="keyboards/xd75/config.h"',
    'QMK_KEYMAP="xd75-flash"', 'QMK_KEYMAP_CONFIG_H="config.h"', 'QMK_VERSION="xd75-flash"', 'QMK_BUILDDATE="-"',
    'XD_RGB_TOG=0x5CC2'

$common = @('-mmcu=atmega32u4', '-Os') + ($defines | ForEach-Object { "-D$_" }) + ($includes | ForEach-Object { "-I$_" }) +
    @('-include', "$Qmk/keyboards/xd75/config.h", '-include', "$here/config.h")
$cflags = '-std=gnu99', '-funsigned-char', '-funsigned-bitfields', '-ffunction-sections', '-fdata-sections', '-fpack-struct',
    '-fshort-enums', '-fno-inline-small-functions', '-fno-strict-aliasing', '-Wall', '-Wstrict-prototypes'

$results = $sources | ForEach-Object -ThrottleLimit ([Math]::Max(2, [Environment]::ProcessorCount / 2)) -Parallel {
    $src = $_ -match '^([A-Za-z]:)?/' ? $_ : "$using:Qmk/$_"
    $obj = "$using:out/" + ($_ -replace '^.*(firmware|qmk_firmware)/', '' -replace '[/\\:]', '_') + '.o'
    $flags = $src.EndsWith('.S') ? @('-x', 'assembler-with-cpp') : $using:cflags
    $log = & "$using:AvrBin/avr-gcc.exe" -c @using:common @flags $src -o $obj 2>&1 | Out-String
    [pscustomobject]@{ Source = $_; Object = $obj; Ok = $LASTEXITCODE -eq 0; Log = $log }
}
$results | Where-Object Log | ForEach-Object { $_.Log }
if ($results.Ok -contains $false) { throw "Failed to compile: $(($results | Where-Object { -not $_.Ok }).Source -join ', ')" }

$elf = "$out/xd75-base.elf"
$objects = $results | Sort-Object Source | ForEach-Object Object
& "$AvrBin/avr-gcc.exe" -mmcu=atmega32u4 -Os @objects -o $elf '-Wl,--gc-sections' '-Wl,--wrap=get_usb_descriptor' `
    '-Wl,--section-start=.xdcfg=0x6400' "-Wl,-Map=$out/xd75-base.map" -lm
if ($LASTEXITCODE) { throw 'Link failed' }

& "$AvrBin/avr-size.exe" -A $elf | Select-String '^\.(text|data|bss|noinit|xdcfg)'
$code = 0
& "$AvrBin/avr-size.exe" -A $elf | ForEach-Object { if ($_ -match '^\.(text|data)\s+(\d+)') { $code += [int]$Matches[2] } }
if ($code -gt 0x6400) { throw "Code is $code bytes and runs into the config block at $(0x6400)" }
& "$AvrBin/avr-objcopy.exe" -O binary --gap-fill 0xFF -j .text -j .data -j .xdcfg $elf "$here/xd75-base.bin"
if ($LASTEXITCODE) { throw 'objcopy failed' }
"Code $code of $(0x6400) bytes. Wrote xd75-base.bin, $((Get-Item "$here/xd75-base.bin").Length) of 28672 bytes."
