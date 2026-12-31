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

#[cfg(any(not(target_os = "windows"), test))]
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

#[cfg(any(target_os = "windows", test))]
fn resolve_windows_dir(
    xdg_val: Option<&OsStr>,
    win_val: Option<&OsStr>,
    userprofile_val: Option<&OsStr>,
    fallback_rel: &str,
) -> Option<PathBuf> {
    for candidate in [xdg_val, win_val].into_iter().flatten() {
        if !candidate.is_empty() {
            let path = PathBuf::from(candidate);
            if path.is_absolute() {
                return Some(path);
            }
        }
    }
    userprofile_val
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(fallback_rel))
}

#[cfg(not(target_os = "windows"))]
fn xdg_dir_from_env(var: &str, fallback_rel: &str) -> Option<PathBuf> {
    let xdg = env::var_os(var);
    let home = env::var_os("HOME");
    resolve_xdg_dir(xdg.as_deref(), home.as_deref(), fallback_rel)
}

#[cfg(target_os = "windows")]
fn windows_dir_from_env(
    xdg_var: &str,
    win_var: Option<&str>,
    fallback_rel: &str,
) -> Option<PathBuf> {
    let xdg = env::var_os(xdg_var);
    let win = win_var.and_then(env::var_os);
    let profile = env::var_os("USERPROFILE");
    resolve_windows_dir(
        xdg.as_deref(),
        win.as_deref(),
        profile.as_deref(),
        fallback_rel,
    )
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
    #[cfg(target_os = "windows")]
    return windows_dir_from_env("XDG_CONFIG_HOME", Some("APPDATA"), DEFAULT_CONFIG_REL);
    #[cfg(not(target_os = "windows"))]
    xdg_dir_from_env("XDG_CONFIG_HOME", DEFAULT_CONFIG_REL)
}

pub fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return windows_dir_from_env("XDG_DATA_HOME", Some("LOCALAPPDATA"), DEFAULT_DATA_REL);
    #[cfg(not(target_os = "windows"))]
    xdg_dir_from_env("XDG_DATA_HOME", DEFAULT_DATA_REL)
}

pub fn cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return windows_dir_from_env("XDG_CACHE_HOME", Some("LOCALAPPDATA"), DEFAULT_CACHE_REL);
    #[cfg(not(target_os = "windows"))]
    xdg_dir_from_env("XDG_CACHE_HOME", DEFAULT_CACHE_REL)
}

pub fn downloads_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return windows_dir_from_env("XDG_DOWNLOAD_DIR", None, "Downloads");
    #[cfg(not(target_os = "windows"))]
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
        let custom_str = if cfg!(windows) {
            r"C:\custom\xdg"
        } else {
            "/custom/xdg"
        };
        let custom = OsStr::new(custom_str);
        let home = OsStr::new("/home/alice");
        assert_eq!(
            resolve_xdg_dir(Some(custom), Some(home), ".config"),
            Some(PathBuf::from(custom_str))
        );
        assert_eq!(
            resolve_xdg_dir(Some(custom), None, ".cache"),
            Some(PathBuf::from(custom_str))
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

    #[test]
    fn resolve_windows_dir_should_prefer_xdg_then_win_then_profile() {
        let profile = OsStr::new("/Users/alice");
        let win_str = if cfg!(windows) {
            r"C:\AppData\Roaming"
        } else {
            "/AppData/Roaming"
        };
        let xdg_str = if cfg!(windows) {
            r"C:\custom\xdg"
        } else {
            "/custom/xdg"
        };
        let win = OsStr::new(win_str);
        let xdg = OsStr::new(xdg_str);
        assert_eq!(
            resolve_windows_dir(Some(xdg), Some(win), Some(profile), ".config"),
            Some(PathBuf::from(xdg_str))
        );
        assert_eq!(
            resolve_windows_dir(Some(OsStr::new("rel")), Some(win), Some(profile), ".config"),
            Some(PathBuf::from(win_str))
        );
        assert_eq!(
            resolve_windows_dir(None, None, Some(profile), ".config"),
            Some(PathBuf::from(profile).join(".config"))
        );
        assert_eq!(resolve_windows_dir(None, None, None, ".config"), None);
    }
}
