//! Where the widget keeps its files: next to the exe, so that deleting the exe's folder
//! deletes everything. Falls back to %LOCALAPPDATA%\SimpleMusicWidget if that folder is
//! not writable (e.g. Program Files).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Folder of the settings and statistics (computed once).
pub fn data_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
        match exe_dir {
            Some(dir) if is_writable(&dir) => dir,
            _ => dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("SimpleMusicWidget"),
        }
    })
}

fn is_writable(dir: &Path) -> bool {
    let settings = dir.join(crate::config::FILE_NAME);
    if settings.exists() {
        return std::fs::OpenOptions::new().append(true).open(&settings).is_ok();
    }
    let probe = dir.join(".simple-music-widget-test");
    let writable = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    writable
}

/// Replaces a file in one step, so that a power cut never leaves a half-written one.
/// Errors are ignored: the widget must keep working even if it cannot save anything.
pub fn save(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temporary = path.with_extension("tmp");
    let write = || {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        // Otherwise the new name may reach the disk before the content.
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    };
    if write().is_err() {
        let _ = std::fs::remove_file(&temporary);
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_creates_the_folder_and_replaces_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new folder").join("file.json");
        save(&path, "first");
        save(&path, "second");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "no temporary file left");
    }
}
