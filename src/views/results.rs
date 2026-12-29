use std::borrow::Cow;

use rune::tok::{Family, TextStyle};
use rune::{Anim, Cursor, El, Icon, Transition, Tx, col, el, icon, row, spacer, text};

use super::app_footer;
use crate::AppState;
use crate::chart::result_chart_view;
use crate::engine::{TestMode, format_language_label};
use crate::fonts;
use crate::icons;
use crate::motion::{PB_CROWN_SPRINGS, tactile};
use crate::theme::Theme;

pub(super) fn format_result_time(secs: i32) -> String {
    if secs > 60 {
        format!("{}:{:02}", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

pub(super) fn results_page(s: &AppState, win_w: f32, theme: &Theme) -> El {
    let font = s.active_family;
    let content_w = (win_w - 96.0).clamp(620.0, 1020.0);
    let hero_w = 152.0;
    let col_gap = 24.0;
    let chart_w = (content_w - hero_w - col_gap).max(420.0);

    let net_wpm = s.engine.net_wpm().round() as i32;
    let raw_wpm = s.engine.raw_wpm().round() as i32;
    let acc = s.engine.accuracy().round() as i32;
    let con = s.engine.consistency().round() as i32;
    let elapsed = s.engine.elapsed_seconds().round() as i32;
    let chars = s.engine.character_breakdown();
    let err_words = s.engine.error_words();

    let lang_label = if s.engine.language == "english_200" {
        Cow::Borrowed("english")
    } else {
        format_language_label(s.engine.language)
    };
    let mode_line = if s.engine.is_practice {
        "practice".to_owned()
    } else if s.engine.mode == TestMode::Words {
        format!("words {}", s.engine.mode_limit)
    } else if s.engine.mode == TestMode::Zen {
        "zen".to_owned()
    } else {
        format!("time {}", s.engine.mode_limit)
    };

    let mut type_box = col()
        .gap(2.0)
        .items_start()
        .child(
            text("test type")
                .font(fonts::style(font, 12.5, 400.0))
                .color(theme.text_subtle),
        )
        .child(
            text(mode_line)
                .font(fonts::style(font, 15.0, 500.0).lh(20.0))
                .color(theme.accent),
        );
    if s.engine.mode != TestMode::Zen {
        type_box = type_box.child(
            text(lang_label)
                .font(fonts::style(font, 15.0, 500.0).lh(20.0))
                .color(theme.accent),
        );
        if s.engine.punctuation_enabled {
            type_box = type_box.child(
                text("punctuation")
                    .font(fonts::style(font, 15.0, 500.0).lh(20.0))
                    .color(theme.accent),
            );
        }
        if s.engine.numbers_enabled {
            type_box = type_box.child(
                text("numbers")
                    .font(fonts::style(font, 15.0, 500.0).lh(20.0))
                    .color(theme.accent),
            );
        }
    }

    let chars_str = format!(
        "{}/{}/{}/{}",
        chars.correct, chars.incorrect, chars.extra, chars.missed
    );
    let val_style = fonts::style(font, 30.0, 600.0)
        .lh(34.0)
        .features("'tnum' 1");

    // Monkeytype secondary stats row: no divider, all primary values in theme accent, left-aligned.
    let secondary_row = row()
        .key("results-secondary")
        .w_full()
        .gap(24.0)
        .items_start()
        .justify_between()
        .child(type_box)
        .child(mt_stat_col(
            "raw",
            &raw_wpm.to_string(),
            val_style,
            font,
            theme,
        ))
        .child(mt_stat_col(
            "characters",
            &chars_str,
            val_style,
            font,
            theme,
        ))
        .child(mt_stat_col(
            "consistency",
            &format!("{con}%"),
            val_style,
            font,
            theme,
        ))
        .child(mt_stat_col(
            "time",
            &format_result_time(elapsed),
            val_style,
            font,
            theme,
        ));

    let repeat_disabled = s.engine.mode == TestMode::Zen;
    let repeat_tip = if repeat_disabled {
        "repeat disabled in zen"
    } else {
        "repeat test  ·  enter"
    };
    let has_errors = !err_words.is_empty();
    let practice_tip = if has_errors {
        "practice missed words  ·  p"
    } else {
        "no missed words"
    };
    let actions = col()
        .key("results-actions")
        .gap(6.0)
        .items_center()
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    result_icon_btn(
                        "btn-next",
                        &icons::CHEVRON_RIGHT,
                        19.0,
                        "next test  ·  esc",
                        false,
                        theme,
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| s.restart_test(tx)),
                )
                .child(
                    result_icon_btn(
                        "btn-repeat",
                        &icons::ROTATE_CW,
                        17.0,
                        repeat_tip,
                        repeat_disabled,
                        theme,
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| {
                        if s.engine.mode != TestMode::Zen {
                            s.repeat_test(tx);
                        }
                    }),
                )
                .child(
                    result_icon_btn(
                        "btn-practice",
                        &icons::ALERT_TRIANGLE,
                        17.0,
                        practice_tip,
                        !has_errors,
                        theme,
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| {
                        if !s.engine.error_words().is_empty() {
                            s.practice_errors(tx);
                        }
                    }),
                )
                .child(
                    result_icon_btn(
                        "btn-stats",
                        &icons::CHART,
                        17.0,
                        "stats  ·  s",
                        false,
                        theme,
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| s.show_stats(tx)),
                ),
        )
        .child(
            el().h(16.0).center().child(
                text(s.hover.result_action.unwrap_or(""))
                    .font(fonts::style(font, 11.5, 400.0))
                    .color(theme.text_subtle.alpha(0.78))
                    .nowrap(),
            ),
        );

    let footer = app_footer("results-footer", win_w, true, font, theme);

    let pb_ref = if s.engine.is_practice {
        0.0
    } else {
        s.last_result_pb_ref
    };

    let mut wpm_header = row().gap(8.0).items_center().child(
        text("wpm")
            .font(fonts::style(font, 17.0, 500.0))
            .color(theme.text_subtle),
    );
    if s.last_result_is_pb {
        wpm_header = wpm_header.child(
            el().key("results-pb-crown")
                .size(22.0, 22.0)
                .radius(4.0)
                .fill(theme.accent)
                .center()
                .animated_changes()
                .transition(
                    Transition::scale(0.85)
                        .allow_small_scale()
                        .springs(PB_CROWN_SPRINGS),
                )
                .child(icon(&icons::CROWN, 12.0).color(theme.accent_fg)),
        );
    }

    let page_content = col().w(content_w).gap(24.0).items_center();
    col()
        .key("results-page")
        .w_full()
        .items_center()
        .pt(12.0)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(spacer())
        .child(
            page_content
                .child(
                    row()
                        .w_full()
                        .gap(col_gap)
                        .items_center()
                        .child(
                            col()
                                .key("results-hero")
                                .w(hero_w)
                                .gap(12.0)
                                .items_start()
                                .child(
                                    col().gap(2.0).child(wpm_header).child(
                                        text(net_wpm.to_string())
                                            .font(
                                                fonts::style(font, 64.0, 700.0)
                                                    .lh(66.0)
                                                    .features("'tnum' 1"),
                                            )
                                            .color(theme.accent),
                                    ),
                                )
                                .child(
                                    col()
                                        .gap(2.0)
                                        .child(
                                            text("acc")
                                                .font(fonts::style(font, 17.0, 500.0))
                                                .color(theme.text_subtle),
                                        )
                                        .child(
                                            text(format!("{acc}%"))
                                                .font(
                                                    fonts::style(font, 64.0, 700.0)
                                                        .lh(66.0)
                                                        .features("'tnum' 1"),
                                                )
                                                .color(theme.accent),
                                        ),
                                ),
                        )
                        .child(
                            result_chart_view(
                                s.engine.timeline(),
                                pb_ref,
                                s.hover.chart,
                                chart_w,
                                font,
                                theme,
                            )
                            .key("results-chart"),
                        ),
                )
                .child(secondary_row)
                .child(actions),
        )
        .child(spacer())
        .child(footer)
}

fn mt_stat_col(label: &str, value: &str, style: TextStyle, font: Family, theme: &Theme) -> El {
    col()
        .gap(2.0)
        .items_start()
        .child(
            text(label.to_owned())
                .font(fonts::style(font, 12.5, 400.0))
                .color(theme.text_subtle),
        )
        .child(text(value.to_owned()).font(style).color(theme.accent))
}

fn result_icon_btn(
    key: &'static str,
    ic: &'static Icon,
    size: f32,
    hint: &'static str,
    disabled: bool,
    theme: &Theme,
) -> El {
    let mut btn = el()
        .key(key)
        .w(56.0)
        .h(40.0)
        .radius(6.0)
        .center()
        .role("button")
        .label_static(hint)
        .aria_disabled(disabled)
        .cursor(if disabled {
            Cursor::Default
        } else {
            Cursor::Pointer
        });
    if disabled {
        btn = btn
            .opacity(0.28)
            .child(icon(ic, size).color(theme.text_subtle));
    } else {
        btn = tactile(btn)
            .hover_group_pointer()
            .hover(theme.surface.alpha(0.32))
            .child(
                icon(ic, size)
                    .color(theme.text_subtle)
                    .group_color(theme.text),
            );
    }
    btn.on_hover_change(move |s: &mut AppState, hovering, _tx| {
        if hovering {
            s.hover.result_action = Some(hint);
        } else if s.hover.result_action == Some(hint) {
            s.hover.result_action = None;
        }
    })
}
