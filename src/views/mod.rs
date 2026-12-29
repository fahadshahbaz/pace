mod layout;
mod overlays;
mod results;
mod stats;
mod typing;

use rune::tok::Family;
use rune::{
    Anim, ChromeInsets, Color, Cursor, Curve, El, Icon, SystemMaterial, Transition, Tx, col, el,
    icon, row, text,
};

pub use self::layout::{LayoutCache, typing_arena_width};
use self::overlays::{
    BottomPill, PillInput, bottom_pill_host, changelog_modal, feedback_toast, select_bottom_pill,
    update_check_toast, update_toast,
};
use self::results::results_page;
use self::stats::stats_page;
use self::typing::{mode_bar_view, typing_page};
use crate::fonts;
use crate::icons;
use crate::motion::{EASE_OUT, FOCUS_FADE_IN_SECS, FOCUS_FADE_OUT_SECS};
use crate::theme::Theme;
use crate::{AppState, Page};

pub const TITLEBAR_HEIGHT: f32 = 40.0;

fn win_control_btn(
    key: &'static str,
    ic: &'static Icon,
    label: &'static str,
    hover_fill: Color,
    hover_fg: Color,
    theme: &Theme,
    on_press: fn(&mut AppState, &mut Tx),
) -> El {
    el().key(key)
        .size(28.0, 28.0)
        .radius(14.0)
        .center()
        .cursor(Cursor::Pointer)
        .label(label)
        .fill(Color::TRANSPARENT)
        .hover_fill(hover_fill)
        .hover_group_pointer()
        .transition(Transition::none())
        .child(icon(ic, 16.0).color(theme.text_muted).group_color(hover_fg))
        .on_press(on_press)
}

fn window_controls_bar(theme: &Theme, show_buttons: bool, maximized: bool) -> El {
    let mut bar = row()
        .key("window-drag-strip")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(TITLEBAR_HEIGHT)
        .px(12.0)
        .items_center()
        .justify_end()
        .window_drag();

    if show_buttons {
        let max_icon = if maximized {
            &icons::WINDOW_RESTORE
        } else {
            &icons::WINDOW_MAXIMIZE
        };
        let max_label = if maximized { "Restore" } else { "Maximize" };
        bar = bar.child(
            row()
                .key("window-controls")
                .gap(6.0)
                .items_center()
                .no_window_drag()
                .child(win_control_btn(
                    "win-btn-min",
                    &icons::WINDOW_MINIMIZE,
                    "Minimize",
                    theme.card_hover_bg,
                    theme.text,
                    theme,
                    |_, tx| tx.minimize(),
                ))
                .child(win_control_btn(
                    "win-btn-max",
                    max_icon,
                    max_label,
                    theme.card_hover_bg,
                    theme.text,
                    theme,
                    |_, tx| tx.toggle_maximized(),
                ))
                .child(win_control_btn(
                    "win-btn-close",
                    &icons::WINDOW_CLOSE,
                    "Close",
                    theme.error.alpha(0.20),
                    theme.error,
                    theme,
                    |_, tx| tx.close_window(),
                )),
        );
    }

    bar
}

pub fn app_view(
    s: &AppState,
    window_size: (f32, f32),
    system_scale: f32,
    insets: ChromeInsets,
    maximized: bool,
) -> El {
    let t = s.theme();
    let win_w = window_size.0.max(640.0);
    let show_controls =
        cfg!(target_os = "linux") && insets.leading <= 0.0 && insets.trailing <= 0.0;
    let body = match s.page {
        Page::Typing | Page::Results => {
            let is_typing = s.page == Page::Typing;
            let content = if is_typing {
                typing_page(s, win_w, t)
            } else {
                results_page(s, win_w, t)
            };
            let mut shell = col()
                .key("arena-shell")
                .w_full()
                .h_full()
                .items_center()
                .pt(TITLEBAR_HEIGHT)
                .pb(24.0)
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .child_exit(Transition::none())
                .child_exit_motion(Anim::INSTANT);
            if is_typing {
                shell = shell.child(mode_bar_view(s, t));
            }
            shell.child(content.grow(1.0).min_h(0.0))
        }
        Page::Stats => stats_page(s, win_w, t),
        Page::Settings => crate::settings::settings_page(s, win_w, system_scale, t),
    };

    let page_host = el()
        .key("page-host")
        .w_full()
        .h_full()
        .instant_entrances()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(body);

    let bg_alpha = if s.config.transparent_bg {
        (s.config
            .bg_opacity
            .clamp(crate::config::MIN_BG_OPACITY, crate::config::MAX_BG_OPACITY) as f32)
            / 100.0
    } else {
        1.0
    };
    let mut root = col()
        .key("pace-root")
        .w_full()
        .h_full()
        .fill(t.bg.alpha(bg_alpha))
        .child(page_host)
        .child(window_controls_bar(t, show_controls, maximized));
    if s.config.transparent_bg && bg_alpha < 1.0 {
        root = root.system_material(SystemMaterial::Backdrop);
    }

    if s.changelog_open {
        root = root.child(changelog_modal(s, t));
    }

    let on_about = s.page == Page::Settings
        && s.settings_ui.category == "about"
        && s.settings_ui.query.text.trim().is_empty();
    let pill = match select_bottom_pill(PillInput {
        page: s.page,
        engine_state: s.engine.state,
        palette_open: s.palette.open,
        changelog_open: s.changelog_open,
        on_about,
        toast: s.toast.as_ref(),
        update_status: &s.updater.status,
        update_check_active: s.updater.check_started_at.is_some(),
        update_feedback_visible: s.updater.feedback_clear_at.is_some(),
        update_dismissed: s.updater.dismissed,
    }) {
        BottomPill::Toast(toast) => Some(feedback_toast(s, toast, t)),
        BottomPill::UpdateAvailable(info) => Some(update_toast(s, info, t)),
        BottomPill::UpdateCheck => Some(update_check_toast(s, t)),
        BottomPill::None => None,
    };
    root = root.child(bottom_pill_host(s, pill));

    if s.palette.open {
        root = root.child(crate::palette::palette_view(s));
    }

    root
}

pub(super) fn app_footer(
    key: &'static str,
    win_w: f32,
    interactive: bool,
    font: Family,
    theme: &Theme,
) -> El {
    let content_w = (win_w - 96.0).clamp(620.0, 1020.0);
    let footer_w = (win_w - 160.0).max(content_w);
    let theme_label = theme.name.to_lowercase();
    let version_label = format!("v{}", crate::updater::CURRENT_VERSION);

    let mut palette_btn = footer_link(
        "footer-palette",
        &icons::COMMAND,
        "palette",
        interactive,
        font,
        theme,
    );
    let mut stats_btn = footer_link(
        "footer-stats",
        &icons::CHART,
        "stats",
        interactive,
        font,
        theme,
    );
    let mut settings_btn = footer_link(
        "footer-settings",
        &icons::SETTINGS,
        "settings",
        interactive,
        font,
        theme,
    );
    let mut shortcuts_btn = footer_link(
        "footer-shortcuts",
        &icons::KEYBOARD,
        "shortcuts",
        interactive,
        font,
        theme,
    );
    let mut theme_btn = footer_link(
        "footer-theme",
        &icons::PALETTE,
        &theme_label,
        interactive,
        font,
        theme,
    );
    let mut version_btn = footer_link(
        "footer-version",
        &icons::GIT_BRANCH,
        &version_label,
        interactive,
        font,
        theme,
    );

    if interactive {
        palette_btn = palette_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.open_palette(tx));
        stats_btn = stats_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.show_stats(tx));
        settings_btn = settings_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.show_settings(tx));
        shortcuts_btn = shortcuts_btn.on_press(|s: &mut AppState, tx: &mut Tx| {
            s.show_settings(tx);
            s.set_settings_category("shortcuts", tx);
        });
        theme_btn = theme_btn.on_press(|s: &mut AppState, tx: &mut Tx| {
            s.next_theme();
            tx.instant();
        });
        version_btn = version_btn.on_press(|s: &mut AppState, tx: &mut Tx| {
            s.show_settings(tx);
            s.set_settings_category("about", tx);
        });
    }

    row()
        .key(key)
        .w(footer_w)
        .items_center()
        .justify_between()
        .frame_motion(Anim::INSTANT)
        .opacity(if interactive { 1.0 } else { 0.0 })
        .opacity_motion(Curve::tween(
            if interactive {
                FOCUS_FADE_IN_SECS
            } else {
                FOCUS_FADE_OUT_SECS
            },
            EASE_OUT,
        ))
        .child(
            row()
                .gap(12.0)
                .items_center()
                .frame_motion(Anim::INSTANT)
                .child(palette_btn)
                .child(stats_btn)
                .child(settings_btn)
                .child(shortcuts_btn),
        )
        .child(
            row()
                .gap(12.0)
                .items_center()
                .frame_motion(Anim::INSTANT)
                .child(theme_btn)
                .child(version_btn),
        )
}

fn footer_link(
    key: &'static str,
    ic: &'static Icon,
    label: &str,
    interactive: bool,
    font: Family,
    theme: &Theme,
) -> El {
    let mut ic_el = icon(ic, 13.0)
        .color(theme.text_subtle)
        .frame_motion(Anim::INSTANT);
    let mut lbl = text(label.to_owned())
        .font(fonts::style(font, 12.0, 500.0))
        .color(theme.text_subtle)
        .nowrap()
        .frame_motion(Anim::INSTANT);
    let mut r = row()
        .key(key)
        .px(6.0)
        .py(4.0)
        .gap(6.0)
        .radius(4.0)
        .items_center()
        .frame_motion(Anim::INSTANT)
        .cursor(if interactive {
            Cursor::Pointer
        } else {
            Cursor::Default
        });
    if interactive {
        r = r.hover_group_pointer();
        ic_el = ic_el.group_color(theme.text);
        lbl = lbl.group_color(theme.text);
    }
    r.child(ic_el).child(lbl)
}

pub(super) fn key_hint(key: &str, desc: &str, font: Family, theme: &Theme) -> El {
    row()
        .gap(7.0)
        .items_center()
        .child(
            el().px(5.0)
                .py(2.0)
                .radius(3.0)
                .fill(theme.text_subtle)
                .child(
                    text(key.to_owned())
                        .font(fonts::style(font, 10.0, 600.0).lh(11.0))
                        .color(theme.subtle_fg)
                        .nowrap(),
                ),
        )
        .child(
            text(format!("- {desc}"))
                .font(fonts::style(font, 11.5, 400.0))
                .color(theme.text_subtle)
                .nowrap(),
        )
}

#[cfg(test)]
mod tests {
    use super::layout::{LayoutCache, typing_arena_width};
    use super::overlays::{BottomPill, PillInput, select_bottom_pill, toast_text_color};
    use super::results::format_result_time;
    use super::typing::{WordRenderCtx, append_word_spans};
    use crate::Page;
    use crate::config::{CaretStyle, TextAlign};
    use crate::engine::{Engine, EngineState, TestMode};

    #[test]
    fn layout_cache_should_wrap_line_when_extra_letters_overflow() {
        let mut engine = Engine::with_seed("english_200", 42);
        engine.reset(TestMode::Words, 15);
        let font_size = 24u32;
        let ratio = 0.60_f32;
        let container_w = 520.0_f32;
        let char_w = font_size as f32 * ratio;
        let avail = (container_w - 8.0 - char_w * 2.5).max(char_w * 4.0);

        for align in [TextAlign::Left, TextAlign::Justify] {
            let mut cache = LayoutCache::default();
            cache.ensure(&engine, font_size, container_w, align, ratio);
            let before_end = cache.lines[0].end_word;
            assert!(before_end >= 1);

            for _ in 0..(engine.words[0].text_char_count() + 10) {
                engine.handle_key('x');
            }
            cache.ensure(&engine, font_size, container_w, align, ratio);
            assert!(
                cache.lines[0].end_word < before_end,
                "{align:?}: trailing word should wrap to next line when extra chars overflow"
            );
            assert!(
                cache.lines[0].width <= avail + 0.5,
                "{align:?}: line width {} should stay within avail {}",
                cache.lines[0].width,
                avail
            );

            engine.handle_backspace(true);
            cache.ensure(&engine, font_size, container_w, align, ratio);
            assert_eq!(cache.lines[0].end_word, before_end);
        }
    }

    #[test]
    fn active_pill_should_show_toast_on_all_pages_including_active_typing() {
        let toast = crate::ToastState::error("Disk full".to_owned());
        for (page, engine_state) in [
            (Page::Typing, EngineState::Idle),
            (Page::Typing, EngineState::Running),
            (Page::Results, EngineState::Completed),
            (Page::Stats, EngineState::Idle),
            (Page::Settings, EngineState::Idle),
        ] {
            assert_eq!(
                select_bottom_pill(PillInput {
                    page,
                    engine_state,
                    palette_open: false,
                    changelog_open: false,
                    on_about: false,
                    toast: Some(&toast),
                    update_status: &crate::updater::UpdateStatus::Idle,
                    update_check_active: false,
                    update_feedback_visible: false,
                    update_dismissed: false,
                }),
                BottomPill::Toast(&toast),
                "expected toast pill on {page:?} / {engine_state:?}"
            );
        }
    }

    #[test]
    fn toast_color_should_follow_explicit_kind_not_message_prefix() {
        let theme = crate::theme::find_theme("midnight");
        let deceptive_info = crate::ToastState::info("Failed to worry".to_owned());
        let arbitrary_err = crate::ToastState::error("Disk full".to_owned());
        assert_ne!(toast_text_color(deceptive_info.kind, theme), theme.error);
        assert_eq!(toast_text_color(arbitrary_err.kind, theme), theme.error);
    }

    #[test]
    fn expire_toast_should_clear_only_when_deadline_is_reached() {
        let mut toast = Some(crate::ToastState::info("History cleared".to_owned()));
        let mut toast_clear_at = Some(10.0);
        assert!(!crate::expire_toast_at(
            &mut toast,
            &mut toast_clear_at,
            9.9
        ));
        assert!(toast.is_some());
        assert_eq!(toast_clear_at, Some(10.0));
        assert!(crate::expire_toast_at(
            &mut toast,
            &mut toast_clear_at,
            10.0
        ));
        assert!(toast.is_none());
        assert!(toast_clear_at.is_none());
    }

    #[test]
    fn active_pill_should_show_update_states_when_no_toast_is_present() {
        let info = crate::updater::ReleaseInfo {
            version: "9.9.9".to_owned(),
            tag: "v9.9.9".to_owned(),
            html_url: "https://example.com".to_owned(),
        };
        let avail = crate::updater::UpdateStatus::Available(info.clone());
        let base = PillInput {
            page: Page::Typing,
            engine_state: EngineState::Idle,
            palette_open: false,
            changelog_open: false,
            on_about: false,
            toast: None,
            update_status: &avail,
            update_check_active: false,
            update_feedback_visible: false,
            update_dismissed: false,
        };
        assert_eq!(select_bottom_pill(base), BottomPill::UpdateAvailable(&info));
        assert_eq!(
            select_bottom_pill(PillInput {
                engine_state: EngineState::Running,
                ..base
            }),
            BottomPill::None
        );
        let checking = crate::updater::UpdateStatus::Checking;
        assert_eq!(
            select_bottom_pill(PillInput {
                page: Page::Settings,
                on_about: true,
                update_status: &checking,
                update_check_active: true,
                ..base
            }),
            BottomPill::None
        );
        assert_eq!(
            select_bottom_pill(PillInput {
                update_status: &checking,
                update_check_active: true,
                ..base
            }),
            BottomPill::UpdateCheck
        );
    }

    #[test]
    fn append_word_spans_should_render_completed_error_overflow_and_active_caret() {
        let theme = crate::theme::find_theme("midnight");
        let ctx = WordRenderCtx {
            cur_idx: 2,
            caret_style: CaretStyle::Block,
            blind_mode: false,
            line_y: 40.0,
            char_w: 10.0,
            theme,
        };

        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 4);
        let w0 = engine.words[0].text.to_string();
        for c in w0.chars() {
            engine.handle_key(c);
        }
        engine.handle_key(' ');
        // Type word 1 with wrong char + extra overflow chars, then advance to word 2.
        let w1 = engine.words[1].text.to_string();
        engine.handle_key('!');
        for c in w1.chars().skip(1) {
            engine.handle_key(c);
        }
        engine.handle_key('z');
        engine.handle_key(' ');
        // Partially type active word 2.
        let w2_first = engine.words[2].text.chars().next().unwrap();
        let w2_second = engine.words[2].text.chars().nth(1).unwrap();
        engine.handle_key(w2_first);

        let mut content = String::new();
        let mut spans = Vec::new();
        let out0 = append_word_spans(&engine.words[0], 0, 0.0, &ctx, &mut content, &mut spans);
        assert_eq!(content, w0);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].color, Some(theme.text));
        assert!(out0.block_char.is_none());
        assert!(out0.caret_x.is_none());

        content.clear();
        spans.clear();
        let _ = append_word_spans(&engine.words[1], 1, 50.0, &ctx, &mut content, &mut spans);
        assert_eq!(content, format!("{w1}z"));
        assert_eq!(spans[0].color, Some(theme.error));
        assert_eq!(spans[0].underline, Some(theme.error));
        assert_eq!(spans.last().unwrap().color, Some(theme.overflow));
        assert_eq!(spans.last().unwrap().underline, Some(theme.error));
        assert!(
            spans.len() <= 3,
            "adjacent matching chars should coalesce instead of 1 span per char (got {})",
            spans.len()
        );

        content.clear();
        spans.clear();
        let out2 = append_word_spans(&engine.words[2], 2, 120.0, &ctx, &mut content, &mut spans);
        assert_eq!(out2.caret_x, Some(130.0));
        assert_eq!(out2.block_char, Some((w2_second, 130.0, 40.0, 1)));
        assert_eq!(
            spans.len(),
            2,
            "active word should coalesce typed and untyped runs into 2 spans"
        );
    }

    #[test]
    fn append_word_spans_should_not_underline_inter_word_spaces_between_adjacent_errors() {
        let theme = crate::theme::find_theme("midnight");
        let ctx = WordRenderCtx {
            cur_idx: 2,
            caret_style: CaretStyle::Line,
            blind_mode: false,
            line_y: 0.0,
            char_w: 10.0,
            theme,
        };

        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 4);
        for word_idx in 0..2 {
            let w_len = engine.words[word_idx].text_char_count();
            for _ in 0..w_len {
                engine.handle_key('!');
            }
            engine.handle_key(' ');
        }

        let mut content = String::new();
        let mut spans = Vec::new();
        let _ = append_word_spans(&engine.words[0], 0, 0.0, &ctx, &mut content, &mut spans);
        let space_pos = content.len();
        content.push(' ');
        let _ = append_word_spans(&engine.words[1], 1, 50.0, &ctx, &mut content, &mut spans);

        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].start as usize, 0);
        assert_eq!(spans[0].end as usize, space_pos);
        assert_eq!(spans[1].start as usize, space_pos + 1);
        assert_eq!(spans[1].end as usize, content.len());
        assert!(
            spans
                .iter()
                .all(|s| !(s.start as usize <= space_pos && space_pos < s.end as usize)),
            "inter-word space at byte {space_pos} must not be covered by any underlined span: {spans:?}"
        );
    }

    #[test]
    fn append_word_spans_blind_mode_should_hide_error_and_overflow_highlights() {
        let theme = crate::theme::find_theme("midnight");
        let ctx = WordRenderCtx {
            cur_idx: 1,
            caret_style: CaretStyle::Line,
            blind_mode: true,
            line_y: 0.0,
            char_w: 10.0,
            theme,
        };

        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 4);
        let w0 = engine.words[0].text.to_string();
        engine.handle_key('!');
        for c in w0.chars().skip(1) {
            engine.handle_key(c);
        }
        engine.handle_key('z');
        engine.handle_key(' ');

        let w1 = engine.words[1].text.to_string();
        engine.handle_key('!');
        for c in w1.chars().skip(1) {
            engine.handle_key(c);
        }
        engine.handle_key('q');

        let mut content = String::new();
        let mut spans = Vec::new();
        let _ = append_word_spans(&engine.words[0], 0, 0.0, &ctx, &mut content, &mut spans);
        assert_eq!(content, format!("{w0}z"));
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].color, Some(theme.text));
        assert_eq!(spans[0].underline, None);

        content.clear();
        spans.clear();
        let _ = append_word_spans(&engine.words[1], 1, 60.0, &ctx, &mut content, &mut spans);
        assert_eq!(content, format!("{w1}q"));
        assert!(spans.iter().all(|s| s.color == Some(theme.text)));
        assert!(spans.iter().all(|s| s.underline.is_none()));
    }

    #[test]
    fn layout_cache_matches_should_reuse_identical_metrics_and_invalidate_on_width() {
        let mut engine = Engine::with_seed("english_200", 7);
        engine.reset(TestMode::Words, 12);
        let mut cache = LayoutCache::default();
        let w_normal = typing_arena_width(1200.0, crate::config::TestWidth::Normal);
        cache.ensure(&engine, 30, w_normal, TextAlign::Left, 0.6);
        assert!(cache.matches(&engine, 30, w_normal, TextAlign::Left, 0.6));
        assert!(!cache.matches(&engine, 30, w_normal - 50.0, TextAlign::Left, 0.6));
        assert!(!cache.matches(&engine, 36, w_normal, TextAlign::Left, 0.6));
        assert_eq!(
            typing_arena_width(400.0, crate::config::TestWidth::Wide),
            420.0
        );
    }

    #[test]
    fn layout_cache_zen_mode_should_force_left_wrap_and_keep_caret_room() {
        let mut engine = Engine::with_seed("english_200", 7);
        engine.reset(TestMode::Zen, 0);
        let font_size = 42u32;
        let ratio = 0.60_f32;
        let arena_w = 1250.0_f32;
        let char_w = font_size as f32 * ratio;

        for ch in "This is a very UX and not easy on eyes so please ".chars() {
            engine.handle_key(ch);
        }
        let mut cache = LayoutCache::default();
        cache.ensure(&engine, font_size, arena_w, TextAlign::Justify, ratio);
        assert!(
            cache.lines.len() >= 2,
            "zen mode should wrap before shrinking past the right margin"
        );
        for (idx, line) in cache.lines.iter().enumerate() {
            assert_eq!(line.start_word, cache.lines[idx].start_word);
            assert_eq!(cache.line_x(line, TextAlign::Center, 4.0), 4.0);
            assert_eq!(cache.justify_space_add(line, idx, TextAlign::Justify), 0.0);
            let block_caret_right = 4.0 + line.width + char_w + 1.0;
            assert!(
                block_caret_right < arena_w,
                "line {idx} block caret right edge {block_caret_right} must stay inside arena {arena_w}"
            );
        }
    }

    #[test]
    fn format_result_time_should_format_seconds_and_minutes() {
        assert_eq!(format_result_time(45), "45s");
        assert_eq!(format_result_time(60), "60s");
        assert_eq!(format_result_time(61), "1:01");
        assert_eq!(format_result_time(125), "2:05");
    }
}
