use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SAVE_COUNTER: AtomicU64 = AtomicU64::new(0);

use crate::engine::{
    ConfidenceMode, Difficulty, SUPPORTED_LANGUAGES, TIME_LIMITS, TestMode, WORD_LIMITS,
};

pub const PRESET_FONT_SIZES: [u32; 5] = [26, 30, 36, 42, 52];
pub const PRESET_UI_SCALES: [u32; 5] = [0, 100, 110, 125, 150];
pub const PRESET_MIN_ACCURACIES: [u32; 4] = [0, 90, 95, 98];
pub const PRESET_MIN_SPEEDS: [u32; 6] = [0, 40, 60, 80, 100, 120];
pub const PRESET_GHOST_CURSOR_SPEEDS: [u32; 8] = [40, 60, 80, 100, 120, 140, 160, 180];
pub const DEFAULT_GHOST_CURSOR_SPEED: u32 = 80;

fn next_nonzero_preset(presets: &[u32], current: u32) -> u32 {
    let active: Vec<u32> = presets.iter().copied().filter(|&v| v > 0).collect();
    let idx = active.iter().position(|&v| v == current).unwrap_or(0);
    active[(idx + 1) % active.len()]
}

pub fn next_active_min_accuracy(current: u32) -> u32 {
    next_nonzero_preset(&PRESET_MIN_ACCURACIES, current)
}

pub fn next_active_min_speed(current: u32) -> u32 {
    next_nonzero_preset(&PRESET_MIN_SPEEDS, current)
}
pub const DEFAULT_FONT_SIZE: u32 = 30;
pub const MIN_FONT_SIZE: u32 = 26;
pub const MAX_FONT_SIZE: u32 = 52;
pub const DEFAULT_BG_OPACITY: u32 = 85;
pub const MIN_BG_OPACITY: u32 = 20;
pub const MAX_BG_OPACITY: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretStyle {
    Block,
    Line,
    Underline,
}

impl CaretStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Line => "line",
            Self::Underline => "underline",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "block" => Self::Block,
            "underline" => Self::Underline,
            _ => Self::Line,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostCursorMode {
    Off,
    Pb,
    Average,
    Daily,
    Last,
    Custom,
}

impl GhostCursorMode {
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Pb,
        Self::Average,
        Self::Daily,
        Self::Last,
        Self::Custom,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Pb => "pb",
            Self::Average => "average",
            Self::Daily => "daily",
            Self::Last => "last",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Pb => "Personal best",
            Self::Average => "Average (last 10)",
            Self::Daily => "Daily best",
            Self::Last => "Last test",
            Self::Custom => "Custom",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Pb => "pb",
            Self::Average => "avg",
            Self::Daily => "daily",
            Self::Last => "last",
            Self::Custom => "ghost",
        }
    }

    pub fn next_active(self) -> Self {
        match self {
            Self::Pb => Self::Average,
            Self::Average => Self::Daily,
            Self::Daily => Self::Last,
            Self::Last => Self::Custom,
            Self::Custom | Self::Off => Self::Pb,
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "pb" => Self::Pb,
            "average" => Self::Average,
            "daily" => Self::Daily,
            "last" => Self::Last,
            "custom" => Self::Custom,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}

impl TextAlign {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Justify => "justify",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "center" => Self::Center,
            "right" => Self::Right,
            "justify" => Self::Justify,
            _ => Self::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestWidth {
    Normal,
    Wide,
    Max,
}

impl TestWidth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Wide => "wide",
            Self::Max => "max",
        }
    }

    pub fn pixels(self) -> f32 {
        match self {
            Self::Normal => 960.0,
            Self::Wide => 1250.0,
            Self::Max => 1600.0,
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "wide" => Self::Wide,
            "max" => Self::Max,
            _ => Self::Normal,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub path: PathBuf,
    pub theme_id: String,
    pub mode: TestMode,
    pub word_limit: usize,
    pub time_limit: usize,
    pub language: String,
    pub punctuation: bool,
    pub numbers: bool,
    pub difficulty: Difficulty,
    pub confidence_mode: ConfidenceMode,
    pub blind_mode: bool,
    pub min_accuracy: u32,
    pub min_speed: u32,
    pub smooth_caret: bool,
    pub caret_style: CaretStyle,
    pub ghost_cursor: GhostCursorMode,
    pub ghost_cursor_speed: u32,
    pub ghost_cursor_style: CaretStyle,
    pub font_size: u32,
    pub font_family: String,
    pub ui_scale: u32,
    pub show_keytips: bool,
    pub transparent_bg: bool,
    pub bg_opacity: u32,
    pub text_align: TextAlign,
    pub test_width: TestWidth,
    pub window_width: i32,
    pub window_height: i32,
    pub window_maximized: bool,
    pub sound_click: String,
    pub sound_volume: f64,
    pub show_changelog: bool,
    pub check_updates: bool,
    pub last_seen_version: String,
}

impl Config {
    pub fn default_path() -> PathBuf {
        crate::paths::pace_config_dir().join("config.ini")
    }

    pub fn colors_path(&self) -> PathBuf {
        Self::colors_path_for(&self.path)
    }

    pub fn colors_path_for(config_path: &Path) -> PathBuf {
        config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join("colors.ini")
    }

    pub fn with_defaults(path: PathBuf) -> Self {
        Self {
            path,
            theme_id: "monochrome".to_owned(),
            mode: TestMode::Words,
            word_limit: 25,
            time_limit: 30,
            language: "english_200".to_owned(),
            punctuation: false,
            numbers: false,
            difficulty: Difficulty::Normal,
            confidence_mode: ConfidenceMode::Off,
            blind_mode: false,
            min_accuracy: 0,
            min_speed: 0,
            smooth_caret: true,
            caret_style: CaretStyle::Line,
            ghost_cursor: GhostCursorMode::Off,
            ghost_cursor_speed: DEFAULT_GHOST_CURSOR_SPEED,
            ghost_cursor_style: CaretStyle::Line,
            font_size: 0,
            font_family: String::new(),
            ui_scale: 0,
            show_keytips: true,
            transparent_bg: false,
            bg_opacity: DEFAULT_BG_OPACITY,
            text_align: TextAlign::Left,
            test_width: TestWidth::Normal,
            window_width: 1000,
            window_height: 600,
            window_maximized: false,
            sound_click: "nk_creams".to_owned(),
            sound_volume: 0.5,
            show_changelog: true,
            check_updates: true,
            last_seen_version: String::new(),
        }
    }

    pub fn load_default() -> Self {
        Self::load_from(Self::default_path())
    }

    pub fn load_from(path: PathBuf) -> Self {
        let mut cfg = Self::with_defaults(path);
        let Ok(content) = read_text_bounded(&cfg.path, MAX_TEXT_FILE_BYTES) else {
            return cfg;
        };
        cfg.parse_ini(&content);
        cfg
    }

    pub fn active_limit(&self) -> usize {
        match self.mode {
            TestMode::Words => self.word_limit,
            TestMode::Time => self.time_limit,
            TestMode::Zen => 0,
        }
    }

    pub fn effective_font_size(&self) -> u32 {
        if self.font_size >= MIN_FONT_SIZE && self.font_size <= MAX_FONT_SIZE {
            self.font_size
        } else {
            DEFAULT_FONT_SIZE
        }
    }

    /// Returns the active UI zoom factor (`0` follows the OS text-size scale factor).
    pub fn effective_ui_scale(&self, system_scale: f32) -> f32 {
        if (75..=200).contains(&self.ui_scale) {
            self.ui_scale as f32 / 100.0
        } else if system_scale.is_finite() && system_scale > 0.0 {
            system_scale.clamp(0.75, 2.5)
        } else {
            1.0
        }
    }

    fn parse_ini(&mut self, content: &str) {
        let mut section = "";
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = sec.trim();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match (section, key) {
                ("Theme", "id") if !val.is_empty() => self.theme_id = val.to_owned(),
                ("Mode", "type") => {
                    self.mode = match val {
                        "time" => TestMode::Time,
                        "zen" => TestMode::Zen,
                        _ => TestMode::Words,
                    };
                }
                ("Mode", "word_limit") => {
                    if let Ok(wl) = val.parse::<usize>()
                        && WORD_LIMITS.contains(&wl)
                    {
                        self.word_limit = wl;
                    }
                }
                ("Mode", "time_limit") => {
                    if let Ok(tl) = val.parse::<usize>()
                        && TIME_LIMITS.contains(&tl)
                    {
                        self.time_limit = tl;
                    }
                }
                ("Typing", "language") if SUPPORTED_LANGUAGES.contains(&val) => {
                    self.language = val.to_owned();
                }
                ("Typing", "punctuation") => {
                    if let Some(b) = parse_bool(val) {
                        self.punctuation = b;
                    }
                }
                ("Typing", "numbers") => {
                    if let Some(b) = parse_bool(val) {
                        self.numbers = b;
                    }
                }
                ("Typing", "difficulty") => {
                    self.difficulty = Difficulty::from_str(val);
                }
                ("Typing", "confidence_mode") => {
                    self.confidence_mode = ConfidenceMode::from_str(val);
                }
                ("Typing", "blind_mode") => {
                    if let Some(b) = parse_bool(val) {
                        self.blind_mode = b;
                    }
                }
                ("Typing", "min_accuracy") => {
                    if let Ok(ma) = val.parse::<u32>()
                        && ma <= 100
                    {
                        self.min_accuracy = ma;
                    }
                }
                ("Typing", "min_speed") => {
                    if let Ok(ms) = val.parse::<u32>()
                        && ms <= 300
                    {
                        self.min_speed = ms;
                    }
                }
                ("Caret", "smooth") => {
                    if let Some(b) = parse_bool(val) {
                        self.smooth_caret = b;
                    }
                }
                ("Caret", "style") => self.caret_style = CaretStyle::from_str(val),
                ("Caret", "ghost") => self.ghost_cursor = GhostCursorMode::from_str(val),
                ("Caret", "ghost_speed") => {
                    if let Ok(sp) = val.parse::<u32>()
                        && (10..=300).contains(&sp)
                    {
                        self.ghost_cursor_speed = sp;
                    }
                }
                ("Caret", "ghost_style") => self.ghost_cursor_style = CaretStyle::from_str(val),
                ("Appearance", "font_size") => {
                    if let Ok(fs) = val.parse::<u32>()
                        && fs <= 72
                    {
                        self.font_size = fs;
                    }
                }
                ("Appearance", "font_family") => {
                    self.font_family = crate::fonts::sanitize_font_name(val);
                }
                ("Appearance", "ui_scale") => {
                    if let Ok(sc) = val.parse::<u32>()
                        && (sc == 0 || (75..=200).contains(&sc))
                    {
                        self.ui_scale = sc;
                    }
                }
                ("Appearance", "show_keytips") => {
                    if let Some(b) = parse_bool(val) {
                        self.show_keytips = b;
                    }
                }
                ("Appearance", "transparent_bg") => {
                    if let Some(b) = parse_bool(val) {
                        self.transparent_bg = b;
                    }
                }
                ("Appearance", "bg_opacity") => {
                    if let Ok(op) = val.parse::<u32>()
                        && (MIN_BG_OPACITY..=MAX_BG_OPACITY).contains(&op)
                    {
                        self.bg_opacity = op;
                    }
                }
                ("Appearance", "text_align") => self.text_align = TextAlign::from_str(val),
                ("Appearance", "test_width") => self.test_width = TestWidth::from_str(val),
                ("Window", "width") => {
                    if let Ok(w) = val.parse::<i32>()
                        && (400..=7680).contains(&w)
                    {
                        self.window_width = w;
                    }
                }
                ("Window", "height") => {
                    if let Ok(h) = val.parse::<i32>()
                        && (300..=4320).contains(&h)
                    {
                        self.window_height = h;
                    }
                }
                ("Window", "maximized") => {
                    if let Some(b) = parse_bool(val) {
                        self.window_maximized = b;
                    }
                }
                ("Sound", "click")
                    if matches!(val, "off" | "nk_creams" | "akko_lavenders" | "rubber_keys") =>
                {
                    self.sound_click = val.to_owned();
                }
                ("Sound", "volume") => {
                    if let Ok(v) = val.parse::<f64>()
                        && (0.0..=1.0).contains(&v)
                    {
                        self.sound_volume = v;
                    }
                }
                ("Updates", "show_changelog") => {
                    if let Some(b) = parse_bool(val) {
                        self.show_changelog = b;
                    }
                }
                ("Updates", "check_updates") => {
                    if let Some(b) = parse_bool(val) {
                        self.check_updates = b;
                    }
                }
                ("Updates", "last_seen_version") => {
                    self.last_seen_version = val.trim().trim_start_matches('v').to_owned();
                }
                _ => {}
            }
        }
        // Migrate legacy `min_accuracy=100` configs into Difficulty::Master.
        if self.min_accuracy == 100 {
            if self.difficulty == Difficulty::Normal {
                self.difficulty = Difficulty::Master;
            }
            self.min_accuracy = 0;
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Path::new(&self.path);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create config directory {}: {e}",
                parent.display()
            )
        })?;
        let ini = format!(
            "[Theme]\nid={}\n\n[Mode]\ntype={}\nword_limit={}\ntime_limit={}\n\n[Typing]\nlanguage={}\npunctuation={}\nnumbers={}\ndifficulty={}\nconfidence_mode={}\nblind_mode={}\nmin_accuracy={}\nmin_speed={}\n\n[Caret]\nsmooth={}\nstyle={}\nghost={}\nghost_speed={}\nghost_style={}\n\n[Appearance]\nfont_size={}\nfont_family={}\nui_scale={}\nshow_keytips={}\ntransparent_bg={}\nbg_opacity={}\ntext_align={}\ntest_width={}\n\n[Window]\nwidth={}\nheight={}\nmaximized={}\n\n[Sound]\nclick={}\nvolume={:.2}\n\n[Updates]\nshow_changelog={}\ncheck_updates={}\nlast_seen_version={}\n",
            self.theme_id,
            self.mode.as_str(),
            self.word_limit,
            self.time_limit,
            self.language,
            self.punctuation,
            self.numbers,
            self.difficulty.as_str(),
            self.confidence_mode.as_str(),
            self.blind_mode,
            self.min_accuracy,
            self.min_speed,
            self.smooth_caret,
            self.caret_style.as_str(),
            self.ghost_cursor.as_str(),
            self.ghost_cursor_speed,
            self.ghost_cursor_style.as_str(),
            self.font_size,
            self.font_family,
            self.ui_scale,
            self.show_keytips,
            self.transparent_bg,
            self.bg_opacity,
            self.text_align.as_str(),
            self.test_width.as_str(),
            self.window_width,
            self.window_height,
            self.window_maximized,
            self.sound_click,
            self.sound_volume,
            self.show_changelog,
            self.check_updates,
            self.last_seen_version,
        );
        let seq = SAVE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.ini");
        let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
        let write_res = (|| -> Result<(), String> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)
                .map_err(|e| format!("Failed to create temp config file: {e}"))?;
            file.write_all(ini.as_bytes())
                .map_err(|e| format!("Failed to write config file: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Failed to sync config file: {e}"))?;
            drop(file);
            fs::rename(&tmp_path, path)
                .map_err(|e| format!("Failed to replace config file: {e}"))?;
            Ok(())
        })();
        if write_res.is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
        write_res
    }
}

pub(crate) const MAX_TEXT_FILE_BYTES: usize = 64 * 1024;

/// Reads a regular file (following symlinks for dotfiles/Nix) up to `max_bytes`.
pub(crate) fn read_text_bounded(path: &Path, max_bytes: usize) -> std::io::Result<String> {
    let meta = fs::metadata(path)?;
    if !meta.file_type().is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    let file = fs::File::open(path)?;
    let mut buf = Vec::new();
    file.take((max_bytes + 1) as u64).read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "file exceeds maximum allowed size",
        ));
    }
    String::from_utf8(buf)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid UTF-8"))
}

fn parse_bool(s: &str) -> Option<bool> {
    match s {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn parse_ini_should_match_pace_format() {
        let mut cfg = Config::with_defaults(PathBuf::from("/tmp/unused-pace-test.ini"));
        cfg.parse_ini(
            "[Theme]\nid=tokyo-night\n[Mode]\ntype=time\ntime_limit=60\n[Typing]\npunctuation=true\ndifficulty=expert\nconfidence_mode=on\nblind_mode=true\nmin_accuracy=98\nmin_speed=80\n[Caret]\nsmooth=false\nstyle=block\n[Appearance]\nfont_family=Maple Mono\nshow_keytips=false\ntransparent_bg=true\nbg_opacity=72\n[Sound]\nclick=akko_lavenders\nvolume=0.75\n[Updates]\nshow_changelog=false\ncheck_updates=false\nlast_seen_version=v0.1.0\n",
        );
        assert_eq!(cfg.theme_id, "tokyo-night");
        assert_eq!(cfg.mode, TestMode::Time);
        assert_eq!(cfg.time_limit, 60);
        assert!(cfg.punctuation);
        assert_eq!(cfg.difficulty, Difficulty::Expert);
        assert_eq!(cfg.confidence_mode, ConfidenceMode::On);
        assert!(cfg.blind_mode);
        assert_eq!(cfg.min_accuracy, 98);
        assert_eq!(cfg.min_speed, 80);
        assert!(!cfg.smooth_caret);
        assert_eq!(cfg.caret_style, CaretStyle::Block);
        assert_eq!(cfg.font_family, "Maple Mono");
        assert!(!cfg.show_keytips);
        assert!(cfg.transparent_bg);
        assert_eq!(cfg.bg_opacity, 72);
        assert_eq!(cfg.sound_click, "akko_lavenders");
        assert!((cfg.sound_volume - 0.75).abs() < 1e-6);
        assert!(!cfg.show_changelog);
        assert!(!cfg.check_updates);
        assert_eq!(cfg.last_seen_version, "0.1.0");
        cfg.parse_ini("[Mode]\ntype=zen\n");
        assert_eq!(cfg.mode, TestMode::Zen);
        assert_eq!(cfg.active_limit(), 0);
    }

    #[test]
    fn effective_ui_scale_should_follow_system_when_auto() {
        let mut cfg = Config::with_defaults(PathBuf::from("/tmp/unused-pace-test.ini"));
        assert!((cfg.effective_ui_scale(1.2) - 1.2).abs() < 1e-6);
        assert!((cfg.effective_ui_scale(f32::NAN) - 1.0).abs() < 1e-6);

        cfg.parse_ini("[Appearance]\nui_scale=125\n");
        assert_eq!(cfg.ui_scale, 125);
        assert!((cfg.effective_ui_scale(1.2) - 1.25).abs() < 1e-6);

        cfg.parse_ini("[Appearance]\nui_scale=999\n");
        assert_eq!(cfg.ui_scale, 125);
    }

    #[test]
    fn legacy_min_accuracy_100_should_migrate_to_master() {
        let mut cfg = Config::with_defaults(PathBuf::from("/tmp/unused-pace-test.ini"));
        cfg.parse_ini("[Typing]\nmin_accuracy=100\n");
        assert_eq!(cfg.difficulty, Difficulty::Master);
        assert_eq!(cfg.min_accuracy, 0);
    }

    #[test]
    fn save_and_load_should_round_trip_atomically() {
        let dir = env::temp_dir().join(format!("pace-cfg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("config.ini");
        let mut cfg = Config::with_defaults(path.clone());
        cfg.theme_id = "nord".to_owned();
        cfg.mode = TestMode::Time;
        cfg.time_limit = 60;
        cfg.punctuation = true;
        cfg.numbers = true;
        cfg.difficulty = Difficulty::Master;
        cfg.min_accuracy = 97;
        cfg.min_speed = 60;
        cfg.save().unwrap();

        let loaded = Config::load_from(path);
        assert_eq!(loaded.theme_id, "nord");
        assert_eq!(loaded.mode, TestMode::Time);
        assert_eq!(loaded.time_limit, 60);
        assert!(loaded.punctuation);
        assert!(loaded.numbers);
        assert_eq!(loaded.difficulty, Difficulty::Master);
        assert_eq!(loaded.min_accuracy, 97);
        assert_eq!(loaded.min_speed, 60);

        let leftover_tmps = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftover_tmps, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_failure_should_not_truncate_existing_config() {
        let dir = env::temp_dir().join(format!("pace-cfg-fail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("config.ini");
        fs::create_dir_all(&dir).unwrap();
        let initial = "[Theme]\nid=dracula\n";
        fs::write(&path, initial).unwrap();

        // Replace target path with a directory sibling so rename fails cleanly on Linux.
        let as_dir = dir.join("existing_dir");
        fs::create_dir(&as_dir).unwrap();
        let bad_cfg = Config::with_defaults(as_dir);
        assert!(bad_cfg.save().is_err());

        // Original config.ini remains intact.
        assert_eq!(fs::read_to_string(&path).unwrap(), initial);
        let leftover_tmps = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftover_tmps, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ghost_cursor_config_should_parse_and_round_trip() {
        let mut cfg = Config::with_defaults(PathBuf::from("/tmp/ghost-cursor-test.ini"));
        cfg.parse_ini("[Caret]\nghost=average\nghost_speed=120\nghost_style=block\n");
        assert_eq!(cfg.ghost_cursor, GhostCursorMode::Average);
        assert_eq!(cfg.ghost_cursor_speed, 120);
        assert_eq!(cfg.ghost_cursor_style, CaretStyle::Block);

        cfg.parse_ini("[Caret]\nghost=unknown\nghost_speed=999\nghost_style=invalid\n");
        assert_eq!(cfg.ghost_cursor, GhostCursorMode::Off);
        // Out-of-range speed keeps previous valid value.
        assert_eq!(cfg.ghost_cursor_speed, 120);
        assert_eq!(cfg.ghost_cursor_style, CaretStyle::Line);
        assert_eq!(GhostCursorMode::Pb.next_active(), GhostCursorMode::Average);
        assert_eq!(GhostCursorMode::Custom.next_active(), GhostCursorMode::Pb);
    }
}
