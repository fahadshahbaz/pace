use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static ATOMIC_WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let seq = ATOMIC_WRITE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    let res = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, path)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    res
}

fn resolve_xdg_dir(
    xdg_val: Option<&OsStr>,
    home_val: Option<&OsStr>,
    fallback_rel: &str,
) -> Option<PathBuf> {
    if let Some(val) = xdg_val
        && !val.is_empty()
    {
        let path = PathBuf::from(val);
        if path.is_absolute() {
            return Some(path);
        }
    }
    home_val
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(fallback_rel))
}

fn xdg_dir_from_env(var: &str, fallback_rel: &str) -> Option<PathBuf> {
    let xdg = env::var_os(var);
    let home = env::var_os("HOME");
    resolve_xdg_dir(xdg.as_deref(), home.as_deref(), fallback_rel)
}

#[cfg(target_os = "macos")]
const DEFAULT_CONFIG_REL: &str = "Library/Application Support";
#[cfg(not(target_os = "macos"))]
const DEFAULT_CONFIG_REL: &str = ".config";

#[cfg(target_os = "macos")]
const DEFAULT_DATA_REL: &str = "Library/Application Support";
#[cfg(not(target_os = "macos"))]
const DEFAULT_DATA_REL: &str = ".local/share";

#[cfg(target_os = "macos")]
const DEFAULT_CACHE_REL: &str = "Library/Caches";
#[cfg(not(target_os = "macos"))]
const DEFAULT_CACHE_REL: &str = ".cache";

pub fn config_dir() -> Option<PathBuf> {
    xdg_dir_from_env("XDG_CONFIG_HOME", DEFAULT_CONFIG_REL)
}

pub fn data_dir() -> Option<PathBuf> {
    xdg_dir_from_env("XDG_DATA_HOME", DEFAULT_DATA_REL)
}

pub fn cache_dir() -> Option<PathBuf> {
    xdg_dir_from_env("XDG_CACHE_HOME", DEFAULT_CACHE_REL)
}

pub fn downloads_dir() -> Option<PathBuf> {
    xdg_dir_from_env("XDG_DOWNLOAD_DIR", "Downloads")
}

pub fn pace_config_dir() -> PathBuf {
    config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pace")
}

pub fn pace_data_dir() -> PathBuf {
    data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pace")
}

pub fn pace_cache_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join("pace"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_xdg_dir_should_fall_back_to_home_when_unset() {
        let home = OsStr::new("/home/alice");
        assert_eq!(
            resolve_xdg_dir(None, Some(home), ".config"),
            Some(PathBuf::from("/home/alice/.config"))
        );
        assert_eq!(
            resolve_xdg_dir(None, Some(home), ".local/share"),
            Some(PathBuf::from("/home/alice/.local/share"))
        );
        assert_eq!(
            resolve_xdg_dir(None, Some(home), ".cache"),
            Some(PathBuf::from("/home/alice/.cache"))
        );
        assert_eq!(
            resolve_xdg_dir(None, Some(home), "Downloads"),
            Some(PathBuf::from("/home/alice/Downloads"))
        );
    }

    #[test]
    fn resolve_xdg_dir_should_return_none_when_both_unset_or_home_empty() {
        assert_eq!(resolve_xdg_dir(None, None, ".config"), None);
        assert_eq!(resolve_xdg_dir(None, Some(OsStr::new("")), ".config"), None);
    }

    #[test]
    fn resolve_xdg_dir_should_use_absolute_xdg_override() {
        let custom = OsStr::new("/custom/xdg");
        let home = OsStr::new("/home/alice");
        assert_eq!(
            resolve_xdg_dir(Some(custom), Some(home), ".config"),
            Some(PathBuf::from("/custom/xdg"))
        );
        assert_eq!(
            resolve_xdg_dir(Some(custom), None, ".cache"),
            Some(PathBuf::from("/custom/xdg"))
        );
    }

    #[test]
    fn resolve_xdg_dir_should_ignore_empty_and_relative_xdg_values() {
        let home = OsStr::new("/home/alice");
        for bad in ["", "relative/dir", "./config", "../data"] {
            assert_eq!(
                resolve_xdg_dir(Some(OsStr::new(bad)), Some(home), ".config"),
                Some(PathBuf::from("/home/alice/.config")),
                "expected fallback for invalid XDG value: {bad:?}"
            );
            assert_eq!(
                resolve_xdg_dir(Some(OsStr::new(bad)), None, ".config"),
                None,
                "expected None when HOME unset and XDG invalid: {bad:?}"
            );
        }
    }
}
