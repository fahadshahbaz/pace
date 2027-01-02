mod dropdown;
mod rows;
mod tabs;
mod widgets;

use rune::text_input;
use rune::{
    Align, Anim, Color, Cursor, El, Key, KeyEvent, ScrollFade, ScrollSpec, Side, Transition, Tx,
    col, el, icon, row, text,
};

use self::dropdown::{build_dropdown_menu, dropdown_trigger};
use self::tabs::{TabViewCtx, build_tab_groups};
use self::widgets::{category_label, mono, nav_item, ring_in, settings_pal};
use crate::AppState;
use crate::icons;
use crate::motion::tactile;
use crate::theme::Theme;

pub fn settings_page(s: &AppState, win_w: f32, system_scale: f32, theme: &Theme) -> El {
    let sp = settings_pal(theme, s.ui_family, s.config.transparent_bg);
    let raw_query = s.settings_ui.query.text.trim().to_lowercase();
    let is_searching = !raw_query.is_empty();
    let active_cat = if is_searching {
        "search"
    } else {
        s.settings_ui.category
    };
    let narrow = win_w > 0.0 && win_w < 800.0;
    let wrap_rows = narrow;

    let search_focused = s.settings_ui.query.focused;
    let search_lit = search_focused || is_searching;

    let search_input = text_input(&s.settings_ui.query, mono(&sp, 12.0, 400.0).lh(16.0))
        .key("settings-query")
        .label("Search settings")
        .single_line()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .color(sp.ink)
        .caret_color(sp.accent)
        .placeholder("Search", sp.muted.alpha(0.65))
        .on_edit(|s: &mut AppState| &mut s.settings_ui.query)
        .on_input_key(
            |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
                Key::Escape => {
                    s.handle_settings_escape(tx);
                    true
                }
                _ => false,
            },
        );

    let mut search_row = row()
        .key("settings-search")
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .fill(if search_lit {
            sp.hover
        } else {
            Color::TRANSPARENT
        })
        .hover(sp.hover)
        .child(icon(&icons::SEARCH, 14.0).color(sp.muted))
        .child(search_input);
    if search_focused {
        search_row = search_row.box_shadow(ring_in(sp.accent.alpha(0.75)));
    }
    if is_searching {
        search_row = search_row.child(
            el().key("settings-search-clear")
                .size(18.0, 18.0)
                .radius(4.0)
                .center()
                .role("button")
                .label_static("Clear search")
                .hover(sp.layer3)
                .cursor(Cursor::Pointer)
                .child(
                    text("×")
                        .font(mono(&sp, 12.0, 500.0).lh(12.0))
                        .color(sp.muted),
                )
                .on_press(|s: &mut AppState, tx: &mut Tx| s.clear_settings_query(tx)),
        );
    }

    let back_btn = tactile(
        row()
            .key("settings-back")
            .h(30.0)
            .px(10.0)
            .gap(7.0)
            .radius(6.0)
            .items_center()
            .fill(sp.layer1)
            .box_shadow(ring_in(sp.border_base))
            .hover(sp.layer2)
            .hover_group()
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .cursor(Cursor::Pointer)
            .child(
                icon(&icons::ARROW_LEFT, 13.5)
                    .color(sp.muted)
                    .group_color(sp.ink),
            )
            .child(
                text("Back to app")
                    .font(mono(&sp, 12.0, 500.0).lh(16.0))
                    .color(sp.muted)
                    .group_color(sp.ink)
                    .nowrap(),
            ),
    )
    .on_press(|s: &mut AppState, tx: &mut Tx| s.close_settings(tx));

    let dd_open = |id: &str| s.settings_ui.dropdown == Some(id);

    let (page_title, page_sub) = if is_searching {
        (
            "Search",
            format!(
                "Filtering settings for \"{}\"",
                s.settings_ui.query.text.trim()
            ),
        )
    } else {
        match active_cat {
            "appearance" => (
                "Appearance",
                "Theme palette, font scale, alignment, and cursor style".to_owned(),
            ),
            "typing" => (
                "Typing",
                "Test rules, word lists, modifiers, and fail thresholds".to_owned(),
            ),
            "sound" => (
                "Sound",
                "Mechanical key-click packs and audio gain".to_owned(),
            ),
            "shortcuts" => (
                "Shortcuts",
                "Keyboard controls available anywhere in pace".to_owned(),
            ),
            "about" => (
                "About",
                "Application version, renderer, and local config details".to_owned(),
            ),
            _ => (
                "Preferences",
                "Customize preferences, theme, and default behavior".to_owned(),
            ),
        }
    };

    let header = row()
        .key("settings-tab-header")
        .w_full()
        .items_start()
        .justify_between()
        .gap(16.0)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(page_title)
                        .font(mono(&sp, 15.5, 600.0).lh(20.0))
                        .color(sp.ink),
                )
                .child(
                    text(page_sub)
                        .font(mono(&sp, 12.0, 400.0).lh(18.0))
                        .color(sp.muted),
                ),
        )
        .child(
            tactile(
                row()
                    .key("settings-reset")
                    .h(28.0)
                    .px(11.0)
                    .gap(6.0)
                    .radius(6.0)
                    .items_center()
                    .fill(if s.settings_ui.reset_confirming {
                        sp.error.alpha(0.18)
                    } else {
                        sp.layer2
                    })
                    .box_shadow(ring_in(if s.settings_ui.reset_confirming {
                        sp.error.alpha(0.55)
                    } else {
                        sp.border_base
                    }))
                    .hover(if s.settings_ui.reset_confirming {
                        sp.error.alpha(0.26)
                    } else {
                        sp.layer3
                    })
                    .cursor(Cursor::Pointer)
                    .child(
                        icon(&icons::ROTATE_CW, 12.5).color(if s.settings_ui.reset_confirming {
                            sp.error
                        } else {
                            sp.muted
                        }),
                    )
                    .child(
                        text(if s.settings_ui.reset_confirming {
                            "Confirm reset?"
                        } else {
                            "Reset defaults"
                        })
                        .font(mono(&sp, 11.5, 500.0).lh(16.0))
                        .color(if s.settings_ui.reset_confirming {
                            sp.error
                        } else {
                            sp.ink
                        })
                        .nowrap(),
                    ),
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| s.click_reset_settings(tx)),
        );

    let header_band = col()
        .key("settings-tab-header-band")
        .w_full()
        .px(4.0)
        .pt(if narrow { 16.0 } else { 48.0 })
        .pb(16.0)
        .fill(sp.bg)
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(header);

    let (groups, visible_dropdowns) = build_tab_groups(
        &TabViewCtx {
            s,
            sp: &sp,
            theme,
            system_scale,
            narrow,
            wrap_rows,
        },
        active_cat,
        &raw_query,
        is_searching,
    );

    let mut body = col()
        .key("settings-content-body")
        .w_full()
        .px(4.0)
        .gap(32.0)
        .pt(12.0)
        .pb(80.0)
        .instant_changes()
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT);

    for g in groups {
        body = body.child(g);
    }

    let content_scroll = col()
        .key("settings-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_fade(ScrollFade::strength(32.0).blur(3.5))
        .scroll_margin(32.0)
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .child(body);

    let scroller = if narrow {
        let nav_bar = row()
            .key("settings-mobile-nav")
            .w_full()
            .px(16.0)
            .pt(crate::views::TITLEBAR_HEIGHT)
            .pb(10.0)
            .items_center()
            .justify_between()
            .border_sides([0.0, 0.0, 0.5, 0.0], sp.border_muted)
            .child(back_btn)
            .child(dropdown_trigger(
                "dd-nav",
                "nav",
                dd_open("nav"),
                None,
                category_label(s.settings_ui.category),
                &sp,
            ));

        col()
            .w_full()
            .h_full()
            .child(nav_bar)
            .child(col().w_full().px(16.0).pt(12.0).pb(4.0).child(search_row))
            .child(col().w_full().px(16.0).child(header_band))
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .shrink()
                    .min_h(0.0)
                    .px(16.0)
                    .child(content_scroll),
            )
    } else {
        let t = ((win_w - 800.0) / (1008.0 - 800.0)).clamp(0.0, 1.0);
        let rail_w = 240.0 + 16.0 * t;
        let content_gap = 12.0 + 16.0 * t;

        let rail = col()
            .key("settings-sidebar")
            .w(rail_w)
            .pt(50.0)
            .pb(48.0)
            .pr(12.0)
            .gap(16.0)
            .child(el().w_full().pb(12.0).child(back_btn))
            .child(search_row)
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(nav_item(
                        "general",
                        "Preferences",
                        &icons::SLIDERS,
                        active_cat == "general",
                        &sp,
                    ))
                    .child(nav_item(
                        "appearance",
                        "Appearance",
                        &icons::PALETTE,
                        active_cat == "appearance",
                        &sp,
                    ))
                    .child(nav_item(
                        "typing",
                        "Typing",
                        &icons::KEYBOARD,
                        active_cat == "typing",
                        &sp,
                    ))
                    .child(nav_item(
                        "sound",
                        "Sound",
                        &icons::VOLUME,
                        active_cat == "sound",
                        &sp,
                    )),
            )
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(nav_item(
                        "shortcuts",
                        "Shortcuts",
                        &icons::COMMAND,
                        active_cat == "shortcuts",
                        &sp,
                    ))
                    .child(nav_item(
                        "about",
                        "About",
                        &icons::INFO,
                        active_cat == "about",
                        &sp,
                    )),
            );

        let content_col = col()
            .key("settings-content")
            .w_full()
            .h_full()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .max_w(728.0)
            .ml(content_gap)
            .child_exit(Transition::none())
            .child_exit_motion(Anim::INSTANT)
            .child(header_band)
            .child(content_scroll);

        row().w_full().h_full().px(24.0).justify_center().child(
            row()
                .w_full()
                .h_full()
                .max_w(1056.0 - 48.0)
                .items_start()
                .child(rail)
                .child(content_col),
        )
    };

    let mut page = el()
        .key("settings-page")
        .w_full()
        .h_full()
        .fill(sp.bg)
        .transition(Transition::none())
        .child(scroller);

    if let Some(dd_id) = s.settings_ui.dropdown
        && visible_dropdowns.contains(&dd_id)
        && let Some((trigger_key, menu)) = build_dropdown_menu(dd_id, s, system_scale, &sp)
    {
        page = page
            .child(
                el().key("settings-dd-backdrop")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .transition(Transition::none())
                    .on_press(|s: &mut AppState, _tx: &mut Tx| s.close_settings_dropdown()),
            )
            .child(menu.anchored_fit(trigger_key, Side::Bottom, Align::End, 6.0));
    }

    page
}

#[cfg(test)]
mod tests {
    use super::dropdown::dropdown_accessible_name;
    use super::widgets::{matches_query, nearest_stop, ui_scale_label};

    #[test]
    fn dropdown_accessible_name_should_map_font_family() {
        assert_eq!(dropdown_accessible_name("font_family"), "Font family");
        assert_eq!(dropdown_accessible_name("ui_font_family"), "UI font");
        assert_eq!(dropdown_accessible_name("custom_id"), "custom_id");
    }

    #[test]
    fn matches_query_should_match_ascii_and_unicode_case_insensitively() {
        assert!(matches_query("", &["Theme"]));
        assert!(matches_query("theme dark", &["Theme", "DARK"]));
        assert!(!matches_query("theme light", &["Theme", "DARK"]));
        assert!(matches_query("café", &["CAFÉ Mono"]));
    }

    #[test]
    fn ui_scale_label_should_format_auto_and_explicit_percentages() {
        assert_eq!(ui_scale_label(0, 1.25), "Auto (125%)");
        assert_eq!(ui_scale_label(0, f32::NAN), "Auto (100%)");
        assert_eq!(ui_scale_label(0, 4.0), "Auto (250%)");
        assert_eq!(ui_scale_label(110, 1.5), "110%");
    }

    #[test]
    fn nearest_stop_should_pick_closest_preset_value() {
        let stops = [26, 30, 36, 42, 52];
        assert_eq!(nearest_stop(10, stops), 0);
        assert_eq!(nearest_stop(30, stops), 1);
        assert_eq!(nearest_stop(34, stops), 2);
        assert_eq!(nearest_stop(80, stops), 4);
    }
}
