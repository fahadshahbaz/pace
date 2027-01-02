use std::borrow::Cow;

use rune::{
    Anim, Color, Cursor, El, Key, KeyEvent, ScrollSpec, Transition, Tx, col, el, icon, row, text,
    text_input,
};

use crate::config::{
    CaretStyle, GhostCursorMode, PRESET_FONT_SIZES, PRESET_GHOST_CURSOR_SPEEDS,
    PRESET_MIN_ACCURACIES, PRESET_MIN_SPEEDS, PRESET_UI_SCALES, TestWidth, TextAlign,
};
use crate::engine::{
    ConfidenceMode, Difficulty, SUPPORTED_LANGUAGES, TIME_LIMITS, TestMode, WORD_LIMITS,
    format_language_label,
};
use crate::fonts;
use crate::icons;
use crate::theme::themes;
use crate::{AppState, Page};

#[derive(Clone)]
pub enum CommandAction {
    SetTheme(&'static str),
    SetWordLimit(usize),
    SetTimeLimit(usize),
    SetModeZen,
    SetLanguage(&'static str),
    TogglePunctuation,
    ToggleNumbers,
    SetDifficulty(Difficulty),
    SetConfidenceMode(ConfidenceMode),
    ToggleBlindMode,
    SetMinAccuracy(u32),
    SetMinSpeed(u32),
    SetSmoothCaret(bool),
    SetCaretStyle(CaretStyle),
    SetGhostCursor(GhostCursorMode),
    SetGhostCursorStyle(CaretStyle),
    SetGhostCursorSpeed(u32),
    SetFontFamily(String),
    SetUiFontFamily(String),
    SetFontSize(u32),
    SetUiScale(u32),
    SetShowKeytips(bool),
    SetTransparentBg(bool),
    SetTextAlign(TextAlign),
    SetTestWidth(TestWidth),
    SetSoundPack(&'static str),
    SetSoundVolume(u32),
    SetCheckUpdates(bool),
    SetShowChangelog(bool),
    CheckForUpdates,
    OpenChangelog,
    NextTest,
    RepeatTest,
    ToggleStats,
    ToggleSettings,
}

#[derive(Clone)]
pub struct CommandItem {
    pub id: Cow<'static, str>,
    pub title: String,
    pub category: &'static str,
    pub swatch: Option<Color>,
    pub action: CommandAction,
    title_lower: String,
    search_key: String,
}

#[derive(Clone, Copy)]
pub struct ActiveContext<'a> {
    pub active_theme_id: &'a str,
    pub config: &'a crate::config::Config,
    pub engine: &'a crate::engine::Engine,
    pub sound_pack: &'a str,
    pub sound_volume: f64,
}

fn is_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.'
}

fn contains_word(haystack: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(token) {
        let idx = start + rel;
        let before_ok = idx == 0 || !is_word_char(bytes[idx - 1]);
        let after = idx + token.len();
        let after_ok = after >= bytes.len() || !is_word_char(bytes[after]);
        if before_ok && after_ok {
            return true;
        }
        let step = haystack[idx..].chars().next().map_or(1, char::len_utf8);
        start = idx + step;
    }
    false
}

fn push_lower(dst: &mut String, src: &str) {
    dst.reserve(src.len());
    for ch in src.chars() {
        if ch.is_ascii() {
            dst.push(ch.to_ascii_lowercase());
        } else {
            for lc in ch.to_lowercase() {
                dst.push(lc);
            }
        }
    }
}

impl CommandItem {
    fn new(
        id: Cow<'static, str>,
        title: String,
        subtitle: &str,
        category: &'static str,
        swatch: Option<Color>,
        action: CommandAction,
    ) -> Self {
        let mut title_lower = String::with_capacity(title.len());
        push_lower(&mut title_lower, &title);
        let mut search_key = String::with_capacity(
            title_lower.len() + subtitle.len() + category.len() + id.len() + 3,
        );
        search_key.push_str(&title_lower);
        search_key.push(' ');
        push_lower(&mut search_key, subtitle);
        search_key.push(' ');
        push_lower(&mut search_key, category);
        search_key.push(' ');
        push_lower(&mut search_key, &id);
        Self {
            id,
            title,
            category,
            swatch,
            action,
            title_lower,
            search_key,
        }
    }

    fn with_keyword(mut self, keyword: &str) -> Self {
        self.search_key.push(' ');
        push_lower(&mut self.search_key, keyword);
        self
    }

    #[cfg(test)]
    pub fn score(&self, query: &str) -> Option<i32> {
        let q = query.trim().to_lowercase();
        self.score_normalized(&q)
    }

    fn score_normalized(&self, q: &str) -> Option<i32> {
        if q.is_empty() {
            return None;
        }
        let mut result = if self.search_key.starts_with(q) {
            100
        } else if self.search_key.contains(q) {
            50
        } else {
            0
        };
        for token in q.split_whitespace() {
            if !self.search_key.contains(token) {
                return None;
            }
            result += 20;
            if self.title_lower.contains(token) {
                result += 10;
            }
            if contains_word(&self.title_lower, token) {
                result += 25;
            } else if contains_word(&self.search_key, token) {
                result += 15;
            }
        }
        Some(result)
    }

    pub fn is_available_in(&self, ctx: ActiveContext<'_>) -> bool {
        match &self.action {
            CommandAction::SetTextAlign(_) => ctx.engine.mode != TestMode::Zen,
            CommandAction::RepeatTest => ctx.engine.mode != TestMode::Zen,
            _ => true,
        }
    }

    pub fn is_active_in(&self, ctx: ActiveContext<'_>) -> bool {
        match &self.action {
            CommandAction::SetTheme(id) => ctx.active_theme_id == *id,
            CommandAction::SetWordLimit(l) => {
                ctx.engine.mode == TestMode::Words && ctx.engine.mode_limit == *l
            }
            CommandAction::SetTimeLimit(l) => {
                ctx.engine.mode == TestMode::Time && ctx.engine.mode_limit == *l
            }
            CommandAction::SetModeZen => ctx.engine.mode == TestMode::Zen,
            CommandAction::SetLanguage(lang) => ctx.engine.language == *lang,
            CommandAction::TogglePunctuation => ctx.engine.punctuation_enabled,
            CommandAction::ToggleNumbers => ctx.engine.numbers_enabled,
            CommandAction::SetDifficulty(d) => ctx.engine.difficulty == *d,
            CommandAction::SetConfidenceMode(c) => ctx.engine.confidence_mode == *c,
            CommandAction::ToggleBlindMode => ctx.config.blind_mode,
            CommandAction::SetMinAccuracy(acc) => ctx.engine.min_accuracy == *acc,
            CommandAction::SetMinSpeed(sp) => ctx.engine.min_speed == *sp,
            CommandAction::SetSmoothCaret(on) => ctx.config.smooth_caret == *on,
            CommandAction::SetCaretStyle(st) => ctx.config.caret_style == *st,
            CommandAction::SetGhostCursor(m) => ctx.config.ghost_cursor == *m,
            CommandAction::SetGhostCursorStyle(st) => ctx.config.ghost_cursor_style == *st,
            CommandAction::SetGhostCursorSpeed(sp) => ctx.config.ghost_cursor_speed == *sp,
            CommandAction::SetFontFamily(name) => {
                if name.is_empty() {
                    ctx.config.font_family.is_empty()
                } else {
                    ctx.config.font_family.eq_ignore_ascii_case(name)
                }
            }
            CommandAction::SetUiFontFamily(name) => {
                if name.is_empty() {
                    ctx.config.ui_font_family.is_empty()
                } else {
                    ctx.config.ui_font_family.eq_ignore_ascii_case(name)
                }
            }
            CommandAction::SetFontSize(sz) => {
                (*sz == crate::config::DEFAULT_FONT_SIZE && ctx.config.font_size == 0)
                    || ctx.config.font_size == *sz
            }
            CommandAction::SetUiScale(pct) => ctx.config.ui_scale == *pct,
            CommandAction::SetShowKeytips(on) => ctx.config.show_keytips == *on,
            CommandAction::SetTransparentBg(on) => ctx.config.transparent_bg == *on,
            CommandAction::SetTextAlign(a) => ctx.config.text_align == *a,
            CommandAction::SetTestWidth(w) => ctx.config.test_width == *w,
            CommandAction::SetSoundPack(p) => ctx.sound_pack == *p,
            CommandAction::SetSoundVolume(v) => (ctx.sound_volume * 100.0).round() as u32 == *v,
            CommandAction::SetCheckUpdates(on) => ctx.config.check_updates == *on,
            CommandAction::SetShowChangelog(on) => ctx.config.show_changelog == *on,
            CommandAction::CheckForUpdates
            | CommandAction::OpenChangelog
            | CommandAction::NextTest
            | CommandAction::RepeatTest
            | CommandAction::ToggleStats
            | CommandAction::ToggleSettings => false,
        }
    }
}

pub fn sync_palette_selection(selected: &mut usize, last_query: &mut String, query: &str) {
    if last_query.as_str() != query {
        *selected = 0;
        last_query.clear();
        last_query.push_str(query);
    }
}

pub fn effective_palette_selected(
    selected: usize,
    last_query: &str,
    query: &str,
    count: usize,
) -> usize {
    if count == 0 || last_query != query {
        0
    } else {
        selected.min(count - 1)
    }
}

pub fn is_query_mutating_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Text(_)
            | Key::Backspace
            | Key::Delete
            | Key::Command('v')
            | Key::Command('x')
            | Key::Command('z')
            | Key::Command('y')
    )
}

fn font_slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn build_commands(
    system_fonts: &[String],
    system_ui_fonts: &[String],
    custom_theme: Option<&crate::theme::Theme>,
) -> Vec<CommandItem> {
    let mut items = Vec::with_capacity(83 + system_fonts.len() + system_ui_fonts.len());

    if let Some(t) = custom_theme {
        items.push(
            CommandItem::new(
                Cow::Borrowed(t.id),
                format!("Theme > {}", t.name),
                t.description,
                "Theme",
                Some(t.accent),
                CommandAction::SetTheme(t.id),
            )
            .with_keyword(if t.is_dark() { "dark" } else { "light" }),
        );
    }

    for t in themes() {
        items.push(
            CommandItem::new(
                Cow::Borrowed(t.id),
                format!("Theme > {}", t.name),
                t.description,
                "Theme",
                Some(t.accent),
                CommandAction::SetTheme(t.id),
            )
            .with_keyword(if t.is_dark() { "dark" } else { "light" }),
        );
    }

    for &limit in &WORD_LIMITS {
        items.push(CommandItem::new(
            Cow::Borrowed(match limit {
                10 => "words-10",
                25 => "words-25",
                50 => "words-50",
                _ => "words-100",
            }),
            format!("Mode > {limit} words"),
            &format!("Switch to {limit} words typing test"),
            "Mode",
            None,
            CommandAction::SetWordLimit(limit),
        ));
    }

    for &limit in &TIME_LIMITS {
        items.push(CommandItem::new(
            Cow::Borrowed(match limit {
                15 => "time-15",
                30 => "time-30",
                60 => "time-60",
                _ => "time-120",
            }),
            format!("Mode > {limit} seconds"),
            &format!("Switch to {limit} seconds timed test"),
            "Mode",
            None,
            CommandAction::SetTimeLimit(limit),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("mode-zen"),
        "Mode > Zen".to_owned(),
        "Free-type with no target text or limit (Shift+Enter to finish)",
        "Mode",
        None,
        CommandAction::SetModeZen,
    ));

    let lang_meta: [(&str, &str); 4] = [
        ("lang-english-200", "200 common English words (Monkeytype)"),
        ("lang-english-1k", "1000 common English words (Monkeytype)"),
        ("lang-english-5k", "5000 common English words (Monkeytype)"),
        (
            "lang-english-10k",
            "~10,000 common English words (Monkeytype)",
        ),
    ];
    for (code, (id, desc)) in SUPPORTED_LANGUAGES.iter().zip(lang_meta) {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Language > {}", format_language_label(code)),
            desc,
            "Language",
            None,
            CommandAction::SetLanguage(code),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("mod-punctuation-toggle"),
        "Typing > Punctuation".to_owned(),
        "Toggle capitalization, periods, commas, and quotes",
        "Typing",
        None,
        CommandAction::TogglePunctuation,
    ));
    items.push(CommandItem::new(
        Cow::Borrowed("mod-numbers-toggle"),
        "Typing > Numbers".to_owned(),
        "Toggle digits and numbers intermixed with words",
        "Typing",
        None,
        CommandAction::ToggleNumbers,
    ));

    for (diff, id, subtitle) in [
        (
            Difficulty::Normal,
            "difficulty-normal",
            "Classic typing test experience",
        ),
        (
            Difficulty::Expert,
            "difficulty-expert",
            "Fail test if you submit an incorrect word",
        ),
        (
            Difficulty::Master,
            "difficulty-master",
            "Fail test on a single wrong key",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Difficulty > {}", diff.label()),
            subtitle,
            "Typing",
            None,
            CommandAction::SetDifficulty(diff),
        ));
    }

    for (conf, id, subtitle) in [
        (
            ConfidenceMode::Off,
            "confidence-off",
            "Normal backspace behavior",
        ),
        (
            ConfidenceMode::On,
            "confidence-on",
            "Prevent backspacing into previous words",
        ),
        (
            ConfidenceMode::Max,
            "confidence-max",
            "Disable backspace completely while typing",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Confidence mode > {}", conf.label()),
            subtitle,
            "Typing",
            None,
            CommandAction::SetConfidenceMode(conf),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("mod-blind-mode-toggle"),
        "Typing > Blind mode".to_owned(),
        "Toggle hiding error highlights and underlines while typing",
        "Typing",
        None,
        CommandAction::ToggleBlindMode,
    ));

    for acc in PRESET_MIN_ACCURACIES {
        let id = match acc {
            0 => "min-accuracy-0",
            90 => "min-accuracy-90",
            95 => "min-accuracy-95",
            98 => "min-accuracy-98",
            _ => continue,
        };
        let title = if acc == 0 {
            "Min accuracy > off".to_owned()
        } else {
            format!("Min accuracy > {acc}%")
        };
        let subtitle: Cow<'static, str> = if acc == 0 {
            Cow::Borrowed("Do not fail test on low accuracy")
        } else {
            Cow::Owned(format!(
                "Fail test immediately if accuracy falls below {acc}%"
            ))
        };
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            title,
            &subtitle,
            "Typing",
            None,
            CommandAction::SetMinAccuracy(acc),
        ));
    }

    for speed in PRESET_MIN_SPEEDS {
        let id = match speed {
            0 => "min-speed-0",
            40 => "min-speed-40",
            60 => "min-speed-60",
            80 => "min-speed-80",
            100 => "min-speed-100",
            120 => "min-speed-120",
            _ => continue,
        };
        let title = if speed == 0 {
            "Min speed > off".to_owned()
        } else {
            format!("Min speed > {speed} WPM")
        };
        let subtitle: Cow<'static, str> = if speed == 0 {
            Cow::Borrowed("Do not fail test on low typing speed")
        } else {
            Cow::Owned(format!("Fail test if net speed falls below {speed} WPM"))
        };
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            title,
            &subtitle,
            "Typing",
            None,
            CommandAction::SetMinSpeed(speed),
        ));
    }

    for (on, id, label) in [
        (true, "caret-smooth-on", "on"),
        (false, "caret-smooth-off", "off"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Smooth caret > {label}"),
            "Glide or snap between characters",
            "Caret",
            None,
            CommandAction::SetSmoothCaret(on),
        ));
    }

    for (style, id) in [
        (CaretStyle::Block, "caret-style-block"),
        (CaretStyle::Line, "caret-style-line"),
        (CaretStyle::Underline, "caret-style-underline"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Caret style > {}", style.as_str()),
            "Cursor shape",
            "Caret",
            None,
            CommandAction::SetCaretStyle(style),
        ));
    }

    for mode in GhostCursorMode::ALL {
        let id = match mode {
            GhostCursorMode::Off => "ghost-cursor-off",
            GhostCursorMode::Pb => "ghost-cursor-pb",
            GhostCursorMode::Average => "ghost-cursor-average",
            GhostCursorMode::Daily => "ghost-cursor-daily",
            GhostCursorMode::Last => "ghost-cursor-last",
            GhostCursorMode::Custom => "ghost-cursor-custom",
        };
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Ghost cursor > {}", mode.label()),
            "Race against a target WPM with a ghost cursor",
            "Caret",
            None,
            CommandAction::SetGhostCursor(mode),
        ));
    }

    for (style, id) in [
        (CaretStyle::Block, "ghost-style-block"),
        (CaretStyle::Line, "ghost-style-line"),
        (CaretStyle::Underline, "ghost-style-underline"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Ghost cursor style > {}", style.as_str()),
            "Shape of the ghost cursor",
            "Caret",
            None,
            CommandAction::SetGhostCursorStyle(style),
        ));
    }

    for &speed in &PRESET_GHOST_CURSOR_SPEEDS {
        let id = match speed {
            40 => "ghost-speed-40",
            60 => "ghost-speed-60",
            80 => "ghost-speed-80",
            100 => "ghost-speed-100",
            120 => "ghost-speed-120",
            140 => "ghost-speed-140",
            160 => "ghost-speed-160",
            _ => "ghost-speed-180",
        };
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Ghost cursor speed > {speed} WPM"),
            "Custom target speed for the ghost cursor",
            "Caret",
            None,
            CommandAction::SetGhostCursorSpeed(speed),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("font-family-default"),
        format!("Font family > {}", fonts::DEFAULT_FONT_LABEL),
        "Use bundled default monospace font stack",
        "Appearance",
        None,
        CommandAction::SetFontFamily(String::new()),
    ));
    for (idx, name) in system_fonts.iter().enumerate() {
        let slug = font_slug(name);
        items.push(CommandItem::new(
            Cow::Owned(if slug.is_empty() {
                format!("font-family-{idx}")
            } else {
                format!("font-family-{idx}-{slug}")
            }),
            format!("Font family > {name}"),
            "Switch monospace typeface",
            "Appearance",
            None,
            CommandAction::SetFontFamily(name.clone()),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("ui-font-default"),
        format!("UI font > {}", fonts::DEFAULT_UI_FONT_LABEL),
        "Use default system UI font stack",
        "Appearance",
        None,
        CommandAction::SetUiFontFamily(String::new()),
    ));
    items.push(CommandItem::new(
        Cow::Borrowed("ui-font-match-typing"),
        format!("UI font > {}", fonts::MATCH_TYPING_FONT_LABEL),
        "Use the same font as the typing area",
        "Appearance",
        None,
        CommandAction::SetUiFontFamily(fonts::MATCH_TYPING_FONT_VALUE.to_owned()),
    ));
    for (idx, name) in system_ui_fonts.iter().enumerate() {
        let slug = font_slug(name);
        items.push(CommandItem::new(
            Cow::Owned(if slug.is_empty() {
                format!("ui-font-{idx}")
            } else {
                format!("ui-font-{idx}-{slug}")
            }),
            format!("UI font > {name}"),
            "Switch interface typeface",
            "Appearance",
            None,
            CommandAction::SetUiFontFamily(name.clone()),
        ));
    }

    let font_meta: [(&str, &str, &str); 5] = [
        ("font-1", "1 (26px)", "Compact typing text size"),
        (
            "font-1.25",
            "1.25 (30px - default)",
            "Default typing text size",
        ),
        ("font-1.5", "1.5 (36px)", "Large typing text size"),
        ("font-2", "2 (42px)", "Extra large typing text size"),
        ("font-2.5", "2.5 (52px)", "Huge typing text size"),
    ];
    for (&sz, (id, title, desc)) in PRESET_FONT_SIZES.iter().zip(font_meta) {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Font size > {title}"),
            desc,
            "Appearance",
            None,
            CommandAction::SetFontSize(sz),
        ));
    }

    for &pct in &PRESET_UI_SCALES {
        let (id, label, desc) = match pct {
            0 => (
                "ui-scale-auto",
                Cow::Borrowed("Auto"),
                Cow::Borrowed("Follow OS text scaling"),
            ),
            _ => (
                match pct {
                    100 => "ui-scale-100",
                    110 => "ui-scale-110",
                    125 => "ui-scale-125",
                    _ => "ui-scale-150",
                },
                Cow::Owned(format!("{pct}%")),
                Cow::Owned(format!("Lock interface zoom to {pct}%")),
            ),
        };
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("UI scale > {label}"),
            &desc,
            "Appearance",
            None,
            CommandAction::SetUiScale(pct),
        ));
    }

    for (on, id, label) in [
        (true, "keytips-show", "show"),
        (false, "keytips-hide", "hide"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Shortcut hints > {label}"),
            "Show or hide esc and tab hints on the homepage",
            "Appearance",
            None,
            CommandAction::SetShowKeytips(on),
        ));
    }

    for (on, id, label, desc) in [
        (
            true,
            "transparent-bg-on",
            "on",
            "Show the desktop behind Pace with translucent compositor blur",
        ),
        (
            false,
            "transparent-bg-off",
            "off",
            "Use an opaque theme background",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Transparent background > {label}"),
            desc,
            "Appearance",
            None,
            CommandAction::SetTransparentBg(on),
        ));
    }

    for (align, id, title, desc) in [
        (
            TextAlign::Left,
            "text-align-left",
            "Left (default)",
            "Align typing test text to the left",
        ),
        (
            TextAlign::Center,
            "text-align-center",
            "Center",
            "Center typing test text horizontally",
        ),
        (
            TextAlign::Right,
            "text-align-right",
            "Right",
            "Align typing test text to the right",
        ),
        (
            TextAlign::Justify,
            "text-align-justify",
            "Justify",
            "Justify typing test text evenly across lines",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Text align > {title}"),
            desc,
            "Appearance",
            None,
            CommandAction::SetTextAlign(align),
        ));
    }

    for (width, id, title, desc) in [
        (
            TestWidth::Normal,
            "test-width-normal",
            "Normal (960px - default)",
            "Standard compact typing text width",
        ),
        (
            TestWidth::Wide,
            "test-width-wide",
            "Wide (1250px)",
            "Wider typing text area for larger displays",
        ),
        (
            TestWidth::Max,
            "test-width-max",
            "Max (1600px)",
            "Maximum typing text width for ultrawide screens",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Test width > {title}"),
            desc,
            "Appearance",
            None,
            CommandAction::SetTestWidth(width),
        ));
    }

    for (pack, id, title, desc) in [
        (
            "nk_creams",
            "sound-nk-creams",
            "NK Creams (mechanical)",
            "Play NovelKeys Cream mechanical switch sound on key press",
        ),
        (
            "akko_lavenders",
            "sound-akko-lavenders",
            "Akko Lavenders (mechanical)",
            "Play Akko Lavender Purple mechanical switch sound on key press",
        ),
        (
            "rubber_keys",
            "sound-rubber-keys",
            "Rubber Keys",
            "Play soft rubber key press sound on key press",
        ),
        ("off", "sound-off", "Off", "Disable key click sounds"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Sound > {title}"),
            desc,
            "Sound",
            None,
            CommandAction::SetSoundPack(pack),
        ));
    }

    for (vol, id) in [
        (25, "sound-volume-25"),
        (50, "sound-volume-50"),
        (75, "sound-volume-75"),
        (100, "sound-volume-100"),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Sound Volume > {vol}%"),
            "Adjust sound effects volume",
            "Sound",
            None,
            CommandAction::SetSoundVolume(vol),
        ));
    }

    items.push(CommandItem::new(
        Cow::Borrowed("updates-check"),
        "Updates > Check for updates".to_owned(),
        "Check GitHub Releases for newer versions",
        "Updates",
        None,
        CommandAction::CheckForUpdates,
    ));
    for (on, id, label, desc) in [
        (
            true,
            "updates-auto-on",
            "on",
            "Look for new releases in the background at startup",
        ),
        (
            false,
            "updates-auto-off",
            "off",
            "Disable automatic background update checks",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Auto update check > {label}"),
            desc,
            "Updates",
            None,
            CommandAction::SetCheckUpdates(on),
        ));
    }
    for (on, id, label, desc) in [
        (
            true,
            "updates-changelog-on",
            "on",
            "Display What's new once on launch after upgrading",
        ),
        (
            false,
            "updates-changelog-off",
            "off",
            "Hide What's new popup after updates",
        ),
    ] {
        items.push(CommandItem::new(
            Cow::Borrowed(id),
            format!("Show changelog > {label}"),
            desc,
            "Updates",
            None,
            CommandAction::SetShowChangelog(on),
        ));
    }
    items.push(CommandItem::new(
        Cow::Borrowed("about-whats-new"),
        "About > What's new".to_owned(),
        "Review release notes included in this version",
        "About",
        None,
        CommandAction::OpenChangelog,
    ));

    items.push(CommandItem::new(
        Cow::Borrowed("action-next"),
        "Action > Next test".to_owned(),
        "Start a new test with shuffled words",
        "Action",
        None,
        CommandAction::NextTest,
    ));
    items.push(CommandItem::new(
        Cow::Borrowed("action-repeat"),
        "Action > Repeat test".to_owned(),
        "Repeat the same word test",
        "Action",
        None,
        CommandAction::RepeatTest,
    ));
    items.push(CommandItem::new(
        Cow::Borrowed("view-stats"),
        "Stats > View statistics & history".to_owned(),
        "View all-time metrics, personal bests, and test history",
        "Stats",
        None,
        CommandAction::ToggleStats,
    ));
    items.push(CommandItem::new(
        Cow::Borrowed("view-settings"),
        "Settings > Open settings".to_owned(),
        "Themes, font size, caret style, alignment, sounds, and shortcuts",
        "Settings",
        None,
        CommandAction::ToggleSettings,
    ));

    items
}

#[cfg(test)]
pub fn filtered_command_indices(commands: &[CommandItem], query: &str) -> Vec<usize> {
    filtered_command_indices_where(commands, query, |_| true)
}

pub fn filtered_command_indices_for(
    commands: &[CommandItem],
    query: &str,
    ctx: ActiveContext<'_>,
) -> Vec<usize> {
    filtered_command_indices_where(commands, query, |cmd| cmd.is_available_in(ctx))
}

fn filtered_command_indices_where(
    commands: &[CommandItem],
    query: &str,
    allow: impl Fn(&CommandItem) -> bool,
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(usize, i32)> = commands
        .iter()
        .enumerate()
        .filter(|(_, cmd)| allow(cmd))
        .filter_map(|(i, cmd)| cmd.score_normalized(&q).map(|sc| (i, sc)))
        .collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
    ranked.into_iter().take(20).map(|(i, _)| i).collect()
}

fn active_context_for(s: &AppState) -> ActiveContext<'_> {
    ActiveContext {
        active_theme_id: s.active_theme.id,
        config: &s.config,
        engine: &s.engine,
        sound_pack: &s.sound.pack,
        sound_volume: s.sound.volume,
    }
}

pub fn execute_command(s: &mut AppState, action: CommandAction, tx: &mut Tx) {
    s.close_palette(tx);
    match action {
        CommandAction::SetTheme(id) => s.set_theme(id),
        CommandAction::SetWordLimit(l) => s.set_word_limit(l, tx),
        CommandAction::SetTimeLimit(l) => s.set_time_limit(l, tx),
        CommandAction::SetModeZen => s.set_mode(TestMode::Zen, tx),
        CommandAction::SetLanguage(lang) => s.set_language(lang, tx),
        CommandAction::TogglePunctuation => s.toggle_punctuation(tx),
        CommandAction::ToggleNumbers => s.toggle_numbers(tx),
        CommandAction::SetDifficulty(d) => s.set_difficulty(d, tx),
        CommandAction::SetConfidenceMode(c) => s.set_confidence_mode(c, tx),
        CommandAction::ToggleBlindMode => s.set_blind_mode(!s.config.blind_mode),
        CommandAction::SetMinAccuracy(acc) => s.set_min_accuracy(acc, tx),
        CommandAction::SetMinSpeed(sp) => s.set_min_speed(sp, tx),
        CommandAction::SetSmoothCaret(on) => s.set_smooth_caret(on),
        CommandAction::SetCaretStyle(st) => s.set_caret_style(st),
        CommandAction::SetGhostCursor(m) => s.set_ghost_cursor(m),
        CommandAction::SetGhostCursorStyle(st) => s.set_ghost_cursor_style(st),
        CommandAction::SetGhostCursorSpeed(sp) => s.set_ghost_cursor_speed(sp),
        CommandAction::SetFontFamily(name) => s.set_font_family(&name),
        CommandAction::SetUiFontFamily(name) => s.set_ui_font_family(&name),
        CommandAction::SetFontSize(sz) => s.set_font_size(sz, true),
        CommandAction::SetUiScale(pct) => s.set_ui_scale(pct),
        CommandAction::SetShowKeytips(on) => s.set_show_keytips(on),
        CommandAction::SetTransparentBg(on) => s.set_transparent_bg(on),
        CommandAction::SetTextAlign(a) => s.set_text_align(a),
        CommandAction::SetTestWidth(w) => s.set_test_width(w),
        CommandAction::SetSoundPack(pack) => s.set_sound_pack(pack),
        CommandAction::SetSoundVolume(vol) => s.set_sound_volume(vol, true),
        CommandAction::SetCheckUpdates(on) => s.set_check_updates(on),
        CommandAction::SetShowChangelog(on) => s.set_show_changelog(on),
        CommandAction::CheckForUpdates => s.check_updates_manual(tx),
        CommandAction::OpenChangelog => s.open_changelog(tx),
        CommandAction::NextTest => s.restart_test(tx),
        CommandAction::RepeatTest => s.repeat_test(tx),
        CommandAction::ToggleStats => {
            if s.page == Page::Stats {
                s.close_stats(tx);
            } else {
                s.show_stats(tx);
            }
        }
        CommandAction::ToggleSettings => s.toggle_settings(tx),
    }
}

pub fn palette_view(s: &AppState) -> El {
    let t = s.theme();
    let font = s.ui_family;
    let query_str = s.palette.query.text.as_str();
    let active_ctx = active_context_for(s);
    let matches = filtered_command_indices_for(&s.commands, query_str, active_ctx);
    let selected = effective_palette_selected(
        s.palette.selected,
        &s.palette.last_query,
        query_str,
        matches.len(),
    );

    let search_style = fonts::style(font, 13.0, 400.0).lh(20.0);
    let input = text_input(&s.palette.query, search_style)
        .key("palette-query")
        .label("Search commands")
        .single_line()
        .grow(1.0)
        .color(t.text)
        .caret_color(t.accent)
        .placeholder("Search...", t.text_muted)
        .on_edit(|s: &mut AppState| &mut s.palette.query)
        .on_input_key(|s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let matches = filtered_command_indices_for(
                &s.commands,
                &s.palette.query.text,
                active_context_for(s),
            );
            let count = matches.len();
            match ev.key {
                Key::Escape => {
                    s.close_palette(tx);
                    true
                }
                Key::Down if count > 0 => {
                    sync_palette_selection(
                        &mut s.palette.selected,
                        &mut s.palette.last_query,
                        &s.palette.query.text,
                    );
                    let cur = s.palette.selected.min(count - 1);
                    s.palette.selected = (cur + 1) % count;
                    let id = &s.commands[matches[s.palette.selected]].id;
                    tx.scroll_into_view(format!("cmd-{id}"));
                    true
                }
                Key::Up if count > 0 => {
                    sync_palette_selection(
                        &mut s.palette.selected,
                        &mut s.palette.last_query,
                        &s.palette.query.text,
                    );
                    let cur = s.palette.selected.min(count - 1);
                    s.palette.selected = (cur + count - 1) % count;
                    let id = &s.commands[matches[s.palette.selected]].id;
                    tx.scroll_into_view(format!("cmd-{id}"));
                    true
                }
                Key::Enter if count > 0 => {
                    sync_palette_selection(
                        &mut s.palette.selected,
                        &mut s.palette.last_query,
                        &s.palette.query.text,
                    );
                    let pick = s.palette.selected.min(count - 1);
                    let action = s.commands[matches[pick]].action.clone();
                    execute_command(s, action, tx);
                    true
                }
                Key::Tab => {
                    s.close_palette(tx);
                    true
                }
                Key::Command('k') => {
                    s.close_palette(tx);
                    true
                }
                _ if is_query_mutating_key(&ev.key) => {
                    s.palette.selected = 0;
                    s.palette.last_query.clear();
                    false
                }
                _ => false,
            }
        });

    let search_box = row()
        .w_full()
        .h(42.0)
        .px(14.0)
        .gap(10.0)
        .items_center()
        .child(icon(&icons::SEARCH, 15.0).color(t.accent.alpha(0.72)))
        .child(input);

    let mut card = col()
        .key("palette-card")
        .w(540.0)
        .radius(10.0)
        .fill(t.surface)
        .shadow(
            10.0,
            24.0,
            Color::BLACK.alpha(if t.is_dark() { 0.30 } else { 0.12 }),
        )
        .transition(Transition::none())
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .on_press(|_: &mut AppState| {})
        .child(search_box);

    const ROW_H: f32 = 34.0;
    const ROW_GAP: f32 = 2.0;
    const VISIBLE_ROWS: usize = 8;
    const LIST_MAX_H: f32 = ROW_H * VISIBLE_ROWS as f32 + ROW_GAP * (VISIBLE_ROWS - 1) as f32;

    if !query_str.trim().is_empty() {
        let mut list = col()
            .key("palette-list")
            .w_full()
            .gap(ROW_GAP)
            .transition(Transition::none())
            .child_exit(Transition::none())
            .child_exit_motion(Anim::INSTANT);
        if matches.is_empty() {
            list = list.child(
                row().w_full().px(16.0).py(10.0).child(
                    text("No matching commands")
                        .font(fonts::style(font, 12.5, 400.0))
                        .color(t.text_muted),
                ),
            );
        } else {
            for (row_idx, &cmd_idx) in matches.iter().enumerate() {
                let item = &s.commands[cmd_idx];
                let is_sel = row_idx == selected;
                let active = item.is_active_in(active_ctx);
                let display_title = if active {
                    if let Some(sep) = item.title.find(" > ") {
                        format!("{}✓ {}", &item.title[..sep + 3], &item.title[sep + 3..])
                    } else {
                        format!("✓ {}", item.title)
                    }
                } else {
                    item.title.clone()
                };
                let fg = if is_sel { t.surface } else { t.text };
                let bg = if is_sel { t.text } else { Color::TRANSPARENT };
                let action = item.action.clone();
                let swatch = item.swatch.unwrap_or(Color::TRANSPARENT);

                let row_el = row()
                    .key(format!("cmd-{}", item.id))
                    .h(ROW_H)
                    .mx(6.0)
                    .px(10.0)
                    .gap(10.0)
                    .radius(6.0)
                    .items_center()
                    .fill(bg)
                    .hover(if is_sel { t.text } else { t.sub_surface })
                    .hover_motion(Anim::INSTANT, Anim::INSTANT)
                    .cursor(Cursor::Pointer)
                    .child(
                        el().size(12.0, 12.0)
                            .center()
                            .child(el().size(8.0, 8.0).radius(4.0).fill(swatch)),
                    )
                    .child(
                        text(display_title)
                            .font(fonts::style(font, 12.5, 500.0))
                            .color(fg)
                            .truncate(),
                    )
                    .on_press(move |s: &mut AppState, tx: &mut Tx| {
                        execute_command(s, action.clone(), tx);
                    });
                list = list.child(row_el);
            }
        }
        card = card.pb(6.0).child(
            list.scroll(ScrollSpec::default())
                .max_h(LIST_MAX_H)
                .min_h(0.0),
        );
    }

    el().key("palette-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK.alpha(0.52))
        .transition(Transition::none())
        .child_exit(Transition::none())
        .child_exit_motion(Anim::INSTANT)
        .instant_changes()
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .pt(140.0)
                .pb(16.0)
                .child(card),
        )
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            s.close_palette(tx);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_commands_should_include_all_non_slider_settings_and_fonts() {
        let fonts = vec!["Maple Mono".to_owned(), "Iosevka Term".to_owned()];
        let ui_fonts = vec!["Inter".to_owned()];
        let cmds = build_commands(&fonts, &ui_fonts, None);
        let ids: Vec<&str> = cmds.iter().map(|c| c.id.as_ref()).collect();

        for expected in [
            "everforest",
            "font-family-default",
            "font-family-0-maple-mono",
            "font-family-1-iosevka-term",
            "ui-font-default",
            "ui-font-match-typing",
            "ui-font-0-inter",
            "ui-scale-auto",
            "ui-scale-100",
            "ui-scale-110",
            "ui-scale-125",
            "ui-scale-150",
            "transparent-bg-on",
            "transparent-bg-off",
            "updates-check",
            "updates-auto-on",
            "updates-auto-off",
            "updates-changelog-on",
            "updates-changelog-off",
            "about-whats-new",
        ] {
            assert!(ids.contains(&expected), "missing command id: {expected}");
        }

        // Background opacity slider stays out of the command palette.
        assert!(
            !cmds
                .iter()
                .any(|c| c.title.to_lowercase().contains("opacity"))
        );

        let blur_hits = filtered_command_indices(&cmds, "blur");
        assert!(blur_hits.iter().any(|&i| cmds[i].id == "transparent-bg-on"));
    }

    #[test]
    fn command_keys_should_be_precomputed_lowercase_and_rank_title_matches_first() {
        let cmds = build_commands(&["Maple Mono".to_owned()], &[], None);
        let maple = cmds
            .iter()
            .find(|c| c.id == "font-family-0-maple-mono")
            .unwrap();
        assert_eq!(maple.title_lower, "font family > maple mono");
        assert!(maple.search_key.contains("maple mono"));
        assert!(maple.search_key.contains("font-family-0-maple-mono"));
        assert_eq!(maple.search_key, maple.search_key.to_lowercase());

        let theme_hits = filtered_command_indices(&cmds, "theme");
        assert!(!theme_hits.is_empty());
        assert_eq!(cmds[theme_hits[0]].category, "Theme");
        assert!(cmds[theme_hits[0]].title_lower.starts_with("theme"));
        assert!(cmds[0].score("   ").is_none());
    }

    #[test]
    fn active_command_matching_should_reflect_config_engine_and_sound() {
        let mut cfg = crate::config::Config::with_defaults(std::path::PathBuf::from(
            "/tmp/unused-palette-test.ini",
        ));
        cfg.theme_id = "nord".to_owned();
        cfg.font_size = 0;
        cfg.font_family = "Maple Mono".to_owned();
        cfg.ui_font_family = "Inter".to_owned();
        cfg.transparent_bg = true;
        let mut engine = crate::engine::Engine::with_seed("english_200", 7);
        engine.set_punctuation(true, false);
        engine.reset(TestMode::Words, 50);

        let ctx = ActiveContext {
            active_theme_id: "nord",
            config: &cfg,
            engine: &engine,
            sound_pack: "akko_lavenders",
            sound_volume: 0.75,
        };
        let cmds = build_commands(&["Maple Mono".to_owned()], &["Inter".to_owned()], None);
        let is_active_id = |id: &str| cmds.iter().find(|c| c.id == id).unwrap().is_active_in(ctx);

        assert!(is_active_id("nord"));
        assert!(!is_active_id("monochrome"));
        assert!(is_active_id("words-50"));
        assert!(!is_active_id("words-25"));
        assert!(is_active_id("mod-punctuation-toggle"));
        assert!(is_active_id("font-1.25"));
        assert!(is_active_id("font-family-0-maple-mono"));
        assert!(is_active_id("ui-font-0-inter"));
        assert!(!is_active_id("ui-font-default"));
        assert!(is_active_id("transparent-bg-on"));
        assert!(is_active_id("sound-akko-lavenders"));
        assert!(is_active_id("sound-volume-75"));
    }

    #[test]
    fn custom_theme_command_shows_when_present_and_tracks_active_id() {
        let base = crate::theme::find_theme("monochrome");
        let custom = crate::theme::ColorOverrides::parse("accent = #ff6600").apply(base);
        let cmds = build_commands(&[], &[], Some(&custom));
        let cfg = crate::config::Config::with_defaults(std::path::PathBuf::from(
            "/tmp/unused-palette-custom-test.ini",
        ));
        let engine = crate::engine::Engine::with_seed("english_200", 7);
        let ctx = ActiveContext {
            active_theme_id: crate::theme::CUSTOM_THEME_ID,
            config: &cfg,
            engine: &engine,
            sound_pack: "off",
            sound_volume: 0.5,
        };
        let custom_cmd = cmds.iter().find(|c| c.id == "custom").unwrap();
        let mono_cmd = cmds.iter().find(|c| c.id == "monochrome").unwrap();
        assert_eq!(custom_cmd.title, "Theme > Custom");
        assert!(custom_cmd.is_active_in(ctx));
        assert!(!mono_cmd.is_active_in(ctx));
    }

    #[test]
    fn ghost_cursor_commands_should_be_searchable_and_track_active_state() {
        let mut cfg = crate::config::Config::with_defaults(std::path::PathBuf::from(
            "/tmp/unused-palette-ghost-test.ini",
        ));
        cfg.ghost_cursor = GhostCursorMode::Custom;
        cfg.ghost_cursor_style = CaretStyle::Underline;
        cfg.ghost_cursor_speed = 120;
        let engine = crate::engine::Engine::with_seed("english_200", 7);
        let ctx = ActiveContext {
            active_theme_id: "monochrome",
            config: &cfg,
            engine: &engine,
            sound_pack: "off",
            sound_volume: 0.5,
        };
        let cmds = build_commands(&[], &[], None);
        let custom_cmd = cmds.iter().find(|c| c.id == "ghost-cursor-custom").unwrap();
        let pb_cmd = cmds.iter().find(|c| c.id == "ghost-cursor-pb").unwrap();
        let style_cmd = cmds
            .iter()
            .find(|c| c.id == "ghost-style-underline")
            .unwrap();
        let speed_cmd = cmds.iter().find(|c| c.id == "ghost-speed-120").unwrap();
        assert!(custom_cmd.is_active_in(ctx));
        assert!(!pb_cmd.is_active_in(ctx));
        assert!(style_cmd.is_active_in(ctx));
        assert!(speed_cmd.is_active_in(ctx));
    }

    #[test]
    fn selection_should_reset_to_top_when_query_changes() {
        let mut selected = 3;
        let mut last_query = "theme".to_owned();
        assert_eq!(
            effective_palette_selected(selected, &last_query, "theme", 5),
            3
        );
        assert_eq!(
            effective_palette_selected(selected, &last_query, "theme n", 5),
            0
        );

        sync_palette_selection(&mut selected, &mut last_query, "theme n");
        assert_eq!(selected, 0);
        assert_eq!(last_query, "theme n");

        assert!(is_query_mutating_key(&Key::Text("a".to_owned())));
        assert!(is_query_mutating_key(&Key::Backspace));
        assert!(!is_query_mutating_key(&Key::Down));
        assert!(!is_query_mutating_key(&Key::Left));
    }

    #[test]
    fn dark_and_light_queries_should_match_all_matching_themes() {
        let cmds = build_commands(&[], &[], None);
        let dark_ids: Vec<&str> = filtered_command_indices(&cmds, "dark")
            .into_iter()
            .filter_map(|i| match cmds[i].action {
                CommandAction::SetTheme(id) => Some(id),
                _ => None,
            })
            .collect();
        let light_ids: Vec<&str> = filtered_command_indices(&cmds, "light")
            .into_iter()
            .filter_map(|i| match cmds[i].action {
                CommandAction::SetTheme(id) => Some(id),
                _ => None,
            })
            .collect();

        for t in themes() {
            if t.is_dark() {
                assert!(dark_ids.contains(&t.id), "dark missing {}", t.id);
                assert!(!light_ids.contains(&t.id), "light wrongly matched {}", t.id);
            } else {
                assert!(light_ids.contains(&t.id), "light missing {}", t.id);
                assert!(!dark_ids.contains(&t.id), "dark wrongly matched {}", t.id);
            }
        }
        assert_eq!(dark_ids.len(), 16);
        assert_eq!(light_ids.len(), 3);
    }

    #[test]
    fn text_align_commands_should_be_hidden_in_zen_mode() {
        let cmds = build_commands(&[], &[], None);
        let cfg = crate::config::Config::with_defaults(std::path::PathBuf::from("/tmp/p.ini"));
        let mut engine = crate::engine::Engine::with_seed("english_200", 1);

        let has_align = |c: &crate::config::Config, e: &crate::engine::Engine| {
            let ctx = ActiveContext {
                active_theme_id: "monochrome",
                config: c,
                engine: e,
                sound_pack: "off",
                sound_volume: 0.5,
            };
            filtered_command_indices_for(&cmds, "align", ctx)
                .into_iter()
                .any(|i| matches!(cmds[i].action, CommandAction::SetTextAlign(_)))
        };

        engine.reset(TestMode::Words, 25);
        assert!(has_align(&cfg, &engine));

        engine.reset(TestMode::Zen, 0);
        assert!(!has_align(&cfg, &engine));
    }

    #[test]
    fn repeat_test_command_should_be_hidden_in_zen_mode() {
        let cmds = build_commands(&[], &[], None);
        let cfg = crate::config::Config::with_defaults(std::path::PathBuf::from("/tmp/p.ini"));
        let mut engine = crate::engine::Engine::with_seed("english_200", 1);

        let has_repeat = |e: &crate::engine::Engine| {
            let ctx = ActiveContext {
                active_theme_id: "monochrome",
                config: &cfg,
                engine: e,
                sound_pack: "off",
                sound_volume: 0.5,
            };
            filtered_command_indices_for(&cmds, "repeat", ctx)
                .into_iter()
                .any(|i| matches!(cmds[i].action, CommandAction::RepeatTest))
        };

        engine.reset(TestMode::Words, 25);
        assert!(has_repeat(&engine));

        engine.reset(TestMode::Zen, 0);
        assert!(!has_repeat(&engine));
    }
}
