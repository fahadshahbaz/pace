use rune::{El, col, el, row, text};

use super::dropdown::{dropdown_trigger, dropdown_trigger_locked};
use super::widgets::{
    SettingsPal, SliderControlSpec, SliderSpec, VOLUME_STOPS, caret_card, font_size_meta, mono,
    nearest_stop, ring_in, round_toggle, setting_row, setting_row_wrap, slider_control,
    stepped_slider, theme_dots, title_lang, ui_scale_label, volume_meta,
};
use crate::config::{CaretStyle, GhostCursorMode, PRESET_FONT_SIZES};
use crate::engine::{ConfidenceMode, Difficulty, TestMode};
use crate::fonts;
use crate::theme::Theme;

pub(super) struct TabViewCtx<'a> {
    pub(super) s: &'a crate::AppState,
    pub(super) sp: &'a SettingsPal,
    pub(super) theme: &'a Theme,
    pub(super) system_scale: f32,
    pub(super) narrow: bool,
    pub(super) wrap_rows: bool,
}

impl<'a> TabViewCtx<'a> {
    fn dd_open(&self, id: &str) -> bool {
        self.s.settings_ui.dropdown == Some(id)
    }

    pub(super) fn caret_row(&self) -> El {
        setting_row_wrap(
            "row-caret-style",
            "Caret style",
            "Choose how the active typing cursor is drawn",
            row()
                .gap(10.0)
                .items_center()
                .child(caret_card(
                    CaretStyle::Line,
                    CaretStyle::Line.label(),
                    self.s.config.caret_style == CaretStyle::Line,
                    self.s.active_family,
                    self.s.char_width_ratio,
                    self.sp,
                ))
                .child(caret_card(
                    CaretStyle::Block,
                    CaretStyle::Block.label(),
                    self.s.config.caret_style == CaretStyle::Block,
                    self.s.active_family,
                    self.s.char_width_ratio,
                    self.sp,
                ))
                .child(caret_card(
                    CaretStyle::Underline,
                    CaretStyle::Underline.label(),
                    self.s.config.caret_style == CaretStyle::Underline,
                    self.s.active_family,
                    self.s.char_width_ratio,
                    self.sp,
                )),
            self.wrap_rows,
            self.sp,
        )
    }

    pub(super) fn theme_row(&self) -> El {
        let desc = if self.s.use_custom_theme {
            "Using colors.ini overrides (Shift+Tab to switch)"
        } else if self.s.custom_theme.is_some() {
            "Color palette across pace (colors.ini available)"
        } else {
            "Color palette across pace (Shift+Tab)"
        };
        setting_row(
            "row-theme",
            "Theme",
            desc,
            dropdown_trigger(
                "dd-theme",
                "theme",
                self.dd_open("theme"),
                Some(theme_dots(self.theme, 8.0)),
                self.theme.name,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn font_row(&self) -> El {
        let cur_px = self.s.config.effective_font_size();
        let stop = nearest_stop(cur_px, PRESET_FONT_SIZES);
        let (lbl, detail) = font_size_meta(cur_px);
        let summary_label = format!("{lbl} ({cur_px} px)");
        stepped_slider(
            SliderSpec {
                key: "slider-font-size",
                title: "Font size",
                desc: "Scale typing arena text (Ctrl+= / - / 0)",
                stop_count: PRESET_FONT_SIZES.len(),
                active_stop: stop,
                summary_label: &summary_label,
                summary_desc: detail,
            },
            self.sp,
            move |s, idx, save| {
                let target = PRESET_FONT_SIZES[idx];
                if save || s.config.effective_font_size() != target {
                    s.set_font_size(target, save);
                }
            },
        )
    }

    pub(super) fn ui_scale_row(&self) -> El {
        let lbl = ui_scale_label(self.s.config.ui_scale, self.system_scale);
        setting_row(
            "row-ui-scale",
            "UI scale",
            "Follow OS text scaling or lock interface zoom",
            dropdown_trigger(
                "dd-ui-scale",
                "ui_scale",
                self.dd_open("ui_scale"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn font_family_row(&self) -> El {
        let lbl = fonts::display_label(&self.s.config.font_family);
        setting_row(
            "row-font-family",
            "Font family",
            "Monospace font for the typing area",
            dropdown_trigger(
                "dd-font-family",
                "font_family",
                self.dd_open("font_family"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn ui_font_family_row(&self) -> El {
        let lbl = fonts::ui_display_label(&self.s.config.ui_font_family);
        setting_row(
            "row-ui-font-family",
            "UI font",
            "Font for settings, menus, and interface text",
            dropdown_trigger(
                "dd-ui-font-family",
                "ui_font_family",
                self.dd_open("ui_font_family"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn align_row(&self) -> El {
        let (desc, control) = if self.s.config.mode == TestMode::Zen {
            (
                "Locked to left in Zen mode",
                dropdown_trigger_locked("dd-text-align", "text_align", "Left", self.sp),
            )
        } else {
            (
                "Horizontal alignment across typing lines",
                dropdown_trigger(
                    "dd-text-align",
                    "text_align",
                    self.dd_open("text_align"),
                    None,
                    self.s.config.text_align.label(),
                    self.sp,
                ),
            )
        };
        setting_row("row-text-align", "Text align", desc, control, self.sp)
    }

    pub(super) fn width_row(&self) -> El {
        setting_row(
            "row-test-width",
            "Test width",
            "Narrower lines reduce eye travel; wider lines show more words",
            dropdown_trigger(
                "dd-test-width",
                "test_width",
                self.dd_open("test_width"),
                None,
                self.s.config.test_width.label(),
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn smooth_row(&self) -> El {
        setting_row(
            "row-smooth-caret",
            "Smooth caret",
            "Glide horizontally between characters while typing",
            round_toggle(
                "tgl-smooth-caret",
                "Smooth caret",
                self.s.config.smooth_caret,
                self.sp,
                |s, _tx| {
                    s.set_smooth_caret(!s.config.smooth_caret);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn ghost_cursor_row(&self) -> El {
        let lbl = self.s.config.ghost_cursor.label();
        setting_row(
            "row-ghost-cursor",
            "Ghost cursor",
            "Race against PB, average, daily best, last test, or custom speed",
            dropdown_trigger(
                "dd-ghost-cursor",
                "ghost_cursor",
                self.dd_open("ghost_cursor"),
                None,
                lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn ghost_cursor_style_row(&self) -> El {
        let enabled = self.s.config.ghost_cursor != GhostCursorMode::Off;
        let control = dropdown_trigger(
            "dd-ghost-style",
            "ghost_style",
            self.dd_open("ghost_style"),
            None,
            self.s.config.ghost_cursor_style.label(),
            self.sp,
        )
        .opacity(if enabled { 1.0 } else { 0.42 });
        setting_row(
            "row-ghost-style",
            "Ghost cursor style",
            "Shape of the ghost cursor while typing",
            control,
            self.sp,
        )
    }

    pub(super) fn ghost_cursor_speed_row(&self) -> El {
        let enabled = self.s.config.ghost_cursor == GhostCursorMode::Custom;
        let lbl = format!("{} WPM", self.s.config.ghost_cursor_speed);
        let control = dropdown_trigger(
            "dd-ghost-speed",
            "ghost_speed",
            self.dd_open("ghost_speed"),
            None,
            &lbl,
            self.sp,
        )
        .opacity(if enabled { 1.0 } else { 0.42 });
        setting_row(
            "row-ghost-speed",
            "Ghost cursor speed",
            "Target speed when Ghost cursor is set to Custom",
            control,
            self.sp,
        )
    }

    pub(super) fn keytips_row(&self) -> El {
        setting_row(
            "row-keytips",
            "Shortcut hints",
            "Show esc and tab key hints above the homepage footer",
            round_toggle(
                "tgl-keytips",
                "Shortcut hints",
                self.s.config.show_keytips,
                self.sp,
                |s, _tx| {
                    s.set_show_keytips(!s.config.show_keytips);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn transparent_row(&self) -> El {
        setting_row(
            "row-transparent-bg",
            "Transparent background",
            "Show the desktop behind Pace. Your compositor controls the blur.",
            round_toggle(
                "tgl-transparent-bg",
                "Transparent background",
                self.s.config.transparent_bg,
                self.sp,
                |s, _tx| {
                    s.set_transparent_bg(!s.config.transparent_bg);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn opacity_row(&self) -> El {
        let enabled = self.s.config.transparent_bg;
        let min = crate::config::MIN_BG_OPACITY;
        let max = crate::config::MAX_BG_OPACITY;
        let pct = self.s.config.bg_opacity.clamp(min, max);
        let frac = (pct - min) as f32 / (max - min) as f32;
        let a11y_val = format!("{pct}%");
        let slider = slider_control(
            SliderControlSpec {
                key: "slider-bg-opacity",
                track_key: "opacity-track",
                progress_key: "opacity-progress",
                thumb_lane_key: "opacity-thumb-lane",
                thumb_key: "opacity-thumb",
                title: "Background opacity",
                a11y_value: &a11y_val,
                width: Some(180.0),
                value: pct as f64,
                min: min as f64,
                max: max as f64,
                frac,
                enabled,
                stops: None,
            },
            self.sp,
            move |s, x, save| {
                let val = min + (x * (max - min) as f32).round() as u32;
                s.set_bg_opacity(val, save);
            },
        );

        let badge = el()
            .key("opacity-badge")
            .w(56.0)
            .h(28.0)
            .radius(6.0)
            .center()
            .fill(self.sp.layer2)
            .box_shadow(ring_in(self.sp.border_base))
            .child(
                text(format!("{pct}%"))
                    .font(mono(self.sp, 11.5, 500.0))
                    .color(self.sp.ink)
                    .nowrap(),
            );

        let controls = row()
            .gap(10.0)
            .items_center()
            .opacity(if enabled { 1.0 } else { 0.42 })
            .child(slider)
            .child(badge);

        setting_row_wrap(
            "row-bg-opacity",
            "Background opacity",
            "Lower values show more of the desktop behind Pace",
            controls,
            self.narrow,
            self.sp,
        )
    }

    pub(super) fn mode_row(&self) -> El {
        setting_row(
            "row-mode",
            "Default mode",
            "Count completed words, run a timer, or free-type in Zen mode",
            dropdown_trigger(
                "dd-mode",
                "mode",
                self.dd_open("mode"),
                None,
                self.s.config.mode.label(),
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn limit_row(&self) -> El {
        let lbl = match self.s.config.mode {
            TestMode::Words => format!("{} words", self.s.config.word_limit),
            TestMode::Time => format!("{}s", self.s.config.time_limit),
            TestMode::Zen => {
                return setting_row(
                    "row-limit",
                    "Length",
                    "Not used in Zen mode",
                    dropdown_trigger_locked("dd-limit", "limit", "None", self.sp),
                    self.sp,
                );
            }
        };
        setting_row(
            "row-limit",
            "Length",
            "Default word count or duration in seconds",
            dropdown_trigger(
                "dd-limit",
                "limit",
                self.dd_open("limit"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn lang_row(&self) -> El {
        setting_row(
            "row-language",
            "Language",
            "Word list used when generating new tests",
            dropdown_trigger(
                "dd-language",
                "language",
                self.dd_open("language"),
                None,
                &title_lang(&self.s.config.language),
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn punc_row(&self) -> El {
        setting_row(
            "row-punctuation",
            "Punctuation",
            "Add capitalization, commas, periods, and quotes",
            round_toggle(
                "tgl-punctuation",
                "Punctuation",
                self.s.config.punctuation,
                self.sp,
                |s, tx| {
                    s.toggle_punctuation(tx);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn num_row(&self) -> El {
        setting_row(
            "row-numbers",
            "Numbers",
            "Mix numeric tokens into the typing stream",
            round_toggle(
                "tgl-numbers",
                "Numbers",
                self.s.config.numbers,
                self.sp,
                |s, tx| {
                    s.toggle_numbers(tx);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn difficulty_row(&self) -> El {
        let desc = match self.s.config.difficulty {
            Difficulty::Normal => "Classic typing test experience",
            Difficulty::Expert => "Fail if you submit (Space) an incorrect word",
            Difficulty::Master => "Fail on a single incorrect key (100% accuracy)",
        };
        setting_row(
            "row-difficulty",
            "Difficulty",
            desc,
            dropdown_trigger(
                "dd-difficulty",
                "difficulty",
                self.dd_open("difficulty"),
                None,
                self.s.config.difficulty.label(),
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn confidence_mode_row(&self) -> El {
        let desc = match self.s.config.confidence_mode {
            ConfidenceMode::Off => "Normal backspace behavior",
            ConfidenceMode::On => "Prevent backspacing into previous words",
            ConfidenceMode::Max => "Disable backspace completely while typing",
        };
        setting_row(
            "row-confidence-mode",
            "Confidence mode",
            desc,
            dropdown_trigger(
                "dd-confidence-mode",
                "confidence_mode",
                self.dd_open("confidence_mode"),
                None,
                self.s.config.confidence_mode.label(),
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn blind_mode_row(&self) -> El {
        setting_row(
            "row-blind-mode",
            "Blind mode",
            "Hide error highlights and underlines while typing",
            round_toggle(
                "tgl-blind-mode",
                "Blind mode",
                self.s.config.blind_mode,
                self.sp,
                |s, _tx| {
                    s.set_blind_mode(!s.config.blind_mode);
                },
            ),
            self.sp,
        )
    }

    pub(super) fn min_acc_row(&self) -> El {
        let lbl = if self.s.config.min_accuracy == 0 {
            "Off".to_owned()
        } else {
            format!("{}%", self.s.config.min_accuracy)
        };
        setting_row(
            "row-min-acc",
            "Min accuracy",
            "Fail the test immediately below this threshold",
            dropdown_trigger(
                "dd-min-acc",
                "min_acc",
                self.dd_open("min_acc"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn min_speed_row(&self) -> El {
        let lbl = if self.s.config.min_speed == 0 {
            "Off".to_owned()
        } else {
            format!("{} WPM", self.s.config.min_speed)
        };
        setting_row(
            "row-min-speed",
            "Min speed",
            "Fail the test if net WPM drops below this threshold",
            dropdown_trigger(
                "dd-min-speed",
                "min_speed",
                self.dd_open("min_speed"),
                None,
                &lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn sound_row(&self) -> El {
        let lbl = match self.s.sound.pack.as_str() {
            "nk_creams" => "NK Creams",
            "akko_lavenders" => "Akko Lavenders",
            "rubber_keys" => "Rubber Keys",
            _ => "Off",
        };
        setting_row(
            "row-sound",
            "Sound pack",
            "Key press sounds, plays a sample on change",
            dropdown_trigger(
                "dd-sound",
                "sound",
                self.dd_open("sound"),
                None,
                lbl,
                self.sp,
            ),
            self.sp,
        )
    }

    pub(super) fn sound_status_row(&self) -> Option<El> {
        let msg = self.s.sound.status_message()?;
        Some(
            row()
                .key("row-sound-status")
                .w_full()
                .items_center()
                .justify_between()
                .gap(16.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text("Audio status")
                                .font(mono(self.sp, 13.0, 500.0))
                                .color(self.sp.error),
                        )
                        .child(
                            text(msg)
                                .font(mono(self.sp, 12.0, 400.0))
                                .color(self.sp.muted)
                                .wrap(),
                        ),
                ),
        )
    }

    pub(super) fn vol_row(&self) -> El {
        let cur = (self.s.sound.volume * 100.0).round() as u32;
        let stop = nearest_stop(cur, VOLUME_STOPS);
        let (lbl, detail) = volume_meta(VOLUME_STOPS[stop]);
        let summary_label = format!("{lbl} ({cur}%)");
        stepped_slider(
            SliderSpec {
                key: "slider-volume",
                title: "Volume",
                desc: "Output gain for keystroke audio feedback",
                stop_count: VOLUME_STOPS.len(),
                active_stop: stop,
                summary_label: &summary_label,
                summary_desc: detail,
            },
            self.sp,
            move |s, idx, save| {
                let target = VOLUME_STOPS[idx];
                if save || (s.sound.volume * 100.0).round() as u32 != target {
                    s.set_sound_volume(target, save);
                }
            },
        )
    }
}
