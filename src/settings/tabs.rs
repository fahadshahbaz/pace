use rune::{Anim, Cursor, El, Transition, Tx, col, el, row, text};

pub(super) use super::rows::TabViewCtx;
use super::widgets::{
    matches_query, mono, mono_tnum, ring_in, round_toggle, section_group, setting_row,
    shortcut_row, theme_dots,
};
use crate::AppState;
use crate::motion::{self, STATUS_SPRINGS, tactile};

pub(super) fn build_tab_groups(
    ctx: &TabViewCtx<'_>,
    active_cat: &str,
    raw_query: &str,
    is_searching: bool,
) -> (Vec<El>, Vec<&'static str>) {
    let mut groups: Vec<El> = Vec::new();
    let mut visible_dropdowns: Vec<&'static str> = Vec::new();
    if ctx.narrow {
        visible_dropdowns.push("nav");
    }

    if is_searching {
        search_tab(ctx, raw_query, &mut groups, &mut visible_dropdowns);
    } else {
        match active_cat {
            "appearance" => appearance_tab(ctx, &mut groups, &mut visible_dropdowns),
            "typing" => typing_tab(ctx, &mut groups, &mut visible_dropdowns),
            "sound" => sound_tab(ctx, &mut groups, &mut visible_dropdowns),
            "shortcuts" => shortcuts_tab(ctx, &mut groups),
            "about" => about_tab(ctx, &mut groups),
            _ => general_tab(ctx, &mut groups, &mut visible_dropdowns),
        }
    }

    (groups, visible_dropdowns)
}

fn search_tab(
    ctx: &TabViewCtx<'_>,
    raw_query: &str,
    groups: &mut Vec<El>,
    visible_dropdowns: &mut Vec<&'static str>,
) {
    let mut appearance_rows = Vec::new();
    if matches_query(
        raw_query,
        &["caret", "cursor", "style", "block", "line", "underline"],
    ) {
        appearance_rows.push(ctx.caret_row());
    }
    if matches_query(
        raw_query,
        &["theme", "color", "palette", "dark", "light", ctx.theme.name],
    ) {
        appearance_rows.push(ctx.theme_row());
        visible_dropdowns.push("theme");
    }
    if matches_query(raw_query, &["font", "size", "scale", "text", "zoom"]) {
        appearance_rows.push(ctx.font_row());
    }
    if matches_query(
        raw_query,
        &[
            "font",
            "family",
            "typeface",
            "mono",
            "typing",
            "system",
            &ctx.s.config.font_family,
        ],
    ) {
        appearance_rows.push(ctx.font_family_row());
        visible_dropdowns.push("font_family");
    }
    if matches_query(
        raw_query,
        &[
            "ui",
            "font",
            "family",
            "typeface",
            "sans",
            "interface",
            "system",
            &ctx.s.config.ui_font_family,
        ],
    ) {
        appearance_rows.push(ctx.ui_font_family_row());
        visible_dropdowns.push("ui_font_family");
    }
    if matches_query(
        raw_query,
        &["ui", "scale", "zoom", "dpi", "display", "auto"],
    ) {
        appearance_rows.push(ctx.ui_scale_row());
        visible_dropdowns.push("ui_scale");
    }
    if matches_query(
        raw_query,
        &["text", "align", "left", "center", "right", "justify"],
    ) {
        appearance_rows.push(ctx.align_row());
        visible_dropdowns.push("text_align");
    }
    if matches_query(raw_query, &["width", "normal", "wide", "max", "layout"]) {
        appearance_rows.push(ctx.width_row());
        visible_dropdowns.push("test_width");
    }
    if matches_query(
        raw_query,
        &["smooth", "caret", "cursor", "glide", "animation"],
    ) {
        appearance_rows.push(ctx.smooth_row());
    }
    if matches_query(
        raw_query,
        &[
            "ghost",
            "cursor",
            "caret",
            "pace",
            "race",
            "pb",
            "average",
            "daily",
            "last",
            "custom",
            "speed",
            "wpm",
            "style",
            "line",
            "block",
            "underline",
        ],
    ) {
        appearance_rows.push(ctx.ghost_cursor_row());
        appearance_rows.push(ctx.ghost_cursor_style_row());
        appearance_rows.push(ctx.ghost_cursor_speed_row());
        visible_dropdowns.extend(["ghost_cursor", "ghost_style", "ghost_speed"]);
    }
    if matches_query(
        raw_query,
        &[
            "shortcut", "hints", "keytips", "esc", "tab", "hide", "homepage",
        ],
    ) {
        appearance_rows.push(ctx.keytips_row());
    }
    if matches_query(
        raw_query,
        &[
            "transparent",
            "transparency",
            "opacity",
            "blur",
            "glass",
            "translucent",
            "background",
            "desktop",
            "compositor",
        ],
    ) {
        appearance_rows.push(ctx.transparent_row());
        appearance_rows.push(ctx.opacity_row());
    }
    if !appearance_rows.is_empty() {
        groups.push(section_group(
            "grp-appearance",
            "Appearance",
            ctx.sp,
            appearance_rows,
        ));
    }

    let mut typing_rows = Vec::new();
    if matches_query(raw_query, &["mode", "words", "time", "zen", "default"]) {
        typing_rows.push(ctx.mode_row());
        visible_dropdowns.push("mode");
    }
    if matches_query(
        raw_query,
        &["length", "limit", "duration", "seconds", "count"],
    ) {
        typing_rows.push(ctx.limit_row());
        visible_dropdowns.push("limit");
    }
    if matches_query(raw_query, &["language", "english", "dictionary", "vocab"]) {
        typing_rows.push(ctx.lang_row());
        visible_dropdowns.push("language");
    }
    if matches_query(
        raw_query,
        &["punctuation", "comma", "period", "capital", "quotes"],
    ) {
        typing_rows.push(ctx.punc_row());
    }
    if matches_query(raw_query, &["numbers", "digits", "numeric"]) {
        typing_rows.push(ctx.num_row());
    }
    if matches_query(
        raw_query,
        &["difficulty", "normal", "expert", "master", "fail", "strict"],
    ) {
        typing_rows.push(ctx.difficulty_row());
        visible_dropdowns.push("difficulty");
    }
    if matches_query(
        raw_query,
        &["confidence", "backspace", "lock", "max", "on", "previous"],
    ) {
        typing_rows.push(ctx.confidence_mode_row());
        visible_dropdowns.push("confidence_mode");
    }
    if matches_query(
        raw_query,
        &["blind", "hide", "error", "highlight", "underline", "flow"],
    ) {
        typing_rows.push(ctx.blind_mode_row());
    }
    if matches_query(raw_query, &["accuracy", "min", "fail", "threshold"]) {
        typing_rows.push(ctx.min_acc_row());
        visible_dropdowns.push("min_acc");
    }
    if matches_query(raw_query, &["speed", "wpm", "min", "fail", "threshold"]) {
        typing_rows.push(ctx.min_speed_row());
        visible_dropdowns.push("min_speed");
    }
    if !typing_rows.is_empty() {
        groups.push(section_group("grp-typing", "Typing", ctx.sp, typing_rows));
    }

    let mut sound_rows = Vec::new();
    if matches_query(
        raw_query,
        &[
            "sound",
            "audio",
            "click",
            "pack",
            "switch",
            "creams",
            "lavenders",
        ],
    ) {
        sound_rows.push(ctx.sound_row());
        visible_dropdowns.push("sound");
    }
    if matches_query(raw_query, &["sound", "audio", "volume", "gain", "loud"]) {
        sound_rows.push(ctx.vol_row());
    }
    if !sound_rows.is_empty() {
        if let Some(status) = ctx.sound_status_row() {
            sound_rows.push(status);
        }
        groups.push(section_group("grp-sound", "Sound", ctx.sp, sound_rows));
    }

    let sc_defs = [
        ("sc-palette", "Tab / Ctrl+K", "Open command palette"),
        ("sc-theme", "Shift+Tab", "Cycle next theme"),
        ("sc-settings", "Ctrl+,", "Open or close settings"),
        ("sc-esc", "Esc", "Restart test / go back"),
        ("sc-del", "Ctrl+Backspace", "Delete current word"),
        ("sc-zen-finish", "Shift+Enter", "Finish Zen session"),
        (
            "sc-badge-off",
            "Ctrl+Click",
            "Turn off an active mode badge",
        ),
        ("sc-font", "Ctrl+= / - / 0", "Scale or reset font size"),
        ("sc-stats", "S", "Open stats dashboard"),
        ("sc-practice", "P", "Practice missed words"),
        ("sc-repeat", "Enter", "Repeat same test"),
    ];
    let sc_rows: Vec<El> = sc_defs
        .into_iter()
        .filter(|(_, k, d)| matches_query(raw_query, &["shortcut", "key", "hotkey", k, d]))
        .map(|(id, k, d)| shortcut_row(id, k, d, ctx.sp))
        .collect();
    if !sc_rows.is_empty() {
        groups.push(section_group("grp-shortcuts", "Shortcuts", ctx.sp, sc_rows));
    }

    if groups.is_empty() {
        groups.push(
            col()
                .key("grp-empty")
                .w_full()
                .py(56.0)
                .gap(12.0)
                .items_center()
                .child(
                    text(format!(
                        "No settings match \"{}\"",
                        ctx.s.settings_ui.query.text.trim()
                    ))
                    .font(mono(ctx.sp, 12.5, 500.0))
                    .color(ctx.sp.ink),
                )
                .child(
                    tactile(
                        row()
                            .key("settings-empty-clear")
                            .h(28.0)
                            .px(12.0)
                            .radius(6.0)
                            .items_center()
                            .fill(ctx.sp.layer2)
                            .box_shadow(ring_in(ctx.sp.border_muted))
                            .hover(ctx.sp.layer3)
                            .cursor(Cursor::Pointer)
                            .child(
                                text("Clear search")
                                    .font(mono(ctx.sp, 11.5, 500.0))
                                    .color(ctx.sp.ink),
                            ),
                    )
                    .on_press(|s: &mut AppState, tx: &mut Tx| s.clear_settings_query(tx)),
                ),
        );
    }
}

fn appearance_tab(
    ctx: &TabViewCtx<'_>,
    groups: &mut Vec<El>,
    visible_dropdowns: &mut Vec<&'static str>,
) {
    groups.push(section_group(
        "grp-caret",
        "Caret",
        ctx.sp,
        vec![
            ctx.caret_row(),
            ctx.smooth_row(),
            ctx.ghost_cursor_row(),
            ctx.ghost_cursor_style_row(),
            ctx.ghost_cursor_speed_row(),
        ],
    ));
    groups.push(section_group(
        "grp-appearance",
        "Visual",
        ctx.sp,
        vec![
            ctx.theme_row(),
            ctx.font_family_row(),
            ctx.ui_font_family_row(),
            ctx.ui_scale_row(),
            ctx.font_row(),
            ctx.align_row(),
            ctx.width_row(),
            ctx.keytips_row(),
            ctx.transparent_row(),
            ctx.opacity_row(),
        ],
    ));
    visible_dropdowns.extend([
        "ghost_cursor",
        "ghost_style",
        "ghost_speed",
        "theme",
        "font_family",
        "ui_font_family",
        "ui_scale",
        "text_align",
        "test_width",
    ]);
}

fn typing_tab(
    ctx: &TabViewCtx<'_>,
    groups: &mut Vec<El>,
    visible_dropdowns: &mut Vec<&'static str>,
) {
    groups.push(section_group(
        "grp-typing",
        "Behavior",
        ctx.sp,
        vec![
            ctx.mode_row(),
            ctx.limit_row(),
            ctx.lang_row(),
            ctx.difficulty_row(),
            ctx.confidence_mode_row(),
            ctx.blind_mode_row(),
            ctx.min_acc_row(),
            ctx.min_speed_row(),
            ctx.punc_row(),
            ctx.num_row(),
        ],
    ));
    visible_dropdowns.extend([
        "mode",
        "limit",
        "language",
        "difficulty",
        "confidence_mode",
        "min_acc",
        "min_speed",
    ]);
}

fn sound_tab(
    ctx: &TabViewCtx<'_>,
    groups: &mut Vec<El>,
    visible_dropdowns: &mut Vec<&'static str>,
) {
    let mut rows = vec![ctx.sound_row(), ctx.vol_row()];
    if let Some(status) = ctx.sound_status_row() {
        rows.push(status);
    }
    groups.push(section_group("grp-sound", "Audio", ctx.sp, rows));
    visible_dropdowns.push("sound");
}

fn shortcuts_tab(ctx: &TabViewCtx<'_>, groups: &mut Vec<El>) {
    groups.push(section_group(
        "grp-sc-nav",
        "Navigation",
        ctx.sp,
        vec![
            shortcut_row("sc-palette", "Tab / Ctrl+K", "Open command palette", ctx.sp),
            shortcut_row("sc-theme", "Shift+Tab", "Cycle next theme", ctx.sp),
            shortcut_row("sc-settings", "Ctrl+,", "Open or close settings", ctx.sp),
            shortcut_row("sc-esc", "Esc", "Restart test / go back", ctx.sp),
        ],
    ));
    groups.push(section_group(
        "grp-sc-typing",
        "Typing",
        ctx.sp,
        vec![
            shortcut_row("sc-del", "Ctrl+Backspace", "Delete current word", ctx.sp),
            shortcut_row("sc-zen-finish", "Shift+Enter", "Finish Zen session", ctx.sp),
            shortcut_row(
                "sc-badge-off",
                "Ctrl+Click",
                "Turn off an active mode badge",
                ctx.sp,
            ),
            shortcut_row(
                "sc-font",
                "Ctrl+= / - / 0",
                "Scale or reset font size",
                ctx.sp,
            ),
        ],
    ));
    groups.push(section_group(
        "grp-sc-results",
        "Results",
        ctx.sp,
        vec![
            shortcut_row("sc-stats", "S", "Open stats dashboard", ctx.sp),
            shortcut_row("sc-practice", "P", "Practice missed words", ctx.sp),
            shortcut_row("sc-repeat", "Enter", "Repeat same test", ctx.sp),
        ],
    ));
}

fn about_tab(ctx: &TabViewCtx<'_>, groups: &mut Vec<El>) {
    let app_row = row()
        .key("row-app")
        .w_full()
        .gap(12.0)
        .items_center()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .items_center()
                .child(
                    el().size(28.0, 28.0)
                        .radius(6.0)
                        .center()
                        .fill(ctx.sp.layer2)
                        .box_shadow(ring_in(ctx.sp.border_muted))
                        .child(
                            text("P")
                                .font(mono(ctx.sp, 12.5, 600.0).lh(14.0))
                                .color(ctx.sp.ink),
                        ),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("pace")
                                .font(mono(ctx.sp, 12.5, 500.0).lh(16.0))
                                .color(ctx.sp.ink),
                        )
                        .child(
                            text("Minimalist native typing test")
                                .font(mono(ctx.sp, 11.5, 400.0).lh(16.0))
                                .color(ctx.sp.muted),
                        ),
                ),
        )
        .child(
            el().px(7.0)
                .py(2.5)
                .radius(4.0)
                .fill(ctx.sp.layer2)
                .box_shadow(ring_in(ctx.sp.border_muted))
                .child(
                    text(format!("v{}", crate::updater::CURRENT_VERSION))
                        .font(mono_tnum(ctx.sp, 11.0, 500.0).lh(14.0))
                        .color(ctx.sp.muted),
                ),
        );

    groups.push(section_group(
        "grp-about",
        "Application",
        ctx.sp,
        vec![
            app_row,
            setting_row(
                "row-renderer",
                "Renderer",
                "GPU-accelerated UI runtime",
                text("Rune · Vulkan")
                    .font(mono(ctx.sp, 12.0, 500.0))
                    .color(ctx.sp.muted),
                ctx.sp,
            ),
            setting_row(
                "row-active-theme",
                "Active theme",
                ctx.theme.description,
                row()
                    .gap(8.0)
                    .items_center()
                    .child(theme_dots(ctx.theme, 8.0))
                    .child(
                        text(ctx.theme.name)
                            .font(mono(ctx.sp, 12.0, 500.0))
                            .color(ctx.sp.muted)
                            .nowrap(),
                    ),
                ctx.sp,
            ),
            setting_row(
                "row-config-path",
                "Config file",
                &{
                    let full = ctx.s.config.path.display().to_string();
                    if let Some(home) =
                        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
                    {
                        let home_s = home.to_string_lossy();
                        if let Some(rest) = full.strip_prefix(home_s.as_ref()) {
                            format!("~{rest}")
                        } else {
                            full
                        }
                    } else {
                        full
                    }
                },
                text("config.ini")
                    .font(mono(ctx.sp, 11.5, 500.0))
                    .color(ctx.sp.muted)
                    .nowrap(),
                ctx.sp,
            ),
        ],
    ));

    let (update_desc, update_btn_label, update_url) = match &ctx.s.updater.status {
        crate::updater::UpdateStatus::Idle => (
            "Check GitHub Releases for newer versions".to_owned(),
            "Check now",
            None,
        ),
        crate::updater::UpdateStatus::Checking => {
            ("Checking GitHub Releases...".to_owned(), "Checking", None)
        }
        crate::updater::UpdateStatus::UpToDate => (
            format!("You are up to date (v{})", crate::updater::CURRENT_VERSION),
            "Check again",
            None,
        ),
        crate::updater::UpdateStatus::Available(info) => (
            format!(
                "v{} is available to install in-app (or via `pace update`)",
                info.version
            ),
            "Release notes",
            Some(info.html_url.clone()),
        ),
        crate::updater::UpdateStatus::Unavailable(err) => {
            (format!("Could not check ({err})"), "Retry", None)
        }
    };

    let is_checking = ctx.s.updater.status == crate::updater::UpdateStatus::Checking;
    let check_base = row()
        .key("about-check-updates")
        .min_w(112.0)
        .px(12.0)
        .h(28.0)
        .gap(7.0)
        .radius(6.0)
        .center()
        .role("button")
        .aria_disabled(is_checking)
        .fill(ctx.sp.layer2)
        .box_shadow(ring_in(ctx.sp.border_base))
        .transition(Transition::none())
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT);

    let check_btn = if is_checking {
        let spinner = motion::spinner(
            "about-check-spinner",
            "Checking for updates",
            13.0,
            ctx.sp.ink,
        );
        check_base.cursor(Cursor::Default).child(
            row()
                .key("about-check-content-checking")
                .gap(7.0)
                .items_center()
                .animated_changes()
                .transition(Transition::opacity().springs(STATUS_SPRINGS))
                .child(spinner)
                .child(
                    text(update_btn_label)
                        .font(mono(ctx.sp, 11.5, 500.0))
                        .color(ctx.sp.muted)
                        .nowrap(),
                ),
        )
    } else {
        tactile(
            check_base
                .cursor(Cursor::Pointer)
                .hover_fill(ctx.sp.hover)
                .child(
                    text(update_btn_label)
                        .key(format!("about-check-label-{update_btn_label}"))
                        .font(mono(ctx.sp, 11.5, 500.0))
                        .color(ctx.sp.ink)
                        .nowrap()
                        .animated_changes()
                        .transition(Transition::opacity().springs(STATUS_SPRINGS)),
                )
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    if let Some(url) = &update_url {
                        crate::updater::open_url(url);
                    } else {
                        s.check_updates_manual(tx);
                    }
                }),
        )
    };

    let whats_new_btn = tactile(
        el().key("about-whats-new")
            .px(10.0)
            .h(28.0)
            .radius(6.0)
            .center()
            .cursor(Cursor::Pointer)
            .fill(ctx.sp.layer2)
            .box_shadow(ring_in(ctx.sp.border_base))
            .hover_fill(ctx.sp.hover)
            .transition(Transition::none())
            .child(
                text("What's new")
                    .font(mono(ctx.sp, 11.5, 500.0))
                    .color(ctx.sp.ink)
                    .nowrap(),
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| s.open_changelog(tx)),
    );

    groups.push(section_group(
        "grp-updates",
        "Updates",
        ctx.sp,
        vec![
            setting_row(
                "row-check-updates",
                "Check for updates",
                &update_desc,
                check_btn,
                ctx.sp,
            ),
            setting_row(
                "row-auto-updates",
                "Check automatically",
                "Look for new releases in the background at startup",
                round_toggle(
                    "tg-auto-updates",
                    "Check for updates automatically",
                    ctx.s.config.check_updates,
                    ctx.sp,
                    |s, _| {
                        s.set_check_updates(!s.config.check_updates);
                    },
                ),
                ctx.sp,
            ),
            setting_row(
                "row-show-changelog",
                "Show changelog after updates",
                "Display What's new once on launch after upgrading",
                round_toggle(
                    "tg-show-changelog",
                    "Show changelog after updates",
                    ctx.s.config.show_changelog,
                    ctx.sp,
                    |s, _| {
                        s.set_show_changelog(!s.config.show_changelog);
                    },
                ),
                ctx.sp,
            ),
            setting_row(
                "row-whats-new",
                "Release notes",
                "Review changes included in this version",
                whats_new_btn,
                ctx.sp,
            ),
        ],
    ));
}

fn general_tab(
    ctx: &TabViewCtx<'_>,
    groups: &mut Vec<El>,
    visible_dropdowns: &mut Vec<&'static str>,
) {
    groups.push(section_group(
        "grp-general",
        "General",
        ctx.sp,
        vec![
            ctx.caret_row(),
            ctx.theme_row(),
            ctx.lang_row(),
            ctx.mode_row(),
            ctx.limit_row(),
            ctx.smooth_row(),
            ctx.punc_row(),
            ctx.num_row(),
        ],
    ));
    groups.push(section_group(
        "grp-display",
        "Arena",
        ctx.sp,
        vec![
            ctx.font_family_row(),
            ctx.ui_font_family_row(),
            ctx.ui_scale_row(),
            ctx.font_row(),
            ctx.width_row(),
            ctx.align_row(),
            ctx.keytips_row(),
        ],
    ));
    visible_dropdowns.extend([
        "theme",
        "language",
        "mode",
        "limit",
        "font_family",
        "ui_font_family",
        "ui_scale",
        "test_width",
        "text_align",
    ]);
}
