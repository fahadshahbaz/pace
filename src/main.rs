mod changelog;
mod chart;
mod config;
mod engine;
mod fonts;
mod ghost;
mod heatmap;
mod icons;
mod justify;
mod motion;
mod palette;
mod paths;
mod scenes;
mod settings;
mod sound;
mod state;
mod stats;
mod theme;
mod updater;
mod views;

use std::time::Duration;

use rune::{AppSpec, Cx, El, Key, KeyEvent, Tx};

use config::Config;
use engine::EngineState;
use palette::build_commands;
use state::{
    COLORS_RELOAD_INTERVAL_SECS, UPDATE_CHECK_MIN_SECS, UPDATE_FEEDBACK_SECS,
    is_headless_invocation,
};

pub use state::{AppState, Page, ToastKind, ToastState, expire_toast_at};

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

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let system_scale = cx.system_text_scale();
    s.system_text_scale.set(system_scale);
    let scale = s.config.effective_ui_scale(system_scale);
    cx.zoom(scale);
    let insets = cx.chrome_insets();
    let maximized = cx.is_maximized();
    views::app_view(s, cx.window_size(), system_scale, insets, maximized)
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
    fonts::spawn_list_system_fonts(std::sync::Arc::clone(&s.fonts_slot), Some(waker));
    if s.config.check_updates && !is_headless_invocation() {
        s.check_updates_now();
    }
}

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
        s.system_fonts = loaded_fonts.mono;
        s.system_ui_fonts = loaded_fonts.ui;
        s.commands = build_commands(
            &s.system_fonts,
            &s.system_ui_fonts,
            s.custom_theme.as_ref(),
        );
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
            Key::Enter if s.engine.mode != crate::engine::TestMode::Zen => {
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

    if ev.key == Key::Enter && ev.mods.shift && s.engine.mode == crate::engine::TestMode::Zen {
        if s.engine.state == EngineState::Running {
            s.finish_zen(tx);
            return true;
        }
        return false;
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
        scenes: scenes::SCENES,
        fonts: &[],
        families: (fonts::DEFAULT_UI_FONT_STACK, fonts::DEFAULT_FONT_STACK),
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
}
