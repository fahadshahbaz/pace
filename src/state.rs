use rune::tok::Family;
use rune::{TextEdit, Tx};

use crate::config::{
    self, CaretStyle, Config, GhostCursorMode, PRESET_FONT_SIZES, TestWidth, TextAlign,
};
use crate::engine::{ConfidenceMode, Difficulty, Engine, EngineState, TestMode};
use crate::fonts;
use crate::ghost::GhostTrack;
use crate::palette::{CommandItem, build_commands};
use crate::sound::SoundManager;
use crate::stats::{StatsSnapshot, StatsStore};
use crate::theme::{
    self, CUSTOM_THEME_ID, ColorOverrides, Theme, find_theme, next_theme_id, themes,
};
use crate::updater;
use crate::views::{self, LayoutCache};

pub(crate) const UPDATE_CHECK_MIN_SECS: f64 = 0.70;
pub(crate) const UPDATE_FEEDBACK_SECS: f64 = 2.5;
pub(crate) const COLORS_RELOAD_INTERVAL_SECS: f64 = 1.0;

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
    pub fail_restart_at: Option<f64>,
    pub clear_reset_at: Option<f64>,
    pub reset_reset_at: Option<f64>,
    pub toast_clear_at: Option<f64>,
    pub pending_geometry_save_at: Option<f64>,
    pub next_colors_check_at: Option<f64>,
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

pub(crate) fn is_headless_invocation() -> bool {
    std::env::args().any(|a| a == "--scene" || a == "--snap")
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
    pub system_ui_fonts: Vec<String>,
    pub active_family: Family,
    pub ui_family: Family,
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
        let start_limit = config.active_limit();
        engine.reset(config.mode, start_limit);
        let window_w = (config.window_width as f32).max(640.0);
        let system_fonts = Vec::new();
        let system_ui_fonts = Vec::new();
        let active_family = fonts::family_for(&config.font_family);
        let ui_family = fonts::ui_family_for(&config.ui_font_family, active_family);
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
            commands: build_commands(&system_fonts, &system_ui_fonts, custom_theme.as_ref()),
            page: Page::Typing,
            stats_origin: Page::Typing,
            settings_ui: SettingsUiState::default(),
            palette: PaletteState::default(),
            layout_cache: LayoutCache::default(),
            window_w,
            system_text_scale: std::cell::Cell::new(1.0),
            system_fonts,
            system_ui_fonts,
            active_family,
            ui_family,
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

    pub(crate) fn save_config(&mut self) {
        if let Err(err) = self.config.save() {
            eprintln!("pace: {err}");
            self.toast = Some(ToastState::error(err));
            self.timers.toast_clear_at = None;
        }
    }

    pub(crate) fn refresh_stats_snapshot(&mut self) -> Option<String> {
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

    pub(crate) fn set_toast(&mut self, msg: String, kind: ToastKind, tx: &mut Tx) {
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

    pub(crate) fn current_line(&self) -> usize {
        self.layout_cache
            .word_to_line
            .get(self.engine.current_word_index)
            .copied()
            .unwrap_or_else(|| self.layout_cache.lines.len().saturating_sub(1))
    }

    pub(crate) fn on_caret_line_changed(
        &mut self,
        prev_line: usize,
        next_line: usize,
        tx: &mut Tx,
    ) {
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
                self.timers.fail_restart_at = None;
                tx.wake_at(due);
            }
            EngineState::Running if self.page == Page::Typing && !self.palette.open => {
                self.caret_visible = true;
                self.timers.next_blink_at = None;
                self.timers.fail_restart_at = None;
                let delay = self.next_running_delay();
                tx.wake_after(delay);
            }
            EngineState::Failed
                if self.page == Page::Typing && !self.palette.open && !self.changelog_open =>
            {
                self.caret_visible = false;
                self.timers.next_blink_at = None;
                if self.timers.fail_restart_at.is_none() {
                    self.timers.fail_restart_at = Some(now + 1.5);
                }
                if let Some(due) = self.timers.fail_restart_at {
                    tx.wake_at(due);
                }
            }
            _ => {
                self.timers.next_blink_at = None;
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
                self.timers.fail_restart_at = Some(tx.clock() + 1.5);
            }
            EngineState::Completed => {
                self.caret_visible = false;
                self.ghost_track = None;
                self.timers.block_glyph_ready_at = None;
                self.timers.next_blink_at = None;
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
        let should_save = if self.engine.is_practice {
            false
        } else if let Some(reason) = self.engine.zen_invalid_reason() {
            self.set_toast(format!("Test invalid - {reason}"), ToastKind::Info, tx);
            false
        } else {
            true
        };
        if should_save {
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
        let limit = self.config.active_limit();
        self.engine.reset(self.config.mode, limit);
        self.page = Page::Typing;
        self.refresh_layout();
        self.on_engine_state_transition(tx);
        tx.blur();
        tx.instant();
    }

    pub fn finish_zen(&mut self, tx: &mut Tx) {
        if self.engine.finish_zen() {
            self.refresh_layout();
            self.on_engine_state_transition(tx);
        }
    }

    pub fn repeat_test(&mut self, tx: &mut Tx) {
        if self.engine.mode == TestMode::Zen {
            return;
        }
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
            let limit = self.config.active_limit();
            self.engine.reset(self.config.mode, limit);
            self.caret_visible = true;
            self.timers.block_glyph_ready_at = None;
            self.timers.fail_restart_at = None;
            self.timers.next_blink_at = None;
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
        self.ui_family = fonts::ui_family_for(&self.config.ui_font_family, self.active_family);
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
        let limit = self.config.active_limit();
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
        self.commands = build_commands(
            &self.system_fonts,
            &self.system_ui_fonts,
            self.custom_theme.as_ref(),
        );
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
        self.ui_family = fonts::ui_family_for(&self.config.ui_font_family, self.active_family);
        self.char_width_ratio = fonts::measure_char_width_ratio(&self.config.font_family);
        self.save_config();
        self.refresh_layout();
    }
    pub fn set_ui_font_family(&mut self, name: &str) {
        let clean = fonts::sanitize_font_name(name);
        if self.config.ui_font_family == clean {
            return;
        }
        self.config.ui_font_family = clean;
        self.ui_family = fonts::ui_family_for(&self.config.ui_font_family, self.active_family);
        self.save_config();
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub(crate) fn make_test_state(cfg: Config) -> AppState {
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
        commands: build_commands(&[], &[], None),
        page: Page::Typing,
        stats_origin: Page::Typing,
        settings_ui: SettingsUiState::default(),
        palette: PaletteState::default(),
        layout_cache: LayoutCache::default(),
        window_w: 1200.0,
        system_text_scale: std::cell::Cell::new(1.0),
        system_fonts: Vec::new(),
        system_ui_fonts: Vec::new(),
        active_family: Family::Mono,
        ui_family: Family::Sans,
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut state = make_test_state(cfg);
        state.window_w = 1000.0;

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
}
