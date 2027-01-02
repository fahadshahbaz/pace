use std::borrow::Cow;

use rune::tok::Family;
use rune::{
    Anim, Color, Cursor, Curve, El, Icon, Mods, MotionBlur, MotionIntent, Span, Transition, Tx,
    col, el, icon, rich, row, spacer, text,
};

use super::layout::{LayoutCache, typing_arena_width};
use super::{app_footer, key_hint};
use crate::AppState;
use crate::config::{CaretStyle, GhostCursorMode};
use crate::engine::{
    ConfidenceMode, Difficulty, EngineState, FailReason, TIME_LIMITS, TestMode, WORD_LIMITS,
    format_language_label,
};
use crate::fonts;
use crate::icons;
use crate::motion::{
    BLINK_FADE_SECS, CARET_SPRING, EASE_OUT, FOCUS_FADE_IN_SECS, FOCUS_FADE_OUT_SECS, SCROLL_SPRING,
};
use crate::theme::Theme;

fn mode_notice_badge(
    key: &'static str,
    ico: &'static Icon,
    label: impl Into<Cow<'static, str>>,
    font: Family,
    theme: &Theme,
) -> El {
    row()
        .key(key)
        .px(10.0)
        .py(4.0)
        .gap(7.0)
        .radius(6.0)
        .items_center()
        .opacity(0.75)
        .hover(theme.ink_overlay(0.05))
        .cursor(Cursor::Pointer)
        .child(icon(ico, 14.0).color(theme.text_subtle))
        .child(
            text(label.into())
                .font(fonts::style(font, 14.0, 400.0))
                .color(theme.text_subtle)
                .nowrap(),
        )
}

fn mode_button(
    key: &'static str,
    label: &'static str,
    active: bool,
    interactive: bool,
    fixed_w: Option<f32>,
    ic: Option<&'static Icon>,
    (font, theme): (Family, &Theme),
) -> El {
    let fg = if active {
        theme.accent
    } else {
        theme.text_muted
    };
    let hover_fg = if active { theme.accent } else { theme.text };
    let weight = if active { 600.0 } else { 500.0 };
    let mut b = row()
        .key(key)
        .h(24.0)
        .px(7.0)
        .gap(5.0)
        .radius(4.0)
        .items_center()
        .cursor(if interactive {
            Cursor::Pointer
        } else {
            Cursor::Default
        });
    if interactive {
        b = b.hover_group_pointer();
    }
    if let Some(w) = fixed_w {
        b = b.w(w).px(0.0).justify_center();
    }
    if let Some(ic_def) = ic {
        let mut ic_el = icon(ic_def, 12.0).color(fg);
        if interactive {
            ic_el = ic_el.group_color(hover_fg);
        }
        b = b.child(ic_el);
    }
    let style = if fixed_w.is_some() {
        fonts::style(font, 12.0, weight).features("'tnum' 1")
    } else {
        fonts::style(font, 12.0, weight)
    };
    let mut lbl = text(label).font(style).color(fg).nowrap();
    if interactive {
        lbl = lbl.group_color(hover_fg);
        return b.child(lbl);
    }
    b.child(lbl)
}

fn mode_group_pill(key: &'static str, theme: &Theme) -> El {
    row()
        .key(key)
        .px(8.0)
        .py(4.0)
        .gap(2.0)
        .radius(7.0)
        .items_center()
        .fill(theme.card_hover_bg)
}

const WORD_LIMIT_BTNS: [(&str, &str); 4] = [
    ("word-limit-10", "10"),
    ("word-limit-25", "25"),
    ("word-limit-50", "50"),
    ("word-limit-100", "100"),
];
const TIME_LIMIT_BTNS: [(&str, &str); 4] = [
    ("time-limit-15", "15"),
    ("time-limit-30", "30"),
    ("time-limit-60", "60"),
    ("time-limit-120", "120"),
];
const _: () = assert!(WORD_LIMITS.len() == WORD_LIMIT_BTNS.len());
const _: () = assert!(TIME_LIMITS.len() == TIME_LIMIT_BTNS.len());

pub(super) fn mode_bar_view(s: &AppState, theme: &Theme) -> El {
    let interactive = s.engine.state == EngineState::Idle;
    let words_active = s.engine.mode == TestMode::Words;
    let time_active = s.engine.mode == TestMode::Time;
    let zen_active = s.engine.mode == TestMode::Zen;
    let punc_on = s.engine.punctuation_enabled;
    let num_on = s.engine.numbers_enabled;
    let font = s.ui_family;

    let mut punc_btn = mode_button(
        "mod-punctuation",
        "punctuation",
        punc_on,
        interactive,
        None,
        Some(&icons::PUNCTUATION),
        (font, theme),
    );
    let mut num_btn = mode_button(
        "mod-numbers",
        "numbers",
        num_on,
        interactive,
        None,
        Some(&icons::NUMBERS),
        (font, theme),
    );
    let mut words_btn = mode_button(
        "mode-words",
        "words",
        words_active,
        interactive,
        None,
        Some(&icons::TYPE),
        (font, theme),
    );
    let mut time_btn = mode_button(
        "mode-time",
        "time",
        time_active,
        interactive,
        None,
        Some(&icons::CLOCK),
        (font, theme),
    );
    let mut zen_btn = mode_button(
        "mode-zen",
        "zen",
        zen_active,
        interactive,
        None,
        Some(&icons::INFINITY),
        (font, theme),
    );
    if interactive {
        punc_btn = punc_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.toggle_punctuation(tx));
        num_btn = num_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.toggle_numbers(tx));
        words_btn =
            words_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.set_mode(TestMode::Words, tx));
        time_btn =
            time_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.set_mode(TestMode::Time, tx));
        zen_btn = zen_btn.on_press(|s: &mut AppState, tx: &mut Tx| s.set_mode(TestMode::Zen, tx));
    }

    let mods_group = mode_group_pill("mode-group-mods", theme)
        .child(punc_btn)
        .child(num_btn);
    let mode_group = mode_group_pill("mode-group-mode", theme)
        .child(words_btn)
        .child(time_btn)
        .child(zen_btn);

    let mut capsule = row()
        .key("mode-capsule")
        .gap(12.0)
        .items_center()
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
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT);

    if !zen_active {
        capsule = capsule.child(mods_group);
    }
    capsule = capsule.child(mode_group);

    if !zen_active {
        let mut limits_group = mode_group_pill("mode-group-limits", theme)
            .instant_changes()
            .child_exit(Transition::none())
            .child_exit_motion(Anim::INSTANT);
        if words_active {
            for (&limit, &(btn_key, btn_label)) in WORD_LIMITS.iter().zip(&WORD_LIMIT_BTNS) {
                let active = s.config.word_limit == limit;
                let mut btn = mode_button(
                    btn_key,
                    btn_label,
                    active,
                    interactive,
                    Some(30.0),
                    None,
                    (font, theme),
                );
                if interactive {
                    btn = btn
                        .on_press(move |s: &mut AppState, tx: &mut Tx| s.set_word_limit(limit, tx));
                }
                limits_group = limits_group.child(btn);
            }
        } else {
            for (&limit, &(btn_key, btn_label)) in TIME_LIMITS.iter().zip(&TIME_LIMIT_BTNS) {
                let active = s.config.time_limit == limit;
                let mut btn = mode_button(
                    btn_key,
                    btn_label,
                    active,
                    interactive,
                    Some(30.0),
                    None,
                    (font, theme),
                );
                if interactive {
                    btn = btn
                        .on_press(move |s: &mut AppState, tx: &mut Tx| s.set_time_limit(limit, tx));
                }
                limits_group = limits_group.child(btn);
            }
        }
        capsule = capsule.child(limits_group);
    }

    capsule
}

pub(super) fn typing_page(s: &AppState, win_w: f32, theme: &Theme) -> El {
    let arena_w = typing_arena_width(win_w, s.config.test_width);
    let font_size = s.config.effective_font_size();
    let font = s.ui_family;
    let hud_font = s.active_family;
    let ratio = s.char_width_ratio;
    let layout_matches =
        s.layout_cache
            .matches(&s.engine, font_size, arena_w, s.config.text_align, ratio);
    let cache: Cow<'_, LayoutCache> = if layout_matches {
        Cow::Borrowed(&s.layout_cache)
    } else {
        let mut fresh = LayoutCache::default();
        fresh.ensure(&s.engine, font_size, arena_w, s.config.text_align, ratio);
        Cow::Owned(fresh)
    };
    let is_idle = s.engine.state == EngineState::Idle;
    let is_failed = s.engine.state == EngineState::Failed;

    let effective_margin = cache.effective_margin(arena_w);

    let hud_el = if is_idle && s.engine.mode == TestMode::Zen {
        row().key("modes-notice").gap(6.0).items_center().child(
            text("type freely, press shift+enter to finish")
                .font(fonts::style(font, 14.0, 400.0))
                .color(theme.text_subtle)
                .opacity(0.72)
                .nowrap(),
        )
    } else if is_idle {
        let mut notices = row().key("modes-notice").gap(6.0).items_center().child(
            mode_notice_badge(
                "language-badge",
                &icons::GLOBE,
                format_language_label(s.engine.language),
                font,
                theme,
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| {
                let next = crate::engine::next_language(s.engine.language);
                s.set_language(next, tx);
            }),
        );
        if s.engine.is_practice {
            notices = notices.child(
                row()
                    .key("practice-badge")
                    .px(10.0)
                    .py(4.0)
                    .gap(7.0)
                    .radius(6.0)
                    .items_center()
                    .opacity(0.75)
                    .child(icon(&icons::ROTATE_CW, 14.0).color(theme.accent))
                    .child(
                        text("practice")
                            .font(fonts::style(font, 14.0, 400.0))
                            .color(theme.accent)
                            .nowrap(),
                    ),
            );
        }
        if s.engine.difficulty != Difficulty::Normal {
            notices = notices.child(
                mode_notice_badge(
                    "difficulty-badge",
                    &icons::STAR,
                    s.engine.difficulty.as_str(),
                    font,
                    theme,
                )
                .on_press_with(Mods::CTRL, |s: &mut AppState, tx: &mut Tx| {
                    s.set_difficulty(Difficulty::Normal, tx);
                })
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    let next = s.engine.difficulty.next_active();
                    s.set_difficulty(next, tx);
                }),
            );
        }
        if s.engine.confidence_mode != ConfidenceMode::Off {
            notices = notices.child(
                mode_notice_badge(
                    "confidence-badge",
                    &icons::SHIELD,
                    format!("confidence {}", s.engine.confidence_mode.as_str()),
                    font,
                    theme,
                )
                .on_press_with(Mods::CTRL, |s: &mut AppState, tx: &mut Tx| {
                    s.set_confidence_mode(ConfidenceMode::Off, tx);
                })
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    let next = s.engine.confidence_mode.next_active();
                    s.set_confidence_mode(next, tx);
                }),
            );
        }
        if s.config.blind_mode {
            notices = notices.child(
                mode_notice_badge("blind-mode-badge", &icons::EYE_OFF, "blind", font, theme)
                    .on_press_with(Mods::CTRL, |s: &mut AppState, _tx: &mut Tx| {
                        s.set_blind_mode(false);
                    }),
            );
        }
        if s.engine.min_accuracy > 0 {
            notices = notices.child(
                mode_notice_badge(
                    "min-acc-badge",
                    &icons::TARGET,
                    format!("min {}% acc", s.engine.min_accuracy),
                    font,
                    theme,
                )
                .on_press_with(Mods::CTRL, |s: &mut AppState, tx: &mut Tx| {
                    s.set_min_accuracy(0, tx);
                })
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    let next = crate::config::next_active_min_accuracy(s.engine.min_accuracy);
                    s.set_min_accuracy(next, tx);
                }),
            );
        }
        if s.engine.min_speed > 0 {
            notices = notices.child(
                mode_notice_badge(
                    "min-speed-badge",
                    &icons::GAUGE,
                    format!("min {} wpm", s.engine.min_speed),
                    font,
                    theme,
                )
                .on_press_with(Mods::CTRL, |s: &mut AppState, tx: &mut Tx| {
                    s.set_min_speed(0, tx);
                })
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    let next = crate::config::next_active_min_speed(s.engine.min_speed);
                    s.set_min_speed(next, tx);
                }),
            );
        }
        if s.config.ghost_cursor != GhostCursorMode::Off {
            let label = if s.ghost_cursor_wpm > 0.0 {
                format!(
                    "{} {} wpm",
                    s.config.ghost_cursor.short_label(),
                    s.ghost_cursor_wpm.round() as u32
                )
            } else {
                format!("{} (no data)", s.config.ghost_cursor.short_label())
            };
            notices = notices.child(
                mode_notice_badge("ghost-cursor-badge", &icons::CLOCK, label, font, theme)
                    .on_press_with(Mods::CTRL, |s: &mut AppState, _tx: &mut Tx| {
                        s.set_ghost_cursor(GhostCursorMode::Off);
                    })
                    .on_press(|s: &mut AppState, _tx: &mut Tx| {
                        let next = s.config.ghost_cursor.next_active();
                        s.set_ghost_cursor(next);
                    }),
            );
        }
        notices
    } else {
        let (hud_str, color) = if is_failed {
            let msg = match s.engine.fail_reason {
                Some(FailReason::Expert) => "test failed (wrong word)".to_owned(),
                Some(FailReason::Master) => "test failed (wrong key)".to_owned(),
                Some(FailReason::MinSpeed) => {
                    let wpm = s.engine.net_wpm().round().max(0.0) as i32;
                    format!("test failed ({wpm} < {} wpm)", s.engine.min_speed)
                }
                Some(FailReason::MinAccuracy) | None => {
                    let acc = s.engine.accuracy();
                    let acc_str = if acc == acc.floor() {
                        format!("{}%", acc as i32)
                    } else {
                        let mut r = (acc * 10.0).round() / 10.0;
                        if r >= s.engine.min_accuracy as f64 {
                            r = s.engine.min_accuracy as f64 - 0.1;
                        }
                        format!("{r:.1}%")
                    };
                    format!("test failed ({acc_str} < {}%)", s.engine.min_accuracy)
                }
            };
            (msg, theme.error)
        } else if s.engine.mode == TestMode::Words {
            (
                format!("{}/{}", s.engine.current_word_index, s.engine.mode_limit),
                theme.accent,
            )
        } else if s.engine.mode == TestMode::Zen {
            (s.engine.current_word_index.to_string(), theme.accent)
        } else {
            let rem = s.engine.remaining_seconds().ceil().max(0.0) as i32;
            (rem.to_string(), theme.accent)
        };
        let active_hud_font = if is_failed { font } else { hud_font };
        row().w_full().pl(effective_margin).child(
            text(hud_str)
                .font(fonts::style(active_hud_font, 28.0, 700.0).features("'tnum' 1"))
                .color(color),
        )
    };

    let hud_row = row()
        .key("hud-row")
        .w(arena_w)
        .h(36.0)
        .items_center()
        .justify_center()
        .transition(Transition::none())
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(hud_el);

    let canvas = typing_canvas(s, &cache, layout_matches, arena_w, effective_margin, theme);

    let footer = app_footer("typing-footer", win_w, is_idle, font, theme);

    let mut page = col()
        .key("typing-page")
        .w_full()
        .items_center()
        .pt(82.0)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .child(
            col()
                .w(arena_w)
                .gap(18.0)
                .items_center()
                .frame_motion(Anim::INSTANT)
                .child(hud_row)
                .child(canvas),
        )
        .child(spacer());

    if s.config.show_keytips {
        let mut keytips = col()
            .key("typing-keytips")
            .gap(7.0)
            .pb(24.0)
            .items_center()
            .opacity(if is_idle { 1.0 } else { 0.0 })
            .opacity_motion(Curve::tween(
                if is_idle {
                    FOCUS_FADE_IN_SECS
                } else {
                    FOCUS_FADE_OUT_SECS
                },
                EASE_OUT,
            ));
        if s.engine.mode == TestMode::Zen {
            keytips = keytips.child(key_hint("shift+enter", "finish test", font, theme));
        }
        keytips = keytips
            .child(key_hint("esc", "restart test", font, theme))
            .child(key_hint("tab", "command palette", font, theme));
        page = page.child(keytips);
    }

    page.child(footer)
}

pub(super) struct WordRenderCtx<'a> {
    pub(super) cur_idx: usize,
    pub(super) caret_style: CaretStyle,
    pub(super) blind_mode: bool,
    pub(super) line_y: f32,
    pub(super) char_w: f32,
    pub(super) theme: &'a Theme,
}

#[derive(Default)]
pub(super) struct WordSpanOutput {
    pub(super) block_char: Option<(char, f32, f32, usize)>,
    pub(super) caret_x: Option<f32>,
}

fn push_span_segment(
    content: &mut String,
    spans: &mut Vec<Span>,
    ch: char,
    color: Color,
    underline: Option<Color>,
) {
    let char_start = content.len();
    content.push(ch);
    if let Some(last) = spans.last_mut()
        && last.end as usize == char_start
        && last.color == Some(color)
        && last.underline == underline
    {
        last.end = content.len() as u32;
    } else {
        let mut span = Span::new(char_start, content.len()).color(color);
        if let Some(u) = underline {
            span = span.underline(u);
        }
        spans.push(span);
    }
}

pub(super) fn append_word_spans(
    word: &crate::engine::WordItem,
    word_idx: usize,
    word_x: f32,
    ctx: &WordRenderCtx<'_>,
    content: &mut String,
    spans: &mut Vec<Span>,
) -> WordSpanOutput {
    let mut out = WordSpanOutput::default();
    let w_start = content.len();

    if word_idx < ctx.cur_idx {
        if word.is_perfect() || ctx.blind_mode {
            content.push_str(word.text.as_ref());
            if ctx.blind_mode && word.has_overflow() {
                content.push_str(word.overflow_str());
            }
            spans.push(Span::new(w_start, content.len()).color(ctx.theme.text));
        } else {
            let mut typed_chars = word.typed.chars();
            for tc in word.text.chars() {
                let col = if typed_chars.next() == Some(tc) {
                    ctx.theme.text
                } else {
                    ctx.theme.error
                };
                push_span_segment(content, spans, tc, col, Some(ctx.theme.error));
            }
            if word.has_overflow() {
                let os = content.len();
                content.push_str(word.overflow_str());
                spans.push(
                    Span::new(os, content.len())
                        .color(ctx.theme.overflow)
                        .underline(ctx.theme.error),
                );
            }
        }
    } else if word_idx == ctx.cur_idx {
        let typed_len = word.typed_char_count();
        let mut typed_chars = word.typed.chars();
        for (ci, tc) in word.text.chars().enumerate() {
            if ci < typed_len {
                let col = if ctx.blind_mode || typed_chars.next() == Some(tc) {
                    ctx.theme.text
                } else {
                    ctx.theme.error
                };
                push_span_segment(content, spans, tc, col, None);
            } else {
                if ci == typed_len && ctx.caret_style == CaretStyle::Block {
                    out.block_char =
                        Some((tc, word_x + ci as f32 * ctx.char_w, ctx.line_y, typed_len));
                }
                push_span_segment(content, spans, tc, ctx.theme.text_muted, None);
            }
        }
        if word.has_overflow() {
            let os = content.len();
            content.push_str(word.overflow_str());
            let col = if ctx.blind_mode {
                ctx.theme.text
            } else {
                ctx.theme.overflow
            };
            spans.push(Span::new(os, content.len()).color(col));
        }
        out.caret_x = Some(word_x + typed_len as f32 * ctx.char_w);
    } else {
        content.push_str(word.text.as_ref());
        spans.push(Span::new(w_start, content.len()).color(ctx.theme.text_muted));
    }

    out
}

fn typing_canvas(
    s: &AppState,
    cache: &LayoutCache,
    layout_matches: bool,
    arena_w: f32,
    effective_margin: f32,
    theme: &Theme,
) -> El {
    let fs = s.config.effective_font_size() as f32;
    let font = s.active_family;
    let line_h = cache.line_height.max(fs * 1.28);
    let line_spacing = cache.line_spacing.max((line_h * 0.26).round());
    let line_pitch = cache.line_pitch.max(line_h + line_spacing);
    let char_w = cache.char_width.max(fs * s.char_width_ratio);
    const CANVAS_PAD_Y: f32 = 4.0;
    let box_h = 3.0 * line_h + 2.0 * line_spacing + CANVAS_PAD_Y * 2.0;

    let cur_idx = s.engine.current_word_index;
    let active_line = cache
        .word_to_line
        .get(cur_idx)
        .copied()
        .unwrap_or_else(|| cache.lines.len().saturating_sub(1));
    let top_vis = active_line.saturating_sub(1);
    let bot_vis = top_vis + 2;
    let scroll_y = top_vis as f32 * line_pitch;

    let first_visible = active_line.saturating_sub(2);
    let last_visible = (active_line + 2).min(cache.lines.len().saturating_sub(1));

    let mono_style = fonts::style(font, fs, 400.0).lh(line_h);

    let mut target_caret_x = effective_margin;
    let mut target_caret_y = active_line as f32 * line_pitch;

    let mut line_stack = el()
        .key("canvas-lines")
        .w(arena_w)
        .h((cache.lines.len().max(1) as f32) * line_pitch);

    let mut line_els: Vec<El> = Vec::with_capacity(last_visible.saturating_sub(first_visible) + 1);
    let mut block_char: Option<(char, f32, f32, usize)> = None;

    if !cache.lines.is_empty() {
        for l_idx in first_visible..=last_visible {
            let line = &cache.lines[l_idx];
            let lx = cache.line_x(line, s.config.text_align, effective_margin);
            let ly = l_idx as f32 * line_pitch;
            let space_add = cache.justify_space_add(line, l_idx, s.config.text_align);
            let word_ctx = WordRenderCtx {
                cur_idx,
                caret_style: s.config.caret_style,
                blind_mode: s.config.blind_mode,
                line_y: ly,
                char_w,
                theme,
            };

            if space_add.abs() > 0.01 {
                let mut char_offset = 0usize;
                for (rel_idx, w) in s.engine.words[line.start_word..=line.end_word]
                    .iter()
                    .enumerate()
                {
                    let w_idx = line.start_word + rel_idx;
                    let extra_x = rel_idx as f32 * space_add;
                    let wx = lx + char_offset as f32 * char_w + extra_x;
                    let mut content = String::with_capacity(w.text.len() + w.typed.len());
                    let mut spans = Vec::with_capacity(w.text_char_count() + 2);
                    let out = append_word_spans(w, w_idx, wx, &word_ctx, &mut content, &mut spans);
                    if out.block_char.is_some() {
                        block_char = out.block_char;
                    }
                    if let Some(cx) = out.caret_x {
                        target_caret_x = cx;
                        target_caret_y = ly;
                    }

                    line_els.push(
                        el().key(format!("canvas-word-{l_idx}-{w_idx}"))
                            .absolute(wx, ly)
                            .transition(Transition::none())
                            .frame_motion(Anim::INSTANT)
                            .child(rich(content, spans).font(mono_style).nowrap()),
                    );
                    char_offset += if w_idx <= cur_idx {
                        w.text_char_count().max(w.typed_char_count()) + 1
                    } else {
                        w.text_char_count() + 1
                    };
                }
            } else {
                let mut content = String::with_capacity(128);
                let mut spans = Vec::with_capacity(24);
                let mut char_offset = 0usize;

                for (rel_idx, w) in s.engine.words[line.start_word..=line.end_word]
                    .iter()
                    .enumerate()
                {
                    let w_idx = line.start_word + rel_idx;
                    let wx = lx + char_offset as f32 * char_w;
                    let out = append_word_spans(w, w_idx, wx, &word_ctx, &mut content, &mut spans);
                    if out.block_char.is_some() {
                        block_char = out.block_char;
                    }
                    if let Some(cx) = out.caret_x {
                        target_caret_x = cx;
                        target_caret_y = ly;
                    }
                    if w_idx < line.end_word {
                        content.push(' ');
                    }
                    if w_idx < cur_idx {
                        char_offset += w.text_char_count().max(w.typed_char_count()) + 1;
                    }
                }

                line_els.push(
                    el().key(format!("canvas-line-{l_idx}"))
                        .absolute(lx, ly)
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .child(rich(content, spans).font(mono_style).nowrap()),
                );
            }
        }
    }

    let caret_active = !matches!(s.engine.state, EngineState::Completed | EngineState::Failed);
    let show_caret = s.caret_visible && caret_active;

    // Ghost cursor glides on the GPU via Rune's linear render-time Tween, stably keyed so line wraps glide smoothly.
    if layout_matches
        && s.engine.state == EngineState::Running
        && let Some(track) = &s.ghost_track
        && track.line_idx >= first_visible
        && track.line_idx <= last_visible
    {
        let (px, py, pw, ph, pr) = match s.config.ghost_cursor_style {
            CaretStyle::Line => (0.0, 2.0, 2.5, line_h - 4.0, 1.25),
            CaretStyle::Block => (-1.0, 0.0, char_w + 2.0, line_h, 3.0),
            CaretStyle::Underline => (0.0, line_h - 5.0, char_w, 3.0, 1.5),
        };
        let ghost = el()
            .key(format!(
                "ghost-cursor-{}",
                s.config.ghost_cursor_style.as_str()
            ))
            .motion_intent(MotionIntent::TYPING)
            .size(pw, ph)
            .radius(pr)
            .fill(theme.text_subtle.alpha(0.50))
            .absolute(px, py)
            .live_offset(&track.tween)
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT);
        line_stack = line_stack.child(ghost);
    }

    // Keep caret stably keyed across line wraps and idle blinks so its spring never resets.
    if caret_active {
        let (cx, cy, cw, ch, cr) = match s.config.caret_style {
            CaretStyle::Line => (target_caret_x, target_caret_y + 2.0, 3.0, line_h - 4.0, 1.5),
            CaretStyle::Block => (
                target_caret_x - 1.0,
                target_caret_y,
                char_w + 2.0,
                line_h,
                3.0,
            ),
            CaretStyle::Underline => (
                target_caret_x,
                target_caret_y + line_h - 5.0,
                char_w,
                3.0,
                1.5,
            ),
        };
        let smooth_running = s.config.smooth_caret && s.engine.state == EngineState::Running;
        let caret_anim: Anim = if smooth_running {
            CARET_SPRING.into()
        } else {
            Anim::INSTANT
        };
        let blink_anim: Anim = if s.config.smooth_caret && s.engine.state == EngineState::Idle {
            Curve::tween(BLINK_FADE_SECS, EASE_OUT).into()
        } else {
            Anim::INSTANT
        };
        let mut caret = el()
            .key("typing-caret")
            .motion_intent(MotionIntent::TYPING)
            .size(cw, ch)
            .radius(cr)
            .fill(theme.accent)
            .absolute(cx, cy)
            .opacity(if s.caret_visible { 1.0 } else { 0.0 })
            .opacity_motion(blink_anim)
            .transition(Transition::none())
            .frame_motion(caret_anim);
        if smooth_running && s.config.caret_style != CaretStyle::Block {
            caret = caret.motion_blur(
                MotionBlur::auto()
                    .with_shutter_angle(180.0)
                    .with_max_radius(7.0)
                    .with_smooth_shutter(true),
            );
        }
        line_stack = line_stack.child(caret);
    }

    for line_el in line_els {
        line_stack = line_stack.child(line_el);
    }

    // Key the inverted block glyph per character position so it snaps cleanly and never rolls inside the gliding caret.
    // Wait until a cross-line smooth caret glide lands so the target letter never disappears against the background.
    if show_caret
        && s.timers.block_glyph_ready_at.is_none()
        && let Some((ch_glyph, bx, by, typed_len)) = block_char
    {
        line_stack = line_stack.child(
            el().key(format!("caret-glyph-{active_line}-{cur_idx}-{typed_len}"))
                .motion_intent(MotionIntent::TYPING)
                .absolute(bx, by)
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .child(
                    text(ch_glyph.to_string())
                        .font(mono_style)
                        .color(theme.accent_fg)
                        .nowrap(),
                ),
        );
    }

    // Use non-inherited offset_motion so child lines, glyphs, and caret never inherit scroll timing.
    let scroll_anim: Anim = if s.engine.state == EngineState::Running {
        SCROLL_SPRING.into()
    } else {
        Anim::INSTANT
    };
    let scrolled = line_stack
        .absolute(0.0, CANVAS_PAD_Y)
        .offset(0.0, -scroll_y)
        .offset_motion(scroll_anim)
        .frame_motion(Anim::INSTANT);

    let mut viewport = el()
        .key("typing-canvas")
        .w(arena_w)
        .h(box_h)
        .clip_rounded(0.0)
        .child(scrolled);

    if !s.config.transparent_bg {
        if top_vis > 0 {
            viewport = viewport.child(
                el().key("canvas-fade-top")
                    .pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(6.0)
                    .gradient(theme.bg, theme.bg.alpha(0.0)),
            );
        }
        if cache.lines.len() > bot_vis + 1 {
            viewport = viewport.child(
                el().key("canvas-fade-bottom")
                    .pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(6.0)
                    .gradient(theme.bg.alpha(0.0), theme.bg),
            );
        }
    }
    viewport
}
