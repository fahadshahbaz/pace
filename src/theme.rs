use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::OnceLock;
use std::time::SystemTime;

use rune::Color;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub bg: Color,
    pub surface: Color,
    pub sub_surface: Color,
    pub border: Color,
    pub card_bg: Color,
    pub card_hover_bg: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_subtle: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub subtle_fg: Color,
    pub swatch_fg: Color,
    pub error: Color,
    pub overflow: Color,
}

impl Theme {
    pub fn is_dark(&self) -> bool {
        color_luminance(self.bg) < 0.25
    }

    /// Subtle translucent foreground tint for hairlines and row hovers across dark and light themes.
    pub fn ink_overlay(&self, alpha: f32) -> Color {
        if self.is_dark() {
            Color::WHITE.alpha(alpha)
        } else {
            Color::BLACK.alpha(alpha)
        }
    }
}

pub fn lin_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub fn srgb_to_lin(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Steps a color in sRGB lightness while preserving its hue/saturation (unlike linear `Color::mix`).
pub fn shift_srgb(c: Color, delta: f32) -> Color {
    Color {
        r: srgb_to_lin(lin_to_srgb(c.r) + delta),
        g: srgb_to_lin(lin_to_srgb(c.g) + delta),
        b: srgb_to_lin(lin_to_srgb(c.b) + delta),
        a: c.a,
    }
}

pub fn color_luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

fn relative_luminance(hex: u32) -> f32 {
    let r = srgb_to_lin(((hex >> 16) & 0xFF) as f32 / 255.0);
    let g = srgb_to_lin(((hex >> 8) & 0xFF) as f32 / 255.0);
    let b = srgb_to_lin((hex & 0xFF) as f32 / 255.0);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast_ratio(l1: f32, l2: f32) -> f32 {
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn accent_ink(accent: u32, bg: u32) -> Color {
    let la = relative_luminance(accent);
    let lb = relative_luminance(bg);
    if contrast_ratio(la, lb) >= 4.5 {
        return rgb(bg);
    }
    let dark = 0x16181a;
    let light = 0xf8f8f2;
    if contrast_ratio(la, relative_luminance(dark)) >= contrast_ratio(la, relative_luminance(light))
    {
        rgb(dark)
    } else {
        rgb(light)
    }
}

fn rgb(hex: u32) -> Color {
    Color::srgb_u8(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn rgba(hex: u32, a: f32) -> Color {
    Color::srgba_u8(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn mix_srgb(a: u32, b: u32, weight_b: f32) -> Color {
    let wa = 1.0 - weight_b;
    let ch = |shift: u32| -> u8 {
        let ca = ((a >> shift) & 0xFF) as f32;
        let cb = ((b >> shift) & 0xFF) as f32;
        (ca * wa + cb * weight_b).round().clamp(0.0, 255.0) as u8
    };
    Color::srgb_u8(ch(16), ch(8), ch(0))
}

fn swatch_ink(text: u32, bg: u32) -> Color {
    let lt = relative_luminance(text);
    let lb = relative_luminance(bg);
    if contrast_ratio(lt, lb) >= 4.0 {
        return rgb(text);
    }
    let dark = 0x16181a;
    let light = 0xf8f8f2;
    if contrast_ratio(lb, relative_luminance(dark)) >= contrast_ratio(lb, relative_luminance(light))
    {
        rgb(dark)
    } else {
        rgb(light)
    }
}

#[allow(clippy::too_many_arguments)]
fn make_theme(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    bg: u32,
    surface: u32,
    sub_surface: u32,
    border_hex: u32,
    border_alpha: f32,
    text: u32,
    text_muted: u32,
    text_subtle: u32,
    accent: u32,
    error: u32,
    overflow: u32,
) -> Theme {
    Theme {
        id,
        name,
        description,
        bg: rgb(bg),
        surface: rgb(surface),
        sub_surface: rgb(sub_surface),
        border: rgba(border_hex, border_alpha),
        card_bg: mix_srgb(bg, surface, 0.28),
        card_hover_bg: mix_srgb(bg, surface, 0.55),
        text: rgb(text),
        text_muted: rgb(text_muted),
        text_subtle: rgb(text_subtle),
        accent: rgb(accent),
        accent_fg: accent_ink(accent, bg),
        subtle_fg: accent_ink(text_subtle, bg),
        swatch_fg: swatch_ink(text, bg),
        error: rgb(error),
        overflow: rgb(overflow),
    }
}

pub fn themes() -> &'static [Theme; 19] {
    static CACHE: OnceLock<[Theme; 19]> = OnceLock::new();
    CACHE.get_or_init(|| {
        [
            make_theme(
                "monochrome",
                "Monochrome",
                "Soft matte charcoal and brushed silver grayscale",
                0x1b1b1b,
                0x242424,
                0x303030,
                0xd4d4d4,
                0.10,
                0xdcdcdc,
                0x6e6e6e,
                0x8c8c8c,
                0xc8c8c8,
                0xc27070,
                0xb56868,
            ),
            make_theme(
                "serika-dark",
                "Serika Dark",
                "Classic Monkeytype yellow gold on charcoal",
                0x1e1e1e,
                0x2c2e31,
                0x3b3e42,
                0xffffff,
                0.08,
                0xe6e6e6,
                0x646669,
                0x7f849c,
                0xe2b714,
                0xe06c75,
                0xca4754,
            ),
            make_theme(
                "tokyo-night",
                "Tokyo Night",
                "Dark indigo theme celebrating downtown Tokyo",
                0x1a1b26,
                0x24283b,
                0x2f3549,
                0x7aa2f7,
                0.18,
                0xc0caf5,
                0x565f89,
                0x7aa2f7,
                0x7aa2f7,
                0xf7768e,
                0xdb4b4b,
            ),
            make_theme(
                "catppuccin-mocha",
                "Catppuccin Mocha",
                "Soothing pastel dark theme with lavender mauve accent",
                0x1e1e2e,
                0x313244,
                0x45475a,
                0xcdd6f4,
                0.12,
                0xcdd6f4,
                0x6c7086,
                0xa6adc8,
                0xcba6f7,
                0xf38ba8,
                0xeba0ac,
            ),
            make_theme(
                "one-dark-pro",
                "One Dark Pro",
                "Atom-inspired iconic developer theme with deep dark and blue tint",
                0x21252b,
                0x232a36,
                0x2c3545,
                0x61afef,
                0.18,
                0xabb2bf,
                0x5c6370,
                0x7f849c,
                0x61afef,
                0xe06c75,
                0xbe5046,
            ),
            make_theme(
                "dracula",
                "Dracula",
                "Famous dark theme with electric purple and vibrant pink",
                0x282a36,
                0x343746,
                0x44475a,
                0xbd93f9,
                0.18,
                0xf8f8f2,
                0x6272a4,
                0x8be9fd,
                0xbd93f9,
                0xff5555,
                0xff5555,
            ),
            make_theme(
                "nord",
                "Nord",
                "Arctic, north-bluish clean and elegant color palette",
                0x2e3440,
                0x3b4252,
                0x434c5e,
                0x88c0d0,
                0.18,
                0xeceff4,
                0x6c7a96,
                0x8ca9c7,
                0x88c0d0,
                0xe5828b,
                0xd08770,
            ),
            make_theme(
                "gruvbox-dark",
                "Gruvbox Dark",
                "Retro groove warm colors with sunny gold accent",
                0x282828,
                0x3c3836,
                0x504945,
                0xfabd2f,
                0.18,
                0xebdbb2,
                0x928374,
                0xa89984,
                0xfabd2f,
                0xfb604b,
                0xe05246,
            ),
            make_theme(
                "everforest",
                "Everforest",
                "Warm green-tinted forest palette designed for calm readability",
                0x2d353b,
                0x343f44,
                0x3d484d,
                0xa7c080,
                0.18,
                0xd3c6aa,
                0x7a8478,
                0x9da9a0,
                0xa7c080,
                0xe67e80,
                0xe69875,
            ),
            make_theme(
                "rose-pine",
                "Rosé Pine",
                "All natural pine, faux fur and cozy dark warmth",
                0x191724,
                0x1f1d2e,
                0x26233a,
                0xebbcba,
                0.18,
                0xe0def4,
                0x6e6a86,
                0x908caa,
                0xebbcba,
                0xeb6f92,
                0xb4637a,
            ),
            make_theme(
                "github",
                "GitHub Dark",
                "GitHub's classic dark theme with vibrant emerald green",
                0x212830,
                0x2d333b,
                0x373e47,
                0x41ce5c,
                0.18,
                0xccdae6,
                0x788386,
                0x8b949e,
                0x41ce5c,
                0xe86b66,
                0xd95f5a,
            ),
            make_theme(
                "iceberg-dark",
                "Iceberg Dark",
                "Crisp cold slate with frosty icy blue accent",
                0x161821,
                0x1e2132,
                0x272c42,
                0x84a0c6,
                0.18,
                0xc6c8d1,
                0x595e76,
                0x6b7089,
                0x84a0c6,
                0xe27878,
                0xe2a478,
            ),
            make_theme(
                "lime",
                "Lime",
                "Punchy fresh lime green on sleek industrial slate",
                0x242a2e,
                0x2f373c,
                0x3b444a,
                0x93c247,
                0.22,
                0xe6edf3,
                0x7c8a94,
                0x9aa8b2,
                0x93c247,
                0xf2705a,
                0xd9534f,
            ),
            make_theme(
                "superuser",
                "Superuser",
                "Cyberpunk hacker dark with glowing neon mint accent",
                0x262a33,
                0x1f232c,
                0x2d323d,
                0x43ffaf,
                0.18,
                0xe5f7ef,
                0x5a7080,
                0x738b9e,
                0x43ffaf,
                0xff5f5f,
                0xe85858,
            ),
            make_theme(
                "terminal",
                "Terminal",
                "Vintage UNIX console with classic phosphor green",
                0x191a1b,
                0x222425,
                0x2c2e30,
                0x79a617,
                0.18,
                0xe7eae0,
                0x5c5f63,
                0x808489,
                0x79a617,
                0xe05a5a,
                0xc44b4b,
            ),
            make_theme(
                "lumon",
                "Lumon",
                "Sterile Severance-inspired MDR navy with fluorescent cyan",
                0x1b2d40,
                0x22384f,
                0x2b445e,
                0x6fb8e3,
                0.20,
                0xd6e2ee,
                0x63829e,
                0x86a9c6,
                0x6fb8e3,
                0xf07c86,
                0xe06370,
            ),
            make_theme(
                "paper",
                "Paper",
                "Soft matte light paper with crisp charcoal ink",
                0xf4f2ed,
                0xe9e6df,
                0xdcd8cf,
                0x1e1e1e,
                0.12,
                0x1f1f1d,
                0x85827b,
                0x5f5c55,
                0x2c2b28,
                0xb43c3c,
                0xc7524a,
            ),
            make_theme(
                "serika-light",
                "Serika Light",
                "Classic Monkeytype amber gold on soft warm gray",
                0xe1e1e3,
                0xd4d4d7,
                0xc6c6ca,
                0x323437,
                0.14,
                0x2b2d30,
                0x76787d,
                0x52555a,
                0x7d5800,
                0xa83232,
                0xba4b3f,
            ),
            make_theme(
                "catppuccin-latte",
                "Catppuccin Latte",
                "Soothing pastel light theme with royal blue accent",
                0xeff1f5,
                0xe0e4ec,
                0xd2d6e0,
                0x4c4f69,
                0.14,
                0x3c3f56,
                0x7c7f93,
                0x5c5f77,
                0x1857d8,
                0xc20f35,
                0xd20f39,
            ),
        ]
    })
}

pub fn find_theme(id: &str) -> &'static Theme {
    let list = themes();
    list.iter().find(|t| t.id == id).unwrap_or(&list[0])
}

pub fn next_theme_id(current_id: &str) -> &'static str {
    let list = themes();
    let idx = list.iter().position(|t| t.id == current_id).unwrap_or(0);
    list[(idx + 1) % list.len()].id
}

pub const CUSTOM_THEME_ID: &str = "custom";
pub const CUSTOM_THEME_NAME: &str = "Custom";
pub const CUSTOM_THEME_DESC: &str = "Color overrides from colors.ini";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: Option<SystemTime>,
    pub len: u64,
    #[cfg(unix)]
    pub ino: u64,
}

pub fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    #[cfg(unix)]
    let ino = {
        use std::os::unix::fs::MetadataExt;
        meta.ino()
    };
    Some(FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
        #[cfg(unix)]
        ino,
    })
}

/// Watches `colors.ini`'s parent directory via `inotify` on Linux so theme overrides
/// reload immediately with zero idle polling wakeups. Sets `watching` to `true` while
/// active and clears it to `false` if unsupported, if the directory does not exist yet,
/// or if re-arming fails after parent directory replacement (caller falls back to polling).
#[cfg(target_os = "linux")]
pub fn spawn_colors_watcher(
    path: std::path::PathBuf,
    dirty: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watching: std::sync::Arc<std::sync::atomic::AtomicBool>,
    waker: rune::Waker,
) -> bool {
    const REARM_RETRY_DELAYS: &[std::time::Duration] = &[
        std::time::Duration::from_millis(0),
        std::time::Duration::from_millis(10),
        std::time::Duration::from_millis(25),
        std::time::Duration::from_millis(50),
        std::time::Duration::from_millis(100),
        std::time::Duration::from_millis(150),
        std::time::Duration::from_millis(250),
        std::time::Duration::from_millis(500),
    ];
    spawn_colors_watcher_with_delays(
        path,
        dirty,
        watching,
        move || waker(),
        REARM_RETRY_DELAYS,
        #[cfg(test)]
        None,
    )
}

#[cfg(target_os = "linux")]
fn rearm_colors_watch(
    fd: libc::c_int,
    c_parent: &std::ffi::CString,
    old_wd: libc::c_int,
    remove_old: bool,
    mask: u32,
    retry_delays: &[std::time::Duration],
) -> Option<libc::c_int> {
    if remove_old {
        // SAFETY: `fd` is a live inotify descriptor and `old_wd` was returned by `inotify_add_watch`.
        unsafe {
            libc::inotify_rm_watch(fd, old_wd);
        }
    }
    for &delay in retry_delays {
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        // SAFETY: `fd` is a live inotify descriptor and `c_parent` is NUL-terminated.
        let new_wd = unsafe { libc::inotify_add_watch(fd, c_parent.as_ptr(), mask) };
        if new_wd >= 0 {
            return Some(new_wd);
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ENOENT) | Some(libc::EAGAIN) => continue,
            _ => return None,
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn spawn_colors_watcher_with_delays(
    path: std::path::PathBuf,
    dirty: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watching: std::sync::Arc<std::sync::atomic::AtomicBool>,
    waker: impl Fn() + Send + 'static,
    retry_delays: &'static [std::time::Duration],
    #[cfg(test)] rearm_count: Option<std::sync::Arc<std::sync::atomic::AtomicUsize>>,
) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::sync::atomic::Ordering;

    struct FdGuard(libc::c_int);
    impl Drop for FdGuard {
        fn drop(&mut self) {
            if self.0 >= 0 {
                // SAFETY: `self.0` is an owned file descriptor created by `inotify_init1`.
                unsafe {
                    libc::close(self.0);
                }
            }
        }
    }

    let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        watching.store(false, Ordering::Release);
        return false;
    };
    let Some(target_name) = path.file_name().map(|n| n.as_bytes().to_vec()) else {
        watching.store(false, Ordering::Release);
        return false;
    };
    let Ok(c_parent) = CString::new(parent.as_os_str().as_bytes()) else {
        watching.store(false, Ordering::Release);
        return false;
    };

    // SAFETY: `IN_CLOEXEC` is a valid flag with no pointer arguments.
    let raw_fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if raw_fd < 0 {
        watching.store(false, Ordering::Release);
        return false;
    }
    let fd = FdGuard(raw_fd);
    let mask = libc::IN_CLOSE_WRITE
        | libc::IN_MOVED_TO
        | libc::IN_CREATE
        | libc::IN_DELETE
        | libc::IN_MOVED_FROM
        | libc::IN_MODIFY
        | libc::IN_ATTRIB
        | libc::IN_DELETE_SELF
        | libc::IN_MOVE_SELF;
    // SAFETY: `fd.0` is a live inotify descriptor and `c_parent` is NUL-terminated.
    let initial_wd = unsafe { libc::inotify_add_watch(fd.0, c_parent.as_ptr(), mask) };
    if initial_wd < 0 {
        watching.store(false, Ordering::Release);
        return false;
    }

    watching.store(true, Ordering::Release);
    let watching_thread = std::sync::Arc::clone(&watching);
    let spawned = std::thread::Builder::new()
        .name("pace-colors-watch".to_owned())
        .spawn(move || {
            // Move the entire `FdGuard` into the thread; capturing only `fd.0` lets Rust
            // copy the `c_int` and drop `fd` when the spawning function returns.
            let fd = fd;
            let mut wd = initial_wd;
            let mut buf = [0u8; 4096];
            let header_size = std::mem::size_of::<libc::inotify_event>();
            loop {
                // SAFETY: `fd.0` is valid and `buf` is writable storage of `buf.len()` bytes.
                let n =
                    unsafe { libc::read(fd.0, buf.as_mut_ptr().cast::<libc::c_void>(), buf.len()) };
                if n < 0 {
                    let err = std::io::Error::last_os_error();
                    if err.kind() == std::io::ErrorKind::Interrupted {
                        continue;
                    }
                    break;
                }
                if n == 0 {
                    break;
                }
                let total = n as usize;
                let mut offset = 0usize;
                let mut hit = false;
                let mut needs_rearm = false;
                let mut remove_old = false;
                while offset + header_size <= total {
                    // SAFETY: `offset + header_size <= total`, unaligned read avoids alignment assumptions.
                    let ev = unsafe {
                        std::ptr::read_unaligned(
                            buf.as_ptr().add(offset).cast::<libc::inotify_event>(),
                        )
                    };
                    let name_len = ev.len as usize;
                    let next = match offset
                        .checked_add(header_size)
                        .and_then(|v| v.checked_add(name_len))
                    {
                        Some(v) if v <= total => v,
                        _ => break,
                    };
                    if (ev.mask & libc::IN_Q_OVERFLOW) != 0 {
                        hit = true;
                        offset = next;
                        continue;
                    }
                    if ev.wd != wd {
                        offset = next;
                        continue;
                    }
                    if (ev.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED))
                        != 0
                    {
                        needs_rearm = true;
                        if (ev.mask & libc::IN_MOVE_SELF) != 0 {
                            remove_old = true;
                        }
                        hit = true;
                    } else if name_len == 0 {
                        hit = true;
                    } else {
                        let name_bytes =
                            &buf[offset + header_size..offset + header_size + name_len];
                        let trimmed = name_bytes.split(|&b| b == 0).next().unwrap_or(&[]);
                        if trimmed == target_name.as_slice() {
                            hit = true;
                        }
                    }
                    offset = next;
                }
                if hit {
                    dirty.store(true, Ordering::Release);
                    waker();
                }
                if needs_rearm {
                    match rearm_colors_watch(fd.0, &c_parent, wd, remove_old, mask, retry_delays) {
                        Some(new_wd) => {
                            wd = new_wd;
                            // Re-check in case `colors.ini` changed during the recreation gap.
                            dirty.store(true, Ordering::Release);
                            waker();
                            #[cfg(test)]
                            if let Some(count) = &rearm_count {
                                count.fetch_add(1, Ordering::Release);
                            }
                        }
                        None => break,
                    }
                }
            }
            watching_thread.store(false, Ordering::Release);
            dirty.store(true, Ordering::Release);
            waker();
        });
    if spawned.is_err() {
        watching.store(false, Ordering::Release);
        return false;
    }
    true
}

#[cfg(not(target_os = "linux"))]
pub fn spawn_colors_watcher(
    _path: std::path::PathBuf,
    _dirty: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watching: std::sync::Arc<std::sync::atomic::AtomicBool>,
    _waker: rune::Waker,
) -> bool {
    watching.store(false, std::sync::atomic::Ordering::Release);
    false
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorOverrides {
    pub bg: Option<u32>,
    pub surface: Option<u32>,
    pub sub_surface: Option<u32>,
    pub border: Option<(u32, Option<f32>)>,
    pub border_alpha: Option<f32>,
    pub text: Option<u32>,
    pub text_muted: Option<u32>,
    pub text_subtle: Option<u32>,
    pub accent: Option<u32>,
    pub error: Option<u32>,
    pub overflow: Option<u32>,
}

fn color_to_rgb_u32(c: Color) -> u32 {
    let r = (lin_to_srgb(c.r).clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (lin_to_srgb(c.g).clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (lin_to_srgb(c.b).clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

/// Parses `#RGB`, `#RRGGBB`, or `#RRGGBBAA` (with or without leading `#`).
pub fn parse_hex_color(raw: &str) -> Option<(u32, Option<f32>)> {
    let s = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .strip_prefix('#')
        .unwrap_or_else(|| raw.trim().trim_matches(|c| c == '"' || c == '\''));
    if !s.is_ascii() || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match s.len() {
        3 => {
            let mut it = s.chars();
            let r = it.next()?.to_digit(16)? * 17;
            let g = it.next()?.to_digit(16)? * 17;
            let b = it.next()?.to_digit(16)? * 17;
            Some(((r << 16) | (g << 8) | b, None))
        }
        6 => {
            let val = u32::from_str_radix(s, 16).ok()?;
            Some((val, None))
        }
        8 => {
            let val = u32::from_str_radix(&s[..6], 16).ok()?;
            let alpha = u8::from_str_radix(&s[6..8], 16).ok()? as f32 / 255.0;
            Some((val, Some(alpha)))
        }
        _ => None,
    }
}

impl ColorOverrides {
    pub fn load(path: &Path) -> Self {
        match crate::config::read_text_bounded(path, crate::config::MAX_TEXT_FILE_BYTES) {
            Ok(content) => Self::parse(&content),
            Err(err) if err.kind() == ErrorKind::NotFound => Self::default(),
            Err(err) => {
                eprintln!("pace: failed to read {}: {err}", path.display());
                Self::default()
            }
        }
    }

    pub fn parse(content: &str) -> Self {
        let mut out = Self::default();
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let val = val.trim();
            match key.as_str() {
                "bg" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.bg = Some(hex);
                    }
                }
                "surface" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.surface = Some(hex);
                    }
                }
                "sub_surface" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.sub_surface = Some(hex);
                    }
                }
                "border" => {
                    if let Some(parsed) = parse_hex_color(val) {
                        out.border = Some(parsed);
                    }
                }
                "border_alpha" => {
                    let clean = val.trim_matches(|c| c == '"' || c == '\'');
                    if let Ok(a) = clean.parse::<f32>()
                        && a.is_finite()
                    {
                        out.border_alpha = Some(a.clamp(0.0, 1.0));
                    }
                }
                "text" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.text = Some(hex);
                    }
                }
                "text_muted" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.text_muted = Some(hex);
                    }
                }
                "text_subtle" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.text_subtle = Some(hex);
                    }
                }
                "accent" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.accent = Some(hex);
                    }
                }
                "error" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.error = Some(hex);
                    }
                }
                "overflow" => {
                    if let Some((hex, _)) = parse_hex_color(val) {
                        out.overflow = Some(hex);
                    }
                }
                _ => {}
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn apply(&self, base: &Theme) -> Theme {
        if self.is_empty() {
            return *base;
        }
        let mut theme = *base;
        theme.id = CUSTOM_THEME_ID;
        theme.name = CUSTOM_THEME_NAME;
        theme.description = CUSTOM_THEME_DESC;
        let bg_hex = self.bg.unwrap_or_else(|| color_to_rgb_u32(base.bg));
        let surface_hex = self
            .surface
            .unwrap_or_else(|| color_to_rgb_u32(base.surface));
        let text_hex = self.text.unwrap_or_else(|| color_to_rgb_u32(base.text));
        let subtle_hex = self
            .text_subtle
            .unwrap_or_else(|| color_to_rgb_u32(base.text_subtle));
        let accent_hex = self.accent.unwrap_or_else(|| color_to_rgb_u32(base.accent));

        if let Some(hex) = self.bg {
            theme.bg = rgb(hex);
        }
        if let Some(hex) = self.surface {
            theme.surface = rgb(hex);
        }
        if let Some(hex) = self.sub_surface {
            theme.sub_surface = rgb(hex);
        }
        if let Some((hex, maybe_alpha)) = self.border {
            let alpha = self.border_alpha.or(maybe_alpha).unwrap_or(base.border.a);
            theme.border = rgba(hex, alpha);
        } else if let Some(alpha) = self.border_alpha {
            theme.border.a = alpha.clamp(0.0, 1.0);
        }
        if self.bg.is_some() || self.surface.is_some() {
            theme.card_bg = mix_srgb(bg_hex, surface_hex, 0.28);
            theme.card_hover_bg = mix_srgb(bg_hex, surface_hex, 0.55);
        }
        if let Some(hex) = self.text {
            theme.text = rgb(hex);
        }
        if let Some(hex) = self.text_muted {
            theme.text_muted = rgb(hex);
        }
        if let Some(hex) = self.text_subtle {
            theme.text_subtle = rgb(hex);
        }
        if let Some(hex) = self.accent {
            theme.accent = rgb(hex);
        }
        if self.accent.is_some() || self.bg.is_some() {
            theme.accent_fg = accent_ink(accent_hex, bg_hex);
        }
        if self.text_subtle.is_some() || self.bg.is_some() {
            theme.subtle_fg = accent_ink(subtle_hex, bg_hex);
        }
        if self.text.is_some() || self.bg.is_some() {
            theme.swatch_fg = swatch_ink(text_hex, bg_hex);
        }
        if let Some(hex) = self.error {
            theme.error = rgb(hex);
        }
        if let Some(hex) = self.overflow {
            theme.overflow = rgb(hex);
        }
        theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_contrast(a: Color, b: Color) -> f32 {
        contrast_ratio(color_luminance(a), color_luminance(b))
    }

    #[test]
    fn parse_hex_color_supports_rgb_rrggbb_rrggbbaa_and_rejects_bad_input() {
        assert_eq!(parse_hex_color("#fff"), Some((0xffffff, None)));
        assert_eq!(parse_hex_color("f0a"), Some((0xff00aa, None)));
        assert_eq!(parse_hex_color("\"#1a1b26\""), Some((0x1a1b26, None)));
        assert_eq!(parse_hex_color("7aa2f7"), Some((0x7aa2f7, None)));
        let (hex, alpha) = parse_hex_color("#7aa2f780").unwrap();
        assert_eq!(hex, 0x7aa2f7);
        assert!((alpha.unwrap() - (128.0 / 255.0)).abs() < 1e-4);

        assert_eq!(parse_hex_color(""), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#zzzzzz"), None);
    }

    #[test]
    fn color_overrides_apply_partial_and_fallback_cleanly() {
        let base = find_theme("monochrome");
        let parsed = ColorOverrides::parse(
            "
            # comment line
            ; another comment
            [colors]
            bg = \"#101218\"
            accent = #ffcc00
            border = #7aa2f7
            invalid_key = #000000
            text = not-a-color
            ",
        );
        let applied = parsed.apply(base);

        assert_eq!(applied.id, CUSTOM_THEME_ID);
        assert_eq!(applied.name, CUSTOM_THEME_NAME);
        assert_eq!(applied.description, CUSTOM_THEME_DESC);
        assert_eq!(color_to_rgb_u32(applied.bg), 0x101218);
        assert_eq!(color_to_rgb_u32(applied.accent), 0xffcc00);
        // Unspecified or invalid keys keep the base theme colors.
        assert_eq!(color_to_rgb_u32(applied.text), color_to_rgb_u32(base.text));
        assert_eq!(
            color_to_rgb_u32(applied.surface),
            color_to_rgb_u32(base.surface)
        );
        // Border keeps base alpha when given a 6-digit hex.
        assert_eq!(color_to_rgb_u32(applied.border), 0x7aa2f7);
        assert!((applied.border.a - base.border.a).abs() < 1e-5);
        // Derived ink stays readable against the overridden accent.
        assert!(color_contrast(applied.accent_fg, applied.accent) >= 4.5);
    }

    #[test]
    fn color_overrides_load_returns_default_when_missing() {
        let missing = Path::new("/nonexistent/pace/test-colors.ini");
        let loaded = ColorOverrides::load(missing);
        assert!(loaded.is_empty());
        let base = find_theme("monochrome");
        let applied = loaded.apply(base);
        assert_eq!(applied.id, base.id);
        assert_eq!(applied.name, base.name);
        assert_eq!(color_to_rgb_u32(applied.bg), color_to_rgb_u32(base.bg));
    }

    #[test]
    fn srgb_helpers_should_round_trip_and_shift_lightness() {
        for v in [0.0_f32, 0.02, 0.25, 0.5, 0.85, 1.0] {
            let rt = srgb_to_lin(lin_to_srgb(v));
            assert!((rt - v).abs() < 1e-5, "round trip mismatch for {v}: {rt}");
        }
        let base = Color::srgb_u8(40, 44, 52);
        assert!(color_luminance(shift_srgb(base, 0.05)) > color_luminance(base));
        assert!(color_luminance(shift_srgb(base, -0.05)) < color_luminance(base));
    }

    #[test]
    fn all_themes_should_meet_minimum_wcag_contrast_floors() {
        for t in themes() {
            let text_cr = color_contrast(t.text, t.bg);
            let muted_cr = color_contrast(t.text_muted, t.bg);
            let subtle_cr = color_contrast(t.text_subtle, t.bg);
            let accent_cr = color_contrast(t.accent, t.bg);
            let error_cr = color_contrast(t.error, t.bg);
            let overflow_cr = color_contrast(t.overflow, t.bg);
            let accent_fg_cr = color_contrast(t.accent_fg, t.accent);
            let subtle_fg_cr = color_contrast(t.subtle_fg, t.text_subtle);
            let swatch_fg_cr = color_contrast(t.swatch_fg, t.bg);
            let surface_text_cr = color_contrast(t.text, t.surface);

            assert!(text_cr >= 4.5, "{}: text/bg {text_cr:.2} < 4.5", t.id);
            assert!(
                surface_text_cr >= 4.5,
                "{}: text/surface {surface_text_cr:.2} < 4.5",
                t.id
            );
            assert!(muted_cr >= 2.5, "{}: muted/bg {muted_cr:.2} < 2.5", t.id);
            assert!(subtle_cr >= 3.5, "{}: subtle/bg {subtle_cr:.2} < 3.5", t.id);
            assert!(accent_cr >= 4.5, "{}: accent/bg {accent_cr:.2} < 4.5", t.id);
            assert!(error_cr >= 4.5, "{}: error/bg {error_cr:.2} < 4.5", t.id);
            assert!(
                overflow_cr >= 3.0,
                "{}: overflow/bg {overflow_cr:.2} < 3.0",
                t.id
            );
            assert!(
                accent_fg_cr >= 4.5,
                "{}: accent_fg/accent {accent_fg_cr:.2} < 4.5",
                t.id
            );
            assert!(
                subtle_fg_cr >= 4.5,
                "{}: subtle_fg/text_subtle {subtle_fg_cr:.2} < 4.5",
                t.id
            );
            assert!(
                swatch_fg_cr >= 4.0,
                "{}: swatch_fg/bg {swatch_fg_cr:.2} < 4.0",
                t.id
            );
        }
    }

    #[cfg(target_os = "linux")]
    mod watcher_tests {
        use super::*;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::time::{Duration, Instant};

        static TEST_DIR_SEQ: AtomicUsize = AtomicUsize::new(0);

        struct TempDir(std::path::PathBuf);
        impl TempDir {
            fn new(prefix: &str) -> Self {
                let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("pace-{prefix}-{}-{seq}", std::process::id()));
                let _ = fs::remove_dir_all(&path);
                fs::create_dir_all(&path).unwrap();
                Self(path)
            }
        }
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
            let start = Instant::now();
            while start.elapsed() < timeout {
                if pred() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            pred()
        }

        #[test]
        fn colors_watcher_rearms_after_parent_dir_replacement() {
            const DELAYS: &[Duration] = &[
                Duration::from_millis(0),
                Duration::from_millis(10),
                Duration::from_millis(25),
                Duration::from_millis(50),
                Duration::from_millis(100),
            ];
            let root = TempDir::new("watch-swap");
            let parent = root.0.join("cfg");
            let moved = root.0.join("cfg-old");
            let colors = parent.join("colors.ini");
            fs::create_dir_all(&parent).unwrap();
            fs::write(&colors, "bg=#111111\n").unwrap();

            let dirty = Arc::new(AtomicBool::new(false));
            let watching = Arc::new(AtomicBool::new(false));
            let wakes = Arc::new(AtomicUsize::new(0));
            let rearms = Arc::new(AtomicUsize::new(0));
            let wakes_clone = Arc::clone(&wakes);
            assert!(spawn_colors_watcher_with_delays(
                colors.clone(),
                Arc::clone(&dirty),
                Arc::clone(&watching),
                move || {
                    wakes_clone.fetch_add(1, Ordering::Release);
                },
                DELAYS,
                Some(Arc::clone(&rearms)),
            ));

            // Atomic directory swap (simulates stow / Nix home-manager).
            fs::rename(&parent, &moved).unwrap();
            fs::create_dir_all(&parent).unwrap();
            fs::write(&colors, "bg=#222222\n").unwrap();

            assert!(wait_until(Duration::from_secs(2), || {
                rearms.load(Ordering::Acquire) >= 1
                    && dirty.load(Ordering::Acquire)
                    && wakes.load(Ordering::Acquire) > 0
            }));
            assert!(watching.load(Ordering::Acquire));

            // Re-arm and its post-gap notification have completed; verify edits in
            // the new directory inode still fire.
            dirty.store(false, Ordering::Release);
            wakes.store(0, Ordering::Release);
            fs::write(&colors, "bg=#333333\n").unwrap();

            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire) && wakes.load(Ordering::Acquire) > 0
            }));
            assert!(watching.load(Ordering::Acquire));
        }

        #[test]
        fn colors_watcher_rearms_after_delete_and_delayed_recreate() {
            const DELAYS: &[Duration] = &[
                Duration::from_millis(0),
                Duration::from_millis(20),
                Duration::from_millis(50),
                Duration::from_millis(100),
                Duration::from_millis(200),
            ];
            let root = TempDir::new("watch-recreate");
            let parent = root.0.join("cfg");
            let colors = parent.join("colors.ini");
            fs::create_dir_all(&parent).unwrap();
            fs::write(&colors, "bg=#111111\n").unwrap();

            let dirty = Arc::new(AtomicBool::new(false));
            let watching = Arc::new(AtomicBool::new(false));
            let wakes = Arc::new(AtomicUsize::new(0));
            let rearms = Arc::new(AtomicUsize::new(0));
            let wakes_clone = Arc::clone(&wakes);
            assert!(spawn_colors_watcher_with_delays(
                colors.clone(),
                Arc::clone(&dirty),
                Arc::clone(&watching),
                move || {
                    wakes_clone.fetch_add(1, Ordering::Release);
                },
                DELAYS,
                Some(Arc::clone(&rearms)),
            ));

            fs::remove_dir_all(&parent).unwrap();
            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire)
            }));
            std::thread::sleep(Duration::from_millis(35));
            fs::create_dir_all(&parent).unwrap();
            fs::write(&colors, "bg=#444444\n").unwrap();

            assert!(wait_until(Duration::from_secs(2), || {
                rearms.load(Ordering::Acquire) >= 1
            }));
            assert!(watching.load(Ordering::Acquire));
            dirty.store(false, Ordering::Release);
            wakes.store(0, Ordering::Release);
            fs::write(&colors, "bg=#555555\n").unwrap();

            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire) && wakes.load(Ordering::Acquire) > 0
            }));
            assert!(watching.load(Ordering::Acquire));
        }

        #[test]
        fn colors_watcher_falls_back_when_parent_dir_permanently_removed() {
            const DELAYS: &[Duration] = &[Duration::from_millis(10), Duration::from_millis(10)];
            let root = TempDir::new("watch-gone");
            let parent = root.0.join("cfg");
            let colors = parent.join("colors.ini");
            fs::create_dir_all(&parent).unwrap();

            let dirty = Arc::new(AtomicBool::new(false));
            let watching = Arc::new(AtomicBool::new(false));
            let wakes = Arc::new(AtomicUsize::new(0));
            let wakes_clone = Arc::clone(&wakes);
            assert!(spawn_colors_watcher_with_delays(
                colors,
                Arc::clone(&dirty),
                Arc::clone(&watching),
                move || {
                    wakes_clone.fetch_add(1, Ordering::Release);
                },
                DELAYS,
                None,
            ));

            fs::remove_dir_all(&parent).unwrap();
            assert!(wait_until(Duration::from_secs(2), || {
                !watching.load(Ordering::Acquire)
                    && dirty.load(Ordering::Acquire)
                    && wakes.load(Ordering::Acquire) > 0
            }));
        }

        #[test]
        fn colors_watcher_handles_edit_atomic_rename_and_delete() {
            const DELAYS: &[Duration] = &[Duration::from_millis(10)];
            let root = TempDir::new("watch-normal");
            let colors = root.0.join("colors.ini");
            let tmp = root.0.join("colors.ini.tmp");

            let dirty = Arc::new(AtomicBool::new(false));
            let watching = Arc::new(AtomicBool::new(false));
            let wakes = Arc::new(AtomicUsize::new(0));
            let wakes_clone = Arc::clone(&wakes);
            assert!(spawn_colors_watcher_with_delays(
                colors.clone(),
                Arc::clone(&dirty),
                Arc::clone(&watching),
                move || {
                    wakes_clone.fetch_add(1, Ordering::Release);
                },
                DELAYS,
                None,
            ));

            // Normal write.
            fs::write(&colors, "bg=#111111\n").unwrap();
            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire) && wakes.load(Ordering::Acquire) > 0
            }));

            // Atomic rename into directory.
            dirty.store(false, Ordering::Release);
            wakes.store(0, Ordering::Release);
            fs::write(&tmp, "bg=#222222\n").unwrap();
            fs::rename(&tmp, &colors).unwrap();
            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire) && wakes.load(Ordering::Acquire) > 0
            }));

            // Delete colors.ini.
            dirty.store(false, Ordering::Release);
            wakes.store(0, Ordering::Release);
            fs::remove_file(&colors).unwrap();
            assert!(wait_until(Duration::from_secs(2), || {
                dirty.load(Ordering::Acquire) && wakes.load(Ordering::Acquire) > 0
            }));
            assert!(watching.load(Ordering::Acquire));
        }
    }
}
