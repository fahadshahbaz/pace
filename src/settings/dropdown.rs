use rune::{
    Anim, Color, Cursor, El, HasPopup, ScrollSpec, Shadow, Transition, Tx, Vec2, col, el, icon,
    row, text,
};

use super::widgets::{
    SettingsPal, mono, mono_tnum, ring_in, ring_out, theme_dots, title_lang, ui_scale_label,
};
use crate::AppState;
use crate::config::{
    CaretStyle, GhostCursorMode, PRESET_GHOST_CURSOR_SPEEDS, PRESET_MIN_ACCURACIES,
    PRESET_MIN_SPEEDS, PRESET_UI_SCALES, TestWidth, TextAlign,
};
use crate::engine::{
    ConfidenceMode, Difficulty, SUPPORTED_LANGUAGES, TIME_LIMITS, TestMode, WORD_LIMITS,
};
use crate::fonts;
use crate::icons;
use crate::motion::DROPDOWN_SPRINGS;
use crate::theme::themes;

pub(super) fn dropdown_accessible_name(dd_id: &'static str) -> &'static str {
    match dd_id {
        "theme" => "Theme",
        "font_family" => "Font family",
        "ui_font_family" => "UI font",
        "font_size" => "Font size",
        "ui_scale" => "UI scale",
        "text_align" => "Text alignment",
        "test_width" => "Test width",
        "mode" => "Default mode",
        "limit" => "Length",
        "language" => "Language",
        "difficulty" => "Difficulty",
        "confidence_mode" => "Confidence mode",
        "min_acc" => "Minimum accuracy",
        "min_speed" => "Minimum speed",
        "ghost_cursor" => "Ghost cursor",
        "ghost_style" => "Ghost cursor style",
        "ghost_speed" => "Ghost cursor speed",
        "sound" => "Sound pack",
        _ => dd_id,
    }
}

pub(super) fn dropdown_trigger(
    key: &'static str,
    dd_id: &'static str,
    open: bool,
    prefix: Option<El>,
    label: &str,
    sp: &SettingsPal,
) -> El {
    let mut inner = row().gap(6.0).items_center();
    if let Some(p) = prefix {
        inner = inner.child(p);
    }
    inner = inner
        .child(
            text(label.to_owned())
                .font(mono_tnum(sp, 12.0, 500.0))
                .color(sp.ink)
                .nowrap(),
        )
        .child(icon(&icons::CHEVRON_DOWN, 13.0).color(if open { sp.ink } else { sp.muted }));

    let dd_name = dropdown_accessible_name(dd_id);

    row()
        .key(key)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .items_center()
        .role("button")
        .has_popup(HasPopup::Listbox)
        .label_static(dd_name)
        .a11y_value(label.to_owned())
        .fill(if open { sp.layer3 } else { sp.layer2 })
        .box_shadow(ring_in(if open {
            sp.border_strong
        } else {
            sp.border_base
        }))
        .hover(sp.layer3)
        .cursor(Cursor::Pointer)
        .child(inner)
        .on_press(move |s: &mut AppState, _tx: &mut Tx| s.toggle_settings_dropdown(dd_id))
}

pub(super) fn dropdown_trigger_locked(
    key: &'static str,
    dd_id: &'static str,
    label: &str,
    sp: &SettingsPal,
) -> El {
    let dd_name = dropdown_accessible_name(dd_id);
    row()
        .key(key)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .items_center()
        .role("button")
        .label_static(dd_name)
        .a11y_value(label.to_owned())
        .fill(sp.layer2)
        .box_shadow(ring_in(sp.border_base))
        .opacity(0.45)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text(label.to_owned())
                        .font(mono_tnum(sp, 12.0, 500.0))
                        .color(sp.ink)
                        .nowrap(),
                )
                .child(icon(&icons::CHEVRON_DOWN, 13.0).color(sp.muted)),
        )
}

fn dropdown_option(
    key: String,
    prefix: Option<El>,
    label: String,
    selected: bool,
    sp: &SettingsPal,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut left = row().gap(8.0).items_center().grow(1.0).min_w(0.0);
    if let Some(p) = prefix {
        left = left.child(p);
    }
    left = left.child(
        text(label)
            .font(mono_tnum(sp, 12.0, if selected { 500.0 } else { 400.0 }).lh(16.0))
            .color(sp.ink)
            .truncate(),
    );

    let mut r = row()
        .key(key)
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(8.0)
        .radius(5.0)
        .items_center()
        .justify_between()
        .fill(Color::TRANSPARENT)
        .hover(sp.layer3)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .cursor(Cursor::Pointer)
        .child(left);
    if selected {
        r = r.child(icon(&icons::CHECK, 12.5).color(sp.ink));
    }
    r.on_press(on_press)
}

pub(super) fn build_dropdown_menu(
    dd_id: &'static str,
    s: &AppState,
    system_scale: f32,
    sp: &SettingsPal,
) -> Option<(&'static str, El)> {
    let (trigger_key, heading, width, options): (&'static str, &'static str, f32, Vec<El>) =
        match dd_id {
            "nav" => {
                let items = [
                    ("general", "General"),
                    ("appearance", "Appearance"),
                    ("typing", "Typing"),
                    ("sound", "Sound"),
                    ("shortcuts", "Shortcuts"),
                    ("about", "About"),
                ];
                (
                    "dd-nav",
                    "Settings",
                    188.0,
                    items
                        .into_iter()
                        .map(|(id, lbl)| {
                            let active = s.settings_ui.category == id;
                            dropdown_option(
                                format!("dd-opt-nav-{id}"),
                                None,
                                lbl.to_owned(),
                                active,
                                sp,
                                move |s, tx| {
                                    s.set_settings_category(id, tx);
                                    s.close_settings_dropdown();
                                },
                            )
                        })
                        .collect(),
                )
            }
            "theme" => {
                let mut opts = Vec::with_capacity(themes().len() + 1);
                if let Some(custom) = &s.custom_theme {
                    opts.push(dropdown_option(
                        format!("dd-opt-theme-{}", custom.id),
                        Some(theme_dots(custom, 8.0)),
                        custom.name.to_owned(),
                        s.active_theme.id == custom.id,
                        sp,
                        move |s, _tx| {
                            s.set_theme(crate::theme::CUSTOM_THEME_ID);
                            s.close_settings_dropdown();
                        },
                    ));
                }
                for item in themes() {
                    let tid = item.id;
                    let active = s.active_theme.id == tid;
                    opts.push(dropdown_option(
                        format!("dd-opt-theme-{tid}"),
                        Some(theme_dots(item, 8.0)),
                        item.name.to_owned(),
                        active,
                        sp,
                        move |s, _tx| {
                            s.set_theme(tid);
                            s.close_settings_dropdown();
                        },
                    ));
                }
                ("dd-theme", "Themes", 244.0, opts)
            }
            "ui_scale" => (
                "dd-ui-scale",
                "UI scale",
                176.0,
                PRESET_UI_SCALES
                    .iter()
                    .map(|&pct| {
                        let active = s.config.ui_scale == pct;
                        dropdown_option(
                            format!("dd-opt-scale-{pct}"),
                            None,
                            ui_scale_label(pct, system_scale),
                            active,
                            sp,
                            move |s, _tx| {
                                s.set_ui_scale(pct);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "font_family" => {
                let mut opts = Vec::with_capacity(s.system_fonts.len() + 1);
                opts.push(dropdown_option(
                    "dd-opt-font-default".to_owned(),
                    None,
                    fonts::DEFAULT_FONT_LABEL.to_owned(),
                    s.config.font_family.is_empty(),
                    sp,
                    |s, _tx| {
                        s.set_font_family("");
                        s.close_settings_dropdown();
                    },
                ));
                for name in &s.system_fonts {
                    let chosen = name.clone();
                    let active = s.config.font_family.eq_ignore_ascii_case(name);
                    opts.push(dropdown_option(
                        format!("dd-opt-font-{}", name.to_lowercase().replace(' ', "-")),
                        None,
                        name.clone(),
                        active,
                        sp,
                        move |s, _tx| {
                            s.set_font_family(&chosen);
                            s.close_settings_dropdown();
                        },
                    ));
                }
                ("dd-font-family", "Font family", 268.0, opts)
            }
            "ui_font_family" => {
                let mut opts = Vec::with_capacity(s.system_ui_fonts.len() + 2);
                opts.push(dropdown_option(
                    "dd-opt-ui-font-default".to_owned(),
                    None,
                    fonts::DEFAULT_UI_FONT_LABEL.to_owned(),
                    s.config.ui_font_family.is_empty(),
                    sp,
                    |s, _tx| {
                        s.set_ui_font_family("");
                        s.close_settings_dropdown();
                    },
                ));
                opts.push(dropdown_option(
                    "dd-opt-ui-font-match-typing".to_owned(),
                    None,
                    fonts::MATCH_TYPING_FONT_LABEL.to_owned(),
                    s.config
                        .ui_font_family
                        .eq_ignore_ascii_case(fonts::MATCH_TYPING_FONT_VALUE),
                    sp,
                    |s, _tx| {
                        s.set_ui_font_family(fonts::MATCH_TYPING_FONT_VALUE);
                        s.close_settings_dropdown();
                    },
                ));
                for name in &s.system_ui_fonts {
                    let chosen = name.clone();
                    let active = s.config.ui_font_family.eq_ignore_ascii_case(name);
                    opts.push(dropdown_option(
                        format!("dd-opt-ui-font-{}", name.to_lowercase().replace(' ', "-")),
                        None,
                        name.clone(),
                        active,
                        sp,
                        move |s, _tx| {
                            s.set_ui_font_family(&chosen);
                            s.close_settings_dropdown();
                        },
                    ));
                }
                ("dd-ui-font-family", "UI font", 268.0, opts)
            }
            "text_align" => (
                "dd-text-align",
                "Alignment",
                164.0,
                [
                    TextAlign::Left,
                    TextAlign::Center,
                    TextAlign::Right,
                    TextAlign::Justify,
                ]
                .iter()
                .map(|&a| {
                    let active = s.config.text_align == a;
                    dropdown_option(
                        format!("dd-opt-align-{}", a.as_str()),
                        None,
                        a.label().to_owned(),
                        active,
                        sp,
                        move |s, _tx| {
                            s.set_text_align(a);
                            s.close_settings_dropdown();
                        },
                    )
                })
                .collect(),
            ),
            "test_width" => (
                "dd-test-width",
                "Arena width",
                204.0,
                [TestWidth::Normal, TestWidth::Wide, TestWidth::Max]
                    .iter()
                    .map(|&w| {
                        let active = s.config.test_width == w;
                        dropdown_option(
                            format!("dd-opt-width-{}", w.as_str()),
                            None,
                            w.label().to_owned(),
                            active,
                            sp,
                            move |s, _tx| {
                                s.set_test_width(w);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "mode" => (
                "dd-mode",
                "Default mode",
                156.0,
                [TestMode::Words, TestMode::Time, TestMode::Zen]
                    .iter()
                    .map(|&m| {
                        let active = s.config.mode == m;
                        dropdown_option(
                            format!("dd-opt-mode-{}", m.as_str()),
                            None,
                            m.label().to_owned(),
                            active,
                            sp,
                            move |s, tx| {
                                s.set_mode(m, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "limit" => {
                let opts: Vec<El> = if s.config.mode == TestMode::Words {
                    WORD_LIMITS
                        .iter()
                        .map(|&l| {
                            let active = s.config.word_limit == l;
                            dropdown_option(
                                format!("dd-opt-w-{l}"),
                                None,
                                format!("{l} words"),
                                active,
                                sp,
                                move |s, tx| {
                                    s.set_word_limit(l, tx);
                                    s.close_settings_dropdown();
                                },
                            )
                        })
                        .collect()
                } else {
                    TIME_LIMITS
                        .iter()
                        .map(|&l| {
                            let active = s.config.time_limit == l;
                            dropdown_option(
                                format!("dd-opt-t-{l}"),
                                None,
                                format!("{l}s"),
                                active,
                                sp,
                                move |s, tx| {
                                    s.set_time_limit(l, tx);
                                    s.close_settings_dropdown();
                                },
                            )
                        })
                        .collect()
                };
                ("dd-limit", "Length", 164.0, opts)
            }
            "language" => (
                "dd-language",
                "Languages",
                192.0,
                SUPPORTED_LANGUAGES
                    .iter()
                    .map(|&code| {
                        let active = s.config.language == code;
                        dropdown_option(
                            format!("dd-opt-lang-{code}"),
                            None,
                            title_lang(code),
                            active,
                            sp,
                            move |s, tx| {
                                s.set_language(code, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "difficulty" => (
                "dd-difficulty",
                "Difficulty",
                156.0,
                [Difficulty::Normal, Difficulty::Expert, Difficulty::Master]
                    .iter()
                    .map(|&diff| {
                        let active = s.config.difficulty == diff;
                        dropdown_option(
                            format!("dd-opt-diff-{}", diff.as_str()),
                            None,
                            diff.label().to_owned(),
                            active,
                            sp,
                            move |s, tx| {
                                s.set_difficulty(diff, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "confidence_mode" => (
                "dd-confidence-mode",
                "Confidence mode",
                156.0,
                ConfidenceMode::ALL
                    .iter()
                    .map(|&mode| {
                        let active = s.config.confidence_mode == mode;
                        dropdown_option(
                            format!("dd-opt-conf-{}", mode.as_str()),
                            None,
                            mode.label().to_owned(),
                            active,
                            sp,
                            move |s, tx| {
                                s.set_confidence_mode(mode, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "min_acc" => (
                "dd-min-acc",
                "Min accuracy",
                156.0,
                PRESET_MIN_ACCURACIES
                    .iter()
                    .map(|&acc| {
                        let active = s.config.min_accuracy == acc;
                        let lbl = if acc == 0 {
                            "Off".to_owned()
                        } else {
                            format!("{acc}%")
                        };
                        dropdown_option(
                            format!("dd-opt-acc-{acc}"),
                            None,
                            lbl,
                            active,
                            sp,
                            move |s, tx| {
                                s.set_min_accuracy(acc, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "min_speed" => (
                "dd-min-speed",
                "Min speed",
                156.0,
                PRESET_MIN_SPEEDS
                    .iter()
                    .map(|&speed| {
                        let active = s.config.min_speed == speed;
                        let lbl = if speed == 0 {
                            "Off".to_owned()
                        } else {
                            format!("{speed} WPM")
                        };
                        dropdown_option(
                            format!("dd-opt-speed-{speed}"),
                            None,
                            lbl,
                            active,
                            sp,
                            move |s, tx| {
                                s.set_min_speed(speed, tx);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "ghost_cursor" => (
                "dd-ghost-cursor",
                "Ghost cursor",
                192.0,
                GhostCursorMode::ALL
                    .iter()
                    .map(|&mode| {
                        let active = s.config.ghost_cursor == mode;
                        dropdown_option(
                            format!("dd-opt-ghost-{}", mode.as_str()),
                            None,
                            mode.label().to_owned(),
                            active,
                            sp,
                            move |s, _tx| {
                                s.set_ghost_cursor(mode);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "ghost_style" => (
                "dd-ghost-style",
                "Ghost cursor style",
                156.0,
                [CaretStyle::Line, CaretStyle::Block, CaretStyle::Underline]
                    .iter()
                    .map(|&style| {
                        let active = s.config.ghost_cursor_style == style;
                        dropdown_option(
                            format!("dd-opt-ghost-style-{}", style.as_str()),
                            None,
                            style.label().to_owned(),
                            active,
                            sp,
                            move |s, _tx| {
                                s.set_ghost_cursor_style(style);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "ghost_speed" => (
                "dd-ghost-speed",
                "Ghost cursor speed",
                156.0,
                PRESET_GHOST_CURSOR_SPEEDS
                    .iter()
                    .map(|&speed| {
                        let active = s.config.ghost_cursor_speed == speed;
                        dropdown_option(
                            format!("dd-opt-ghost-speed-{speed}"),
                            None,
                            format!("{speed} WPM"),
                            active,
                            sp,
                            move |s, _tx| {
                                s.set_ghost_cursor_speed(speed);
                                s.close_settings_dropdown();
                            },
                        )
                    })
                    .collect(),
            ),
            "sound" => (
                "dd-sound",
                "Sound packs",
                196.0,
                [
                    ("nk_creams", "NK Creams"),
                    ("akko_lavenders", "Akko Lavenders"),
                    ("rubber_keys", "Rubber Keys"),
                    ("off", "Off"),
                ]
                .iter()
                .map(|&(id, lbl)| {
                    let active = s.sound.pack == id;
                    dropdown_option(
                        format!("dd-opt-sound-{id}"),
                        None,
                        lbl.to_owned(),
                        active,
                        sp,
                        move |s, _tx| {
                            s.set_sound_pack(id);
                            s.close_settings_dropdown();
                        },
                    )
                })
                .collect(),
            ),
            _ => return None,
        };

    let mut list = col().w_full().gap(1.0).child(
        el().w_full().px(8.0).pt(5.0).pb(4.0).child(
            text(heading.to_owned())
                .font(mono(sp, 11.0, 500.0).lh(14.0))
                .color(sp.muted),
        ),
    );
    for opt in options {
        list = list.child(opt);
    }

    let max_menu_h = match dd_id {
        "font_family" | "ui_font_family" | "theme" => 212.0,
        _ => 456.0,
    };
    let menu = col()
        .key("settings-dd-menu")
        .w(width)
        .max_h(max_menu_h)
        .padding(4.0)
        .radius(8.0)
        .fill(sp.layer2)
        .box_shadow(Shadow {
            y: 4.0,
            blur: 12.0,
            color: sp.drop_shadow,
            ..Shadow::default()
        })
        .box_shadow(ring_out(sp.menu_ring))
        .origin(1.0, 0.0)
        .transition(Transition::scale_anchor(0.96, Vec2::new(1.0, 0.0)).springs(DROPDOWN_SPRINGS))
        .on_press(|_: &mut AppState| {})
        .child(list.scroll(ScrollSpec::default()).shrink().min_h(0.0));

    Some((trigger_key, menu))
}
