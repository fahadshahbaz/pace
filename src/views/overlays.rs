use rune::{
    Anim, Color, Cursor, Curve, Edge, El, Shadow, Transition, Tx, Vec2, col, el, icon, row, text,
};

use crate::engine::EngineState;
use crate::fonts;
use crate::icons;
use crate::motion::{
    self, MODAL_SPRINGS, SONNER_EASE, STATUS_SPRINGS, TOAST_MORPH_SECS, TOAST_SPRINGS,
    ToggleColors, tactile,
};
use crate::theme::Theme;
use crate::{AppState, Page};

pub(super) fn modal_ring(color: Color) -> Shadow {
    Shadow {
        spread: 1.0,
        color,
        inset: true,
        ..Shadow::default()
    }
}

pub(super) fn changelog_modal(s: &AppState, theme: &Theme) -> El {
    let font = s.active_family;
    let entry = crate::changelog::current_entry();
    let show_after = s.config.show_changelog;

    let mut list = col().w_full().gap(8.0);
    for item in entry.items {
        list = list.child(
            row()
                .w_full()
                .gap(10.0)
                .items_start()
                .child(el().w(5.0).h(5.0).radius(2.5).mt(6.0).fill(theme.accent))
                .child(
                    text(item)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap()
                        .font(fonts::style(font, 12.0, 400.0).lh(18.0))
                        .color(theme.text),
                ),
        );
    }

    let card = col()
        .key("changelog-card")
        .w(540.0)
        .max_w(540.0)
        .px(22.0)
        .py(18.0)
        .gap(16.0)
        .radius(12.0)
        .fill(theme.card_bg)
        .box_shadow(modal_ring(theme.border))
        .box_shadow(Shadow {
            y: 8.0,
            blur: 24.0,
            color: Color::BLACK.alpha(if theme.is_dark() { 0.28 } else { 0.10 }),
            ..Shadow::default()
        })
        .transition(
            Transition::scale(0.96)
                .combined(Transition::opacity())
                .springs(MODAL_SPRINGS),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(
                            text("What's new")
                                .font(fonts::style(font, 15.0, 600.0).lh(20.0))
                                .color(theme.text),
                        )
                        .child(
                            el().px(7.0)
                                .py(2.0)
                                .radius(5.0)
                                .fill(theme.accent.alpha(0.16))
                                .box_shadow(modal_ring(theme.accent.alpha(0.35)))
                                .child(
                                    text(format!("v{}", entry.version))
                                        .font(fonts::style(font, 11.0, 600.0).lh(14.0))
                                        .color(theme.accent),
                                ),
                        ),
                )
                .child(tactile(
                    el().key("changelog-close")
                        .size(26.0, 26.0)
                        .radius(13.0)
                        .center()
                        .role("button")
                        .label_static("Close what's new")
                        .cursor(Cursor::Pointer)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(theme.card_hover_bg)
                        .hover_group_pointer()
                        .transition(Transition::none())
                        .child(
                            icon(&icons::WINDOW_CLOSE, 13.0)
                                .color(theme.text_muted)
                                .group_color(theme.text),
                        )
                        .on_press(|s: &mut AppState, tx: &mut Tx| s.close_changelog(tx)),
                )),
        )
        .child(list)
        .child(
            row()
                .w_full()
                .pt(12.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.border.alpha(0.6))
                .items_center()
                .justify_between()
                .child(
                    row()
                        .key("changelog-toggle-row")
                        .gap(8.0)
                        .items_center()
                        .child(motion::toggle_switch(
                            "changelog-toggle",
                            "Show changelog after updates",
                            show_after,
                            ToggleColors {
                                track_on: theme.accent,
                                track_off: theme.card_hover_bg,
                                thumb_on: theme.accent_fg,
                                thumb_off: theme.text_muted,
                                border_off: theme.border,
                            },
                            |s: &mut AppState, _tx: &mut Tx| {
                                s.set_show_changelog(!s.config.show_changelog);
                            },
                        ))
                        .child(
                            text("Show after updates")
                                .font(fonts::style(font, 11.5, 500.0))
                                .color(theme.text_muted),
                        ),
                )
                .child(tactile(
                    el().key("changelog-ok")
                        .px(14.0)
                        .h(30.0)
                        .radius(6.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .fill(theme.accent)
                        .hover_fill(theme.accent.alpha(0.88))
                        .transition(Transition::none())
                        .child(
                            text("Got it")
                                .font(fonts::style(font, 12.0, 600.0))
                                .color(theme.accent_fg)
                                .nowrap(),
                        )
                        .on_press(|s: &mut AppState, tx: &mut Tx| s.close_changelog(tx)),
                )),
        )
        .on_press(|_: &mut AppState, _tx: &mut Tx| {});

    el().key("changelog-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::BLACK.alpha(if theme.is_dark() { 0.42 } else { 0.24 }))
        .transition(Transition::opacity().springs(MODAL_SPRINGS))
        .child(card)
        .on_press(|s: &mut AppState, tx: &mut Tx| s.close_changelog(tx))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BottomPill<'a> {
    None,
    Toast(&'a crate::ToastState),
    UpdateAvailable(&'a crate::updater::ReleaseInfo),
    UpdateCheck,
}

#[derive(Clone, Copy)]
pub(super) struct PillInput<'a> {
    pub(super) page: Page,
    pub(super) engine_state: EngineState,
    pub(super) palette_open: bool,
    pub(super) changelog_open: bool,
    pub(super) on_about: bool,
    pub(super) toast: Option<&'a crate::ToastState>,
    pub(super) update_status: &'a crate::updater::UpdateStatus,
    pub(super) update_check_active: bool,
    pub(super) update_feedback_visible: bool,
    pub(super) update_dismissed: bool,
}

pub(super) fn select_bottom_pill(input: PillInput<'_>) -> BottomPill<'_> {
    if input.palette_open || input.changelog_open {
        return BottomPill::None;
    }
    if let Some(toast) = input.toast {
        return BottomPill::Toast(toast);
    }
    let typing_active = input.page == Page::Typing && input.engine_state == EngineState::Running;
    if typing_active || input.update_dismissed {
        return BottomPill::None;
    }
    match input.update_status {
        crate::updater::UpdateStatus::Available(info) => BottomPill::UpdateAvailable(info),
        crate::updater::UpdateStatus::Checking if !input.on_about && input.update_check_active => {
            BottomPill::UpdateCheck
        }
        crate::updater::UpdateStatus::UpToDate | crate::updater::UpdateStatus::Unavailable(_)
            if !input.on_about && input.update_feedback_visible =>
        {
            BottomPill::UpdateCheck
        }
        _ => BottomPill::None,
    }
}

pub(super) fn toast_text_color(kind: crate::ToastKind, theme: &Theme) -> Color {
    match kind {
        crate::ToastKind::Info => theme.text,
        crate::ToastKind::Error => theme.error,
    }
}

pub(super) fn toast_ring_color(kind: crate::ToastKind, theme: &Theme) -> Color {
    match kind {
        crate::ToastKind::Info => theme.text.alpha(0.12),
        crate::ToastKind::Error => theme.error.alpha(0.32),
    }
}

pub(super) fn bottom_pill_host(s: &AppState, pill: Option<El>) -> El {
    let bottom = match s.page {
        Page::Typing | Page::Results if s.config.show_keytips => 90.0,
        Page::Typing | Page::Results => 36.0,
        Page::Stats | Page::Settings => 18.0,
    };
    let mut host = row()
        .key("update-pill-host")
        .pin(Some(0.0), None, Some(0.0), Some(bottom))
        .justify_center()
        .items_center();
    if let Some(pill) = pill {
        host = host.child(pill);
    }
    host
}

type PillDismiss = (&'static str, fn(&mut AppState, &mut Tx));

fn pill_shell(
    state_key: &'static str,
    has_action: bool,
    ring_color: Color,
    dismiss: Option<PillDismiss>,
    content: El,
    theme: &Theme,
) -> El {
    let sonner_enter_exit = Transition::move_edge(Edge::Bottom)
        .combined(Transition::opacity())
        .combined(Transition::scale_anchor(0.95, Vec2::new(0.5, 1.0)))
        .springs(TOAST_SPRINGS);

    let mut pill = row()
        .key("update-pill")
        .h(36.0)
        .pl(14.0)
        .pr(if has_action { 6.0 } else { 14.0 })
        .radius(18.0)
        .items_center()
        .justify_center()
        .origin(0.5, 1.0)
        .fill(theme.card_bg.alpha(0.84))
        .box_shadow(modal_ring(ring_color))
        .animated_changes()
        .frame_motion(Curve::tween(TOAST_MORPH_SECS, SONNER_EASE))
        .transition(sonner_enter_exit)
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(
            row()
                .key(state_key)
                .gap(10.0)
                .items_center()
                .frame_motion(Anim::INSTANT)
                .animated_changes()
                .transition(Transition::opacity().springs(STATUS_SPRINGS))
                .child(content),
        );

    if let Some((label, on_dismiss)) = dismiss {
        pill = pill
            .role("button")
            .label_static(label)
            .cursor(Cursor::Pointer)
            .hover_fill(theme.card_bg.alpha(0.94))
            .on_press(on_dismiss);
    }

    pill
}

pub(super) fn feedback_toast(s: &AppState, toast: &crate::ToastState, theme: &Theme) -> El {
    let state_key = match toast.kind {
        crate::ToastKind::Info => "pill-state-toast-info",
        crate::ToastKind::Error => "pill-state-toast-error",
    };
    let inner = text(toast.message.clone())
        .font(fonts::style(s.active_family, 11.5, 500.0).lh(16.0))
        .color(toast_text_color(toast.kind, theme))
        .nowrap();
    pill_shell(
        state_key,
        false,
        toast_ring_color(toast.kind, theme),
        Some(("Dismiss notification", |s: &mut AppState, _tx: &mut Tx| {
            s.dismiss_toast();
        })),
        inner,
        theme,
    )
}

pub(super) fn update_check_toast(s: &AppState, theme: &Theme) -> El {
    use crate::updater::UpdateStatus;

    let font = s.active_family;
    let (state_key, spinner, label, label_color) = match &s.updater.status {
        UpdateStatus::Checking => (
            "pill-state-checking",
            Some(motion::spinner(
                "update-check-spinner",
                "Checking for updates",
                14.0,
                theme.accent,
            )),
            "Checking for updates...".to_owned(),
            theme.text,
        ),
        UpdateStatus::UpToDate => (
            "pill-state-uptodate",
            None,
            format!("Up to date · v{}", crate::updater::CURRENT_VERSION),
            theme.text,
        ),
        UpdateStatus::Unavailable(_) => (
            "pill-state-check-failed",
            None,
            "Update check failed".to_owned(),
            theme.error,
        ),
        UpdateStatus::Idle | UpdateStatus::Available(_) => {
            return el().key("update-check-toast-empty");
        }
    };

    let mut inner = row().gap(8.0).items_center();
    if let Some(sp) = spinner {
        inner = inner.child(sp);
    }
    inner = inner.child(
        text(label)
            .font(fonts::style(font, 11.5, 500.0).lh(16.0))
            .color(label_color)
            .nowrap(),
    );

    pill_shell(
        state_key,
        false,
        theme.text.alpha(0.12),
        Some((
            "Dismiss update notification",
            AppState::dismiss_update_popup,
        )),
        inner,
        theme,
    )
}

pub(super) fn update_toast(s: &AppState, info: &crate::updater::ReleaseInfo, theme: &Theme) -> El {
    use crate::updater::UpdateInstallState;

    let font = s.active_family;
    let install_state = &s.updater.install_state;
    let is_updating = matches!(install_state, UpdateInstallState::Updating);
    let is_ready = matches!(install_state, UpdateInstallState::Ready { .. });
    let is_failed = matches!(install_state, UpdateInstallState::Failed(_));

    let (state_key, heading, label_color) = match install_state {
        UpdateInstallState::Idle => (
            "pill-state-available",
            format!("v{} available", info.version),
            theme.text,
        ),
        UpdateInstallState::Updating => (
            "pill-state-updating",
            format!("Updating to v{}...", info.version),
            theme.text,
        ),
        UpdateInstallState::Ready { version, .. } => {
            ("pill-state-ready", format!("v{version} ready"), theme.text)
        }
        UpdateInstallState::Failed(_) => {
            ("pill-state-failed", "Update failed".to_owned(), theme.error)
        }
    };

    let mut inner = row().gap(8.0).items_center();
    if is_updating {
        inner = inner.child(motion::spinner(
            "update-toast-spinner",
            "Installing update",
            14.0,
            theme.accent,
        ));
    }
    inner = inner.child(
        text(heading)
            .font(fonts::style(font, 11.5, 500.0).lh(16.0))
            .color(label_color)
            .nowrap(),
    );

    let mut content = row().gap(10.0).items_center().child(inner);
    if !is_updating {
        let action_label = if is_ready {
            "Restart"
        } else if is_failed {
            "Retry"
        } else {
            "Update"
        };
        let action_btn = tactile(
            row()
                .key("update-toast-action")
                .h(24.0)
                .px(10.0)
                .radius(12.0)
                .center()
                .role("button")
                .cursor(Cursor::Pointer)
                .fill(if is_failed {
                    theme.error.alpha(0.20)
                } else {
                    theme.accent
                })
                .hover_fill(if is_failed {
                    theme.error.alpha(0.28)
                } else {
                    theme.accent.alpha(0.88)
                })
                .transition(Transition::none())
                .child(
                    text(action_label)
                        .font(fonts::style(font, 11.0, 600.0))
                        .color(if is_failed {
                            theme.error
                        } else {
                            theme.accent_fg
                        })
                        .nowrap(),
                )
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    if is_ready {
                        s.restart_after_update(tx);
                    } else {
                        s.start_self_update(tx);
                    }
                }),
        );
        content = content.child(action_btn);
    }

    let dismiss = (!is_updating).then_some((
        "Dismiss update notification",
        AppState::dismiss_update_popup as fn(&mut AppState, &mut Tx),
    ));
    pill_shell(
        state_key,
        !is_updating,
        theme.text.alpha(0.12),
        dismiss,
        content,
        theme,
    )
}
