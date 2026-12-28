use std::path::PathBuf;
use xd75_flash::firmware::{APP_SIZE, build, check_image, from_hex, to_hex};
use xd75_flash::layout::Layout;
use xd75_flash::storage::Library;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("xd75-flash-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn hex_files() {
    let image = build(&Layout::dumheter("test"), 5).unwrap();
    let hex = to_hex(&image);
    assert!(hex.lines().all(|l| l.starts_with(':')) && hex.trim_end().ends_with(":00000001FF"));
    let mut back = from_hex(&hex).unwrap();
    back.truncate(image.len());
    assert!(back == image);

    assert!(from_hex(&hex.replacen("0C94", "0C95", 1)).unwrap_err().to_lowercase().contains("checksum"));
    assert!(from_hex("hello").is_err());
    assert!(from_hex("").is_err());
    assert!(from_hex(":1").is_err());
    assert!(from_hex(":åä00000001FF").is_err());
    // A file with a bootloader in it is for another tool.
    let full = to_hex(&vec![0x55; APP_SIZE + 16]);
    assert!(check_image(&from_hex(&full).unwrap()).unwrap_err().contains("bootloader"));
}

#[test]
fn library() {
    let dir = TempDir::new("library");
    let (mut library, start) = Library::open(&dir.0);
    assert_eq!((library.entries.len(), start), (0, None));

    let first = library.add(Layout::dumheter("My: layout?"));
    assert!(!library.entries[first].is_dirty());
    assert_eq!(dir.names().len(), 1);
    assert!(dir.names()[0].ends_with(".toml"), "{:?}", dir.names());
    assert!(library.check_name("my: LAYOUT? ", None).is_err(), "the name is taken");
    assert!(library.check_name("  ", None).is_err());
    let second = library.add(Layout::new("CON", "xd75"));
    let second = library.entries.iter().position(|e| e.layout.name == "CON").filter(|i| *i == second).unwrap();

    library.entries[second].layout.layers[0].keys[0] = 0x04;
    assert!(library.entries[second].is_dirty());
    library.entries[second].save();
    assert!(!library.entries[second].is_dirty() && library.entries[second].error.is_none());

    library.rename(second, "Åäö").unwrap();
    assert!(dir.names().iter().any(|n| n == "Åäö.toml"), "{:?}", dir.names());
    assert_eq!(dir.names().len(), 2);

    // Someone edits a file, and adds a broken one.
    let file = dir.0.join("Åäö.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("KC_A ", "KC_Z ")).unwrap();
    std::fs::write(dir.0.join("broken.toml"), "keyboard = 3").unwrap();
    std::fs::write(dir.0.join("notes.txt"), "not mine").unwrap();
    library.refresh();
    assert_eq!(library.entries.len(), 2);
    assert_eq!(library.broken.len(), 1);
    let changed = library.entries.iter().find(|e| e.layout.name == "Åäö").unwrap();
    assert_eq!(changed.layout.layers[0].keys[0], 0x1D);

    let (again, start) = Library::open(&dir.0);
    assert_eq!(again.entries.len(), 2);
    assert_eq!(again.entries[start.unwrap()].layout.name, "Åäö", "the last one that changed");

    let index = library.entries.iter().position(|e| e.layout.name == "Åäö").unwrap();
    library.delete(index).unwrap();
    assert!(!file.exists());
    assert_eq!(dir.names().len(), 3);
}

#[cfg(windows)]
#[test]
fn windows_has_the_driver_for_flash_mode() {
    assert_eq!(xd75_flash::usb::driver_is_available(), Ok(true));
}
