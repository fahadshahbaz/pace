use rune::{
    Color, Cursor, Curve, Cycle, Easing, El, LoopSpec, Shadow, Spring, SpringPair, Tx, el, icon,
};

use crate::icons;

pub const EASE_OUT: Easing = Easing::cubic(0.23, 1.0, 0.32, 1.0);
pub const SONNER_EASE: Easing = Easing::cubic(0.25, 0.1, 0.25, 1.0);

pub const PRESS_SCALE: f32 = 0.985;
pub const PRESS_IN_SECS: f32 = 0.06;
pub const PRESS_OUT_SECS: f32 = 0.09;

pub const TOGGLE_SECS: f32 = 0.14;
pub const BLINK_FADE_SECS: f32 = 0.10;
pub const FOCUS_FADE_OUT_SECS: f32 = 0.11;
pub const FOCUS_FADE_IN_SECS: f32 = 0.20;
pub const STATUS_FADE_SECS: f32 = 0.12;
pub const TOAST_MORPH_SECS: f32 = 0.28;

pub const CARET_SPRING: Spring = Spring::new(0.115, 0.0);
pub const SCROLL_SPRING: Spring = Spring::new(0.24, 0.0);

pub const DROPDOWN_SPRINGS: SpringPair =
    SpringPair::new(Spring::new(0.16, 0.0), Spring::new(0.10, 0.0));
pub const MODAL_SPRINGS: SpringPair =
    SpringPair::new(Spring::new(0.20, 0.0), Spring::new(0.13, 0.0));
/// Sonner-inspired toast motion: calm rise from below, slightly faster exit, zero bounce.
pub const TOAST_SPRINGS: SpringPair =
    SpringPair::new(Spring::new(0.36, 0.0), Spring::new(0.22, 0.0));
pub const PB_CROWN_SPRINGS: SpringPair =
    SpringPair::new(Spring::new(0.24, 0.18), Spring::new(0.12, 0.0));
pub const STATUS_SPRINGS: SpringPair =
    SpringPair::new(Spring::new(STATUS_FADE_SECS, 0.0), Spring::new(0.08, 0.0));

const CLASSIC_SPINNER_STOPS: &[(f32, f32)] = &[
    (0.00, 1.00),
    (0.18, 0.72),
    (0.42, 0.36),
    (0.75, 0.16),
    (0.92, 0.16),
    (1.00, 1.00),
];

/// Default app-wide 12-spoke classic radial spinner (no `layer-effects` or rotation layers).
pub fn spinner(key: &'static str, label: &'static str, size: f32, color: Color) -> El {
    let mut ring = el()
        .key(key)
        .role("progressbar")
        .label_static(label)
        .size(size, size);

    for (i, spoke) in icons::SPINNER_SPOKES.iter().enumerate() {
        let cycle = Cycle {
            period: 0.96,
            phase: i as f32 / 12.0,
            stops: CLASSIC_SPINNER_STOPS,
            still: 0.6,
            fps: Cycle::DISPLAY_RATE,
        };
        ring = ring.child(
            icon(spoke, size)
                .absolute(0.0, 0.0)
                .color(color)
                .looping(LoopSpec::cycle(cycle).essential(true)),
        );
    }

    ring
}

/// Crisp, restrained press scale shared by action buttons across the app.
pub fn tactile(e: El) -> El {
    e.press_scale(PRESS_SCALE).press_motion(
        Curve::tween(PRESS_IN_SECS, EASE_OUT),
        Curve::tween(PRESS_OUT_SECS, EASE_OUT),
    )
}

pub struct ToggleColors {
    pub track_on: Color,
    pub track_off: Color,
    pub thumb_on: Color,
    pub thumb_off: Color,
    pub border_off: Color,
}

/// Shared 38x21 pill toggle switch used across Settings and the changelog modal.
pub fn toggle_switch(
    key: &'static str,
    a11y_label: &'static str,
    on: bool,
    colors: ToggleColors,
    on_press: impl Fn(&mut crate::AppState, &mut Tx) + 'static,
) -> El {
    let track_bg = if on {
        colors.track_on
    } else {
        colors.track_off
    };
    let thumb_bg = if on {
        colors.thumb_on
    } else {
        colors.thumb_off
    };
    let ring_col = if on {
        colors.track_on
    } else {
        colors.border_off
    };
    let thumb_x = if on { 19.0 } else { 3.0 };

    el().key(key)
        .w(38.0)
        .h(21.0)
        .radius(10.5)
        .role("switch")
        .label_static(a11y_label)
        .checked(on)
        .fill(track_bg)
        .box_shadow(Shadow {
            spread: 1.0,
            color: ring_col,
            inset: true,
            ..Shadow::default()
        })
        .cursor(Cursor::Pointer)
        .child(
            el().key(format!("{key}-knob"))
                .size(15.0, 15.0)
                .radius(7.5)
                .fill(thumb_bg)
                .absolute(thumb_x, 3.0)
                .animated_changes()
                .frame_motion(Curve::tween(TOGGLE_SECS, EASE_OUT)),
        )
        .on_press(on_press)
}
