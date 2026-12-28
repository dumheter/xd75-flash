//! The layout files next to the program.

use crate::layout::Layout;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct Entry {
    pub path: PathBuf,
    pub layout: Layout,
    /// What the file holds, to tell whether the layout or the file changed.
    saved: String,
    pub error: Option<String>,
}

impl Entry {
    pub fn is_dirty(&self) -> bool {
        self.layout.to_toml() != self.saved
    }

    /// Writes the layout, if it changed.
    pub fn save(&mut self) {
        let text = self.layout.to_toml();
        if text != self.saved {
            match write(&self.path, &text) {
                Ok(()) => {
                    self.saved = text;
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("Could not save {}: {e}", self.path.display())),
            }
        }
    }
}

/// Replaces the file in one go, so that a crash cannot leave half of it.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let temporary = path.with_extension("toml.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

pub struct Library {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    /// Layout files that could not be read, with the reason.
    pub broken: Vec<(PathBuf, String)>,
}

impl Library {
    /// The folder that the program is in.
    pub fn default_dir() -> PathBuf {
        std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)).unwrap_or_else(|| ".".into())
    }

    /// Reads the layouts in a folder. Returns the most recently changed one too.
    pub fn open(dir: &Path) -> (Self, Option<usize>) {
        let mut library = Self { dir: dir.to_owned(), entries: Vec::new(), broken: Vec::new() };
        let mut newest: Option<(SystemTime, PathBuf)> = None;
        for path in library.files() {
            match load(&path) {
                Ok(Some(entry)) => {
                    let time = path.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                    if newest.as_ref().is_none_or(|(t, _)| time > *t) {
                        newest = Some((time, path));
                    }
                    library.entries.push(entry);
                }
                Ok(None) => {}
                Err(e) => library.broken.push((path, e)),
            }
        }
        library.sort();
        let newest = newest.and_then(|(_, path)| library.entries.iter().position(|e| e.path == path));
        (library, newest)
    }

    fn files(&self) -> Vec<PathBuf> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        dir.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml"))).collect()
    }

    fn sort(&mut self) {
        self.entries.sort_by_key(|e| e.layout.name.to_lowercase());
    }

    /// Picks up files that were changed, added or removed by something else.
    pub fn refresh(&mut self) {
        self.broken.clear();
        let files = self.files();
        self.entries.retain(|e| files.contains(&e.path) || e.is_dirty() || e.error.is_some());
        for path in files {
            let known = self.entries.iter_mut().find(|e| e.path == path);
            match (load(&path), known) {
                (Ok(Some(new)), Some(entry)) => {
                    if new.saved != entry.saved && !entry.is_dirty() {
                        *entry = new;
                    }
                }
                (Ok(Some(new)), None) => self.entries.push(new),
                (Err(e), _) => self.broken.push((path, e)),
                (Ok(None), _) => {}
            }
        }
        self.sort();
    }

    /// Adds a layout and writes its file. Returns its index.
    pub fn add(&mut self, mut layout: Layout) -> usize {
        layout.name = layout.name.trim().to_owned();
        let path = self.free_path(&layout.name, None);
        let mut entry = Entry { path: path.clone(), layout, saved: String::new(), error: None };
        entry.save();
        self.entries.push(entry);
        self.sort();
        self.entries.iter().position(|e| e.path == path).unwrap_or(0)
    }

    /// Changes the name of a layout and of its file. Returns its new index.
    pub fn rename(&mut self, index: usize, name: &str) -> Result<usize, String> {
        let name = name.trim();
        self.check_name(name, Some(index))?;
        let path = self.free_path(name, Some(index));
        let entry = &mut self.entries[index];
        entry.save();
        if path != entry.path {
            std::fs::rename(&entry.path, &path).map_err(|e| format!("Could not rename the file: {e}"))?;
            entry.path = path.clone();
        }
        entry.layout.name = name.to_owned();
        entry.save();
        self.sort();
        Ok(self.entries.iter().position(|e| e.path == path).unwrap_or(0))
    }

    pub fn delete(&mut self, index: usize) -> Result<(), String> {
        match std::fs::remove_file(&self.entries[index].path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not delete the file: {e}")),
            _ => {
                self.entries.remove(index);
                Ok(())
            }
        }
    }

    /// Whether a new layout, or the one at `renaming`, can have this name.
    pub fn check_name(&self, name: &str, renaming: Option<usize>) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Enter a name".into());
        }
        let lower = name.to_lowercase();
        if self.entries.iter().enumerate().any(|(i, e)| Some(i) != renaming && e.layout.name.to_lowercase() == lower) {
            return Err("There is already a layout with this name".into());
        }
        Ok(())
    }

    fn free_path(&self, name: &str, renaming: Option<usize>) -> PathBuf {
        let stem = file_stem(name);
        let current = renaming.map(|i| &self.entries[i].path);
        (1..)
            .map(|n| self.dir.join(if n == 1 { format!("{stem}.toml") } else { format!("{stem} {n}.toml") }))
            .find(|p| !p.exists() || current.is_some_and(|c| c.as_os_str().eq_ignore_ascii_case(p)))
            .unwrap_or_default()
    }
}

/// Reads a layout. `None` means that the file is some other TOML file.
fn load(path: &Path) -> Result<Option<Entry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !text.lines().any(|l| l.trim_start().starts_with("keyboard")) {
        return Ok(None);
    }
    let layout = Layout::from_toml(&text)?;
    // Compare with what we would write, so that opening a file that was edited
    // by hand does not rewrite it.
    let saved = layout.to_toml();
    Ok(Some(Entry { path: path.to_owned(), layout, saved, error: None }))
}

/// Turns a layout name into a file name that Windows accepts.
pub fn file_stem(name: &str) -> String {
    let clean: String = name.trim().chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).take(100).collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let device = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    let numbered = |prefix| device.strip_prefix(prefix).is_some_and(|n: &str| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if clean.is_empty() || ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str()) || numbered("COM") || numbered("LPT") {
        format!("_{clean}")
    } else {
        clean.to_owned()
    }
}
