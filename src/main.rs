#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> eframe::Result {
    use eframe::egui::{IconData, ViewportBuilder};
    use xd75_flash::{app::App, layout::parse_hex_u16, storage::Library, usb};

    // The app starts itself like this, as administrator, to install the driver.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [what, vendor, product] = &arguments[..]
        && what == usb::INSTALL_ARGUMENT
        && let (Some(vendor), Some(product)) = (parse_hex_u16(vendor), parse_hex_u16(product))
    {
        std::process::exit(usb::install_driver_elevated(vendor, product) as i32);
    }

    let (icon, size) = icon();
    let viewport = ViewportBuilder::default()
        .with_title("XD75 layout editor and flasher")
        .with_inner_size([1360.0, 900.0])
        .with_min_inner_size([1120.0, 700.0])
        .with_icon(IconData { rgba: icon, width: size, height: size });
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("xd75-flash", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, &Library::default_dir(), || Box::new(usb::Usb))))))
}

/// An orange keycap on a bamboo case.
#[cfg(windows)]
fn icon() -> (Vec<u8>, u32) {
    const SIZE: u32 = 64;
    let inside = |x: u32, y: u32, from: u32, to: u32| {
        // A square with cut corners.
        let far = |v: u32| if v < from + 5 { from + 5 - v } else { (v + 6).saturating_sub(to) };
        (from..to).contains(&x) && (from..to).contains(&y) && far(x) + far(y) <= 6
    };
    let rgba = (0..SIZE * SIZE)
        .flat_map(|i| {
            let (x, y) = (i % SIZE, i / SIZE);
            if inside(x, y + 3, 16, 48) {
                [0xF0, 0xA2, 0x44, 0xFF]
            } else if inside(x, y, 10, 54) {
                [0x9A, 0x62, 0x26, 0xFF]
            } else if inside(x, y, 2, 62) {
                [0xE6, 0xBE, 0x84, 0xFF]
            } else {
                [0; 4]
            }
        })
        .collect();
    (rgba, SIZE)
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This app is for Windows. On Linux, QMK can flash the keyboard with dfu-programmer.");
}
