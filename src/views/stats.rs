use std::fmt::Write as _;

use rune::tok::Family;
use rune::{
    Anim, Color, Cursor, El, ScrollSpec, Span, Transition, Tx, col, el, icon, rich, row, text,
};

use super::TITLEBAR_HEIGHT;
use crate::AppState;
use crate::fonts;
use crate::heatmap::heatmap_view;
use crate::icons;
use crate::motion::tactile;
use crate::stats::format_local_short;
use crate::theme::Theme;

pub(super) fn stats_page(s: &AppState, win_w: f32, theme: &Theme) -> El {
    let font = s.active_family;
    let content_w = (win_w - 64.0).clamp(620.0, 960.0);
    let snap = &s.stats_snapshot;
    let ov = snap.overview;

    let total_secs = ov.total_time_secs as i32;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    let time_str = if hours > 0 {
        format!("{hours}h {mins}m")
    } else if mins > 0 {
        format!("{mins}m {secs}s")
    } else {
        format!("{secs}s")
    };
    let words_str = if ov.total_words_typed >= 1000 {
        format!("{:.1}k", ov.total_words_typed as f64 / 1000.0)
    } else {
        ov.total_words_typed.to_string()
    };
    let streak_str = format!(
        "{} {}",
        ov.current_streak_days,
        if ov.current_streak_days == 1 {
            "day"
        } else {
            "days"
        }
    );
    let streak_sub = format!("best {}", ov.best_streak_days);

    let nav_bar = row()
        .key("stats-nav")
        .w(content_w)
        .pb(12.0)
        .items_center()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.06))
        .child(
            tactile(
                row()
                    .key("stats-back")
                    .h(30.0)
                    .px(10.0)
                    .gap(6.0)
                    .radius(6.0)
                    .items_center()
                    .fill(theme.surface.alpha(0.7))
                    .border(1.0, theme.border)
                    .hover(theme.sub_surface)
                    .hover_group()
                    .cursor(Cursor::Pointer)
                    .child(
                        icon(&icons::ARROW_LEFT, 13.0)
                            .color(theme.text_subtle)
                            .group_color(theme.text),
                    )
                    .child(
                        text("back (esc)")
                            .font(fonts::style(font, 12.0, 500.0))
                            .color(theme.text_subtle)
                            .group_color(theme.text)
                            .nowrap(),
                    ),
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| s.close_stats(tx)),
        )
        .child(
            text("stats")
                .font(fonts::style(font, 16.0, 700.0))
                .color(theme.text),
        )
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    tactile(
                        row()
                            .key("stats-export")
                            .h(30.0)
                            .px(12.0)
                            .radius(6.0)
                            .items_center()
                            .fill(theme.surface.alpha(0.7))
                            .border(1.0, theme.border)
                            .hover(theme.sub_surface)
                            .cursor(Cursor::Pointer)
                            .child(
                                text("export csv")
                                    .font(fonts::style(font, 12.0, 500.0))
                                    .color(theme.text)
                                    .nowrap(),
                            ),
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| s.export_csv(tx)),
                )
                .child(
                    tactile(
                        row()
                            .key("stats-clear")
                            .h(30.0)
                            .px(12.0)
                            .radius(6.0)
                            .items_center()
                            .fill(if s.clear_confirming {
                                theme.error.alpha(0.22)
                            } else {
                                theme.error.alpha(0.10)
                            })
                            .border(
                                1.0,
                                if s.clear_confirming {
                                    theme.error.alpha(0.6)
                                } else {
                                    theme.error.alpha(0.32)
                                },
                            )
                            .hover(theme.error.alpha(0.22))
                            .cursor(Cursor::Pointer)
                            .child(
                                text(if s.clear_confirming {
                                    "confirm clear?"
                                } else {
                                    "clear"
                                })
                                .font(fonts::style(font, 12.0, 500.0))
                                .color(theme.error)
                                .nowrap(),
                            ),
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| s.click_clear_history(tx)),
                ),
        );

    // Single flat borderless overview strip — one focal accent (best wpm), zero card soup.
    let v_sep = || el().w(1.0).h(36.0).fill(theme.ink_overlay(0.06));
    let vitals = row()
        .w_full()
        .px(20.0)
        .py(18.0)
        .radius(10.0)
        .fill(theme.surface.alpha(0.32))
        .items_center()
        .child(vital_col(
            "best wpm",
            &(ov.best_wpm.round() as i32).to_string(),
            None,
            theme.accent,
            font,
            theme,
        ))
        .child(v_sep())
        .child(vital_col(
            "tests",
            &ov.total_tests.to_string(),
            None,
            theme.text,
            font,
            theme,
        ))
        .child(v_sep())
        .child(vital_col(
            "time typing",
            &time_str,
            None,
            theme.text,
            font,
            theme,
        ))
        .child(v_sep())
        .child(vital_col(
            "words typed",
            &words_str,
            None,
            theme.text,
            font,
            theme,
        ))
        .child(v_sep())
        .child(vital_col(
            "streak",
            &streak_str,
            Some(&streak_sub),
            theme.text,
            font,
            theme,
        ));

    // Monkeytype-style 2-group personal bests (words | time).
    let peak_pb = snap
        .personal_bests
        .iter()
        .map(|p| p.wpm)
        .fold(0.0_f64, f64::max);
    let words_pbs: Vec<_> = snap
        .personal_bests
        .iter()
        .filter(|p| p.mode == "words")
        .collect();
    let time_pbs: Vec<_> = snap
        .personal_bests
        .iter()
        .filter(|p| p.mode == "time")
        .collect();
    let pb_group = |title: &str, items: Vec<&crate::stats::PersonalBestItem>| {
        let mut r = row().w_full().gap(8.0);
        for pb in items {
            let lbl = if pb.mode == "words" {
                format!("{}", pb.mode_limit)
            } else {
                format!("{}s", pb.mode_limit)
            };
            let has_pb = pb.wpm > 0.0;
            let is_top = has_pb && (pb.wpm - peak_pb).abs() < 0.01;
            let val = if has_pb {
                (pb.wpm.round() as i32).to_string()
            } else {
                "—".to_owned()
            };
            let acc_str = if has_pb {
                format!("{:.0}%", pb.accuracy)
            } else {
                " ".to_owned()
            };
            r = r.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .items_center()
                    .gap(2.0)
                    .child(
                        text(lbl)
                            .font(fonts::style(font, 11.0, 500.0).features("'tnum' 1"))
                            .color(theme.text_subtle),
                    )
                    .child(
                        text(val)
                            .font(
                                fonts::style(font, 26.0, 800.0)
                                    .lh(30.0)
                                    .features("'tnum' 1"),
                            )
                            .color(if is_top {
                                theme.accent
                            } else if has_pb {
                                theme.text
                            } else {
                                theme.text_muted.alpha(0.5)
                            }),
                    )
                    .child(
                        text(acc_str)
                            .font(fonts::style(font, 11.0, 400.0).features("'tnum' 1"))
                            .color(theme.text_subtle.alpha(0.75)),
                    ),
            );
        }
        col()
            .grow(1.0)
            .min_w(0.0)
            .px(18.0)
            .py(14.0)
            .gap(10.0)
            .radius(10.0)
            .fill(theme.surface.alpha(0.32))
            .child(
                text(title.to_owned())
                    .font(fonts::style(font, 11.5, 600.0))
                    .color(theme.text_subtle.alpha(0.8)),
            )
            .child(r)
    };
    let lang_lbl = crate::engine::format_language_label(&s.config.language);
    let pb_scope_label = match (s.config.punctuation, s.config.numbers) {
        (false, false) => lang_lbl.into_owned(),
        (true, false) => format!("{lang_lbl} · punc"),
        (false, true) => format!("{lang_lbl} · num"),
        (true, true) => format!("{lang_lbl} · punc · num"),
    };
    let pb_section = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text("personal bests")
                        .font(fonts::style(font, 11.5, 600.0))
                        .color(theme.text_subtle),
                )
                .child(
                    text(pb_scope_label)
                        .font(fonts::style(font, 11.0, 500.0))
                        .color(theme.text_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(pb_group("words", words_pbs))
                .child(pb_group("time", time_pbs)),
        );

    let mom = snap.momentum;
    let mom_rows: Vec<(&str, String, String, String, Option<bool>)> = if mom.total_completed > 0 {
        vec![
            (
                "wpm",
                format!("{}", mom.best_wpm.round() as i32),
                format!("{:.1}", mom.avg_wpm),
                format!("{:.1}", mom.recent_wpm),
                Some(mom.recent_wpm >= mom.avg_wpm),
            ),
            (
                "raw",
                format!("{}", mom.best_raw.round() as i32),
                format!("{:.1}", mom.avg_raw),
                format!("{:.1}", mom.recent_raw),
                Some(mom.recent_raw >= mom.avg_raw),
            ),
            (
                "accuracy",
                format!("{:.1}%", mom.best_acc),
                format!("{:.1}%", mom.avg_acc),
                format!("{:.1}%", mom.recent_acc),
                Some(mom.recent_acc >= mom.avg_acc),
            ),
            (
                "consistency",
                format!("{:.0}%", mom.best_con),
                format!("{:.0}%", mom.avg_con),
                format!("{:.0}%", mom.recent_con),
                Some(mom.recent_con >= mom.avg_con),
            ),
        ]
    } else {
        vec![
            ("wpm", "—".into(), "—".into(), "—".into(), None),
            ("raw", "—".into(), "—".into(), "—".into(), None),
            ("accuracy", "—".into(), "—".into(), "—".into(), None),
            ("consistency", "—".into(), "—".into(), "—".into(), None),
        ]
    };

    let mut mom_box = col()
        .w_full()
        .gap(0.0)
        .child(
            row()
                .w_full()
                .pb(8.0)
                .items_center()
                .justify_between()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.06))
                .child(
                    text("momentum")
                        .font(fonts::style(font, 13.0, 600.0))
                        .color(theme.text_subtle),
                )
                .child(
                    text("peak vs lifetime vs last 10")
                        .font(fonts::style(font, 11.0, 400.0))
                        .color(theme.text_subtle.alpha(0.65)),
                ),
        )
        .child(
            row()
                .w_full()
                .py(8.0)
                .gap(16.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.05))
                .child(
                    el().grow(1.0).child(
                        text("metric")
                            .font(fonts::style(font, 11.0, 500.0))
                            .color(theme.text_subtle.alpha(0.75)),
                    ),
                )
                .child(
                    el().w(120.0).justify_end().child(
                        text("peak")
                            .font(fonts::style(font, 11.0, 500.0))
                            .color(theme.text_subtle.alpha(0.75)),
                    ),
                )
                .child(
                    el().w(120.0).justify_end().child(
                        text("lifetime")
                            .font(fonts::style(font, 11.0, 500.0))
                            .color(theme.text_subtle.alpha(0.75)),
                    ),
                )
                .child(
                    el().w(130.0).justify_end().child(
                        text("last 10")
                            .font(fonts::style(font, 11.0, 500.0))
                            .color(theme.text_subtle.alpha(0.75)),
                    ),
                ),
        );
    for (idx, (lbl, best, avg, rec, up)) in mom_rows.iter().enumerate() {
        let mut r = row().w_full().py(9.0).gap(16.0).items_center();
        if idx + 1 < mom_rows.len() {
            r = r.border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.04));
        }
        let rec_cell = match up {
            Some(true) => row()
                .gap(5.0)
                .items_center()
                .child(
                    text(rec.clone())
                        .font(fonts::style(font, 14.0, 700.0).features("'tnum' 1"))
                        .color(theme.text),
                )
                .child(
                    text("↑")
                        .font(fonts::style(font, 12.0, 700.0))
                        .color(theme.accent),
                ),
            Some(false) => row()
                .gap(5.0)
                .items_center()
                .child(
                    text(rec.clone())
                        .font(fonts::style(font, 14.0, 700.0).features("'tnum' 1"))
                        .color(theme.text),
                )
                .child(
                    text("↓")
                        .font(fonts::style(font, 12.0, 700.0))
                        .color(theme.error),
                ),
            None => row().child(
                text(rec.clone())
                    .font(fonts::style(font, 14.0, 500.0))
                    .color(theme.text_subtle),
            ),
        };
        mom_box = mom_box.child(
            r.child(
                el().grow(1.0).child(
                    text(*lbl)
                        .font(fonts::style(font, 13.0, 500.0))
                        .color(theme.text),
                ),
            )
            .child(
                el().w(120.0).justify_end().child(
                    text(best.clone())
                        .font(fonts::style(font, 14.0, 700.0).features("'tnum' 1"))
                        .color(theme.accent),
                ),
            )
            .child(
                el().w(120.0).justify_end().child(
                    text(avg.clone())
                        .font(fonts::style(font, 13.5, 400.0).features("'tnum' 1"))
                        .color(theme.text_subtle),
                ),
            )
            .child(el().w(130.0).justify_end().child(rec_cell)),
        );
    }

    let mut filter_pills = row().gap(4.0).items_center();
    for mode in ["all", "words", "time", "zen"] {
        let active = s.history_filter == mode;
        let m = mode;
        filter_pills = filter_pills.child(
            tactile(
                row()
                    .key(format!("hist-filter-{mode}"))
                    .h(26.0)
                    .px(10.0)
                    .radius(5.0)
                    .items_center()
                    .fill(if active {
                        theme.accent
                    } else {
                        theme.surface.alpha(0.7)
                    })
                    .border(1.0, if active { theme.accent } else { theme.border })
                    .hover(if active {
                        theme.accent
                    } else {
                        theme.sub_surface
                    })
                    .cursor(Cursor::Pointer)
                    .child(
                        text(mode)
                            .font(fonts::style(font, 11.5, if active { 700.0 } else { 500.0 }))
                            .color(if active {
                                theme.accent_fg
                            } else {
                                theme.text_subtle
                            }),
                    ),
            )
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.set_history_filter(m, tx)),
        );
    }

    let mut hist_section = col()
        .key("hist-section")
        .w_full()
        .gap(0.0)
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(
            row()
                .w_full()
                .pb(10.0)
                .justify_between()
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.06))
                .child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(
                            text("history")
                                .font(fonts::style(font, 13.0, 600.0))
                                .color(theme.text_subtle),
                        )
                        .child(
                            text(format!("{}", snap.total_filtered))
                                .font(fonts::style(font, 11.5, 400.0).features("'tnum' 1"))
                                .color(theme.text_subtle.alpha(0.6)),
                        ),
                )
                .child(filter_pills),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.05))
                .child(hist_hdr("date", 148.0, false, font, theme))
                .child(hist_hdr("mode", 104.0, false, font, theme))
                .child(hist_hdr("wpm", 68.0, true, font, theme))
                .child(hist_hdr("raw", 64.0, true, font, theme))
                .child(hist_hdr("acc", 68.0, true, font, theme))
                .child(hist_hdr("con", 68.0, true, font, theme))
                .child(hist_hdr("chars", 150.0, true, font, theme)),
        );

    if snap.history.is_empty() {
        hist_section = hist_section.child(
            el().w_full().py(28.0).center().child(
                text("no tests recorded yet")
                    .font(fonts::style(font, 13.0, 500.0))
                    .color(theme.text_subtle),
            ),
        );
    } else {
        for (idx, item) in snap.history.iter().enumerate() {
            let mode_str = match item.mode.as_str() {
                "words" => format!("words {}", item.mode_limit),
                "zen" => "zen".to_owned(),
                _ => format!("time {}s", item.mode_limit),
            };
            let mut chars_str = String::with_capacity(16);
            let mut c_spans = Vec::with_capacity(7);
            for (idx_seg, (val, col)) in [
                (item.correct_chars, theme.text),
                (item.incorrect_chars, theme.error),
                (item.extra_chars, theme.overflow),
                (item.missed_chars, theme.text_subtle),
            ]
            .into_iter()
            .enumerate()
            {
                if idx_seg > 0 {
                    let slash_start = chars_str.len();
                    chars_str.push('/');
                    c_spans.push(Span::new(slash_start, chars_str.len()).color(theme.text_muted));
                }
                let start = chars_str.len();
                let _ = write!(chars_str, "{val}");
                c_spans.push(Span::new(start, chars_str.len()).color(col));
            }
            let mut hr = row()
                .key(format!("hist-row-{idx}"))
                .w_full()
                .px(10.0)
                .py(9.0)
                .gap(12.0)
                .radius(5.0)
                .items_center()
                .hover(theme.ink_overlay(0.035));
            if idx + 1 < snap.history.len() {
                hr = hr.border_sides([0.0, 0.0, 1.0, 0.0], theme.ink_overlay(0.035));
            }
            hist_section = hist_section.child(
                hr.child(hist_cell(
                    &format_local_short(item.timestamp),
                    148.0,
                    theme.text_subtle,
                    400.0,
                    false,
                    font,
                ))
                .child(hist_cell(&mode_str, 104.0, theme.text, 500.0, false, font))
                .child(hist_cell(
                    &(item.wpm.round() as i32).to_string(),
                    68.0,
                    theme.accent,
                    700.0,
                    true,
                    font,
                ))
                .child(hist_cell(
                    &(item.raw_wpm.round() as i32).to_string(),
                    64.0,
                    theme.text_subtle,
                    400.0,
                    true,
                    font,
                ))
                .child(hist_cell(
                    &format!("{:.0}%", item.accuracy),
                    68.0,
                    theme.text,
                    500.0,
                    true,
                    font,
                ))
                .child(hist_cell(
                    &format!("{:.0}%", item.consistency),
                    68.0,
                    theme.text_subtle,
                    400.0,
                    true,
                    font,
                ))
                .child(
                    el().w(150.0).grow(1.0).justify_end().child(
                        rich(chars_str, c_spans)
                            .font(fonts::style(font, 12.5, 500.0).features("'tnum' 1"))
                            .nowrap(),
                    ),
                ),
            );
        }
        if snap.total_filtered > s.history_limit as i32 {
            let label = format!(
                "load more ({} of {})",
                snap.history.len(),
                snap.total_filtered
            );
            hist_section = hist_section.child(
                el().key("stats-load-more-wrap")
                    .w_full()
                    .pt(12.0)
                    .center()
                    .child(
                        tactile(
                            row()
                                .key("stats-load-more")
                                .h(32.0)
                                .px(16.0)
                                .radius(6.0)
                                .items_center()
                                .fill(theme.surface.alpha(0.7))
                                .border(1.0, theme.border)
                                .hover(theme.sub_surface)
                                .cursor(Cursor::Pointer)
                                .child(
                                    text(label)
                                        .font(fonts::style(font, 12.0, 500.0).features("'tnum' 1"))
                                        .color(theme.text),
                                ),
                        )
                        .on_press(|s: &mut AppState, tx: &mut Tx| s.load_more_history(tx)),
                    ),
            );
        }
    }

    let mut page = col()
        .key("stats-page")
        .w_full()
        .h_full()
        .items_center()
        .pt(TITLEBAR_HEIGHT)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(nav_bar);

    if let Some(err) = s.stats.last_error().or(s.stats_error.as_deref()) {
        page = page.child(
            el().key("stats-storage-error").pt(8.0).child(
                text(err.to_owned())
                    .font(fonts::style(font, 12.0, 500.0))
                    .color(theme.error),
            ),
        );
    }

    let body = col()
        .w(content_w)
        .py(20.0)
        .pb(48.0)
        .gap(28.0)
        .child(vitals)
        .child(pb_section)
        .child(heatmap_view(
            &snap.activity,
            snap.period_tests,
            s.hover.heatmap,
            content_w,
            font,
            theme,
        ))
        .child(mom_box)
        .child(hist_section);

    page.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

fn vital_col(
    label: &str,
    value: &str,
    sub: Option<&str>,
    color: Color,
    font: Family,
    theme: &Theme,
) -> El {
    let mut c = col()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(2.0)
        .child(
            text(label.to_owned())
                .font(fonts::style(font, 11.0, 500.0))
                .color(theme.text_subtle),
        )
        .child(
            text(value.to_owned())
                .font(
                    fonts::style(font, 26.0, 800.0)
                        .lh(30.0)
                        .features("'tnum' 1"),
                )
                .color(color),
        );
    if let Some(sub_text) = sub {
        c = c.child(
            text(sub_text.to_owned())
                .font(fonts::style(font, 10.5, 400.0).features("'tnum' 1"))
                .color(theme.text_subtle.alpha(0.7)),
        );
    }
    c
}

fn hist_hdr(label: &str, width: f32, align_end: bool, font: Family, theme: &Theme) -> El {
    let mut cell = el().w(width).grow(1.0);
    if align_end {
        cell = cell.justify_end();
    }
    cell.child(
        text(label.to_owned())
            .font(fonts::style(font, 11.0, 500.0))
            .color(theme.text_subtle.alpha(0.75))
            .nowrap(),
    )
}

fn hist_cell(
    val: &str,
    width: f32,
    color: Color,
    weight: f32,
    align_end: bool,
    font: Family,
) -> El {
    let mut cell = el().w(width).grow(1.0);
    if align_end {
        cell = cell.justify_end();
    }
    cell.child(
        text(val.to_owned())
            .font(fonts::style(font, 12.5, weight).features("'tnum' 1"))
            .color(color)
            .nowrap(),
    )
}
