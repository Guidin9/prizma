//! The JSON files in the app's config folder. They are replaced in one step, lists the user made
//! keep a backup, and a file that cannot be read is set aside instead of being overwritten.

use anyhow::Result;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

fn beside(path: &Path, ext: &str) -> PathBuf {
    path.with_extension(ext)
}

fn parse<T: DeserializeOwned>(path: &Path) -> std::result::Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// The file's content. A missing file is the default; an unreadable one is kept as `*.bad.json`
/// and its backup is used.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    if matches!(fs::metadata(path), Err(e) if e.kind() == ErrorKind::NotFound) {
        return T::default();
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match parse(path) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("{name} could not be read ({e}); trying its backup");
            let _ = fs::copy(path, beside(path, "bad.json"));
            parse(&beside(path, "json.bak")).unwrap_or_else(|e| {
                log::warn!("no usable backup of {name} ({e})");
                T::default()
            })
        }
    }
}

/// Replace the file. With `backup`, the version it replaces stays next to it as `*.json.bak`.
pub fn save<T: Serialize>(path: &Path, value: &T, backup: bool) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = beside(path, "json.tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(serde_json::to_string_pretty(value)?.as_bytes())?;
    f.sync_all()?;
    drop(f);
    // only a good version may become the backup
    if backup && parse::<serde_json::Value>(path).is_ok() {
        let _ = fs::copy(path, beside(path, "json.bak"));
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An empty folder of its own for one test.
    pub fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("prizma-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trip_and_missing() {
        let p = folder("files-a").join("deep").join("a.json");
        assert_eq!(load::<Vec<u8>>(&p), Vec::<u8>::new());
        save(&p, &vec![1u8, 2], true).unwrap();
        assert_eq!(load::<Vec<u8>>(&p), vec![1, 2]);
        assert!(!beside(&p, "bad.json").exists() && !beside(&p, "json.tmp").exists());
    }

    /// What used to lose every scene: a damaged file read as "empty" and then saved over.
    #[test]
    fn damaged_file_falls_back_and_is_kept() {
        let p = folder("files-b").join("a.json");
        save(&p, &vec![1u8], true).unwrap();
        save(&p, &vec![1u8, 2], true).unwrap(); // [1] is the backup now
        fs::write(&p, "[1, 2, ").unwrap();
        assert_eq!(load::<Vec<u8>>(&p), vec![1]);
        assert_eq!(fs::read_to_string(beside(&p, "bad.json")).unwrap(), "[1, 2, ");
        // saving now must not turn the damaged version into the backup
        save(&p, &vec![1u8, 3], true).unwrap();
        assert_eq!(load::<Vec<u8>>(&p), vec![1, 3]);
        assert_eq!(parse::<Vec<u8>>(&beside(&p, "json.bak")).unwrap(), vec![1]);
    }
}
