use rune::tok::Family;
use rune::{El, Shape, col, el, row, text};

use crate::AppState;
use crate::fonts;
use crate::stats::DayActivityItem;
use crate::theme::Theme;

const MONTH_NAMES: [&str; 13] = [
    "", "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

const LEFT_M: f32 = 34.0;
const RIGHT_M: f32 = 12.0;
const TOP_M: f32 = 22.0;

pub fn heatmap_view(
    items: &[DayActivityItem],
    period_tests: i32,
    hovered_idx: Option<usize>,
    content_w: f32,
    font: Family,
    theme: &Theme,
) -> El {
    let accent = theme.accent;
    let muted = theme.text_muted;
    let box_w = (content_w - 40.0).max(580.0);
    let avail_w = (box_w - LEFT_M - RIGHT_M).max(520.0);
    let step = avail_w / 52.0;
    let cell_size = (step - 3.5).clamp(6.0, 14.0);
    let rad = if cell_size > 10.0 { 2.5 } else { 1.8 };
    let grid_h = TOP_M + 7.0 * step + 4.0;

    let mut shape = Shape::new().view_box(box_w, grid_h);

    if items.is_empty() {
        for w in 0..52 {
            for r in 0..7 {
                shape = shape.rounded_rect(
                    [
                        LEFT_M + w as f32 * step,
                        TOP_M + r as f32 * step,
                        cell_size,
                        cell_size,
                    ],
                    rad,
                    muted.alpha(0.16),
                );
            }
        }
    } else {
        for item in items {
            if item.week_index >= 52 {
                continue;
            }
            let x = LEFT_M + item.week_index as f32 * step;
            let y = TOP_M + item.day_of_week as f32 * step;
            let color = if item.is_future {
                muted.alpha(0.05)
            } else if item.count == 0 {
                muted.alpha(0.16)
            } else if item.count <= 2 {
                accent.alpha(0.32)
            } else if item.count <= 5 {
                accent.alpha(0.64)
            } else {
                accent
            };
            shape = shape.rounded_rect([x, y, cell_size, cell_size], rad, color);
        }
    }

    let mut overlay = el()
        .key("heatmap-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .instant_changes();
    for (label, row_idx) in [("mon", 0.0_f32), ("wed", 2.0), ("fri", 4.0)] {
        overlay = overlay.child(
            el().absolute(2.0, TOP_M + row_idx * step).child(
                text(label)
                    .font(fonts::style(font, 9.5, 400.0))
                    .color(theme.text_subtle.alpha(0.75)),
            ),
        );
    }

    if !items.is_empty() {
        let mut last_month = 0u32;
        let mut last_label_week: isize = -5;
        for w in 0..52usize {
            if let Some(item) = items.get(w * 7) {
                let m = item.month;
                if (1..=12).contains(&m) {
                    if last_month == 0 {
                        last_month = m;
                    } else if m != last_month {
                        if (w as isize) - last_label_week >= 3 && w <= 49 {
                            overlay = overlay.child(
                                el().absolute(LEFT_M + w as f32 * step, 2.0).child(
                                    text(MONTH_NAMES[m as usize])
                                        .font(fonts::style(font, 9.5, 400.0))
                                        .color(theme.text_subtle.alpha(0.75)),
                                ),
                            );
                            last_label_week = w as isize;
                        }
                        last_month = m;
                    }
                }
            }
        }
    }

    let period_label = if period_tests == 1 {
        "1 test in the last year".to_owned()
    } else {
        format!("{period_tests} tests in the last year")
    };

    let hover_text = hovered_idx
        .and_then(|idx| items.get(idx))
        .filter(|it| !it.is_future)
        .map(|it| match it.count {
            0 => format!("{} · 0 tests", it.date_str),
            1 => format!("{} · 1 test", it.date_str),
            n => format!("{} · {n} tests", it.date_str),
        });

    let legend_shape = Shape::new()
        .rounded_rect([0.0, 1.0, 11.0, 11.0], 2.5, muted.alpha(0.16))
        .rounded_rect([15.0, 1.0, 11.0, 11.0], 2.5, accent.alpha(0.32))
        .rounded_rect([30.0, 1.0, 11.0, 11.0], 2.5, accent.alpha(0.64))
        .rounded_rect([45.0, 1.0, 11.0, 11.0], 2.5, accent)
        .view_box(56.0, 13.0);

    let grid_el = el()
        .key("heatmap-grid")
        .w(box_w)
        .h(grid_h)
        .child(el().w(box_w).h(grid_h).shape(shape))
        .child(overlay)
        .on_pointer_move_local(|s: &mut AppState, ev, tx| {
            let avail_w = (ev.w - LEFT_M - RIGHT_M).max(520.0);
            let step = avail_w / 52.0;
            let next = if ev.x < LEFT_M || ev.y < TOP_M {
                None
            } else {
                let w = ((ev.x - LEFT_M) / step) as usize;
                let r = ((ev.y - TOP_M) / step) as usize;
                if w < 52 && r < 7 {
                    Some(w * 7 + r)
                } else {
                    None
                }
            };
            if s.hover.heatmap == next {
                tx.live_only();
                return;
            }
            s.hover.heatmap = next;
        })
        .on_hover_change(|s: &mut AppState, hovering, tx| {
            let next = if hovering { s.hover.heatmap } else { None };
            if s.hover.heatmap == next {
                tx.live_only();
                return;
            }
            s.hover.heatmap = next;
        });

    let footer_left = el()
        .h(16.0)
        .items_center()
        .child(if let Some(msg) = hover_text {
            text(msg)
                .font(fonts::style(font, 11.0, 500.0).features("'tnum' 1"))
                .color(theme.text_subtle)
        } else {
            text("hover a square to inspect")
                .font(fonts::style(font, 10.5, 400.0))
                .color(theme.text_subtle.alpha(0.45))
        });

    col()
        .key("stats-heatmap")
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.surface.alpha(0.32))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text("activity")
                        .font(fonts::style(font, 13.0, 600.0))
                        .color(theme.text_subtle),
                )
                .child(
                    text(period_label)
                        .font(fonts::style(font, 11.5, 400.0).features("'tnum' 1"))
                        .color(theme.text_subtle.alpha(0.8)),
                ),
        )
        .child(grid_el)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(footer_left)
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text("less")
                                .font(fonts::style(font, 10.5, 400.0))
                                .color(theme.text_subtle.alpha(0.75)),
                        )
                        .child(el().size(56.0, 13.0).shape(legend_shape))
                        .child(
                            text("more")
                                .font(fonts::style(font, 10.5, 400.0))
                                .color(theme.text_subtle.alpha(0.75)),
                        ),
                ),
        )
}
