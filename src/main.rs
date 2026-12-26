mod changelog;
mod chart;
mod config;
mod engine;
mod fonts;
mod heatmap;
mod icons;
mod justify;
mod motion;
mod palette;
mod paths;
mod settings;
mod sound;
mod stats;
mod theme;
mod updater;
mod views;

use std::time::Duration;

use rune::tok::Family;
use rune::{AppSpec, Cx, El, Key, KeyEvent, TextEdit, Tx};

use config::{CaretStyle, Config, GhostCursorMode, PRESET_FONT_SIZES, TestWidth, TextAlign};
use engine::{ConfidenceMode, Difficulty, Engine, EngineState, TestMode};
use palette::{CommandItem, build_commands};
use sound::SoundManager;
use stats::{StatsSnapshot, StatsStore};
use theme::{CUSTOM_THEME_ID, ColorOverrides, Theme, find_theme, next_theme_id, themes};
use views::LayoutCache;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastState {
    pub message: String,
    pub kind: ToastKind,
}

impl ToastState {
    pub fn info(message: String) -> Self {
        Self {
            message,
            kind: ToastKind::Info,
        }
    }

    pub fn error(message: String) -> Self {
        Self {
            message,
            kind: ToastKind::Error,
        }
    }
}

pub fn expire_toast_at(
    toast: &mut Option<ToastState>,
    toast_clear_at: &mut Option<f64>,
    now: f64,
) -> bool {
    if let Some(due) = *toast_clear_at
        && now >= due
    {
        *toast = None;
        *toast_clear_at = None;
        return true;
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Typing,
    Results,
    Stats,
    Settings,
}

pub struct SettingsUiState {
    pub origin: Page,
    pub query: TextEdit,
    pub category: &'static str,
    pub dropdown: Option<&'static str>,
    pub reset_confirming: bool,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            origin: Page::Typing,
            query: TextEdit::new(""),
            category: "general",
            dropdown: None,
            reset_confirming: false,
        }
    }
}

pub struct PaletteState {
    pub open: bool,
    pub query: TextEdit,
    pub last_query: String,
    pub selected: usize,
}

impl Default for PaletteState {
    fn default() -> Self {
        Self {
            open: false,
            query: TextEdit::new(""),
            last_query: String::new(),
            selected: 0,
        }
    }
}

pub struct UpdaterState {
    pub status: updater::UpdateStatus,
    pub check_started_at: Option<f64>,
    pub feedback_clear_at: Option<f64>,
    pub pending_status: Option<updater::UpdateStatus>,
    pub dismissed: bool,
    pub install_state: updater::UpdateInstallState,
    pub install_slot: updater::UpdateInstallSlot,
    pub slot: updater::UpdateSlot,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            status: updater::UpdateStatus::Idle,
            check_started_at: None,
            feedback_clear_at: None,
            pending_status: None,
            dismissed: false,
            install_state: updater::UpdateInstallState::Idle,
            install_slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
            slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

#[derive(Default)]
pub struct HoverState {
    pub result_action: Option<&'static str>,
    pub chart: Option<usize>,
    pub heatmap: Option<usize>,
}

#[derive(Default)]
pub struct TimerDeadlines {
    pub block_glyph_ready_at: Option<f64>,
    pub next_blink_at: Option<f64>,
    pub next_tick_at: Option<f64>,
    pub fail_restart_at: Option<f64>,
    pub clear_reset_at: Option<f64>,
    pub reset_reset_at: Option<f64>,
    pub toast_clear_at: Option<f64>,
    pub pending_geometry_save_at: Option<f64>,
    pub next_colors_check_at: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GhostKey {
    line_idx: usize,
    line_x: i32,
    line_end_x: i32,
    line_y: i32,
    correction: usize,
}

#[derive(Clone, Copy)]
struct GhostAnchor {
    line_idx: usize,
    x: f32,
    x_end: f32,
    ly: f32,
    rem_chars: f64,
    at_or_past_end: bool,
    key: GhostKey,
}

#[derive(Clone)]
pub struct GhostTrack {
    pub line_idx: usize,
    key: GhostKey,
    pub next_wrap_secs: f64,
    pub tween: rune::Tween<[f32; 2]>,
    from_x: f32,
    to_x: f32,
    from_y: f32,
    to_y: f32,
    start_elapsed: f64,
    duration_secs: f64,
    /// Set while the ghost is catching up/rewinding after a correction or wrapping lines.
    settle_at: Option<f64>,
}

const GHOST_WRAP_SECS: f64 = 0.115;

impl GhostTrack {
    fn progress(&self, elapsed: f64) -> f32 {
        if self.duration_secs <= 0.0 {
            return 1.0;
        }
        ((elapsed - self.start_elapsed) / self.duration_secs).clamp(0.0, 1.0) as f32
    }

    fn x_at(&self, elapsed: f64) -> f32 {
        let t = self.progress(elapsed);
        self.from_x + (self.to_x - self.from_x) * t
    }

    fn y_at(&self, elapsed: f64) -> f32 {
        let t = self.progress(elapsed);
        self.from_y + (self.to_y - self.from_y) * t
    }
}

pub struct AppState {
    pub config: Config,
    pub color_overrides: ColorOverrides,
    pub colors_stamp: Option<theme::FileStamp>,
    pub colors_dirty: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub colors_watching: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub custom_theme: Option<Theme>,
    pub use_custom_theme: bool,
    pub active_theme: Theme,
    pub engine: Engine,
    pub stats: StatsStore,
    pub sound: SoundManager,
    pub commands: Vec<CommandItem>,

    pub page: Page,
    pub stats_origin: Page,
    pub settings_ui: SettingsUiState,
    pub palette: PaletteState,

    pub layout_cache: LayoutCache,
    pub window_w: f32,
    pub system_text_scale: std::cell::Cell<f32>,
    pub system_fonts: Vec<String>,
    pub active_family: Family,
    pub char_width_ratio: f32,

    pub caret_visible: bool,
    pub ghost_cursor_wpm: f64,
    pub ghost_track: Option<GhostTrack>,
    pub clear_confirming: bool,
    pub toast: Option<ToastState>,
    pub timers: TimerDeadlines,

    pub last_result_is_pb: bool,
    pub last_result_pb_ref: f64,
    pub hover: HoverState,

    pub history_filter: &'static str,
    pub history_limit: usize,
    pub stats_snapshot: StatsSnapshot,
    pub stats_error: Option<String>,

    pub changelog_open: bool,
    pub updater: UpdaterState,
    pub fonts_slot: fonts::FontListSlot,
    pub waker: Option<rune::Waker>,
}

static INITIAL_CONFIG: std::sync::Mutex<Option<Config>> = std::sync::Mutex::new(None);

fn take_initial_config() -> Config {
    INITIAL_CONFIG
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .unwrap_or_else(Config::load_default)
}

fn init_app_state() -> AppState {
    AppState::from_config(take_initial_config())
}

impl AppState {
    pub fn new() -> Self {
        Self::from_config(Config::load_default())
    }

    pub fn from_config(mut config: Config) -> Self {
        let headless = is_headless_invocation();
        let mut changelog_open = false;
        if !headless {
            let current = updater::CURRENT_VERSION;
            if config.last_seen_version.is_empty() {
                config.last_seen_version = current.to_owned();
                if let Err(err) = config.save() {
                    eprintln!("pace: {err}");
                }
            } else if config.last_seen_version != current {
                config.last_seen_version = current.to_owned();
                if let Err(err) = config.save() {
                    eprintln!("pace: {err}");
                }
                if config.show_changelog {
                    changelog_open = true;
                }
            }
        }
        let stats = StatsStore::open_default();
        let startup_toast = stats
            .last_error()
            .map(|err| ToastState::error(err.to_owned()));
        let sound = SoundManager::new(config.sound_click.clone(), config.sound_volume);
        let mut engine = Engine::new(&config.language);
        engine.set_punctuation(config.punctuation, false);
        engine.set_numbers(config.numbers, false);
        engine.difficulty = config.difficulty;
        engine.confidence_mode = config.confidence_mode;
        engine.min_accuracy = config.min_accuracy;
        engine.min_speed = config.min_speed;
        let start_limit = if config.mode == TestMode::Words {
            config.word_limit
        } else {
            config.time_limit
        };
        engine.reset(config.mode, start_limit);
        let window_w = (config.window_width as f32).max(640.0);
        let system_fonts = Vec::new();
        let active_family = fonts::family_for(&config.font_family);
        let char_width_ratio = fonts::measure_char_width_ratio(&config.font_family);

        let colors_path = config.colors_path();
        let colors_stamp = theme::file_stamp(&colors_path);
        let color_overrides = ColorOverrides::load(&colors_path);
        let base_theme = find_theme(&config.theme_id);
        let custom_theme = (!color_overrides.is_empty()).then(|| color_overrides.apply(base_theme));
        let use_custom_theme = custom_theme.is_some();
        let active_theme = custom_theme.unwrap_or(*base_theme);

        let mut state = Self {
            config,
            color_overrides,
            colors_stamp,
            colors_dirty: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            colors_watching: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            custom_theme,
            use_custom_theme,
            active_theme,
            engine,
            stats,
            sound,
            commands: build_commands(&system_fonts, custom_theme.as_ref()),
            page: Page::Typing,
            stats_origin: Page::Typing,
            settings_ui: SettingsUiState::default(),
            palette: PaletteState::default(),
            layout_cache: LayoutCache::default(),
            window_w,
            system_text_scale: std::cell::Cell::new(1.0),
            system_fonts,
            active_family,
            char_width_ratio,
            caret_visible: true,
            ghost_cursor_wpm: 0.0,
            ghost_track: None,
            clear_confirming: false,
            toast: startup_toast,
            timers: TimerDeadlines::default(),
            last_result_is_pb: false,
            last_result_pb_ref: 0.0,
            hover: HoverState::default(),
            history_filter: "all",
            history_limit: 25,
            stats_snapshot: StatsSnapshot::default(),
            stats_error: None,
            changelog_open,
            updater: UpdaterState::default(),
            fonts_slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
            waker: None,
        };
        state.refresh_ghost_cursor();
        state.refresh_layout();
        state
    }

    pub fn theme(&self) -> &Theme {
        &self.active_theme
    }

    pub fn effective_ui_scale(&self) -> f32 {
        self.config.effective_ui_scale(self.system_text_scale.get())
    }

    pub fn arena_width(&self) -> f32 {
        // Match view()'s zoomed coordinate space (window_viewport / zoom, clamped like app_view).
        let view_w = (self.window_w / self.effective_ui_scale()).max(640.0);
        views::typing_arena_width(view_w, self.config.test_width)
    }

    pub fn refresh_ghost_cursor(&mut self) {
        let limit = if self.config.mode == TestMode::Words {
            self.config.word_limit
        } else {
            self.config.time_limit
        };
        self.ghost_cursor_wpm = self.stats.ghost_cursor_wpm(
            self.config.ghost_cursor,
            self.config.ghost_cursor_speed,
            self.config.mode.as_str(),
            limit,
            &self.config.language,
            self.config.punctuation,
            self.config.numbers,
        );
        self.ghost_track = None;
    }

    fn ghost_anchor_at(
        &self,
        target_chars: f64,
        effective_margin: f32,
        char_w: f32,
    ) -> Option<GhostAnchor> {
        let cache = &self.layout_cache;
        let line_pitch = cache.line_pitch;
        let cur_idx = self.engine.current_word_index;
        let correction = self.engine.ghost_correction_chars();
        let mut remaining = target_chars.max(0.0);

        for (l_idx, line) in cache.lines.iter().enumerate() {
            let is_last_line = l_idx + 1 == cache.lines.len();
            let lx = cache.line_x(line, self.config.text_align, effective_margin);
            let ly = l_idx as f32 * line_pitch;
            let space_add = cache.justify_space_add(line, l_idx, self.config.text_align);

            let mut line_chars = 0.0_f64;
            let mut line_rendered_w = 0.0_f32;
            let word_count = line.end_word - line.start_word + 1;
            for (rel_idx, w) in self.engine.words[line.start_word..=line.end_word]
                .iter()
                .enumerate()
            {
                let w_idx = line.start_word + rel_idx;
                let base_len = w.text_char_count();
                let rendered_len = if w_idx < cur_idx {
                    base_len.max(w.typed_char_count())
                } else {
                    base_len
                };
                let is_last_word_in_line = rel_idx + 1 == word_count;
                let trailing_space = if is_last_line && is_last_word_in_line {
                    0.0
                } else {
                    1.0
                };
                line_chars += base_len as f64 + trailing_space;
                line_rendered_w += rendered_len as f32 * char_w;
                if !is_last_word_in_line {
                    line_rendered_w += char_w + space_add;
                }
            }

            if remaining < line_chars || is_last_line {
                let clamped = remaining.min(line_chars);
                let x_end = lx + line_rendered_w;
                let at_or_past_end = is_last_line && remaining >= line_chars;

                // Compute exact X on this line at `clamped` target characters.
                let mut walk = clamped;
                let mut char_offset = 0usize;
                let mut x_now = x_end;
                for (rel_idx, w) in self.engine.words[line.start_word..=line.end_word]
                    .iter()
                    .enumerate()
                {
                    let w_idx = line.start_word + rel_idx;
                    let base_len = w.text_char_count();
                    let rendered_len = if w_idx < cur_idx {
                        base_len.max(w.typed_char_count())
                    } else {
                        base_len
                    };
                    let step = (base_len + 1) as f64;
                    let extra_x = rel_idx as f32 * space_add;
                    if walk < step {
                        let frac = walk.min(base_len as f64) as f32;
                        x_now = lx + (char_offset as f32 + frac) * char_w + extra_x;
                        break;
                    }
                    walk -= step;
                    char_offset += rendered_len + 1;
                }

                let key = GhostKey {
                    line_idx: l_idx,
                    line_x: (lx * 10.0).round() as i32,
                    line_end_x: (x_end * 10.0).round() as i32,
                    line_y: (ly * 10.0).round() as i32,
                    correction,
                };
                return Some(GhostAnchor {
                    line_idx: l_idx,
                    x: if at_or_past_end { x_end } else { x_now },
                    x_end,
                    ly,
                    rem_chars: (line_chars - clamped).max(0.0),
                    at_or_past_end,
                    key,
                });
            }
            remaining -= line_chars;
        }
        None
    }

    pub fn sync_ghost_track(&mut self) {
        self.sync_ghost_track_at(self.engine.elapsed_seconds());
    }

    fn sync_ghost_track_at(&mut self, elapsed: f64) {
        if self.config.ghost_cursor == GhostCursorMode::Off
            || self.ghost_cursor_wpm <= 0.0
            || self.engine.state != EngineState::Running
            || self.layout_cache.lines.is_empty()
        {
            self.ghost_track = None;
            return;
        }
        let arena_w = self.arena_width();
        let remaining_space = arena_w - self.layout_cache.max_line_w;
        let effective_margin = if remaining_space > 0.0 && self.layout_cache.max_line_w > 0.0 {
            (remaining_space / 2.0).floor().max(4.0)
        } else {
            4.0
        };
        let char_w = self
            .layout_cache
            .char_width
            .max(self.config.effective_font_size() as f32 * self.char_width_ratio);
        let chars_per_sec = self.ghost_cursor_wpm / 12.0;
        let correction = self.engine.ghost_correction_chars();
        let target_chars = (elapsed * chars_per_sec).max(0.0) + correction as f64;
        let Some(anchor) = self.ghost_anchor_at(target_chars, effective_margin, char_w) else {
            self.ghost_track = None;
            return;
        };
        let rem_secs = if anchor.at_or_past_end {
            0.0
        } else {
            (anchor.rem_chars / chars_per_sec).max(0.0)
        };

        if let Some(existing) = self.ghost_track.as_mut() {
            let keep = existing.key == anchor.key
                && match existing.settle_at {
                    Some(t) => elapsed < t,
                    None => true,
                };
            if keep {
                existing.next_wrap_secs = match existing.settle_at {
                    Some(t) => (t - elapsed).max(0.02),
                    None => rem_secs,
                };
                return;
            }
        }

        let old = self.ghost_track.take();
        let spc = 1.0 / chars_per_sec;
        let mut transition: Option<(f32, f32, f32, f32, f64)> = None;
        if let Some(old_track) = old.as_ref() {
            if old_track.line_idx == anchor.line_idx
                && old_track.key.correction != anchor.key.correction
                && let Some(next_anchor) =
                    self.ghost_anchor_at(target_chars + 1.0, effective_margin, char_w)
                && next_anchor.line_idx == anchor.line_idx
            {
                transition = Some((
                    old_track.x_at(elapsed),
                    old_track.y_at(elapsed),
                    next_anchor.x,
                    anchor.ly,
                    spc,
                ));
            } else if self.config.smooth_caret
                && old_track.line_idx + 1 == anchor.line_idx
                && old_track.key.correction == anchor.key.correction
                && !anchor.at_or_past_end
                && (old_track.to_x - old_track.x_at(elapsed)).abs() <= char_w * 1.5
                && let Some(next_anchor) = self.ghost_anchor_at(
                    target_chars + GHOST_WRAP_SECS * chars_per_sec,
                    effective_margin,
                    char_w,
                )
                && next_anchor.line_idx == anchor.line_idx
            {
                // Glide diagonally from the end of the previous line to the live spot on the next line.
                transition = Some((
                    old_track.x_at(elapsed),
                    old_track.y_at(elapsed),
                    next_anchor.x,
                    anchor.ly,
                    GHOST_WRAP_SECS,
                ));
            }
        }

        if let Some((from_x, from_y, to_x, to_y, dur_secs)) = transition {
            self.ghost_track = Some(GhostTrack {
                line_idx: anchor.line_idx,
                key: anchor.key,
                next_wrap_secs: dur_secs,
                tween: rune::Tween::linear(
                    [from_x, from_y],
                    [to_x, to_y],
                    Duration::from_secs_f64(dur_secs),
                ),
                from_x,
                to_x,
                from_y,
                to_y,
                start_elapsed: elapsed,
                duration_secs: dur_secs,
                settle_at: Some(elapsed + dur_secs),
            });
            return;
        }

        let dur = if anchor.at_or_past_end {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(rem_secs)
        };
        let start_x = if dur.is_zero() {
            anchor.x_end
        } else {
            anchor.x
        };
        self.ghost_track = Some(GhostTrack {
            line_idx: anchor.line_idx,
            key: anchor.key,
            next_wrap_secs: rem_secs,
            tween: rune::Tween::linear([start_x, anchor.ly], [anchor.x_end, anchor.ly], dur),
            from_x: start_x,
            to_x: anchor.x_end,
            from_y: anchor.ly,
            to_y: anchor.ly,
            start_elapsed: elapsed,
            duration_secs: dur.as_secs_f64(),
            settle_at: None,
        });
    }

    fn next_running_delay(&self) -> Duration {
        let base = self.engine.next_timer_delay();
        if let Some(track) = &self.ghost_track
            && track.next_wrap_secs > 0.0
        {
            base.min(Duration::from_secs_f64(track.next_wrap_secs.max(0.02)))
        } else {
            base
        }
    }

    pub fn refresh_layout(&mut self) {
        let arena_w = self.arena_width();
        let font_size = self.config.effective_font_size();
        self.layout_cache.ensure(
            &self.engine,
            font_size,
            arena_w,
            self.config.text_align,
            self.char_width_ratio,
        );
        self.sync_ghost_track();
    }

    fn save_config(&mut self) {
        if let Err(err) = self.config.save() {
            eprintln!("pace: {err}");
            self.toast = Some(ToastState::error(err));
            self.timers.toast_clear_at = None;
        }
    }

    fn refresh_stats_snapshot(&mut self) -> Option<String> {
        match self.stats.snapshot_for(
            self.history_filter,
            self.history_limit,
            &self.config.language,
            self.config.punctuation,
            self.config.numbers,
        ) {
            Ok(snap) => {
                self.stats_snapshot = snap;
                self.stats_error = None;
                None
            }
            Err(err) => {
                eprintln!("pace: {err}");
                self.stats_error = Some(err.clone());
                Some(err)
            }
        }
    }

    fn refresh_stats_history(&mut self, tx: &mut Tx) {
        match self
            .stats
            .filtered_results(self.history_filter, self.history_limit, 0)
        {
            Ok((history, total_filtered)) => {
                self.stats_snapshot.history = history;
                self.stats_snapshot.total_filtered = total_filtered;
                self.stats_error = None;
            }
            Err(err) => {
                eprintln!("pace: {err}");
                self.stats_error = Some(err.clone());
                self.set_toast(err, ToastKind::Error, tx);
            }
        }
    }

    fn set_toast(&mut self, msg: String, kind: ToastKind, tx: &mut Tx) {
        self.toast = Some(ToastState { message: msg, kind });
        let due = tx.clock() + 4.0;
        self.timers.toast_clear_at = Some(due);
        tx.wake_at(due);
    }

    pub fn dismiss_toast(&mut self) {
        self.toast = None;
        self.timers.toast_clear_at = None;
    }

    pub fn set_show_changelog(&mut self, show: bool) {
        self.config.show_changelog = show;
        self.save_config();
    }

    pub fn open_changelog(&mut self, tx: &mut Tx) {
        self.changelog_open = true;
        tx.animated();
    }

    pub fn close_changelog(&mut self, tx: &mut Tx) {
        self.changelog_open = false;
        self.sync_timers(tx.clock(), tx);
        tx.animated();
    }

    pub fn set_check_updates(&mut self, check: bool) {
        self.config.check_updates = check;
        self.save_config();
    }

    pub fn check_updates_now(&mut self) {
        if self.updater.status == updater::UpdateStatus::Checking
            || matches!(
                self.updater.install_state,
                updater::UpdateInstallState::Updating | updater::UpdateInstallState::Ready { .. }
            )
        {
            return;
        }
        self.updater.status = updater::UpdateStatus::Checking;
        self.updater.dismissed = false;
        updater::spawn_update_check(
            std::sync::Arc::clone(&self.updater.slot),
            self.waker.clone(),
        );
    }

    pub fn check_updates_manual(&mut self, tx: &mut Tx) {
        if self.updater.status == updater::UpdateStatus::Checking {
            return;
        }
        let now = tx.clock();
        self.updater.pending_status = None;
        self.updater.feedback_clear_at = None;
        self.updater.check_started_at = Some(now);
        tx.wake_at(now + UPDATE_CHECK_MIN_SECS);
        self.check_updates_now();
        tx.animated();
    }

    pub fn dismiss_update_popup(&mut self, _tx: &mut Tx) {
        self.updater.dismissed = true;
        self.updater.feedback_clear_at = None;
    }

    pub fn start_self_update(&mut self, tx: &mut Tx) {
        if matches!(
            self.updater.install_state,
            updater::UpdateInstallState::Updating | updater::UpdateInstallState::Ready { .. }
        ) {
            return;
        }
        tx.animated();
        self.updater.install_state = updater::UpdateInstallState::Updating;
        updater::spawn_self_update(
            std::sync::Arc::clone(&self.updater.install_slot),
            self.waker.clone(),
        );
    }

    pub fn restart_after_update(&mut self, tx: &mut Tx) {
        let exe_path = match &self.updater.install_state {
            updater::UpdateInstallState::Ready { exe_path, .. } => exe_path.clone(),
            _ => return,
        };
        match updater::relaunch(&exe_path) {
            Ok(()) => tx.close_window(),
            Err(err) => self.set_toast(err, ToastKind::Error, tx),
        }
    }

    fn current_line(&self) -> usize {
        self.layout_cache
            .word_to_line
            .get(self.engine.current_word_index)
            .copied()
            .unwrap_or_else(|| self.layout_cache.lines.len().saturating_sub(1))
    }

    fn on_caret_line_changed(&mut self, prev_line: usize, next_line: usize, tx: &mut Tx) {
        if self.config.smooth_caret
            && self.config.caret_style == CaretStyle::Block
            && self.engine.state == EngineState::Running
        {
            if next_line != prev_line {
                let due = tx.clock() + 0.105;
                self.timers.block_glyph_ready_at = Some(due);
                tx.wake_at(due);
            } else {
                self.timers.block_glyph_ready_at = None;
            }
        } else {
            self.timers.block_glyph_ready_at = None;
        }
    }

    pub fn sync_timers(&mut self, now: f64, tx: &mut Tx) {
        match self.engine.state {
            EngineState::Idle if self.page == Page::Typing && !self.palette.open => {
                let due = self.timers.next_blink_at.unwrap_or(now + 0.53);
                self.timers.next_blink_at = Some(due);
                self.timers.next_tick_at = None;
                self.timers.fail_restart_at = None;
                tx.wake_at(due);
            }
            EngineState::Running if self.page == Page::Typing && !self.palette.open => {
                self.caret_visible = true;
                self.timers.next_blink_at = None;
                self.timers.fail_restart_at = None;
                let delay = self.next_running_delay();
                let due = now + delay.as_secs_f64();
                self.timers.next_tick_at = Some(due);
                tx.wake_after(delay);
            }
            EngineState::Failed
                if self.page == Page::Typing && !self.palette.open && !self.changelog_open =>
            {
                self.caret_visible = false;
                self.timers.next_blink_at = None;
                self.timers.next_tick_at = None;
                if self.timers.fail_restart_at.is_none() {
                    self.timers.fail_restart_at = Some(now + 1.5);
                }
                if let Some(due) = self.timers.fail_restart_at {
                    tx.wake_at(due);
                }
            }
            _ => {
                self.timers.next_blink_at = None;
                self.timers.next_tick_at = None;
                if self.engine.state != EngineState::Failed || self.page != Page::Typing {
                    self.timers.fail_restart_at = None;
                }
            }
        }
        if let Some(due) = self.timers.clear_reset_at {
            tx.wake_at(due);
        }
        if let Some(due) = self.timers.reset_reset_at {
            tx.wake_at(due);
        }
        if let Some(due) = self.timers.toast_clear_at {
            tx.wake_at(due);
        }
        if let Some(due) = self.timers.pending_geometry_save_at {
            tx.wake_at(due);
        }
        if let Some(due) = self.timers.block_glyph_ready_at {
            tx.wake_at(due);
        }
        if let Some(started) = self.updater.check_started_at {
            tx.wake_at(started + UPDATE_CHECK_MIN_SECS);
        }
    }

    pub fn on_engine_state_transition(&mut self, tx: &mut Tx) {
        match self.engine.state {
            EngineState::Idle => {
                self.caret_visible = true;
                self.ghost_track = None;
                self.timers.block_glyph_ready_at = None;
                self.timers.fail_restart_at = None;
                self.timers.next_blink_at = Some(tx.clock() + 0.53);
                self.timers.next_tick_at = None;
            }
            EngineState::Running => {
                self.caret_visible = true;
                self.sync_ghost_track();
                self.timers.next_blink_at = None;
                self.timers.fail_restart_at = None;
            }
            EngineState::Failed => {
                self.caret_visible = false;
                self.ghost_track = None;
                self.timers.block_glyph_ready_at = None;
                self.timers.next_blink_at = None;
                self.timers.next_tick_at = None;
                self.timers.fail_restart_at = Some(tx.clock() + 1.5);
            }
            EngineState::Completed => {
                self.caret_visible = false;
                self.ghost_track = None;
                self.timers.block_glyph_ready_at = None;
                self.timers.next_blink_at = None;
                self.timers.next_tick_at = None;
                self.timers.fail_restart_at = None;
                self.show_results(tx);
                tx.instant();
            }
        }
        self.sync_timers(tx.clock(), tx);
    }

    fn show_results(&mut self, tx: &mut Tx) {
        self.last_result_is_pb = false;
        self.last_result_pb_ref = 0.0;
        if !self.engine.is_practice {
            match self.stats.record_result(&self.engine) {
                Ok(recorded) => {
                    self.last_result_is_pb = recorded.is_pb;
                    self.last_result_pb_ref = recorded.prev_best_wpm;
                }
                Err(err) => {
                    eprintln!("pace: {err}");
                    self.last_result_is_pb = false;
                    self.last_result_pb_ref = 0.0;
                    self.set_toast(format!("Result not saved: {err}"), ToastKind::Error, tx);
                }
            }
        }
        self.refresh_ghost_cursor();
        self.hover.result_action = None;
        self.hover.chart = None;
        self.page = Page::Results;
    }

    pub fn restart_test(&mut self, tx: &mut Tx) {
        let limit = if self.config.mode == TestMode::Words {
            self.config.word_limit
        } else {
            self.config.time_limit
        };
        self.engine.reset(self.config.mode, limit);
        self.page = Page::Typing;
        self.refresh_layout();
        self.on_engine_state_transition(tx);
        tx.blur();
        tx.instant();
    }

    pub fn repeat_test(&mut self, tx: &mut Tx) {
        self.engine.repeat();
        self.page = Page::Typing;
        self.refresh_layout();
        self.on_engine_state_transition(tx);
        tx.blur();
        tx.instant();
    }

    pub fn practice_errors(&mut self, tx: &mut Tx) {
        let errors = self.engine.error_words();
        if !errors.is_empty() {
            self.engine.start_practice_words(errors);
            self.page = Page::Typing;
            self.refresh_layout();
            self.on_engine_state_transition(tx);
            tx.blur();
            tx.instant();
        }
    }

    pub fn show_stats(&mut self, tx: &mut Tx) {
        self.stats_origin = if self.page == Page::Results {
            Page::Results
        } else {
            Page::Typing
        };
        if self.engine.state == EngineState::Running {
            self.engine.pause();
        }
        self.page = Page::Stats;
        self.hover.heatmap = None;
        if let Some(err) = self.refresh_stats_snapshot() {
            self.set_toast(err, ToastKind::Error, tx);
        }
        self.sync_timers(tx.clock(), tx);
        tx.blur();
        tx.instant();
    }

    fn apply_config_reset(&mut self, tx: &mut Tx) {
        self.refresh_ghost_cursor();
        if self.page == Page::Settings {
            let limit = if self.config.mode == TestMode::Words {
                self.config.word_limit
            } else {
                self.config.time_limit
            };
            self.engine.reset(self.config.mode, limit);
            self.caret_visible = true;
            self.timers.block_glyph_ready_at = None;
            self.timers.fail_restart_at = None;
            self.timers.next_blink_at = None;
            self.timers.next_tick_at = None;
            self.refresh_layout();
            self.sync_timers(tx.clock(), tx);
            tx.instant();
        } else {
            self.restart_test(tx);
        }
    }

    pub fn close_stats(&mut self, tx: &mut Tx) {
        if self.stats_origin == Page::Results {
            self.page = Page::Results;
            self.sync_timers(tx.clock(), tx);
            tx.instant();
        } else {
            self.page = Page::Typing;
            if self.engine.state == EngineState::Running {
                self.engine.resume();
            }
            self.sync_timers(tx.clock(), tx);
            tx.instant();
        }
        self.stats_origin = Page::Typing;
    }

    pub fn show_settings(&mut self, tx: &mut Tx) {
        if self.page == Page::Settings {
            return;
        }
        self.settings_ui.origin = match self.page {
            Page::Results => Page::Results,
            Page::Stats => Page::Stats,
            _ => Page::Typing,
        };
        if self.engine.state == EngineState::Running {
            self.engine.pause();
        }
        self.timers.fail_restart_at = None;
        self.settings_ui.reset_confirming = false;
        self.timers.reset_reset_at = None;
        self.settings_ui.query.clear();
        self.settings_ui.query.focused = false;
        self.settings_ui.category = "general";
        self.settings_ui.dropdown = None;
        self.page = Page::Settings;
        self.sync_timers(tx.clock(), tx);
        tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        tx.blur();
        tx.instant();
    }

    pub fn close_settings(&mut self, tx: &mut Tx) {
        self.settings_ui.reset_confirming = false;
        self.timers.reset_reset_at = None;
        self.settings_ui.query.clear();
        self.settings_ui.query.focused = false;
        self.settings_ui.dropdown = None;
        match self.settings_ui.origin {
            Page::Results => {
                self.page = Page::Results;
                self.sync_timers(tx.clock(), tx);
            }
            Page::Stats => {
                self.page = Page::Stats;
                if let Some(err) = self.refresh_stats_snapshot() {
                    self.set_toast(err, ToastKind::Error, tx);
                }
                self.sync_timers(tx.clock(), tx);
            }
            _ => {
                self.page = Page::Typing;
                if self.engine.state == EngineState::Running {
                    self.engine.resume();
                } else if self.engine.state == EngineState::Idle {
                    self.caret_visible = true;
                    self.timers.next_blink_at = Some(tx.clock() + 0.53);
                }
                self.refresh_layout();
                self.sync_timers(tx.clock(), tx);
            }
        }
        self.settings_ui.origin = Page::Typing;
        tx.blur();
        tx.instant();
    }

    pub fn set_settings_category(&mut self, cat: &'static str, tx: &mut Tx) {
        self.settings_ui.category = cat;
        self.settings_ui.query.clear();
        self.settings_ui.dropdown = None;
        tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        tx.instant();
    }

    pub fn clear_settings_query(&mut self, tx: &mut Tx) {
        self.settings_ui.query.clear();
        self.settings_ui.dropdown = None;
        tx.focus("settings-query", false);
        tx.instant();
    }

    pub fn handle_settings_escape(&mut self, tx: &mut Tx) {
        if self.settings_ui.dropdown.is_some() {
            self.close_settings_dropdown();
        } else if !self.settings_ui.query.text.is_empty() {
            self.clear_settings_query(tx);
        } else if self.settings_ui.query.focused {
            self.settings_ui.query.focused = false;
            tx.blur();
            tx.instant();
        } else {
            self.close_settings(tx);
        }
    }

    pub fn toggle_settings_dropdown(&mut self, id: &'static str) {
        if self.settings_ui.dropdown == Some(id) {
            self.settings_ui.dropdown = None;
        } else {
            self.settings_ui.dropdown = Some(id);
        }
    }

    pub fn close_settings_dropdown(&mut self) {
        self.settings_ui.dropdown = None;
    }

    pub fn toggle_settings(&mut self, tx: &mut Tx) {
        if self.page == Page::Settings {
            self.close_settings(tx);
        } else {
            self.show_settings(tx);
        }
    }

    pub fn click_reset_settings(&mut self, tx: &mut Tx) {
        tx.instant();
        if !self.settings_ui.reset_confirming {
            self.settings_ui.reset_confirming = true;
            let due = tx.clock() + 3.0;
            self.timers.reset_reset_at = Some(due);
            tx.wake_at(due);
            return;
        }
        self.settings_ui.reset_confirming = false;
        self.timers.reset_reset_at = None;
        let path = self.config.path.clone();
        let win_w = self.config.window_width;
        let win_h = self.config.window_height;
        let win_max = self.config.window_maximized;
        let mut defaults = Config::with_defaults(path);
        defaults.window_width = win_w;
        defaults.window_height = win_h;
        defaults.window_maximized = win_max;
        self.config = defaults;
        self.save_config();
        self.active_family = fonts::family_for(&self.config.font_family);
        self.char_width_ratio = fonts::measure_char_width_ratio(&self.config.font_family);

        self.sound.set_pack(&self.config.sound_click);
        self.sound.set_volume(self.config.sound_volume);
        self.engine.change_language(&self.config.language, false);
        self.engine.set_punctuation(self.config.punctuation, false);
        self.engine.set_numbers(self.config.numbers, false);
        self.engine.difficulty = self.config.difficulty;
        self.engine.confidence_mode = self.config.confidence_mode;
        self.engine.min_accuracy = self.config.min_accuracy;
        self.engine.min_speed = self.config.min_speed;
        let limit = if self.config.mode == TestMode::Words {
            self.config.word_limit
        } else {
            self.config.time_limit
        };
        self.engine.reset(self.config.mode, limit);
        self.refresh_layout();

        self.set_toast("Settings reset to defaults".to_owned(), ToastKind::Info, tx);
    }

    pub fn set_history_filter(&mut self, mode: &'static str, tx: &mut Tx) {
        self.history_filter = mode;
        self.history_limit = 25;
        self.refresh_stats_history(tx);
        tx.instant();
    }

    pub fn load_more_history(&mut self, tx: &mut Tx) {
        self.history_limit += 25;
        self.refresh_stats_history(tx);
        tx.instant();
    }

    pub fn export_csv(&mut self, tx: &mut Tx) {
        let (msg, kind) = match self.stats.export_csv() {
            Ok((path, count)) => (
                format!("✓ Exported {count} tests to {}", path.display()),
                ToastKind::Info,
            ),
            Err(err) => (format!("Failed to export CSV: {err}"), ToastKind::Error),
        };
        self.set_toast(msg, kind, tx);
        tx.instant();
    }

    pub fn click_clear_history(&mut self, tx: &mut Tx) {
        tx.instant();
        if !self.clear_confirming {
            self.clear_confirming = true;
            let due = tx.clock() + 3.0;
            self.timers.clear_reset_at = Some(due);
            tx.wake_at(due);
        } else {
            self.clear_confirming = false;
            self.timers.clear_reset_at = None;
            match self.stats.clear_history() {
                Ok(()) => {
                    self.refresh_ghost_cursor();
                    if let Some(err) = self.refresh_stats_snapshot() {
                        self.set_toast(err, ToastKind::Error, tx);
                    } else {
                        self.set_toast("History cleared".to_owned(), ToastKind::Info, tx);
                    }
                }
                Err(err) => {
                    eprintln!("pace: {err}");
                    self.set_toast(err, ToastKind::Error, tx);
                }
            }
        }
    }

    pub fn open_palette(&mut self, tx: &mut Tx) {
        if self.palette.open {
            return;
        }
        if self.page == Page::Typing && self.engine.state == EngineState::Running {
            self.engine.pause();
        }
        self.palette.open = true;
        self.palette.query.clear();
        self.palette.last_query.clear();
        self.palette.selected = 0;
        self.sync_timers(tx.clock(), tx);
        tx.focus("palette-query", false);
        tx.instant();
    }

    pub fn close_palette(&mut self, tx: &mut Tx) {
        if !self.palette.open {
            return;
        }
        self.palette.open = false;
        self.palette.query.clear();
        self.palette.last_query.clear();
        self.palette.selected = 0;
        if self.page == Page::Typing {
            if self.engine.state == EngineState::Running {
                self.engine.resume();
            } else if self.engine.state == EngineState::Idle {
                self.caret_visible = true;
                self.timers.next_blink_at = Some(tx.clock() + 0.53);
            }
        }
        tx.blur();
        tx.instant();
        self.sync_timers(tx.clock(), tx);
    }

    pub fn set_mode(&mut self, mode: TestMode, tx: &mut Tx) {
        self.config.mode = mode;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_word_limit(&mut self, limit: usize, tx: &mut Tx) {
        self.config.mode = TestMode::Words;
        self.config.word_limit = limit;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_time_limit(&mut self, limit: usize, tx: &mut Tx) {
        self.config.mode = TestMode::Time;
        self.config.time_limit = limit;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn toggle_punctuation(&mut self, tx: &mut Tx) {
        let next = !self.engine.punctuation_enabled;
        self.engine.set_punctuation(next, false);
        self.config.punctuation = next;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn toggle_numbers(&mut self, tx: &mut Tx) {
        let next = !self.engine.numbers_enabled;
        self.engine.set_numbers(next, false);
        self.config.numbers = next;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_language(&mut self, lang: &str, tx: &mut Tx) {
        self.engine.change_language(lang, false);
        self.config.language = self.engine.language.to_owned();
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty, tx: &mut Tx) {
        self.engine.difficulty = difficulty;
        self.config.difficulty = difficulty;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_confidence_mode(&mut self, mode: ConfidenceMode, tx: &mut Tx) {
        self.engine.confidence_mode = mode;
        self.config.confidence_mode = mode;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_blind_mode(&mut self, enabled: bool) {
        if self.config.blind_mode == enabled {
            return;
        }
        self.config.blind_mode = enabled;
        self.save_config();
    }

    pub fn set_min_accuracy(&mut self, acc: u32, tx: &mut Tx) {
        self.engine.min_accuracy = acc;
        self.config.min_accuracy = acc;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_min_speed(&mut self, speed: u32, tx: &mut Tx) {
        self.engine.min_speed = speed;
        self.config.min_speed = speed;
        self.save_config();
        self.apply_config_reset(tx);
    }

    pub fn set_theme(&mut self, id: &str) {
        if id == CUSTOM_THEME_ID {
            if self.color_overrides.is_empty() || self.use_custom_theme {
                return;
            }
            let base = find_theme(&self.config.theme_id);
            let custom = self.color_overrides.apply(base);
            self.custom_theme = Some(custom);
            self.use_custom_theme = true;
            self.active_theme = custom;
            return;
        }
        let theme = find_theme(id);
        if !self.use_custom_theme && self.config.theme_id == theme.id {
            return;
        }
        self.use_custom_theme = false;
        self.config.theme_id = theme.id.to_owned();
        self.active_theme = *theme;
        if !self.color_overrides.is_empty() {
            self.custom_theme = Some(self.color_overrides.apply(theme));
        }
        self.save_config();
    }

    pub fn apply_color_overrides(&mut self, new_overrides: ColorOverrides) -> bool {
        if new_overrides == self.color_overrides {
            return false;
        }
        let had_custom = self.custom_theme.is_some();
        self.color_overrides = new_overrides;
        if new_overrides.is_empty() {
            self.custom_theme = None;
            if self.use_custom_theme {
                self.use_custom_theme = false;
                self.active_theme = *find_theme(&self.config.theme_id);
            }
        } else {
            let base = find_theme(&self.config.theme_id);
            let custom = new_overrides.apply(base);
            self.custom_theme = Some(custom);
            if self.use_custom_theme || !had_custom {
                self.use_custom_theme = true;
                self.active_theme = custom;
            }
        }
        self.commands = build_commands(&self.system_fonts, self.custom_theme.as_ref());
        true
    }

    pub fn reload_colors_if_changed(&mut self) -> bool {
        let path = self.config.colors_path();
        let stamp = theme::file_stamp(&path);
        if stamp == self.colors_stamp {
            return false;
        }
        self.colors_stamp = stamp;
        let new_overrides = if stamp.is_some() {
            ColorOverrides::load(&path)
        } else {
            ColorOverrides::default()
        };
        self.apply_color_overrides(new_overrides)
    }

    pub fn next_theme(&mut self) {
        if self.custom_theme.is_some() {
            let list = themes();
            if self.use_custom_theme {
                self.set_theme(list[0].id);
            } else if self.config.theme_id == list[list.len() - 1].id {
                self.set_theme(CUSTOM_THEME_ID);
            } else {
                let next = next_theme_id(&self.config.theme_id);
                self.set_theme(next);
            }
            return;
        }
        let next = next_theme_id(&self.config.theme_id);
        self.set_theme(next);
    }

    pub fn set_smooth_caret(&mut self, enabled: bool) {
        self.config.smooth_caret = enabled;
        self.save_config();
    }

    pub fn set_caret_style(&mut self, style: CaretStyle) {
        self.config.caret_style = style;
        self.save_config();
    }

    pub fn set_ghost_cursor(&mut self, mode: GhostCursorMode) {
        self.config.ghost_cursor = mode;
        self.refresh_ghost_cursor();
        self.save_config();
    }

    pub fn set_ghost_cursor_speed(&mut self, speed: u32) {
        self.config.ghost_cursor_speed = speed.clamp(10, 300);
        self.refresh_ghost_cursor();
        self.save_config();
    }

    pub fn set_ghost_cursor_style(&mut self, style: CaretStyle) {
        self.config.ghost_cursor_style = style;
        self.save_config();
    }

    pub fn set_font_size(&mut self, size: u32, save: bool) {
        let (changed, should_save) = apply_font_size(&mut self.config, size, save);
        if should_save {
            self.save_config();
        }
        if changed {
            self.refresh_layout();
        }
    }

    pub fn increase_font_size(&mut self) {
        let cur = self.config.effective_font_size();
        if let Some(&next) = PRESET_FONT_SIZES.iter().find(|&&sz| sz > cur) {
            self.set_font_size(next, true);
        }
    }

    pub fn decrease_font_size(&mut self) {
        let cur = self.config.effective_font_size();
        if let Some(&prev) = PRESET_FONT_SIZES.iter().rev().find(|&&sz| sz < cur) {
            self.set_font_size(prev, true);
        }
    }

    pub fn set_text_align(&mut self, align: TextAlign) {
        self.config.text_align = align;
        self.save_config();
        self.refresh_layout();
    }

    pub fn set_test_width(&mut self, width: TestWidth) {
        self.config.test_width = width;
        self.save_config();
        self.refresh_layout();
    }

    pub fn set_sound_pack(&mut self, pack: &str) {
        self.sound.set_pack(pack);
        self.config.sound_click = pack.to_owned();
        self.save_config();
        if pack != "off" {
            self.sound.play_click();
        }
    }

    pub fn set_sound_volume(&mut self, percent: u32, save: bool) {
        let mut cur_vol = self.sound.volume;
        let update = apply_sound_volume(&mut self.config, &mut cur_vol, percent, save);
        self.sound.set_volume(cur_vol);
        if update.should_save {
            self.save_config();
        }
        if update.preview_click {
            self.sound.play_click();
        }
    }

    pub fn set_ui_scale(&mut self, percent: u32) {
        let val = if percent == 0 {
            0
        } else {
            percent.clamp(75, 200)
        };
        self.config.ui_scale = val;
        self.refresh_layout();
        self.save_config();
    }

    pub fn set_show_keytips(&mut self, show: bool) {
        self.config.show_keytips = show;
        self.save_config();
    }

    pub fn set_transparent_bg(&mut self, enabled: bool) {
        self.config.transparent_bg = enabled;
        self.save_config();
    }

    pub fn set_bg_opacity(&mut self, pct: u32, save: bool) {
        let clamped = pct.clamp(config::MIN_BG_OPACITY, config::MAX_BG_OPACITY);
        self.config.bg_opacity = clamped;
        if save {
            self.save_config();
        }
    }

    pub fn set_font_family(&mut self, name: &str) {
        let clean = fonts::sanitize_font_name(name);
        if self.config.font_family == clean {
            return;
        }
        self.config.font_family = clean;
        self.active_family = fonts::family_for(&self.config.font_family);
        self.char_width_ratio = fonts::measure_char_width_ratio(&self.config.font_family);
        self.save_config();
        self.refresh_layout();
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let system_scale = cx.system_text_scale();
    s.system_text_scale.set(system_scale);
    let scale = s.config.effective_ui_scale(system_scale);
    cx.zoom(scale);
    let insets = cx.chrome_insets();
    let maximized = cx.is_maximized();
    views::app_view(s, cx.window_size(), system_scale, insets, maximized)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VolumeUpdate {
    should_save: bool,
    preview_click: bool,
}

fn apply_font_size(config: &mut Config, size: u32, save: bool) -> (bool, bool) {
    let changed = config.font_size != size;
    config.font_size = size;
    (changed, save)
}

fn apply_sound_volume(
    config: &mut Config,
    current_volume: &mut f64,
    percent: u32,
    save: bool,
) -> VolumeUpdate {
    let clamped = percent.min(100);
    let vol = clamped as f64 / 100.0;
    let changed = (*current_volume * 100.0).round() as u32 != clamped
        || (config.sound_volume * 100.0).round() as u32 != clamped;
    *current_volume = vol;
    config.sound_volume = vol;
    VolumeUpdate {
        should_save: save,
        preview_click: changed && clamped > 0,
    }
}

fn is_headless_invocation() -> bool {
    std::env::args().any(|a| a == "--scene" || a == "--snap")
}

fn setup(s: &mut AppState, waker: rune::Waker) {
    s.waker = Some(waker.clone());
    s.sound.set_waker(waker.clone());
    if !is_headless_invocation() {
        theme::spawn_colors_watcher(
            s.config.colors_path(),
            std::sync::Arc::clone(&s.colors_dirty),
            std::sync::Arc::clone(&s.colors_watching),
            waker.clone(),
        );
    }
    fonts::spawn_list_system_mono_fonts(std::sync::Arc::clone(&s.fonts_slot), Some(waker));
    if s.config.check_updates && !is_headless_invocation() {
        s.check_updates_now();
    }
}

const UPDATE_CHECK_MIN_SECS: f64 = 0.70;
const UPDATE_FEEDBACK_SECS: f64 = 2.5;
const COLORS_RELOAD_INTERVAL_SECS: f64 = 1.0;

fn apply_update_status(s: &mut AppState, status: updater::UpdateStatus, now: f64, tx: &mut Tx) {
    let was_manual = s.updater.check_started_at.is_some();
    s.updater.check_started_at = None;
    s.updater.pending_status = None;
    if was_manual && !matches!(status, updater::UpdateStatus::Available(_)) {
        let due = now + UPDATE_FEEDBACK_SECS;
        s.updater.feedback_clear_at = Some(due);
        tx.wake_at(due);
    } else {
        s.updater.feedback_clear_at = None;
    }
    s.updater.status = status;
    tx.animated();
}

fn poll(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;

    if let Some(loaded_fonts) = s
        .fonts_slot
        .try_lock()
        .ok()
        .and_then(|mut slot| slot.take())
    {
        s.system_fonts = loaded_fonts;
        s.commands = build_commands(&s.system_fonts, s.custom_theme.as_ref());
        changed = true;
    }

    let new_update = s
        .updater
        .slot
        .try_lock()
        .ok()
        .and_then(|mut slot| slot.take());
    if let Some(status) = new_update {
        if let Some(started) = s.updater.check_started_at
            && now < started + UPDATE_CHECK_MIN_SECS
        {
            s.updater.pending_status = Some(status);
            tx.wake_at(started + UPDATE_CHECK_MIN_SECS);
        } else {
            apply_update_status(s, status, now, tx);
            changed = true;
        }
    }

    if let Some(started) = s.updater.check_started_at
        && now >= started + UPDATE_CHECK_MIN_SECS
        && let Some(status) = s.updater.pending_status.take()
    {
        apply_update_status(s, status, now, tx);
        changed = true;
    }

    let install_update = s
        .updater
        .install_slot
        .try_lock()
        .ok()
        .and_then(|mut slot| slot.take());
    if let Some(state) = install_update {
        if let updater::UpdateInstallState::Failed(ref err) = state {
            s.set_toast(format!("Update failed: {err}"), ToastKind::Error, tx);
        }
        s.updater.install_state = state;
        tx.animated();
        changed = true;
    }

    if let Some(due) = s.timers.block_glyph_ready_at
        && now >= due
    {
        s.timers.block_glyph_ready_at = None;
        changed = true;
    }

    if let Some(due) = s.timers.clear_reset_at
        && now >= due
    {
        s.clear_confirming = false;
        s.timers.clear_reset_at = None;
        changed = true;
    }

    if let Some(due) = s.timers.reset_reset_at
        && now >= due
    {
        s.settings_ui.reset_confirming = false;
        s.timers.reset_reset_at = None;
        changed = true;
    }

    if expire_toast_at(&mut s.toast, &mut s.timers.toast_clear_at, now) {
        changed = true;
    }

    if let Some(due) = s.updater.feedback_clear_at
        && now >= due
    {
        s.updater.feedback_clear_at = None;
        tx.animated();
        changed = true;
    }

    if let Some(due) = s.timers.pending_geometry_save_at
        && now >= due
    {
        s.timers.pending_geometry_save_at = None;
        s.save_config();
    }

    if s.colors_dirty
        .swap(false, std::sync::atomic::Ordering::AcqRel)
        && s.reload_colors_if_changed()
    {
        changed = true;
    }

    if !is_headless_invocation() && !s.colors_watching.load(std::sync::atomic::Ordering::Acquire) {
        if let Some(due) = s.timers.next_colors_check_at {
            if now >= due {
                let next = now + COLORS_RELOAD_INTERVAL_SECS;
                s.timers.next_colors_check_at = Some(next);
                tx.wake_at(next);
                if s.reload_colors_if_changed() {
                    changed = true;
                }
            } else {
                tx.wake_at(due);
            }
        } else {
            let next = now + COLORS_RELOAD_INTERVAL_SECS;
            s.timers.next_colors_check_at = Some(next);
            tx.wake_at(next);
        }
    }

    if let Some(due) = s.timers.fail_restart_at
        && now >= due
        && s.engine.state == EngineState::Failed
        && s.page == Page::Typing
        && !s.palette.open
        && !s.changelog_open
    {
        s.timers.fail_restart_at = None;
        s.restart_test(tx);
        return true;
    }

    if s.page == Page::Typing && !s.palette.open {
        if s.engine.state == EngineState::Idle {
            if let Some(due) = s.timers.next_blink_at {
                if now >= due {
                    s.caret_visible = !s.caret_visible;
                    s.timers.next_blink_at = Some(now + 0.53);
                    tx.wake_after(Duration::from_millis(530));
                    changed = true;
                } else {
                    tx.wake_at(due);
                }
            } else {
                let due = now + 0.53;
                s.timers.next_blink_at = Some(due);
                tx.wake_at(due);
            }
        } else if s.engine.state == EngineState::Running {
            let state_changed = s.engine.tick();
            if state_changed {
                s.on_engine_state_transition(tx);
                return true;
            }
            s.refresh_layout();
            let delay = s.next_running_delay();
            s.timers.next_tick_at = Some(now + delay.as_secs_f64());
            tx.wake_after(delay);
            changed = true;
        }
    }

    changed
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.alt || ev.mods.logo {
        return false;
    }

    if ev.key == Key::Tab && ev.mods.shift && !s.palette.open {
        s.next_theme();
        tx.instant();
        return true;
    }

    let is_tab_toggle = ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.shift;
    let is_cmd_k = ev.is_command('k');
    if (is_tab_toggle && (s.palette.open || (s.page != Page::Settings && !s.changelog_open)))
        || (is_cmd_k && (s.palette.open || !s.changelog_open))
    {
        if s.palette.open {
            s.close_palette(tx);
        } else {
            s.open_palette(tx);
        }
        return true;
    }

    if s.palette.open {
        if ev.key == Key::Escape {
            s.close_palette(tx);
            return true;
        }
        return false;
    }

    if s.changelog_open {
        if ev.key == Key::Escape || ev.key == Key::Enter {
            s.close_changelog(tx);
            return true;
        }
        return true;
    }

    if ev.is_command(',') && !s.palette.open {
        s.toggle_settings(tx);
        return true;
    }

    if ev.mods.ctrl {
        match &ev.key {
            Key::Command('=') | Key::Command('+') => {
                s.increase_font_size();
                return true;
            }
            Key::Command('-') | Key::Command('_') => {
                s.decrease_font_size();
                return true;
            }
            Key::Command('0') => {
                s.set_font_size(0, true);
                return true;
            }
            _ => {}
        }
    }

    if s.page == Page::Settings {
        if ev.key == Key::Escape {
            s.handle_settings_escape(tx);
            return true;
        }
        if !ev.mods.ctrl
            && !s.settings_ui.query.focused
            && matches!(&ev.key, Key::Text(t) if t == "/")
        {
            s.close_settings_dropdown();
            tx.focus("settings-query", false);
            tx.instant();
            return true;
        }
        return false;
    }

    if s.page == Page::Stats {
        if ev.key == Key::Escape || matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("s")) {
            s.close_stats(tx);
            return true;
        }
        return false;
    }

    if s.page == Page::Results {
        return match &ev.key {
            Key::Enter => {
                s.repeat_test(tx);
                true
            }
            Key::Escape => {
                s.restart_test(tx);
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("s") => {
                s.show_stats(tx);
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("p") => {
                s.practice_errors(tx);
                true
            }
            _ => false,
        };
    }

    if s.engine.state == EngineState::Failed {
        return match &ev.key {
            Key::Enter => {
                s.repeat_test(tx);
                true
            }
            Key::Escape => {
                s.restart_test(tx);
                true
            }
            Key::Text(t) if t == " " => {
                s.restart_test(tx);
                true
            }
            _ => true,
        };
    }

    if ev.key == Key::Escape {
        s.restart_test(tx);
        return true;
    }

    if ev.key == Key::Backspace {
        let was_running = s.engine.state == EngineState::Running;
        let prev_line = s.current_line();
        let changed = s.engine.handle_backspace(ev.mods.ctrl);
        if was_running {
            s.sound.play_click();
        }
        s.refresh_layout();
        let next_line = s.current_line();
        if changed {
            s.on_engine_state_transition(tx);
        } else {
            s.on_caret_line_changed(prev_line, next_line, tx);
        }
        return true;
    }

    if ev.mods.ctrl {
        return false;
    }

    if let Key::Text(ref txt) = ev.key {
        let prev_line = s.current_line();
        let mut handled = false;
        let mut changed = false;
        for c in txt.chars() {
            if c >= ' ' && c != '\x7f' {
                if s.engine.handle_key(c) {
                    changed = true;
                }
                handled = true;
            }
        }
        if handled {
            if s.engine.state == EngineState::Running || changed {
                s.sound.play_click();
            }
            s.refresh_layout();
            let next_line = s.current_line();
            if changed {
                s.on_engine_state_transition(tx);
            } else {
                s.on_caret_line_changed(prev_line, next_line, tx);
                s.sync_timers(tx.clock(), tx);
            }
            return true;
        }
    }

    false
}

fn scene_results(s: &mut AppState) {
    s.config.mode = TestMode::Words;
    s.config.word_limit = 10;
    s.config.punctuation = false;
    s.config.numbers = false;
    s.engine.set_punctuation(false, false);
    s.engine.set_numbers(false, false);
    s.engine.reset(TestMode::Words, 10);
    let t0 = std::time::Instant::now();
    for i in 0..s.engine.words.len() {
        let word = s.engine.words[i].text.to_string();
        let step_ms = (i as u64) * 520;
        for (j, c) in word.chars().enumerate() {
            let ch = if i == 2 && j == 0 { 'x' } else { c };
            s.engine
                .handle_key_at(ch, t0 + Duration::from_millis(step_ms + j as u64 * 70));
        }
        if i + 1 < s.engine.words.len() {
            s.engine
                .handle_key_at(' ', t0 + Duration::from_millis(step_ms + 420));
        }
        s.engine.tick_at(t0 + Duration::from_millis(step_ms + 500));
    }
    s.engine.finish_test_at(t0 + Duration::from_millis(5600));
    s.last_result_is_pb = true;
    s.last_result_pb_ref = 72.5;
    s.page = Page::Results;
}

fn scene_typing_wrap(s: &mut AppState) {
    s.engine.reset(TestMode::Words, 50);
    s.refresh_layout();
    let target_word = s.layout_cache.lines.get(2).map_or(10, |l| l.start_word + 1);
    let t0 = std::time::Instant::now();
    for i in 0..target_word.min(s.engine.words.len()) {
        let word = s.engine.words[i].text.to_string();
        let step_ms = (i as u64) * 400;
        for (j, c) in word.chars().enumerate() {
            let ch = if i == 3 && j == 1 { 'z' } else { c };
            s.engine
                .handle_key_at(ch, t0 + Duration::from_millis(step_ms + j as u64 * 50));
        }
        s.engine
            .handle_key_at(' ', t0 + Duration::from_millis(step_ms + 320));
    }
    // Type half of the active word plus an extra overflow character on a previous word check
    if let Some(cur) = s.engine.current_word() {
        let half: Vec<char> = cur.text.chars().take(2).collect();
        for c in half {
            s.engine.handle_key(c);
        }
    }
    s.caret_visible = true;
    s.page = Page::Typing;
    s.refresh_layout();
}

fn scene_stats(s: &mut AppState) {
    s.refresh_stats_snapshot();
    s.page = Page::Stats;
}

fn scene_palette(s: &mut AppState) {
    s.palette.open = true;
    s.palette.query.insert("theme");
    s.palette.selected = 0;
}

fn scene_settings(s: &mut AppState) {
    s.page = Page::Settings;
}

fn scene_settings_about(s: &mut AppState) {
    s.settings_ui.category = "about";
    s.page = Page::Settings;
}

fn scene_changelog(s: &mut AppState) {
    s.changelog_open = true;
}

fn scene_update_popup(s: &mut AppState) {
    s.updater.status = updater::UpdateStatus::Available(updater::ReleaseInfo {
        version: "0.2.0".to_owned(),
        tag: "v0.2.0".to_owned(),
        html_url: "https://github.com/fahadshahbaz/pace/releases/tag/v0.2.0".to_owned(),
    });
    s.updater.dismissed = false;
}

fn print_help() {
    println!(
        "pace {} - minimalist, keyboard-centric typing test

Usage:
  pace                Launch the app
  pace update         Update to the latest Linux release
  pace -v, --version  Print version
  pace -h, --help     Show this help message",
        updater::CURRENT_VERSION
    );
}

fn logical_window_size(physical_size: (u32, u32), scale_factor: f64) -> Option<(i32, i32)> {
    if physical_size.0 == 0 || physical_size.1 == 0 {
        return None;
    }
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return None;
    }
    let w = ((physical_size.0 as f64) / scale_factor).round() as i32;
    let h = ((physical_size.1 as f64) / scale_factor).round() as i32;
    Some((w.clamp(640, 7680), h.clamp(480, 4320)))
}

fn on_window_geometry(s: &mut AppState, geo: rune::WindowGeometry, tx: &mut Tx) -> bool {
    let mut cfg_changed = false;
    let mut view_changed = false;

    if s.config.window_maximized != geo.maximized && !geo.full_screen {
        s.config.window_maximized = geo.maximized;
        cfg_changed = true;
    }

    if let Some((w, h)) = logical_window_size(geo.physical_size, geo.scale_factor) {
        let new_wf = w as f32;
        if (s.window_w - new_wf).abs() >= 1.0 {
            s.window_w = new_wf;
            s.refresh_layout();
            view_changed = true;
        }
        if !geo.maximized
            && !geo.full_screen
            && (s.config.window_width != w || s.config.window_height != h)
        {
            s.config.window_width = w;
            s.config.window_height = h;
            cfg_changed = true;
        }
    }

    if cfg_changed {
        let due = tx.clock() + 0.6;
        s.timers.pending_geometry_save_at = Some(due);
        tx.wake_at(due);
    }

    if view_changed || cfg_changed {
        tx.instant();
    }

    view_changed
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first() {
        match first.as_str() {
            "--version" | "-V" | "-v" | "version" => {
                println!("pace {}", updater::CURRENT_VERSION);
                return;
            }
            "--help" | "-h" | "help" => {
                print_help();
                return;
            }
            "update" => {
                if let Err(err) = updater::run_cli_update() {
                    eprintln!("error: {err}");
                    std::process::exit(1);
                }
                return;
            }
            _ => {}
        }
    }

    let cfg = Config::load_default();
    let w = (cfg.window_width as f32).clamp(640.0, 2560.0);
    let h = (cfg.window_height as f32).clamp(480.0, 1440.0);
    let maximized = cfg.window_maximized;
    if let Ok(mut slot) = INITIAL_CONFIG.lock() {
        *slot = Some(cfg);
    }
    let spec = AppSpec::<AppState> {
        title: "pace".into(),
        size: (w, h),
        min_size: Some((640.0, 480.0)),
        init: init_app_state,
        view,
        scenes: &[
            ("typing", |_| {}),
            ("typing-wrap", scene_typing_wrap),
            ("results", scene_results),
            ("stats", scene_stats),
            ("palette", scene_palette),
            ("settings", scene_settings),
            ("settings-about", scene_settings_about),
            ("changelog", scene_changelog),
            ("update-popup", scene_update_popup),
        ],
        fonts: &[],
        families: (fonts::DEFAULT_FONT_STACK, fonts::DEFAULT_FONT_STACK),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
    };
    let titlebar = rune::Titlebar::new(views::TITLEBAR_HEIGHT)
        .own_frame(true)
        .controls(!cfg!(target_os = "linux"));
    rune::set_app_id("pace");
    rune::App::new(spec)
        .app_id("pace")
        .transparent(true)
        .titlebar(titlebar)
        .color_scheme(rune::ColorScheme::Dark)
        .maximized(maximized)
        .on_window_geometry(on_window_geometry)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_window_size_should_convert_and_clamp_valid_geometry() {
        assert_eq!(logical_window_size((1280, 720), 1.0), Some((1280, 720)));
        assert_eq!(logical_window_size((1600, 900), 1.25), Some((1280, 720)));
        assert_eq!(logical_window_size((300, 200), 1.0), Some((640, 480)));
        assert_eq!(logical_window_size((0, 720), 1.0), None);
        assert_eq!(logical_window_size((1280, 720), 0.0), None);
        assert_eq!(logical_window_size((1280, 720), f64::NAN), None);
    }

    #[test]
    fn deferred_font_size_and_volume_updates_should_only_save_when_requested() {
        let mut cfg = Config::with_defaults(std::path::PathBuf::from("/tmp/unused-slider.ini"));

        assert_eq!(apply_font_size(&mut cfg, 36, false), (true, false));
        assert_eq!(cfg.font_size, 36);
        assert_eq!(apply_font_size(&mut cfg, 36, true), (false, true));
        assert_eq!(cfg.font_size, 36);

        let mut cur_vol = 0.5;
        let first_move = apply_sound_volume(&mut cfg, &mut cur_vol, 75, false);
        assert_eq!(
            first_move,
            VolumeUpdate {
                should_save: false,
                preview_click: true,
            }
        );
        assert!((cfg.sound_volume - 0.75).abs() < f64::EPSILON);

        let repeated_move = apply_sound_volume(&mut cfg, &mut cur_vol, 75, false);
        assert_eq!(
            repeated_move,
            VolumeUpdate {
                should_save: false,
                preview_click: false,
            }
        );

        let release = apply_sound_volume(&mut cfg, &mut cur_vol, 75, true);
        assert_eq!(
            release,
            VolumeUpdate {
                should_save: true,
                preview_click: false,
            }
        );

        let muted = apply_sound_volume(&mut cfg, &mut cur_vol, 0, true);
        assert_eq!(
            muted,
            VolumeUpdate {
                should_save: true,
                preview_click: false,
            }
        );
    }

    #[test]
    fn live_color_overrides_reload_should_respect_active_selection() {
        let dir = std::env::temp_dir().join(format!("pace-live-colors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.ini");
        let colors_path = Config::colors_path_for(&cfg_path);

        let mut cfg = Config::with_defaults(cfg_path);
        cfg.theme_id = "nord".to_owned();
        let base = *find_theme("nord");
        let mut state = AppState {
            config: cfg,
            color_overrides: ColorOverrides::default(),
            colors_stamp: None,
            colors_dirty: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            colors_watching: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            custom_theme: None,
            use_custom_theme: false,
            active_theme: base,
            engine: Engine::new("english_200"),
            stats: StatsStore::open_memory(),
            sound: SoundManager::new("off".to_owned(), 0.0),
            commands: build_commands(&[], None),
            page: Page::Typing,
            stats_origin: Page::Typing,
            settings_ui: SettingsUiState::default(),
            palette: PaletteState::default(),
            layout_cache: LayoutCache::default(),
            window_w: 1000.0,
            system_text_scale: std::cell::Cell::new(1.0),
            system_fonts: Vec::new(),
            active_family: Family::Mono,
            char_width_ratio: fonts::DEFAULT_CHAR_WIDTH_RATIO,
            caret_visible: true,
            ghost_cursor_wpm: 0.0,
            ghost_track: None,
            clear_confirming: false,
            toast: None,
            timers: TimerDeadlines::default(),
            last_result_is_pb: false,
            last_result_pb_ref: 0.0,
            hover: HoverState::default(),
            history_filter: "all",
            history_limit: 25,
            stats_snapshot: StatsSnapshot::default(),
            stats_error: None,
            changelog_open: false,
            updater: UpdaterState::default(),
            fonts_slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
            waker: None,
        };

        // Writing colors.ini for the first time activates Custom immediately.
        std::fs::write(&colors_path, "bg = #101218\naccent = #7aa2f7\n").unwrap();
        assert!(state.reload_colors_if_changed());
        assert!(state.use_custom_theme);
        assert_eq!(state.active_theme.id, CUSTOM_THEME_ID);
        // Repeating with no file change is a no-op.
        assert!(!state.reload_colors_if_changed());

        // Switching to a built-in theme keeps the user's choice when colors.ini updates.
        state.set_theme("nord");
        assert!(!state.use_custom_theme);
        assert_eq!(state.active_theme.id, "nord");
        std::fs::write(&colors_path, "bg = #181a24\naccent = #ff8800\n# updated\n").unwrap();
        assert!(state.reload_colors_if_changed());
        assert!(!state.use_custom_theme);
        assert_eq!(state.active_theme.id, "nord");
        assert!(state.custom_theme.is_some());

        // Switching back to Custom picks up the refreshed palette.
        state.set_theme(CUSTOM_THEME_ID);
        assert!(state.use_custom_theme);
        assert_eq!(state.active_theme.id, CUSTOM_THEME_ID);

        // Removing colors.ini falls back cleanly to the configured built-in theme.
        std::fs::remove_file(&colors_path).unwrap();
        assert!(state.reload_colors_if_changed());
        assert!(!state.use_custom_theme);
        assert_eq!(state.active_theme.id, "nord");
        assert!(state.custom_theme.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn make_test_state(cfg: Config) -> AppState {
        let theme = *find_theme(&cfg.theme_id);
        let engine = Engine::new(&cfg.language);
        AppState {
            config: cfg,
            color_overrides: ColorOverrides::default(),
            colors_stamp: None,
            colors_dirty: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            colors_watching: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            custom_theme: None,
            use_custom_theme: false,
            active_theme: theme,
            engine,
            stats: StatsStore::open_memory(),
            sound: SoundManager::new("off".to_owned(), 0.0),
            commands: build_commands(&[], None),
            page: Page::Typing,
            stats_origin: Page::Typing,
            settings_ui: SettingsUiState::default(),
            palette: PaletteState::default(),
            layout_cache: LayoutCache::default(),
            window_w: 1200.0,
            system_text_scale: std::cell::Cell::new(1.0),
            system_fonts: Vec::new(),
            active_family: Family::Mono,
            char_width_ratio: fonts::DEFAULT_CHAR_WIDTH_RATIO,
            caret_visible: true,
            ghost_cursor_wpm: 0.0,
            ghost_track: None,
            clear_confirming: false,
            toast: None,
            timers: TimerDeadlines::default(),
            last_result_is_pb: false,
            last_result_pb_ref: 0.0,
            hover: HoverState::default(),
            history_filter: "all",
            history_limit: 25,
            stats_snapshot: StatsSnapshot::default(),
            stats_error: None,
            changelog_open: false,
            updater: UpdaterState::default(),
            fonts_slot: std::sync::Arc::new(std::sync::Mutex::new(None)),
            waker: None,
        }
    }

    #[test]
    fn arena_width_should_match_zoomed_view_space() {
        let mut cfg = Config::with_defaults(std::path::PathBuf::from("/tmp/unused-zoom.ini"));
        cfg.ui_scale = 125;
        cfg.test_width = TestWidth::Wide;
        let mut state = make_test_state(cfg);

        // Floating window: 1200 / 1.25 = 960 view points -> arena 800 (matches typing_page).
        state.window_w = 1200.0;
        assert!((state.arena_width() - 800.0).abs() < 1e-3);

        // Full width: 1536 / 1.25 = 1228.8 view points -> arena 1068.8 (not capped at 1280).
        state.window_w = 1536.0;
        assert!((state.arena_width() - 1068.8).abs() < 1e-3);

        // Narrow window clamps zoomed view width to 640 just like app_view().
        state.window_w = 700.0;
        assert!((state.arena_width() - 480.0).abs() < 1e-3);

        // Auto scale follows recorded system_text_scale.
        state.config.ui_scale = 0;
        state.system_text_scale.set(1.5);
        state.window_w = 1500.0;
        assert!((state.arena_width() - 840.0).abs() < 1e-3);
    }

    #[test]
    fn ghost_track_should_glide_across_line_wrap_when_smooth_caret_enabled() {
        let mut cfg = Config::with_defaults(std::path::PathBuf::from("/tmp/unused-ghost.ini"));
        cfg.ghost_cursor = GhostCursorMode::Custom;
        cfg.ghost_cursor_speed = 60;
        cfg.font_size = 42;
        cfg.ui_scale = 125;
        cfg.test_width = TestWidth::Wide;
        cfg.text_align = TextAlign::Justify;
        cfg.smooth_caret = true;

        let mut state = make_test_state(cfg);
        state.engine.reset(TestMode::Words, 50);
        state.window_w = 1200.0;
        state.ghost_cursor_wpm = 60.0; // 5 chars/sec
        state.engine.state = EngineState::Running;
        state.refresh_layout();
        assert!(state.layout_cache.lines.len() >= 3);

        // Layout cache must match the exact zoomed arena width that typing_page renders.
        assert!(state.layout_cache.matches(
            &state.engine,
            state.config.effective_font_size(),
            views::typing_arena_width(1200.0 / 1.25, TestWidth::Wide),
            state.config.text_align,
            state.char_width_ratio,
        ));

        state.sync_ghost_track_at(0.0);
        let line0 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line0.line_idx, 0);
        let wrap_at = line0.next_wrap_secs;
        assert!(wrap_at > 0.0);

        // Advancing right to the end of line 0 triggers a smooth cross-line glide from line 0 end to line 1.
        state.sync_ghost_track_at(wrap_at + 0.001);
        let wrap_track = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(wrap_track.line_idx, 1);
        assert!((wrap_track.from_x - line0.to_x).abs() < 1e-3);
        assert!((wrap_track.from_y - line0.to_y).abs() < 1e-3);
        assert!(wrap_track.to_y > line0.to_y);
        assert!(wrap_track.settle_at.is_some());

        // After the wrap glide settles, the track resumes steady horizontal gliding along line 1.
        state.sync_ghost_track_at(wrap_at + 0.001 + GHOST_WRAP_SECS);
        let line1 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line1.line_idx, 1);
        assert!((line1.from_y - wrap_track.to_y).abs() < 1e-3);
        assert!((line1.to_y - line1.from_y).abs() < 1e-3);
        assert!((line1.from_x - wrap_track.to_x).abs() < 1.0);
        assert!(line1.settle_at.is_none());

        // Turning smooth_caret off snaps directly to line 2 on wrap.
        state.config.smooth_caret = false;
        let wrap_at_2 = wrap_at + 0.001 + GHOST_WRAP_SECS + line1.next_wrap_secs + 0.001;
        state.sync_ghost_track_at(wrap_at_2);
        let line2 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line2.line_idx, 2);
        assert!((line2.from_y - line2.to_y).abs() < 1e-3);
        assert!(line2.settle_at.is_none());

        // Narrowing the window mid-line snaps cleanly rather than gliding diagonally from a stale end.
        state.config.smooth_caret = true;
        state.window_w = 1000.0;
        state.layout_cache.ensure(
            &state.engine,
            state.config.effective_font_size(),
            state.arena_width(),
            state.config.text_align,
            state.char_width_ratio,
        );
        state.sync_ghost_track_at(wrap_at_2 + 0.05);
        let resized = state.ghost_track.as_ref().unwrap().clone();
        assert!((resized.from_y - resized.to_y).abs() < 1e-3);
        assert!(resized.settle_at.is_none());
    }
}
