use rune::tok::{Family, TextStyle};
use rune::{
    Anim, Color, Cursor, Drag, El, Icon, Phase, Shadow, Span, Transition, Tx, col, el, icon, rich,
    row, rule, text,
};

use crate::AppState;
use crate::config::CaretStyle;
use crate::engine::format_language_label;
use crate::fonts;
use crate::icons;
use crate::motion::{self, ToggleColors};
use crate::theme::{Theme, color_luminance, shift_srgb};

pub(super) const VOLUME_STOPS: [u32; 5] = [0, 25, 50, 75, 100];

/// Theme-derived surface and hairline tokens for layered settings cards.
pub(super) struct SettingsPal {
    pub(super) bg: Color,
    pub(super) layer1: Color,
    pub(super) layer2: Color,
    pub(super) layer3: Color,
    pub(super) hover: Color,
    pub(super) border_muted: Color,
    pub(super) border_base: Color,
    pub(super) border_strong: Color,
    pub(super) menu_ring: Color,
    pub(super) drop_shadow: Color,
    pub(super) ink: Color,
    pub(super) muted: Color,
    pub(super) accent: Color,
    pub(super) accent_fg: Color,
    pub(super) error: Color,
    pub(super) marker: Color,
    pub(super) toggle_off: Color,
    pub(super) thumb_off: Color,
    pub(super) font: Family,
}

pub(super) fn settings_pal(theme: &Theme, font: Family, transparent_bg: bool) -> SettingsPal {
    let dark = color_luminance(theme.bg) < 0.25;
    let dir = if dark { 1.0 } else { -1.0 };
    let ink_ref = if dark { Color::WHITE } else { Color::BLACK };
    let layer1_base = shift_srgb(theme.bg, dir * 0.036);
    SettingsPal {
        bg: if transparent_bg {
            Color::TRANSPARENT
        } else {
            theme.bg
        },
        layer1: if transparent_bg {
            layer1_base.alpha(0.62)
        } else {
            layer1_base
        },
        layer2: shift_srgb(theme.bg, dir * 0.068),
        layer3: shift_srgb(theme.bg, dir * 0.105),
        hover: shift_srgb(theme.bg, dir * 0.056),
        border_muted: ink_ref.alpha(if dark { 0.085 } else { 0.10 }),
        border_base: ink_ref.alpha(if dark { 0.07 } else { 0.085 }),
        border_strong: ink_ref.alpha(if dark { 0.34 } else { 0.28 }),
        menu_ring: ink_ref.alpha(if dark { 0.12 } else { 0.14 }),
        drop_shadow: Color::BLACK.alpha(if dark { 0.24 } else { 0.08 }),
        ink: theme.text,
        muted: theme.text_subtle,
        accent: theme.accent,
        accent_fg: theme.accent_fg,
        error: theme.error,
        marker: ink_ref.alpha(0.22),
        toggle_off: ink_ref.alpha(if dark { 0.15 } else { 0.16 }),
        thumb_off: if dark {
            Color::WHITE.alpha(0.92)
        } else {
            Color::WHITE
        },
        font,
    }
}

pub(super) fn ring_in(c: Color) -> Shadow {
    Shadow {
        spread: 0.5,
        color: c,
        inset: true,
        ..Shadow::default()
    }
}

pub(super) fn ring_out(c: Color) -> Shadow {
    Shadow {
        spread: 0.5,
        color: c,
        ..Shadow::default()
    }
}

pub(super) fn mono(sp: &SettingsPal, size: f32, weight: f32) -> TextStyle {
    fonts::style(sp.font, size, weight)
}

pub(super) fn mono_tnum(sp: &SettingsPal, size: f32, weight: f32) -> TextStyle {
    fonts::style(sp.font, size, weight).features("'tnum' 1")
}

fn contains_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.is_empty() {
            return true;
        }
        return n.len() <= h.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    haystack.to_lowercase().contains(needle_lower)
}

pub(super) fn matches_query(query_lower: &str, terms: &[&str]) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    for tok in query_lower.split_whitespace() {
        if !terms.iter().any(|t| contains_case_insensitive(t, tok)) {
            return false;
        }
    }
    true
}

pub(super) fn title_lang(code: &str) -> String {
    let raw = format_language_label(code);
    let mut chars = raw.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => raw.into_owned(),
    }
}

pub(super) fn theme_dots(t: &Theme, size: f32) -> El {
    row()
        .gap(3.0)
        .items_center()
        .child(
            el().size(size, size)
                .radius(size / 2.0)
                .fill(t.bg)
                .box_shadow(ring_in(Color::WHITE.alpha(0.24))),
        )
        .child(el().size(size, size).radius(size / 2.0).fill(t.text))
        .child(el().size(size, size).radius(size / 2.0).fill(t.accent))
}

pub(super) fn round_toggle(
    key: &'static str,
    a11y_label: &'static str,
    on: bool,
    sp: &SettingsPal,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    motion::toggle_switch(
        key,
        a11y_label,
        on,
        ToggleColors {
            track_on: sp.accent,
            track_off: sp.toggle_off,
            thumb_on: sp.accent_fg,
            thumb_off: sp.thumb_off,
            border_off: sp.border_muted,
        },
        on_press,
    )
}

/// Visual radio preview card:
/// recessed `bg` frame, miniature typing arena fading smoothly into the label,
/// 2 pt neutral border when selected, and an inset 16 pt check badge with a `bg` halo.
pub(super) fn caret_card(
    style: CaretStyle,
    label: &str,
    selected: bool,
    typing_font: Family,
    char_width_ratio: f32,
    sp: &SettingsPal,
) -> El {
    const CARD_W: f32 = 114.0;
    const WINDOW_H: f32 = 52.0;

    let dim = if selected { 1.0 } else { 0.45 };
    let typed = "the ";
    let active = "q";
    let rest = "uick";
    let full = format!("{typed}{active}{rest}");
    let fs = 11.0_f32;
    let char_w = fs * char_width_ratio;
    let lh = 16.0_f32;
    let t_style = fonts::style(typing_font, fs, 400.0).lh(lh);
    let spans = vec![
        Span::new(0, typed.len()).color(sp.ink.alpha(0.9 * dim)),
        Span::new(typed.len(), typed.len() + 1).color(if selected && style == CaretStyle::Block {
            sp.accent_fg
        } else {
            sp.muted.alpha(0.85 * dim)
        }),
        Span::new(typed.len() + 1, full.len()).color(sp.muted.alpha(0.75 * dim)),
    ];
    let caret_color = if selected {
        sp.accent
    } else {
        sp.muted.alpha(dim)
    };
    let cx = typed.len() as f32 * char_w;
    let (bx, by, bw, bh, br) = match style {
        CaretStyle::Line => (cx, 1.0, 2.0, lh - 2.0, 1.0),
        CaretStyle::Block => (cx - 1.0, 0.0, char_w + 2.0, lh, 2.5),
        CaretStyle::Underline => (cx, lh - 2.5, char_w, 2.0, 1.0),
    };

    let sample = el()
        .w(full.len() as f32 * char_w)
        .h(lh)
        .child(
            el().size(bw, bh)
                .radius(br)
                .fill(caret_color)
                .absolute(bx, by),
        )
        .child(
            el().absolute(0.0, 0.0)
                .child(rich(full, spans).font(t_style).nowrap()),
        );

    let mini_border = Color {
        a: sp.border_muted.a * dim,
        ..sp.border_muted
    };
    let mini_window = col()
        .key("sketch")
        .corners([5.0, 5.0, 0.0, 0.0])
        .fill(sp.layer1.alpha(dim))
        .box_shadow(ring_in(mini_border))
        .w_full()
        .h(WINDOW_H)
        .pt(10.0)
        .items_center()
        .child(sample);

    let clear = sp.bg.alpha(0.0);
    let fade = el()
        .key("fade")
        .pin(Some(10.0), Some(10.0), Some(10.0), None)
        .h(WINDOW_H)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, clear),
                (0.45, clear),
                ((WINDOW_H - 12.0) / WINDOW_H, sp.bg),
                (1.0, sp.bg),
            ],
        );

    let sketch_box = el()
        .key("sketch-box")
        .w_full()
        .h(10.0 + WINDOW_H - 14.0)
        .child(
            el().pin(Some(10.0), Some(10.0), Some(10.0), None)
                .h(WINDOW_H)
                .child(mini_window),
        )
        .child(fade);

    let body = col()
        .key("body")
        .w_full()
        .child(sketch_box)
        .child(
            row().key("name").w_full().px(6.0).pb(8.0).center().child(
                text(label.to_owned())
                    .font(mono(sp, 11.0, if selected { 600.0 } else { 500.0 }))
                    .color(if selected { sp.ink } else { sp.muted })
                    .group_color(sp.ink)
                    .nowrap(),
            ),
        );

    let ring = |k: &'static str, c: Color, w: f32| {
        el().key(k)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(8.0)
            .border(w, c)
    };

    let mut card = el()
        .key(format!("set-caret-card-{}", style.as_str()))
        .w(CARD_W)
        .radius(8.0)
        .role("radio")
        .label(format!("Caret style: {label}"))
        .checked(selected)
        .fill(sp.bg)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .child(body)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| {
            s.set_caret_style(style);
            s.close_settings_dropdown();
        });

    if selected {
        card = card
            .child(ring("checked-border", sp.border_strong, 2.0))
            .child(
                el().key("check")
                    .pin(None, Some(6.0), Some(6.0), None)
                    .size(16.0, 16.0)
                    .radius(8.0)
                    .center()
                    .fill(sp.accent)
                    .box_shadow(Shadow {
                        spread: 2.0,
                        color: sp.bg,
                        ..Shadow::default()
                    })
                    .child(icon(&icons::CHECK, 10.0).color(sp.accent_fg)),
            );
    } else {
        card = card
            .child(ring("border", sp.border_muted, 1.0).group_opacity(1.0, 0.0))
            .child(ring("hover-border", sp.border_strong, 1.0).group_opacity(0.0, 1.0));
    }

    card
}

pub(super) struct SliderControlSpec<'a> {
    pub(super) key: &'static str,
    pub(super) track_key: &'static str,
    pub(super) progress_key: &'static str,
    pub(super) thumb_lane_key: &'static str,
    pub(super) thumb_key: &'static str,
    pub(super) title: &'a str,
    pub(super) a11y_value: &'a str,
    pub(super) width: Option<f32>,
    pub(super) value: f64,
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) frac: f32,
    pub(super) enabled: bool,
    pub(super) stops: Option<(usize, usize)>,
}

pub(super) fn slider_control(
    spec: SliderControlSpec<'_>,
    sp: &SettingsPal,
    on_drag_value: impl Fn(&mut AppState, f32, bool) + 'static,
) -> El {
    let frac = spec.frac.clamp(0.0, 1.0);
    let accent = shift_srgb(sp.accent, 0.02);
    let thumb_top = shift_srgb(sp.accent, 0.09);

    let mut track = el()
        .key(spec.track_key)
        .pin(Some(8.0), Some(13.0), Some(8.0), None)
        .h(2.0)
        .radius(1.0)
        .fill(sp.layer3)
        .child(
            el().key(spec.progress_key)
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(frac)
                .radius(1.0)
                .fill(accent),
        );
    if let Some((stop_count, clamped)) = spec.stops {
        let dots = (0..stop_count).fold(
            row()
                .key("stops")
                .pin(Some(-4.0), Some(-3.0), Some(-4.0), None)
                .h(8.0)
                .justify_between(),
            |r, i| {
                r.child(el().size(8.0, 8.0).radius(4.0).fill(if i <= clamped {
                    accent
                } else {
                    sp.marker
                }))
            },
        );
        track = track.child(dots);
    }

    let thumb = row()
        .key(spec.thumb_lane_key)
        .pin(Some(0.0), Some(6.0), Some(0.0), None)
        .h(16.0)
        .child(el().grow(frac))
        .child(
            el().key(spec.thumb_key)
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .gradient(thumb_top, sp.accent)
                .box_shadow(ring_in(sp.border_strong))
                .child(
                    el().size(7.0, 7.0)
                        .radius(3.5)
                        .fill(sp.ink.alpha(0.92))
                        .box_shadow(ring_in(Color::BLACK.alpha(0.25))),
                ),
        )
        .child(el().grow(1.0 - frac));

    let mut slider = el().key(spec.key).h(28.0);
    if let Some(w) = spec.width {
        slider = slider.w(w);
    } else {
        slider = slider.w_full();
    }
    slider = slider
        .role("slider")
        .label(spec.title.to_owned())
        .aria_disabled(!spec.enabled)
        .range_value(spec.value, spec.min, spec.max)
        .range_step(1.0)
        .a11y_value(spec.a11y_value.to_owned())
        .child(
            row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .child(track)
                .child(thumb),
        );
    if spec.enabled {
        slider = slider.cursor(Cursor::Pointer).on_drag(
            move |s: &mut AppState, g: &mut Drag, tx: &mut Tx| {
                let x = ((g.x - 8.0) / (g.w - 16.0).max(1.0)).clamp(0.0, 1.0);
                let save = matches!(g.phase, Phase::Up);
                tx.instant();
                on_drag_value(s, x, save);
            },
        );
    } else {
        slider = slider.cursor(Cursor::Default);
    }
    slider
}

pub(super) struct SliderSpec<'a> {
    pub(super) key: &'static str,
    pub(super) title: &'a str,
    pub(super) desc: &'a str,
    pub(super) stop_count: usize,
    pub(super) active_stop: usize,
    pub(super) summary_label: &'a str,
    pub(super) summary_desc: &'a str,
}

/// Stepped slider for discrete setting stops.
pub(super) fn stepped_slider(
    spec: SliderSpec<'_>,
    sp: &SettingsPal,
    on_stop: impl Fn(&mut AppState, usize, bool) + 'static,
) -> El {
    let SliderSpec {
        key,
        title,
        desc,
        stop_count,
        active_stop,
        summary_label,
        summary_desc,
    } = spec;
    let max_idx = stop_count.saturating_sub(1).max(1);
    let clamped = active_stop.min(max_idx);
    let frac = clamped as f32 / max_idx as f32;
    let scale = slider_control(
        SliderControlSpec {
            key,
            track_key: "track",
            progress_key: "progress",
            thumb_lane_key: "thumb-lane",
            thumb_key: "thumb",
            title,
            a11y_value: summary_label,
            width: None,
            value: clamped as f64,
            min: 0.0,
            max: max_idx as f64,
            frac,
            enabled: true,
            stops: Some((stop_count, clamped)),
        },
        sp,
        move |s, x, save| {
            let stop_idx = ((x * max_idx as f32).round() as usize).min(max_idx);
            on_stop(s, stop_idx, save);
        },
    );

    let prefix = format!("{summary_label}:");
    let full_summary = format!("{prefix} {summary_desc}");
    let summary = rich(full_summary, vec![Span::new(0, prefix.len()).color(sp.ink)])
        .font(mono(sp, 11.5, 400.0).lh(17.0))
        .color(sp.muted);

    col()
        .key(format!("row-{key}"))
        .w_full()
        .gap(8.0)
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(title.to_owned())
                        .font(mono(sp, 12.5, 500.0))
                        .color(sp.ink),
                )
                .child(
                    text(desc.to_owned())
                        .font(mono(sp, 11.5, 400.0).lh(17.0))
                        .color(sp.muted)
                        .wrap(),
                ),
        )
        .child(scale)
        .child(summary)
}

pub(super) fn setting_row(
    key: &'static str,
    title: &str,
    desc: &str,
    control: El,
    sp: &SettingsPal,
) -> El {
    row()
        .key(key)
        .w_full()
        .gap(16.0)
        .items_center()
        .justify_between()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(title.to_owned())
                        .font(mono(sp, 12.5, 500.0).lh(16.0))
                        .color(sp.ink),
                )
                .child(
                    text(desc.to_owned())
                        .font(mono(sp, 11.5, 400.0).lh(17.0))
                        .color(sp.muted)
                        .wrap(),
                ),
        )
        .child(row().shrink().items_center().justify_end().child(control))
}

pub(super) fn setting_row_wrap(
    key: &'static str,
    title: &str,
    desc: &str,
    control: El,
    wrap: bool,
    sp: &SettingsPal,
) -> El {
    if !wrap {
        return setting_row(key, title, desc, control, sp);
    }
    col()
        .key(key)
        .w_full()
        .gap(14.0)
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(title.to_owned())
                        .font(mono(sp, 12.5, 500.0).lh(16.0))
                        .color(sp.ink),
                )
                .child(
                    text(desc.to_owned())
                        .font(mono(sp, 11.5, 400.0).lh(17.0))
                        .color(sp.muted)
                        .wrap(),
                ),
        )
        .child(row().w_full().justify_end().child(control))
}

pub(super) fn section_group(key: &'static str, label: &str, sp: &SettingsPal, rows: Vec<El>) -> El {
    let mut card = col()
        .w_full()
        .px(20.0)
        .radius(8.0)
        .fill(sp.layer1)
        .box_shadow(ring_in(sp.border_muted))
        .transition(Transition::none())
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT);

    let count = rows.len();
    for (idx, r) in rows.into_iter().enumerate() {
        card = card.child(el().w_full().py(19.0).child(r));
        if idx + 1 < count {
            card = card.child(rule(0.5, sp.border_base));
        }
    }

    col()
        .key(key)
        .w_full()
        .gap(14.0)
        .transition(Transition::none())
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(
            text(label.to_owned())
                .font(mono(sp, 12.5, 500.0).lh(16.0))
                .color(sp.ink),
        )
        .child(card)
}

pub(super) fn nav_item(
    id: &'static str,
    label: &str,
    ic: &'static Icon,
    active: bool,
    sp: &SettingsPal,
) -> El {
    let ink = if active { sp.ink } else { sp.muted };
    row()
        .key(format!("set-nav-{id}"))
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .fill(if active {
            sp.layer3
        } else {
            Color::TRANSPARENT
        })
        .hover(if active { sp.layer3 } else { sp.layer1 })
        .hover_group()
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .cursor(Cursor::Pointer)
        .child(icon(ic, 15.0).color(ink).group_color(sp.ink))
        .child(
            text(label.to_owned())
                .font(mono(sp, 12.0, if active { 500.0 } else { 400.0 }).lh(16.0))
                .color(ink)
                .group_color(sp.ink)
                .nowrap(),
        )
        .on_press(move |s: &mut AppState, tx: &mut Tx| s.set_settings_category(id, tx))
}

pub(super) fn ui_scale_label(percent: u32, system_scale: f32) -> String {
    if percent == 0 {
        let sys_pct = (crate::config::clamp_system_scale(system_scale) * 100.0).round() as u32;
        format!("Auto ({sys_pct}%)")
    } else {
        format!("{percent}%")
    }
}

pub(super) fn shortcut_row(key_id: &'static str, keys: &str, desc: &str, sp: &SettingsPal) -> El {
    row()
        .key(key_id)
        .w_full()
        .items_center()
        .justify_between()
        .gap(16.0)
        .child(
            text(desc.to_owned())
                .font(mono(sp, 12.0, 400.0).lh(16.0))
                .color(sp.ink),
        )
        .child(
            el().px(7.0)
                .py(3.0)
                .radius(5.0)
                .fill(sp.layer2)
                .box_shadow(ring_in(sp.border_muted))
                .child(
                    text(keys.to_owned())
                        .font(mono(sp, 11.0, 500.0).lh(14.0))
                        .color(sp.muted)
                        .nowrap(),
                ),
        )
}

pub(super) fn nearest_stop<const N: usize>(val: u32, stops: [u32; N]) -> usize {
    stops
        .iter()
        .enumerate()
        .min_by_key(|(_, s)| s.abs_diff(val))
        .map_or(0, |(i, _)| i)
}

pub(super) fn font_size_meta(px: u32) -> (&'static str, &'static str) {
    match px {
        26 => (
            "Compact",
            "Fits more words per line across smaller screens.",
        ),
        30 => (
            "Balanced",
            "Default reading scale with comfortable line spacing.",
        ),
        36 => (
            "Large",
            "Generous glyph clarity for relaxed typing sessions.",
        ),
        42 => ("Extra large", "High-visibility text for wide displays."),
        _ => ("Focus", "Maximum scale for single-line immersion."),
    }
}

pub(super) fn volume_meta(pct: u32) -> (&'static str, &'static str) {
    match pct {
        0 => (
            "Muted",
            "Silence keystroke feedback while keeping pack selected.",
        ),
        25 => ("Quiet", "Subtle tactile clicks for low-noise environments."),
        50 => ("Medium", "Balanced keystroke feedback at half output gain."),
        75 => ("Loud", "Crisp, forward mechanical switch clicks."),
        _ => ("Full", "Maximum output gain for keystroke audio."),
    }
}

pub(super) fn category_label(id: &str) -> &'static str {
    match id {
        "appearance" => "Appearance",
        "typing" => "Typing",
        "sound" => "Sound",
        "shortcuts" => "Shortcuts",
        "about" => "About",
        _ => "Preferences",
    }
}
