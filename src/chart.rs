use rune::tok::Family;
use rune::{Anim, Color, El, LineCap, Path, Shape, StrokeStyle, Transition, col, el, row, text};

use crate::AppState;
use crate::engine::TimelineSample;
use crate::fonts;
use crate::theme::Theme;

const LEFT_M: f32 = 38.0;
const RIGHT_M: f32 = 28.0;
const TOP_M: f32 = 24.0;
const BOTTOM_M: f32 = 28.0;
const SIDE_PAD: f32 = 8.0;
const CHART_H: f32 = 228.0;

fn sample_x(sec: usize, min_sec: usize, max_sec: usize, plot_inner_w: f32) -> f32 {
    let progress = if max_sec > min_sec {
        (sec - min_sec) as f32 / (max_sec - min_sec) as f32
    } else {
        0.5
    };
    LEFT_M + SIDE_PAD + progress * plot_inner_w
}

fn spline_path(pts: &[[f32; 2]], min_y: f32, max_y: f32) -> Path {
    let mut path = Path::new();
    if pts.is_empty() {
        return path;
    }
    path = path.move_to(pts[0]);
    if pts.len() == 1 {
        return path.line_to(pts[0]);
    }
    if pts.len() == 2 {
        return path.line_to(pts[1]);
    }
    let tension = 0.22_f32;
    for i in 0..pts.len() - 1 {
        let p0 = if i > 0 { pts[i - 1] } else { pts[i] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 < pts.len() { pts[i + 2] } else { p2 };
        let cp1 = [
            p1[0] + (p2[0] - p0[0]) * tension,
            (p1[1] + (p2[1] - p0[1]) * tension).clamp(min_y, max_y),
        ];
        let cp2 = [
            p2[0] - (p3[0] - p1[0]) * tension,
            (p2[1] - (p3[1] - p1[1]) * tension).clamp(min_y, max_y),
        ];
        path = path.cubic_to(cp1, cp2, p2);
    }
    path
}

fn error_mark(s: Shape, cx: f32, cy: f32, r: f32, color: Color) -> Shape {
    s.line(
        [cx - r, cy - r],
        [cx + r, cy + r],
        1.9,
        LineCap::Round,
        color,
    )
    .line(
        [cx + r, cy - r],
        [cx - r, cy + r],
        1.9,
        LineCap::Round,
        color,
    )
}

const COS_PI_8: f32 = 0.923_879_5;
const SIN_PI_8: f32 = 0.382_683_43;
const SQRT1_2: f32 = std::f32::consts::FRAC_1_SQRT_2;

const UNIT_CIRCLE_16: [[f32; 2]; 16] = [
    [1.0, 0.0],
    [COS_PI_8, SIN_PI_8],
    [SQRT1_2, SQRT1_2],
    [SIN_PI_8, COS_PI_8],
    [0.0, 1.0],
    [-SIN_PI_8, COS_PI_8],
    [-SQRT1_2, SQRT1_2],
    [-COS_PI_8, SIN_PI_8],
    [-1.0, 0.0],
    [-COS_PI_8, -SIN_PI_8],
    [-SQRT1_2, -SQRT1_2],
    [-SIN_PI_8, -COS_PI_8],
    [0.0, -1.0],
    [SIN_PI_8, -COS_PI_8],
    [SQRT1_2, -SQRT1_2],
    [COS_PI_8, -SIN_PI_8],
];

fn circle_fill(s: Shape, cx: f32, cy: f32, r: f32, color: Color) -> Shape {
    let mut p = Path::new().move_to([cx + UNIT_CIRCLE_16[0][0] * r, cy + UNIT_CIRCLE_16[0][1] * r]);
    for &[ux, uy] in &UNIT_CIRCLE_16[1..] {
        p = p.line_to([cx + ux * r, cy + uy * r]);
    }
    s.fill_path(&p.close(), color)
}

pub fn result_chart_view(
    samples: &[TimelineSample],
    pb_wpm: f64,
    hovered_idx: Option<usize>,
    chart_w: f32,
    font: Family,
    theme: &Theme,
) -> El {
    let plot_w = (chart_w - LEFT_M - RIGHT_M).max(120.0);
    let plot_h = (CHART_H - TOP_M - BOTTOM_M).max(120.0);
    let plot_inner_w = (plot_w - 2.0 * SIDE_PAD).max(40.0);

    let mut max_wpm = 30.0_f64;
    let mut min_sec = 1usize;
    let mut max_sec = 1usize;
    let mut max_errors = 0usize;

    if let Some(first) = samples.first() {
        min_sec = first.second;
        max_sec = first.second;
        for s in samples {
            min_sec = min_sec.min(s.second);
            max_sec = max_sec.max(s.second);
            max_wpm = max_wpm.max(s.raw_wpm).max(s.wpm);
            max_errors = max_errors.max(s.errors);
        }
    }
    if pb_wpm > max_wpm {
        max_wpm = pb_wpm;
    }
    let num_grid = 3usize;
    let step_wpm = ((max_wpm / num_grid as f64) / 10.0).ceil().max(2.0) * 10.0;
    max_wpm = step_wpm * num_grid as f64;
    let error_axis_max = max_errors.max(1);

    let accent = theme.accent;
    let subtle = theme.text_subtle;
    let err_col = theme.error;

    let mut shape = Shape::new().view_box(chart_w, CHART_H);
    let baseline_y = TOP_M + plot_h;

    // Monkeytype-style subtle horizontal gridlines (no heavy outer box).
    for g in 0..=num_grid {
        let y = baseline_y - (g as f32 / num_grid as f32) * plot_h;
        let alpha = if g == 0 { 0.16 } else { 0.07 };
        shape = shape.line(
            [LEFT_M, y],
            [LEFT_M + plot_w, y],
            1.0,
            LineCap::Butt,
            subtle.alpha(alpha),
        );
    }

    // Subtle vertical gridlines aligned with x ticks.
    let total_secs = max_sec.saturating_sub(min_sec);
    let tick_step = if total_secs <= 15 {
        1
    } else if total_secs <= 30 {
        2
    } else {
        5
    };
    for sec in min_sec..=max_sec {
        if (sec - min_sec).is_multiple_of(tick_step) || sec == min_sec || sec == max_sec {
            let x = sample_x(sec, min_sec, max_sec, plot_inner_w);
            shape = shape.line(
                [x, TOP_M],
                [x, baseline_y],
                1.0,
                LineCap::Butt,
                subtle.alpha(0.055),
            );
        }
    }

    // Subtle Monkeytype PB reference line (1px horizontal line across plot).
    let has_pb = pb_wpm > 0.0;
    let pb_y = (baseline_y - (pb_wpm / max_wpm) as f32 * plot_h).clamp(TOP_M, baseline_y);
    if has_pb {
        shape = shape.line(
            [LEFT_M, pb_y],
            [LEFT_M + plot_w, pb_y],
            1.0,
            LineCap::Butt,
            subtle.alpha(0.35),
        );
    }

    if !samples.is_empty() {
        let mut raw_pts = Vec::with_capacity(samples.len());
        let mut net_pts = Vec::with_capacity(samples.len());
        for s in samples {
            let x = sample_x(s.second, min_sec, max_sec, plot_inner_w);
            let yr = (baseline_y - (s.raw_wpm / max_wpm) as f32 * plot_h).clamp(TOP_M, baseline_y);
            let yn = (baseline_y - (s.wpm / max_wpm) as f32 * plot_h).clamp(TOP_M, baseline_y);
            raw_pts.push([x, yr]);
            net_pts.push([x, yn]);
        }

        // Monkeytype raw WPM line: dashed muted accent, no dots, no area fill.
        let raw_path = spline_path(&raw_pts, TOP_M, baseline_y);
        let raw_style = StrokeStyle::new().with_dash_array([6.0, 6.0]);
        shape = shape.stroke_path_styled(&raw_path, 1.8, &raw_style, accent.alpha(0.55));

        // Primary solid net WPM spline with tiny point markers.
        let net_path = spline_path(&net_pts, TOP_M, baseline_y);
        shape = shape.stroke_path(&net_path, 2.8, LineCap::Round, accent);
        for pt in &net_pts {
            shape = circle_fill(shape, pt[0], pt[1], 1.8, accent);
        }

        // Crisp bare error crosses matching Monkeytype's crossRot scatter markers.
        for s in samples {
            if s.errors > 0 {
                let x = sample_x(s.second, min_sec, max_sec, plot_inner_w);
                let ey = (baseline_y - (s.errors as f32 / error_axis_max as f32) * plot_h)
                    .clamp(TOP_M + 3.0, baseline_y - 3.0);
                shape = error_mark(shape, x, ey, 3.2, err_col);
            }
        }
    }

    // Hover crosshair & halos (no animation: functional chart scrubbing must feel instant).
    let mut overlay = el()
        .key("chart-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .instant_changes();

    // Minimal axis headers directly above the tick columns (avoids broken rotated text layers in Rune Vulkan).
    overlay = overlay
        .child(
            el().w(LEFT_M - 10.0)
                .justify_end()
                .absolute(0.0, 2.0)
                .child(
                    text("wpm")
                        .font(fonts::style(font, 10.0, 500.0).lh(12.0))
                        .color(subtle.alpha(0.68))
                        .nowrap(),
                ),
        )
        .child(
            el().w(24.0)
                .justify_start()
                .absolute(LEFT_M + plot_w + 8.0, 2.0)
                .child(
                    text("err")
                        .font(fonts::style(font, 10.0, 500.0).lh(12.0))
                        .color(subtle.alpha(0.68))
                        .nowrap(),
                ),
        );

    if samples.is_empty() {
        overlay = overlay.child(
            el().w(plot_w)
                .h(plot_h)
                .center()
                .absolute(LEFT_M, TOP_M)
                .child(
                    text("not enough data")
                        .font(fonts::style(font, 12.5, 500.0))
                        .color(subtle.alpha(0.65)),
                ),
        );
    }

    if let Some(idx) = hovered_idx.filter(|&i| i < samples.len()) {
        let s = samples[idx];
        let hx = sample_x(s.second, min_sec, max_sec, plot_inner_w);
        let hy_net = (baseline_y - (s.wpm / max_wpm) as f32 * plot_h).clamp(TOP_M, baseline_y);
        let hy_raw = (baseline_y - (s.raw_wpm / max_wpm) as f32 * plot_h).clamp(TOP_M, baseline_y);
        let ch_path = Path::new().move_to([hx, TOP_M]).line_to([hx, baseline_y]);
        let ch_style = StrokeStyle::new().with_dash_array([2.5, 3.0]);
        shape = shape.stroke_path_styled(&ch_path, 1.0, &ch_style, subtle.alpha(0.45));
        shape = circle_fill(shape, hx, hy_net, 6.0, accent.alpha(0.28));
        shape = circle_fill(shape, hx, hy_net, 3.0, accent);
        shape = circle_fill(shape, hx, hy_raw, 4.5, subtle.alpha(0.24));
        shape = circle_fill(shape, hx, hy_raw, 2.2, subtle.alpha(0.9));

        let tip_est_w = 148.0;
        let tip_h = if s.errors > 0 { 60.0 } else { 44.0 };
        let mut tip_x = hx + 12.0;
        if tip_x + tip_est_w > LEFT_M + plot_w {
            tip_x = (hx - tip_est_w - 12.0).max(LEFT_M + 4.0);
        }
        let mut tip_y = hy_net.min(hy_raw) - tip_h - 8.0;
        if tip_y < TOP_M {
            tip_y = TOP_M + 6.0;
        }
        let sec_suffix = if s.second == 1 { "" } else { "s" };

        let mut tip = col()
            .key("chart-tooltip")
            .min_w(128.0)
            .h(tip_h)
            .px(10.0)
            .py(6.0)
            .gap(2.0)
            .radius(6.0)
            .fill(theme.bg.alpha(0.96))
            .border(1.0, theme.border)
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .absolute(tip_x, tip_y)
            .child(
                text(format!("{} second{sec_suffix}", s.second))
                    .font(fonts::style(font, 10.5, 400.0).features("'tnum' 1"))
                    .color(subtle.alpha(0.85))
                    .nowrap(),
            )
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(format!("{} wpm", s.wpm.round() as i32))
                            .font(fonts::style(font, 12.0, 700.0).features("'tnum' 1"))
                            .color(accent)
                            .nowrap(),
                    )
                    .child(
                        text(format!("raw {}", s.raw_wpm.round() as i32))
                            .font(fonts::style(font, 10.5, 400.0).features("'tnum' 1"))
                            .color(subtle.alpha(0.9))
                            .nowrap(),
                    ),
            );
        if s.errors > 0 {
            let suffix = if s.errors > 1 { "s" } else { "" };
            tip = tip.child(
                text(format!("{} error{suffix}", s.errors))
                    .font(fonts::style(font, 10.5, 500.0).features("'tnum' 1"))
                    .color(err_col)
                    .nowrap(),
            );
        }
        overlay = overlay.child(tip);
    }

    // Y-axis left labels (WPM)
    for g in 0..=num_grid {
        let val = ((max_wpm / num_grid as f64) * g as f64).round() as i32;
        let y = baseline_y - (g as f32 / num_grid as f32) * plot_h;
        overlay = overlay.child(
            el().w(LEFT_M - 10.0)
                .justify_end()
                .absolute(0.0, y - 6.0)
                .child(
                    text(val.to_string())
                        .font(
                            fonts::style(font, 10.0, 400.0)
                                .lh(12.0)
                                .features("'tnum' 1"),
                        )
                        .color(subtle.alpha(0.7))
                        .nowrap(),
                ),
        );
    }

    // Y-axis right labels (Errors)
    let err_step = if error_axis_max > 5 { 2 } else { 1 };
    let mut e = 0usize;
    while e <= error_axis_max {
        let y = baseline_y - (e as f32 / error_axis_max as f32) * plot_h;
        overlay = overlay.child(
            el().w(16.0)
                .justify_start()
                .absolute(LEFT_M + plot_w + 8.0, y - 6.0)
                .child(
                    text(e.to_string())
                        .font(
                            fonts::style(font, 10.0, 400.0)
                                .lh(12.0)
                                .features("'tnum' 1"),
                        )
                        .color(subtle.alpha(0.65))
                        .nowrap(),
                ),
        );
        e += err_step;
    }

    // X-axis tick labels
    for sec in min_sec..=max_sec {
        if (sec - min_sec).is_multiple_of(tick_step) || sec == min_sec || sec == max_sec {
            let x = sample_x(sec, min_sec, max_sec, plot_inner_w);
            overlay = overlay.child(
                el().w(28.0)
                    .justify_center()
                    .absolute(x - 14.0, baseline_y + 8.0)
                    .child(
                        text(sec.to_string())
                            .font(
                                fonts::style(font, 10.0, 400.0)
                                    .lh(12.0)
                                    .features("'tnum' 1"),
                            )
                            .color(subtle.alpha(0.65))
                            .nowrap(),
                    ),
            );
        }
    }

    // Monkeytype-style centered PB pill sitting directly on the PB reference line.
    if has_pb {
        let pill_y = (pb_y - 9.0).clamp(TOP_M, baseline_y - 18.0);
        overlay = overlay.child(
            el().w(plot_w)
                .h(18.0)
                .center()
                .absolute(LEFT_M, pill_y)
                .child(
                    el().px(6.0).py(2.0).radius(3.0).fill(subtle).child(
                        text(format!("PB: {pb_wpm:.2}"))
                            .font(
                                fonts::style(font, 10.0, 600.0)
                                    .lh(12.0)
                                    .features("'tnum' 1"),
                            )
                            .color(theme.subtle_fg)
                            .nowrap(),
                    ),
                ),
        );
    }

    el().key("result-chart")
        .w(chart_w)
        .h(CHART_H)
        .child(el().w(chart_w).h(CHART_H).shape(shape))
        .child(overlay)
        .on_pointer_move_local(move |s: &mut AppState, ev, tx| {
            let samples = s.engine.timeline();
            let pw = (ev.w - LEFT_M - RIGHT_M).max(120.0);
            let next = if samples.is_empty() || ev.x < LEFT_M - 8.0 || ev.x > LEFT_M + pw + 8.0 {
                None
            } else {
                let piw = (pw - 2.0 * SIDE_PAD).max(40.0);
                let min_s = samples.iter().map(|p| p.second).min().unwrap_or(1);
                let max_s = samples.iter().map(|p| p.second).max().unwrap_or(1);
                let mut closest = 0usize;
                let mut min_dist = f32::MAX;
                for (i, sample) in samples.iter().enumerate() {
                    let sx = sample_x(sample.second, min_s, max_s, piw);
                    let d = (ev.x - sx).abs();
                    if d < min_dist {
                        min_dist = d;
                        closest = i;
                    }
                }
                Some(closest)
            };
            if s.hover.chart == next {
                tx.live_only();
                return;
            }
            s.hover.chart = next;
        })
        .on_hover_change(|s: &mut AppState, hovering, tx| {
            let next = if hovering { s.hover.chart } else { None };
            if s.hover.chart == next {
                tx.live_only();
                return;
            }
            s.hover.chart = next;
        })
}
