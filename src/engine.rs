use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SUPPORTED_LANGUAGES: [&str; 4] =
    ["english_200", "english_1k", "english_5k", "english_10k"];

pub const WORD_LIMITS: [usize; 4] = [10, 25, 50, 100];
pub const TIME_LIMITS: [usize; 4] = [15, 30, 60, 120];

const DICT_200: &str = include_str!("../assets/words/english_200.txt");
const DICT_1K: &str = include_str!("../assets/words/english_1k.txt");
const DICT_5K: &str = include_str!("../assets/words/english_5k.txt");
const DICT_10K: &str = include_str!("../assets/words/english_10k.txt");

const FALLBACK_DICT: [&str; 8] = [
    "the", "quick", "brown", "fox", "jumps", "over", "lazy", "dog",
];

static CACHE_200: OnceLock<Vec<&'static str>> = OnceLock::new();
static CACHE_1K: OnceLock<Vec<&'static str>> = OnceLock::new();
static CACHE_5K: OnceLock<Vec<&'static str>> = OnceLock::new();
static CACHE_10K: OnceLock<Vec<&'static str>> = OnceLock::new();

fn parse_dict(raw: &'static str) -> Vec<&'static str> {
    raw.lines()
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .collect()
}

fn load_dictionary(lang: &str) -> &'static [&'static str] {
    let words = match lang {
        "english_1k" => CACHE_1K.get_or_init(|| parse_dict(DICT_1K)),
        "english_5k" => CACHE_5K.get_or_init(|| parse_dict(DICT_5K)),
        "english_10k" => CACHE_10K.get_or_init(|| parse_dict(DICT_10K)),
        _ => CACHE_200.get_or_init(|| parse_dict(DICT_200)),
    };
    if words.is_empty() {
        &FALLBACK_DICT
    } else {
        words.as_slice()
    }
}

pub fn format_language_label(lang: &str) -> Cow<'static, str> {
    match lang {
        "english_200" => Cow::Borrowed("english 200"),
        "english_1k" => Cow::Borrowed("english 1k"),
        "english_5k" => Cow::Borrowed("english 5k"),
        "english_10k" => Cow::Borrowed("english 10k"),
        _ => Cow::Owned(lang.replace('_', " ")),
    }
}

pub fn next_language(current: &str) -> &'static str {
    let idx = SUPPORTED_LANGUAGES
        .iter()
        .position(|&l| l == current)
        .unwrap_or(0);
    SUPPORTED_LANGUAGES[(idx + 1) % SUPPORTED_LANGUAGES.len()]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestMode {
    Words,
    Time,
    Zen,
}

impl TestMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Words => "words",
            Self::Time => "time",
            Self::Zen => "zen",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Words => "Words",
            Self::Time => "Time",
            Self::Zen => "Zen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    Running,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Normal,
    Expert,
    Master,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Expert => "expert",
            Self::Master => "master",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Expert => "Expert",
            Self::Master => "Master",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "expert" => Self::Expert,
            "master" => Self::Master,
            _ => Self::Normal,
        }
    }

    pub fn next_active(self) -> Self {
        match self {
            Self::Expert => Self::Master,
            Self::Master | Self::Normal => Self::Expert,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfidenceMode {
    Off,
    On,
    Max,
}

impl ConfidenceMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::On, Self::Max];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Max => "max",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::Max => "Max",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "on" => Self::On,
            "max" => Self::Max,
            _ => Self::Off,
        }
    }

    pub fn next_active(self) -> Self {
        match self {
            Self::On => Self::Max,
            Self::Max | Self::Off => Self::On,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailReason {
    MinAccuracy,
    MinSpeed,
    Expert,
    Master,
}

#[derive(Clone, Debug)]
pub struct WordItem {
    pub text: Cow<'static, str>,
    pub typed: String,
    pub completed: bool,
    pub had_error: bool,
    text_chars: usize,
    typed_chars: usize,
    /// True when this word was committed wrong and its penalty is still applied to the ghost.
    ghost_penalized: bool,
}

impl WordItem {
    pub fn new(text: Cow<'static, str>) -> Self {
        let text_chars = if text.is_ascii() {
            text.len()
        } else {
            text.chars().count()
        };
        Self {
            text,
            typed: String::new(),
            completed: false,
            had_error: false,
            text_chars,
            typed_chars: 0,
            ghost_penalized: false,
        }
    }

    pub fn is_perfect(&self) -> bool {
        self.typed == self.text.as_ref()
    }

    pub fn text_char_count(&self) -> usize {
        self.text_chars
    }

    pub fn typed_char_count(&self) -> usize {
        self.typed_chars
    }

    pub fn display_char_count(&self) -> usize {
        self.text_chars.max(self.typed_chars)
    }

    pub fn append_char(&mut self, c: char) {
        self.typed.push(c);
        self.typed_chars += 1;
    }

    pub fn backspace(&mut self) {
        if self.typed.pop().is_some() {
            self.typed_chars = self.typed_chars.saturating_sub(1);
        }
    }

    pub fn clear_typed(&mut self) {
        self.typed.clear();
        self.typed_chars = 0;
    }

    fn sync_text_to_typed(&mut self) {
        self.text = Cow::Owned(self.typed.clone());
        self.text_chars = self.typed_chars;
    }

    pub fn has_overflow(&self) -> bool {
        self.typed_chars > self.text_chars
    }

    pub fn overflow_str(&self) -> &str {
        if self.typed_chars <= self.text_chars {
            return "";
        }
        if self.typed.is_ascii() {
            return &self.typed[self.text_chars..];
        }
        let byte_offset = self
            .typed
            .char_indices()
            .nth(self.text_chars)
            .map_or(self.typed.len(), |(idx, _)| idx);
        &self.typed[byte_offset..]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterBreakdown {
    pub correct: usize,
    pub incorrect: usize,
    pub extra: usize,
    pub missed: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct TimelineSample {
    pub second: usize,
    pub wpm: f64,
    pub raw_wpm: f64,
    pub errors: usize,
}

/// Fast, dependency-free SplitMix64 PRNG for word and number generation.
#[derive(Clone, Debug)]
struct Rng {
    state: u64,
}

impl Rng {
    fn from_entropy() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0u64, |d| d.as_nanos() as u64);
        let hash = RandomState::new().build_hasher().finish();
        Self {
            state: nanos ^ hash.rotate_left(17) ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, low: usize, high: usize) -> usize {
        if high <= low {
            return low;
        }
        let span = (high - low) as u64;
        low + (self.next_u64() % span) as usize
    }
}

pub struct Engine {
    pub mode: TestMode,
    pub mode_limit: usize,
    pub difficulty: Difficulty,
    pub confidence_mode: ConfidenceMode,
    pub min_accuracy: u32,
    pub min_speed: u32,
    pub state: EngineState,
    pub fail_reason: Option<FailReason>,
    pub is_practice: bool,

    pub words: Vec<WordItem>,
    pub current_word_index: usize,

    start_time: Option<Instant>,
    end_time: Option<Instant>,
    paused_at: Option<Instant>,
    last_keystroke: Option<Instant>,

    pub total_keystrokes: usize,
    pub correct_keystrokes: usize,
    pub error_keystrokes: usize,
    pub acc_correct_keystrokes: usize,
    pub acc_incorrect_keystrokes: usize,

    pub language: &'static str,
    pub punctuation_enabled: bool,
    pub numbers_enabled: bool,

    /// Monotonically incremented whenever words or typed content change (cache invalidation key).
    pub text_version: u64,
    /// Monotonically incremented whenever line wrapping must be recomputed.
    pub layout_version: u64,

    /// Extra target characters the ghost cursor skips ahead by for wrong committed words.
    ghost_correction: usize,

    dictionary: &'static [&'static str],
    rng: Rng,
    keystroke_intervals: Vec<f64>,
    timeline: Vec<TimelineSample>,
    raw_per_second: Vec<f64>,
    chars_in_current_second: usize,
    last_sampled_second: usize,
    errors_in_current_second: usize,

    next_word_capitalize: bool,
    sentence_word_count: usize,
    open_quote: bool,
    words_since_last_number: usize,
}

impl Engine {
    pub fn new(initial_language: &str) -> Self {
        let language = SUPPORTED_LANGUAGES
            .iter()
            .copied()
            .find(|&l| l == initial_language)
            .unwrap_or("english_200");
        let dictionary = load_dictionary(language);
        Self {
            mode: TestMode::Words,
            mode_limit: 25,
            difficulty: Difficulty::Normal,
            confidence_mode: ConfidenceMode::Off,
            min_accuracy: 0,
            min_speed: 0,
            state: EngineState::Idle,
            fail_reason: None,
            is_practice: false,
            words: Vec::new(),
            current_word_index: 0,
            start_time: None,
            end_time: None,
            paused_at: None,
            last_keystroke: None,
            total_keystrokes: 0,
            correct_keystrokes: 0,
            error_keystrokes: 0,
            acc_correct_keystrokes: 0,
            acc_incorrect_keystrokes: 0,
            language,
            punctuation_enabled: false,
            numbers_enabled: false,
            text_version: 0,
            layout_version: 0,
            ghost_correction: 0,
            dictionary,
            rng: Rng::from_entropy(),
            keystroke_intervals: Vec::with_capacity(256),
            timeline: Vec::with_capacity(64),
            raw_per_second: Vec::with_capacity(64),
            chars_in_current_second: 0,
            last_sampled_second: 0,
            errors_in_current_second: 0,
            next_word_capitalize: true,
            sentence_word_count: 0,
            open_quote: false,
            words_since_last_number: 0,
        }
    }

    #[cfg(test)]
    pub fn with_seed(initial_language: &str, seed: u64) -> Self {
        let mut engine = Self::new(initial_language);
        engine.rng = Rng { state: seed };
        engine
    }

    pub fn set_punctuation(&mut self, enabled: bool, should_reset: bool) {
        if self.punctuation_enabled == enabled {
            return;
        }
        self.punctuation_enabled = enabled;
        if should_reset {
            self.reset(self.mode, self.mode_limit);
        }
    }

    pub fn set_numbers(&mut self, enabled: bool, should_reset: bool) {
        if self.numbers_enabled == enabled {
            return;
        }
        self.numbers_enabled = enabled;
        if should_reset {
            self.reset(self.mode, self.mode_limit);
        }
    }

    pub fn change_language(&mut self, lang: &str, should_reset: bool) {
        let Some(&canonical) = SUPPORTED_LANGUAGES.iter().find(|&&l| l == lang) else {
            return;
        };
        if self.language == canonical && !self.dictionary.is_empty() {
            return;
        }
        self.language = canonical;
        self.dictionary = load_dictionary(canonical);
        if should_reset {
            self.reset(self.mode, self.mode_limit);
        }
    }

    fn reset_session_state(&mut self) {
        self.state = EngineState::Idle;
        self.fail_reason = None;
        self.current_word_index = 0;
        self.start_time = None;
        self.end_time = None;
        self.paused_at = None;
        self.last_keystroke = None;
        self.total_keystrokes = 0;
        self.correct_keystrokes = 0;
        self.error_keystrokes = 0;
        self.acc_correct_keystrokes = 0;
        self.acc_incorrect_keystrokes = 0;
        self.keystroke_intervals.clear();
        self.timeline.clear();
        self.raw_per_second.clear();
        self.chars_in_current_second = 0;
        self.last_sampled_second = 0;
        self.errors_in_current_second = 0;
        self.ghost_correction = 0;
    }

    fn generate_number_token(&mut self) -> String {
        if self.punctuation_enabled {
            match self.rng.range(0, 10) {
                0 => return format!("${}", self.rng.range(1, 100)),
                1 => return format!("{}%", self.rng.range(1, 100)),
                2 => {
                    let thousands = self.rng.range(1, 99);
                    let hundreds = self.rng.range(0, 1000);
                    return format!("{thousands},{hundreds:03}");
                }
                3 => {
                    let whole = self.rng.range(1, 50);
                    let dec = self.rng.range(1, 99);
                    return format!("{whole}.{dec:02}");
                }
                _ => {}
            }
        }

        let r = self.rng.range(0, 10);
        if r < 4 {
            self.rng.range(1, 100).to_string()
        } else if r < 7 {
            self.rng.range(100, 1000).to_string()
        } else if r < 9 {
            self.rng.range(1950, 2030).to_string()
        } else {
            const ROUNDS: [usize; 7] = [10, 20, 50, 100, 200, 500, 1000];
            ROUNDS[self.rng.range(0, ROUNDS.len())].to_string()
        }
    }

    fn random_sentence_terminator(&mut self) -> char {
        let p = self.rng.range(0, 10);
        if p < 7 {
            '.'
        } else if p < 9 {
            '?'
        } else {
            '!'
        }
    }

    fn format_word_punctuated(&mut self, base_word: &str, is_last_word: bool) -> String {
        let mut w = String::with_capacity(base_word.len() + 3);
        self.sentence_word_count += 1;

        let mut capitalized = false;
        let mut chars = base_word.chars();
        if self.next_word_capitalize
            && let Some(first) = chars.next()
            && first.is_alphabetic()
        {
            capitalized = true;
            for up in first.to_uppercase() {
                w.push(up);
            }
            w.push_str(chars.as_str());
            self.next_word_capitalize = false;
        }
        if !capitalized {
            w.push_str(base_word);
        }

        if !self.open_quote
            && self.sentence_word_count >= 2
            && !is_last_word
            && self.rng.range(0, 25) == 0
        {
            self.open_quote = true;
            w.insert(0, '"');
        }

        if is_last_word {
            if self.open_quote {
                w.push('"');
                self.open_quote = false;
            }
            if !w.ends_with(['.', '?', '!']) {
                w.push('.');
            }
            self.next_word_capitalize = true;
            self.sentence_word_count = 0;
        } else if self.open_quote && self.sentence_word_count >= 3 && self.rng.range(0, 3) == 0 {
            w.push('"');
            w.push(self.random_sentence_terminator());
            self.open_quote = false;
            self.next_word_capitalize = true;
            self.sentence_word_count = 0;
        } else if self.sentence_word_count >= 4 {
            let r = self.rng.range(0, 100);
            if r < 22 {
                if !w.ends_with(['.', '?', '!']) {
                    w.push(self.random_sentence_terminator());
                    self.next_word_capitalize = true;
                    self.sentence_word_count = 0;
                }
            } else if r < 40 && !w.ends_with([',', ';', '-', '.', '?', '!', '%']) {
                let mid = self.rng.range(0, 10);
                if mid < 7 {
                    w.push(',');
                } else if mid < 9 {
                    w.push(';');
                } else {
                    w.push('-');
                }
            }
        }

        w
    }

    fn append_generated_words(
        &mut self,
        count: usize,
        allow_number_on_first: bool,
        terminate_last: bool,
    ) {
        if self.dictionary.is_empty() {
            return;
        }
        let mut last_word: Cow<'static, str> = self
            .words
            .last()
            .map(|w| w.text.clone())
            .unwrap_or(Cow::Borrowed(""));

        self.words.reserve(count);
        for i in 0..count {
            let mut is_number = false;
            if self.numbers_enabled {
                self.words_since_last_number += 1;
                if (allow_number_on_first || i > 0)
                    && self.words_since_last_number >= 5
                    && (self.rng.range(0, 4) == 0 || self.words_since_last_number >= 9)
                {
                    is_number = true;
                    self.words_since_last_number = 0;
                }
            }

            let final_word: Cow<'static, str> = if is_number {
                let tok = self.generate_number_token();
                let is_last = terminate_last && i == count - 1;
                let formatted = if self.punctuation_enabled {
                    Cow::Owned(self.format_word_punctuated(&tok, is_last))
                } else {
                    Cow::Owned(tok.clone())
                };
                last_word = Cow::Owned(tok);
                formatted
            } else {
                let pick: &'static str = loop {
                    let idx = self.rng.range(0, self.dictionary.len());
                    let cand = self.dictionary[idx];
                    if !self.punctuation_enabled && cand == "I" {
                        continue;
                    }
                    if cand != last_word.as_ref() || self.dictionary.len() == 1 {
                        break cand;
                    }
                };
                last_word = Cow::Borrowed(pick);
                let is_last = terminate_last && i == count - 1;
                if self.punctuation_enabled {
                    Cow::Owned(self.format_word_punctuated(pick, is_last))
                } else if pick.bytes().all(|b| !b.is_ascii_uppercase()) {
                    Cow::Borrowed(pick)
                } else {
                    Cow::Owned(pick.to_lowercase())
                }
            };

            self.words.push(WordItem::new(final_word));
        }
        self.layout_version += 1;
        self.text_version += 1;
    }

    pub fn reset(&mut self, mode: TestMode, limit: usize) {
        self.mode = mode;
        self.mode_limit = limit;
        self.is_practice = false;
        self.reset_session_state();

        self.next_word_capitalize = true;
        self.sentence_word_count = 0;
        self.open_quote = false;
        self.words_since_last_number = 0;

        self.words.clear();
        if mode == TestMode::Zen {
            self.mode_limit = 0;
            self.words.push(WordItem::new(Cow::Borrowed("")));
            self.layout_version += 1;
            self.text_version += 1;
            return;
        }
        let count = if mode == TestMode::Words { limit } else { 80 };
        self.append_generated_words(count, false, true);
    }

    pub fn repeat(&mut self) {
        if self.mode == TestMode::Zen {
            self.reset(TestMode::Zen, 0);
            return;
        }
        self.reset_session_state();
        for w in &mut self.words {
            w.clear_typed();
            w.completed = false;
            w.had_error = false;
            w.ghost_penalized = false;
        }
        self.layout_version += 1;
        self.text_version += 1;
    }

    pub fn start_practice_words(&mut self, practice_words: Vec<String>) {
        if practice_words.is_empty() {
            return;
        }
        self.mode = TestMode::Words;
        self.mode_limit = practice_words.len();
        self.is_practice = true;
        self.reset_session_state();
        self.words = practice_words
            .into_iter()
            .map(|w| WordItem::new(Cow::Owned(w)))
            .collect();
        self.layout_version += 1;
        self.text_version += 1;
    }

    pub fn current_word(&self) -> Option<&WordItem> {
        self.words.get(self.current_word_index)
    }

    pub fn is_time_expired(&self, now: Instant) -> bool {
        if self.mode != TestMode::Time || self.state != EngineState::Running {
            return false;
        }
        if let Some(start) = self.start_time {
            return now.saturating_duration_since(start)
                >= Duration::from_secs(self.mode_limit as u64);
        }
        false
    }

    fn check_min_accuracy_failed(&mut self, now: Instant) -> bool {
        if self.mode == TestMode::Zen {
            return false;
        }
        let total = self.acc_correct_keystrokes + self.acc_incorrect_keystrokes;
        if self.min_accuracy > 0 && total > 0 && self.accuracy() < self.min_accuracy as f64 {
            self.fail_with_reason_at(FailReason::MinAccuracy, now);
            return true;
        }
        false
    }

    fn check_min_speed_failed(&mut self, now: Instant) -> bool {
        if self.mode == TestMode::Zen {
            return false;
        }
        if self.min_speed > 0
            && self.state == EngineState::Running
            && self.elapsed_seconds_at(now) >= 2.0
            && self.net_wpm_at(now) < self.min_speed as f64
        {
            self.fail_with_reason_at(FailReason::MinSpeed, now);
            return true;
        }
        false
    }

    /// Returns true if the engine state changed as a result of this key.
    pub fn handle_key(&mut self, c: char) -> bool {
        self.handle_key_at(c, Instant::now())
    }

    pub fn handle_key_at(&mut self, c: char, now: Instant) -> bool {
        if matches!(self.state, EngineState::Completed | EngineState::Failed) {
            return false;
        }

        if self.check_min_speed_failed(now) {
            return true;
        }
        if self.is_time_expired(now) {
            self.finish_test_at(now);
            return true;
        }

        let mut state_changed = false;
        if self.state == EngineState::Idle {
            if c == ' ' {
                return false;
            }
            self.state = EngineState::Running;
            self.start_time = Some(now);
            state_changed = true;
        }

        if self.mode == TestMode::Zen {
            return self.handle_zen_key_at(c, now, state_changed);
        }

        let Some(cur) = self.words.get(self.current_word_index) else {
            return state_changed;
        };

        if c == ' ' {
            if !cur.typed.is_empty() {
                let perfect = cur.is_perfect();
                self.chars_in_current_second += 1;
                self.total_keystrokes += 1;
                if perfect {
                    self.correct_keystrokes += 1;
                    self.acc_correct_keystrokes += 1;
                } else {
                    self.acc_incorrect_keystrokes += 1;
                }
                if !perfect {
                    match self.difficulty {
                        Difficulty::Expert => {
                            self.fail_with_reason_at(FailReason::Expert, now);
                            return true;
                        }
                        Difficulty::Master => {
                            self.fail_with_reason_at(FailReason::Master, now);
                            return true;
                        }
                        Difficulty::Normal => {}
                    }
                }
                if self.check_min_accuracy_failed(now) || self.check_min_speed_failed(now) {
                    return true;
                }
                if self.commit_word_and_advance(now) {
                    state_changed = true;
                }
            }
            return state_changed;
        }

        self.chars_in_current_second += 1;
        let char_pos = cur.typed_chars;
        let target_char = if cur.text.is_ascii() {
            cur.text.as_bytes().get(char_pos).map(|&b| b as char)
        } else {
            cur.text.chars().nth(char_pos)
        };
        self.total_keystrokes += 1;

        if target_char == Some(c) {
            self.correct_keystrokes += 1;
            self.acc_correct_keystrokes += 1;
        } else {
            self.error_keystrokes += 1;
            self.errors_in_current_second += 1;
            self.acc_incorrect_keystrokes += 1;
            self.words[self.current_word_index].had_error = true;
            if self.difficulty == Difficulty::Master {
                let cur_idx = self.current_word_index;
                let prev_display_w = self.words[cur_idx].display_char_count();
                self.words[cur_idx].append_char(c);
                if self.words[cur_idx].display_char_count() != prev_display_w {
                    self.layout_version += 1;
                }
                self.last_keystroke = Some(now);
                self.fail_with_reason_at(FailReason::Master, now);
                return true;
            }
        }

        let cur_idx = self.current_word_index;
        let prev_display_w = self.words[cur_idx].display_char_count();
        self.words[cur_idx].append_char(c);
        if self.words[cur_idx].display_char_count() != prev_display_w {
            self.layout_version += 1;
        }
        if let Some(prev) = self.last_keystroke {
            self.keystroke_intervals
                .push(now.saturating_duration_since(prev).as_secs_f64());
        }
        self.last_keystroke = Some(now);
        self.text_version += 1;

        if self.check_min_accuracy_failed(now) || self.check_min_speed_failed(now) {
            return true;
        }

        if self.mode == TestMode::Words
            && self.current_word_index + 1 == self.mode_limit
            && self.words[self.current_word_index].is_perfect()
            && self.commit_word_and_advance(now)
        {
            state_changed = true;
        }

        state_changed
    }

    fn handle_zen_key_at(&mut self, c: char, now: Instant, state_changed: bool) -> bool {
        if self.current_word_index >= self.words.len() {
            self.words.push(WordItem::new(Cow::Borrowed("")));
        }
        let cur_idx = self.current_word_index;
        if c == ' ' {
            if !self.words[cur_idx].typed.is_empty() {
                self.chars_in_current_second += 1;
                self.total_keystrokes += 1;
                self.correct_keystrokes += 1;
                self.acc_correct_keystrokes += 1;
                self.words[cur_idx].sync_text_to_typed();
                self.words[cur_idx].completed = true;
                self.current_word_index += 1;
                self.words.push(WordItem::new(Cow::Borrowed("")));
                self.last_keystroke = Some(now);
                self.layout_version += 1;
                self.text_version += 1;
            }
            return state_changed;
        }

        self.chars_in_current_second += 1;
        self.total_keystrokes += 1;
        self.correct_keystrokes += 1;
        self.acc_correct_keystrokes += 1;
        self.words[cur_idx].append_char(c);
        self.words[cur_idx].sync_text_to_typed();
        if let Some(prev) = self.last_keystroke {
            self.keystroke_intervals
                .push(now.saturating_duration_since(prev).as_secs_f64());
        }
        self.last_keystroke = Some(now);
        self.layout_version += 1;
        self.text_version += 1;
        state_changed
    }

    /// Completes an active Zen session if at least one character has been typed.
    pub fn finish_zen(&mut self) -> bool {
        self.finish_zen_at(Instant::now())
    }

    pub fn finish_zen_at(&mut self, now: Instant) -> bool {
        const ZEN_AFK_TRIM_SECS: u64 = 7;

        if self.mode != TestMode::Zen || self.state != EngineState::Running {
            return false;
        }
        let has_content = self.words.iter().any(|w| !w.typed.is_empty());
        if !has_content {
            return false;
        }
        let idx = self.current_word_index;
        if let Some(cur) = self.words.get_mut(idx)
            && !cur.typed.is_empty()
        {
            cur.sync_text_to_typed();
            cur.completed = true;
            self.current_word_index += 1;
        }
        // Match Monkeytype: trim trailing pause before Shift+Enter when under 7s,
        // and cap timeline boundaries to that adjusted end (tail bucket only >= 0.5s).
        let adjusted_end = match self.last_keystroke {
            Some(last)
                if now.saturating_duration_since(last) < Duration::from_secs(ZEN_AFK_TRIM_SECS) =>
            {
                last
            }
            _ => now,
        };
        self.end_time = Some(adjusted_end);
        self.state = EngineState::Completed;

        let elapsed = self.elapsed_seconds_at(adjusted_end);
        let full_secs = elapsed.floor() as usize;
        let tail = elapsed - full_secs as f64;
        if tail >= 0.5 {
            let tail_len = full_secs + 1;
            if self.last_sampled_second > full_secs {
                self.timeline.truncate(tail_len);
                self.raw_per_second.truncate(tail_len);
                if let Some(raw_slot) = self.raw_per_second.get_mut(full_secs) {
                    let est_chars = (*raw_slot / 12.0).round();
                    *raw_slot = Self::calculate_wpm(est_chars, tail).round();
                }
                let wpm = self.net_wpm_at(adjusted_end);
                let raw_wpm = self.raw_wpm_at(adjusted_end);
                if let Some(sample) = self.timeline.get_mut(full_secs) {
                    sample.wpm = wpm;
                    sample.raw_wpm = raw_wpm;
                }
                self.last_sampled_second = tail_len;
                self.chars_in_current_second = 0;
                self.errors_in_current_second = 0;
            } else {
                let interval = (elapsed - self.last_sampled_second as f64).max(0.1);
                self.record_timeline_sample(tail_len, interval, adjusted_end);
                self.last_sampled_second = tail_len;
            }
        } else if self.last_sampled_second >= full_secs {
            self.timeline.truncate(full_secs);
            self.raw_per_second.truncate(full_secs);
            self.last_sampled_second = full_secs;
            self.chars_in_current_second = 0;
            self.errors_in_current_second = 0;
        } else {
            let interval = (elapsed - self.last_sampled_second as f64).max(0.1);
            self.record_timeline_sample(full_secs, interval, adjusted_end);
            self.last_sampled_second = full_secs;
        }
        self.text_version += 1;
        true
    }

    fn count_correct_keystrokes(item: &WordItem) -> usize {
        if item.typed.is_ascii() && item.text.is_ascii() {
            item.typed
                .as_bytes()
                .iter()
                .zip(item.text.as_bytes())
                .filter(|(tc, target_c)| tc == target_c)
                .count()
        } else {
            item.typed
                .chars()
                .zip(item.text.chars())
                .filter(|(tc, target_c)| tc == target_c)
                .count()
        }
    }

    /// Returns true if the engine state changed as a result of this backspace.
    pub fn handle_backspace(&mut self, ctrl: bool) -> bool {
        self.handle_backspace_at(ctrl, Instant::now())
    }

    pub fn handle_backspace_at(&mut self, ctrl: bool, now: Instant) -> bool {
        if self.state != EngineState::Running {
            return false;
        }

        if self.check_min_speed_failed(now) {
            return true;
        }
        if self.is_time_expired(now) {
            self.finish_test_at(now);
            return true;
        }
        if self.mode == TestMode::Zen {
            return self.handle_zen_backspace(ctrl, now);
        }
        if self.confidence_mode == ConfidenceMode::Max {
            return false;
        }

        let idx = self.current_word_index;
        if idx >= self.words.len() {
            return false;
        }

        if !self.words[idx].typed.is_empty() {
            let prev_display_w = self.words[idx].display_char_count();
            if ctrl {
                let deduct = Self::count_correct_keystrokes(&self.words[idx]);
                self.correct_keystrokes = self.correct_keystrokes.saturating_sub(deduct);
                self.words[idx].clear_typed();
            } else {
                let char_idx = self.words[idx].typed_chars.saturating_sub(1);
                let item = &self.words[idx];
                let matched = if item.typed.is_ascii() && item.text.is_ascii() {
                    item.typed
                        .as_bytes()
                        .get(char_idx)
                        .zip(item.text.as_bytes().get(char_idx))
                        .is_some_and(|(a, b)| a == b)
                } else {
                    item.typed
                        .chars()
                        .nth(char_idx)
                        .zip(item.text.chars().nth(char_idx))
                        .is_some_and(|(a, b)| a == b)
                };
                if matched && self.correct_keystrokes > 0 {
                    self.correct_keystrokes -= 1;
                }
                self.words[idx].backspace();
            }
            if self.words[idx].display_char_count() != prev_display_w {
                self.layout_version += 1;
            }
            self.text_version += 1;
            return false;
        }

        if self.confidence_mode == ConfidenceMode::Off
            && idx > 0
            && !self.words[idx - 1].is_perfect()
        {
            self.current_word_index -= 1;
            let prev_idx = self.current_word_index;
            self.words[prev_idx].completed = false;
            if ctrl {
                let prev_display_w = self.words[prev_idx].display_char_count();
                let deduct = Self::count_correct_keystrokes(&self.words[prev_idx]);
                self.correct_keystrokes = self.correct_keystrokes.saturating_sub(deduct);
                self.words[prev_idx].clear_typed();
                if self.words[prev_idx].display_char_count() != prev_display_w {
                    self.layout_version += 1;
                }
            }
            self.text_version += 1;
        }
        false
    }

    fn handle_zen_backspace(&mut self, ctrl: bool, now: Instant) -> bool {
        let idx = self.current_word_index;
        if idx >= self.words.len() {
            return false;
        }
        self.last_keystroke = Some(now);
        if !self.words[idx].typed.is_empty() {
            if ctrl {
                let deduct = Self::count_correct_keystrokes(&self.words[idx]);
                self.correct_keystrokes = self.correct_keystrokes.saturating_sub(deduct);
                self.words[idx].clear_typed();
            } else {
                if self.correct_keystrokes > 0 {
                    self.correct_keystrokes -= 1;
                }
                self.words[idx].backspace();
            }
            self.words[idx].sync_text_to_typed();
            self.layout_version += 1;
            self.text_version += 1;
            return false;
        }
        if idx > 0 {
            if idx + 1 == self.words.len() {
                self.words.pop();
            }
            self.current_word_index -= 1;
            let prev_idx = self.current_word_index;
            self.words[prev_idx].completed = false;
            if ctrl {
                let deduct = Self::count_correct_keystrokes(&self.words[prev_idx]);
                self.correct_keystrokes = self.correct_keystrokes.saturating_sub(deduct);
                self.words[prev_idx].clear_typed();
                self.words[prev_idx].sync_text_to_typed();
            }
            self.layout_version += 1;
            self.text_version += 1;
        }
        false
    }

    /// Number of target characters a wrong committed word costs in net WPM:
    /// its letters plus its separator space, matching `correct_word_chars`.
    fn word_target_span(&self, word_index: usize) -> usize {
        let Some(word) = self.words.get(word_index) else {
            return 0;
        };
        let is_last = word_index == self.words.len().saturating_sub(1)
            || (self.mode == TestMode::Words && word_index + 1 == self.mode_limit);
        let space = usize::from(!(is_last && self.mode == TestMode::Words));
        word.text_char_count() + space
    }

    /// Extra target characters the ghost cursor should be ahead after wrong committed words.
    pub fn ghost_correction_chars(&self) -> usize {
        self.ghost_correction
    }

    fn commit_word_and_advance(&mut self, now: Instant) -> bool {
        let idx = self.current_word_index;
        let span = self.word_target_span(idx);
        let perfect = self.words.get(idx).is_some_and(WordItem::is_perfect);
        if perfect {
            if self.words.get(idx).is_some_and(|w| w.ghost_penalized) {
                if let Some(word) = self.words.get_mut(idx) {
                    word.ghost_penalized = false;
                }
                self.ghost_correction = self.ghost_correction.saturating_sub(span);
            }
        } else if self.words.get(idx).is_some_and(|w| !w.ghost_penalized) {
            if let Some(word) = self.words.get_mut(idx) {
                word.ghost_penalized = true;
            }
            self.ghost_correction = self.ghost_correction.saturating_add(span);
        }
        if let Some(cur) = self.words.get_mut(idx) {
            cur.completed = true;
        }
        self.current_word_index += 1;
        self.text_version += 1;

        if self.mode == TestMode::Words && self.current_word_index >= self.mode_limit {
            self.finish_test_at(now);
            return true;
        }
        if self.mode == TestMode::Time && self.current_word_index + 10 >= self.words.len() {
            self.append_generated_words(40, true, false);
        }
        false
    }

    fn record_timeline_sample(&mut self, second: usize, interval: f64, now: Instant) {
        let burst_raw = Self::calculate_wpm(self.chars_in_current_second as f64, interval).round();
        self.raw_per_second.push(burst_raw);
        let wpm = self.net_wpm_at(now);
        let raw_wpm = self.raw_wpm_at(now);
        self.timeline.push(TimelineSample {
            second,
            wpm,
            raw_wpm,
            errors: self.errors_in_current_second,
        });
        self.chars_in_current_second = 0;
        self.errors_in_current_second = 0;
    }

    /// Samples elapsed second buckets and completes timed tests. Returns true if state changed.
    pub fn tick(&mut self) -> bool {
        self.tick_at(Instant::now())
    }

    pub fn tick_at(&mut self, now: Instant) -> bool {
        if self.state != EngineState::Running {
            return false;
        }
        let elapsed = self.elapsed_seconds_at(now);
        let current_sec = elapsed.floor() as usize;
        while self.last_sampled_second < current_sec {
            self.last_sampled_second += 1;
            self.record_timeline_sample(self.last_sampled_second, 1.0, now);
        }
        if self.check_min_speed_failed(now) {
            return true;
        }
        if self.is_time_expired(now) {
            self.finish_test_at(now);
            return true;
        }
        false
    }

    pub fn fail_with_reason_at(&mut self, reason: FailReason, now: Instant) {
        if self.state != EngineState::Running {
            return;
        }
        self.state = EngineState::Failed;
        self.fail_reason = Some(reason);
        self.end_time = Some(now);
        self.text_version += 1;
    }

    pub fn finish_test_at(&mut self, now: Instant) {
        if matches!(self.state, EngineState::Completed | EngineState::Failed) {
            return;
        }
        self.end_time = if self.mode == TestMode::Time {
            self.start_time
                .map(|s| s + Duration::from_secs(self.mode_limit as u64))
                .or(Some(now))
        } else {
            Some(now)
        };
        self.state = EngineState::Completed;

        let elapsed = self.elapsed_seconds_at(now);
        let final_sec = if self.mode == TestMode::Time {
            self.mode_limit
        } else {
            (elapsed.ceil() as usize).max(1)
        };
        let has_unrecorded = self.chars_in_current_second > 0
            || self.errors_in_current_second > 0
            || (elapsed - self.last_sampled_second as f64) >= 0.05;
        let needs_final = self
            .timeline
            .last()
            .is_none_or(|last| last.second < final_sec && has_unrecorded);
        if needs_final {
            let mut interval = elapsed - self.last_sampled_second as f64;
            if interval < 0.1 {
                interval = 1.0;
            }
            self.record_timeline_sample(final_sec, interval, now);
        }
        self.text_version += 1;
    }

    pub fn pause(&mut self) {
        if self.state == EngineState::Running && self.paused_at.is_none() {
            self.paused_at = Some(Instant::now());
        }
    }

    pub fn resume(&mut self) {
        if self.state == EngineState::Running
            && let Some(paused) = self.paused_at.take()
        {
            let delta = Instant::now().saturating_duration_since(paused);
            if let Some(start) = self.start_time.as_mut() {
                *start += delta;
            }
            if let Some(last) = self.last_keystroke.as_mut() {
                *last += delta;
            }
        }
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.elapsed_seconds_at(Instant::now())
    }

    pub fn elapsed_seconds_at(&self, now: Instant) -> f64 {
        if self.state == EngineState::Idle {
            return 0.0;
        }
        if self.mode == TestMode::Time && self.state == EngineState::Completed {
            return self.mode_limit as f64;
        }
        let Some(start) = self.start_time else {
            return 0.0;
        };
        let target = if self.state == EngineState::Completed || self.state == EngineState::Failed {
            self.end_time.unwrap_or(now)
        } else {
            self.paused_at.unwrap_or(now)
        };
        let elapsed = target.saturating_duration_since(start).as_secs_f64();
        if self.mode == TestMode::Time && elapsed >= self.mode_limit as f64 {
            self.mode_limit as f64
        } else {
            elapsed
        }
    }

    pub fn remaining_seconds(&self) -> f64 {
        self.remaining_seconds_at(Instant::now())
    }

    pub fn remaining_seconds_at(&self, now: Instant) -> f64 {
        if self.mode != TestMode::Time || self.state == EngineState::Completed {
            return 0.0;
        }
        (self.mode_limit as f64 - self.elapsed_seconds_at(now)).max(0.0)
    }

    /// Time until the next whole-second boundary (used to wake the timer at 1 Hz instead of 10 Hz).
    pub fn next_timer_delay(&self) -> Duration {
        let elapsed = self.elapsed_seconds();
        let next_sec = elapsed.floor() + 1.0;
        let wait = (next_sec - elapsed).clamp(0.02, 1.0);
        if self.mode == TestMode::Time {
            let rem = self.remaining_seconds();
            Duration::from_secs_f64(wait.min(rem.max(0.01)))
        } else {
            Duration::from_secs_f64(wait)
        }
    }

    pub fn calculate_wpm(char_count: f64, duration_seconds: f64) -> f64 {
        if duration_seconds <= 0.0 {
            return 0.0;
        }
        (char_count / 5.0) / (duration_seconds / 60.0)
    }

    pub fn kogasa(cov: f64) -> f64 {
        if cov < 0.0 {
            return 100.0;
        }
        let x = cov + cov.powi(3) / 3.0 + cov.powi(5) / 5.0;
        let res = 100.0 * (1.0 - x.tanh());
        if res.is_nan() || res < 0.0 {
            0.0
        } else {
            res.min(100.0)
        }
    }

    fn consistency_from_values(values: &[f64], zero_mean_default: f64) -> f64 {
        if values.len() < 2 {
            return zero_mean_default;
        }
        let sum: f64 = values.iter().sum();
        let mean = sum / values.len() as f64;
        if mean <= 0.0001 {
            return zero_mean_default;
        }
        let variance = values
            .iter()
            .map(|v| {
                let d = v - mean;
                d * d
            })
            .sum::<f64>()
            / values.len() as f64;
        let cov = variance.sqrt() / mean;
        (Self::kogasa(cov) * 100.0).round() / 100.0
    }

    pub fn consistency(&self) -> f64 {
        if self.raw_per_second.len() >= 2 {
            Self::consistency_from_values(&self.raw_per_second, 0.0)
        } else {
            Self::consistency_from_values(&self.keystroke_intervals, 100.0)
        }
    }

    pub fn correct_word_chars(&self) -> usize {
        let mut chars = 0;
        let last_word_idx = self.words.len().saturating_sub(1);
        for (w, item) in self.words.iter().enumerate() {
            let is_current = w == self.current_word_index;
            if !item.completed && !is_current {
                continue;
            }
            if is_current && !item.completed && item.typed.is_empty() {
                continue;
            }
            let is_last =
                w == last_word_idx || (self.mode == TestMode::Words && w + 1 == self.mode_limit);
            if item.completed {
                if item.is_perfect() {
                    let space = usize::from(!(is_last && self.mode != TestMode::Time));
                    chars += item.text_chars + space;
                }
            } else if item.text.starts_with(&item.typed) {
                chars += item.typed_chars;
            }
        }
        chars
    }

    pub fn raw_word_chars(&self) -> usize {
        let mut chars = 0;
        let last_word_idx = self.words.len().saturating_sub(1);
        for (w, item) in self.words.iter().enumerate() {
            let is_current = w == self.current_word_index;
            if !item.completed && !is_current {
                continue;
            }
            if is_current && !item.completed && item.typed.is_empty() {
                continue;
            }
            let is_last =
                w == last_word_idx || (self.mode == TestMode::Words && w + 1 == self.mode_limit);
            if item.completed {
                let space = usize::from(!(is_last && self.mode != TestMode::Time));
                chars += item.typed_chars + space;
            } else {
                chars += item.typed_chars;
            }
        }
        chars
    }

    pub fn raw_wpm(&self) -> f64 {
        self.raw_wpm_at(Instant::now())
    }

    fn raw_wpm_at(&self, now: Instant) -> f64 {
        let secs = self.elapsed_seconds_at(now);
        if secs < 0.5 {
            return 0.0;
        }
        Self::calculate_wpm(self.raw_word_chars() as f64, secs)
    }

    pub fn net_wpm(&self) -> f64 {
        self.net_wpm_at(Instant::now())
    }

    fn net_wpm_at(&self, now: Instant) -> f64 {
        let secs = self.elapsed_seconds_at(now);
        if secs < 0.5 {
            return 0.0;
        }
        Self::calculate_wpm(self.correct_word_chars() as f64, secs).max(0.0)
    }

    pub fn accuracy(&self) -> f64 {
        let total = self.acc_correct_keystrokes + self.acc_incorrect_keystrokes;
        if total == 0 {
            return 100.0;
        }
        ((self.acc_correct_keystrokes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
    }

    pub fn character_breakdown(&self) -> CharacterBreakdown {
        if self.mode == TestMode::Zen {
            return CharacterBreakdown {
                correct: self.correct_word_chars(),
                incorrect: 0,
                extra: 0,
                missed: 0,
            };
        }
        let mut bd = CharacterBreakdown::default();
        for item in &self.words {
            if !item.completed && item.typed.is_empty() {
                continue;
            }
            for (tc, target_c) in item.typed.chars().zip(item.text.chars()) {
                if tc == target_c {
                    bd.correct += 1;
                } else {
                    bd.incorrect += 1;
                }
            }
            if item.typed_chars > item.text_chars {
                bd.extra += item.typed_chars - item.text_chars;
            } else if item.completed && item.typed_chars < item.text_chars {
                bd.missed += item.text_chars - item.typed_chars;
            }
        }
        bd
    }

    /// Returns why a completed Zen result should not be saved (`None` means valid to save).
    pub fn zen_invalid_reason(&self) -> Option<&'static str> {
        if self.mode != TestMode::Zen {
            return None;
        }
        if self.elapsed_seconds() < 15.0 {
            return Some("too short");
        }
        if self.raw_per_second.iter().rev().take(5).all(|&w| w == 0.0) {
            return Some("AFK detected");
        }
        if !(0.0..=350.0).contains(&self.net_wpm()) {
            return Some("wpm");
        }
        if !(0.0..=350.0).contains(&self.raw_wpm()) {
            return Some("raw");
        }
        None
    }

    pub fn timeline(&self) -> &[TimelineSample] {
        &self.timeline
    }

    pub fn error_words(&self) -> Vec<String> {
        self.words
            .iter()
            .filter(|w| w.had_error || (w.completed && !w.is_perfect()))
            .map(|w| w.text.as_ref().to_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_should_generate_requested_word_count() {
        let mut engine = Engine::with_seed("english_200", 42);
        engine.reset(TestMode::Words, 25);
        assert_eq!(engine.words.len(), 25);
    }

    #[test]
    fn handle_key_should_ignore_leading_space_when_idle() {
        let mut engine = Engine::with_seed("english_200", 42);
        engine.reset(TestMode::Words, 10);
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Idle);
    }

    #[test]
    fn typing_all_words_perfectly_should_complete_test() {
        let mut engine = Engine::with_seed("english_200", 7);
        engine.reset(TestMode::Words, 2);
        let t0 = Instant::now();
        let w0 = engine.words[0].text.to_string();
        let w1 = engine.words[1].text.to_string();
        for c in w0.chars() {
            engine.handle_key_at(c, t0);
        }
        engine.handle_key_at(' ', t0 + Duration::from_millis(500));
        for c in w1.chars() {
            engine.handle_key_at(c, t0 + Duration::from_millis(1200));
        }
        assert_eq!(engine.state, EngineState::Completed);
        assert_eq!(engine.accuracy(), 100.0);
        assert!(engine.net_wpm() > 0.0);
    }

    #[test]
    fn min_accuracy_should_fail_test_immediately() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.min_accuracy = 95;
        engine.reset(TestMode::Words, 10);
        let wrong = if engine.words[0].text.starts_with('z') {
            'q'
        } else {
            'z'
        };
        engine.handle_key(wrong);
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::MinAccuracy));
    }

    #[test]
    fn expert_mode_should_fail_on_submitting_wrong_word() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.difficulty = Difficulty::Expert;
        engine.reset(TestMode::Words, 10);
        let wrong = if engine.words[0].text.starts_with('z') {
            'q'
        } else {
            'z'
        };
        engine.handle_key(wrong);
        assert_eq!(engine.state, EngineState::Running);
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::Expert));
    }

    #[test]
    fn expert_mode_should_allow_fixing_typo_before_space() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.difficulty = Difficulty::Expert;
        engine.reset(TestMode::Words, 10);
        let word = engine.words[0].text.to_string();
        let wrong = if word.starts_with('z') { 'q' } else { 'z' };
        engine.handle_key(wrong);
        assert_eq!(engine.state, EngineState::Running);
        engine.handle_backspace(false);
        for c in word.chars() {
            engine.handle_key(c);
        }
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Running);
        assert_eq!(engine.current_word_index, 1);
    }

    #[test]
    fn zen_mode_should_mirror_typed_words_ignore_limits_and_finish_cleanly() {
        let mut engine = Engine::with_seed("english_200", 1);
        engine.difficulty = Difficulty::Master;
        engine.min_accuracy = 99;
        engine.confidence_mode = ConfidenceMode::Max;
        engine.reset(TestMode::Zen, 25);
        assert_eq!(engine.mode_limit, 0);
        assert_eq!(engine.words.len(), 1);
        assert_eq!(engine.words[0].text.as_ref(), "");

        // Finishing while idle or empty does nothing.
        assert!(!engine.finish_zen());
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Idle);

        let t0 = Instant::now();
        for c in "hello".chars() {
            engine.handle_key_at(c, t0);
        }
        assert_eq!(engine.state, EngineState::Running);
        assert_eq!(engine.words[0].text.as_ref(), "hello");
        assert_eq!(engine.words[0].typed, "hello");

        engine.handle_key_at(' ', t0 + Duration::from_millis(400));
        assert_eq!(engine.current_word_index, 1);
        assert_eq!(engine.words.len(), 2);

        // Backspace across boundary works even if confidence_mode was Max.
        engine.handle_backspace_at(false, t0 + Duration::from_millis(500));
        assert_eq!(engine.current_word_index, 0);
        assert_eq!(engine.words.len(), 1);

        engine.handle_key_at(' ', t0 + Duration::from_millis(600));
        for c in "worldx".chars() {
            engine.handle_key_at(c, t0 + Duration::from_millis(900));
        }
        engine.handle_backspace_at(false, t0 + Duration::from_millis(1000));
        assert_eq!(engine.words[1].text.as_ref(), "world");

        assert!(engine.finish_zen_at(t0 + Duration::from_millis(2000)));
        assert_eq!(engine.state, EngineState::Completed);
        assert_eq!(engine.current_word_index, 2);
        assert_eq!(engine.accuracy(), 100.0);
        let bd = engine.character_breakdown();
        assert_eq!(bd.correct, 11);
        assert_eq!(bd.incorrect, 0);
        assert_eq!(bd.extra, 0);
        assert_eq!(bd.missed, 0);
        assert!(engine.error_words().is_empty());
        assert_eq!(engine.correct_word_chars(), 11); // "hello" + ' ' + "world" (no trailing space)
        // Last keystroke was backspace at 1000ms; 1000ms pause before Shift+Enter is trimmed.
        assert!((engine.elapsed_seconds() - 1.0).abs() < 1e-6);
        assert!((engine.net_wpm() - engine.raw_wpm()).abs() < 1e-6);
        assert!((engine.net_wpm() - 132.0).abs() < 1e-6);
    }

    #[test]
    fn zen_mode_should_trim_pause_under_7s_and_rescale_tail_bucket() {
        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Zen, 0);
        let t0 = Instant::now();

        // 5 chars in first second (60 WPM raw).
        for (i, c) in "hello".chars().enumerate() {
            engine.handle_key_at(c, t0 + Duration::from_millis(i as u64 * 180));
        }
        engine.tick_at(t0 + Duration::from_secs(1));

        // 5 chars in second second (60 WPM raw).
        engine.handle_key_at(' ', t0 + Duration::from_millis(1050));
        for (i, c) in "worl".chars().enumerate() {
            engine.handle_key_at(c, t0 + Duration::from_millis(1200 + i as u64 * 180));
        }
        engine.tick_at(t0 + Duration::from_secs(2));

        // 3 chars in (2.0s, 2.6s], then pause 3s while ticks keep firing.
        engine.handle_key_at('d', t0 + Duration::from_millis(2100));
        engine.handle_key_at(' ', t0 + Duration::from_millis(2350));
        engine.handle_key_at('a', t0 + Duration::from_millis(2600));
        engine.tick_at(t0 + Duration::from_secs(3));
        engine.tick_at(t0 + Duration::from_secs(4));
        engine.tick_at(t0 + Duration::from_secs(5));

        assert!(engine.finish_zen_at(t0 + Duration::from_millis(5600)));
        assert!((engine.elapsed_seconds() - 2.6).abs() < 1e-6);
        assert_eq!(engine.timeline().len(), 3);
        assert_eq!(engine.raw_per_second.len(), 3);
        // 3 chars over 0.6s tail = 60 WPM raw (same pace as first two seconds).
        assert_eq!(engine.raw_per_second[2], 60.0);
        assert_eq!(engine.consistency(), 100.0);
        assert!((engine.net_wpm() - engine.raw_wpm()).abs() < 1e-6);
    }

    #[test]
    fn zen_mode_should_drop_sub_half_second_tail_and_keep_pause_at_or_over_7s() {
        // Sub-0.5s tail after trailing pause trim is dropped.
        let mut short_tail = Engine::with_seed("english_200", 1);
        short_tail.reset(TestMode::Zen, 0);
        let t0 = Instant::now();
        for c in "hello".chars() {
            short_tail.handle_key_at(c, t0 + Duration::from_millis(500));
        }
        short_tail.tick_at(t0 + Duration::from_secs(1));
        for c in "world".chars() {
            short_tail.handle_key_at(c, t0 + Duration::from_millis(1600));
        }
        short_tail.tick_at(t0 + Duration::from_secs(2));
        short_tail.handle_key_at('x', t0 + Duration::from_millis(2700));
        short_tail.tick_at(t0 + Duration::from_secs(3));
        short_tail.tick_at(t0 + Duration::from_secs(4));
        // Last key at 2.2s -> full_secs=2, tail=0.2 < 0.5 -> drop bucket 3 & 4.
        assert!(short_tail.finish_zen_at(t0 + Duration::from_millis(4500)));
        assert!((short_tail.elapsed_seconds() - 2.2).abs() < 1e-6);
        assert_eq!(short_tail.timeline().len(), 2);

        // Pause >= 7s is NOT trimmed (matches Monkeytype AFK threshold).
        let mut long_pause = Engine::with_seed("english_200", 1);
        long_pause.reset(TestMode::Zen, 0);
        let t1 = Instant::now();
        for c in "hello".chars() {
            long_pause.handle_key_at(c, t1);
        }
        long_pause.handle_key_at('!', t1 + Duration::from_secs(1));
        assert!(long_pause.finish_zen_at(t1 + Duration::from_secs(8)));
        assert!((long_pause.elapsed_seconds() - 8.0).abs() < 1e-6);
    }

    #[test]
    fn zen_invalid_reason_should_match_duration_afk_and_wpm_rules() {
        let mut short = Engine::with_seed("english_200", 1);
        short.reset(TestMode::Zen, 0);
        let t0 = Instant::now();
        for c in "hello".chars() {
            short.handle_key_at(c, t0);
        }
        short.handle_key_at('!', t0 + Duration::from_secs(14));
        assert!(short.finish_zen_at(t0 + Duration::from_secs(14)));
        assert_eq!(short.zen_invalid_reason(), Some("too short"));

        // 16s session with steady typing is valid.
        let mut valid = Engine::with_seed("english_200", 1);
        valid.reset(TestMode::Zen, 0);
        let t1 = Instant::now();
        for s in 0..16u64 {
            for i in 0..5u64 {
                valid.handle_key_at('a', t1 + Duration::from_millis(s * 1000 + i * 180));
            }
            valid.tick_at(t1 + Duration::from_secs(s + 1));
        }
        assert!(valid.finish_zen_at(t1 + Duration::from_secs(16)));
        assert_eq!(valid.zen_invalid_reason(), None);

        // 16s session ending in 7s idle pause fails AFK check.
        let mut afk = Engine::with_seed("english_200", 1);
        afk.reset(TestMode::Zen, 0);
        let t2 = Instant::now();
        for s in 0..9u64 {
            for i in 0..5u64 {
                afk.handle_key_at('a', t2 + Duration::from_millis(s * 1000 + i * 180));
            }
            afk.tick_at(t2 + Duration::from_secs(s + 1));
        }
        for s in 9..16u64 {
            afk.tick_at(t2 + Duration::from_secs(s + 1));
        }
        assert!(afk.finish_zen_at(t2 + Duration::from_secs(16)));
        assert_eq!(afk.zen_invalid_reason(), Some("AFK detected"));
    }

    #[test]
    fn expert_mode_should_fail_on_short_word_submit() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.difficulty = Difficulty::Expert;
        engine.reset(TestMode::Words, 10);
        let first = engine.words[0].text.chars().next().unwrap();
        engine.handle_key(first);
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::Expert));
    }

    #[test]
    fn master_difficulty_should_fail_on_wrong_key_and_short_word() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.difficulty = Difficulty::Master;
        engine.reset(TestMode::Words, 10);
        let wrong = if engine.words[0].text.starts_with('z') {
            'q'
        } else {
            'z'
        };
        engine.handle_key(wrong);
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::Master));

        engine.reset(TestMode::Words, 10);
        let first = engine.words[0].text.chars().next().unwrap();
        engine.handle_key(first);
        assert_eq!(engine.state, EngineState::Running);
        engine.handle_key(' ');
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::Master));
    }

    #[test]
    fn min_speed_should_wait_2s_then_fail_below_threshold() {
        let mut engine = Engine::with_seed("english_200", 99);
        engine.min_speed = 60;
        engine.reset(TestMode::Words, 10);
        let t0 = Instant::now();
        let first = engine.words[0].text.chars().next().unwrap();
        engine.handle_key_at(first, t0);
        assert!(!engine.tick_at(t0 + Duration::from_millis(1500)));
        assert_eq!(engine.state, EngineState::Running);
        assert!(engine.tick_at(t0 + Duration::from_millis(2100)));
        assert_eq!(engine.state, EngineState::Failed);
        assert_eq!(engine.fail_reason, Some(FailReason::MinSpeed));
    }

    #[test]
    fn backspace_across_imperfect_word_should_step_back() {
        let mut engine = Engine::with_seed("english_200", 5);
        engine.reset(TestMode::Words, 5);
        engine.handle_key('z');
        engine.handle_key(' ');
        assert_eq!(engine.current_word_index, 1);
        engine.handle_backspace(false);
        assert_eq!(engine.current_word_index, 0);
        assert!(!engine.words[0].completed);
    }

    #[test]
    fn ghost_correction_should_penalize_wrong_words_and_release_on_fix() {
        let mut engine = Engine::with_seed("english_200", 5);
        engine.reset(TestMode::Words, 5);
        let word0 = engine.words[0].text.to_string();

        // Correct word adds no correction.
        for c in word0.chars() {
            engine.handle_key(c);
        }
        engine.handle_key(' ');
        assert_eq!(engine.ghost_correction_chars(), 0);

        // Wrong word adds its target span once.
        let span1 = engine.word_target_span(1);
        let wrong1 = {
            let w = engine.words[1].text.to_string();
            if w.starts_with('z') { 'q' } else { 'z' }
        };
        engine.handle_key(wrong1);
        engine.handle_key(' ');
        assert_eq!(engine.ghost_correction_chars(), span1);

        // Re-committing the same wrong word does not double the penalty.
        engine.handle_backspace(false);
        assert_eq!(engine.current_word_index, 1);
        assert_eq!(engine.ghost_correction_chars(), span1);
        engine.handle_key(' ');
        assert_eq!(engine.ghost_correction_chars(), span1);

        // Fixing the word releases the penalty.
        engine.handle_backspace(false);
        engine.handle_backspace(true);
        let word1 = engine.words[1].text.to_string();
        for c in word1.chars() {
            engine.handle_key(c);
        }
        engine.handle_key(' ');
        assert_eq!(engine.current_word_index, 2);
        assert_eq!(engine.ghost_correction_chars(), 0);
    }

    #[test]
    fn ghost_correction_should_reset_with_repeat_and_reset() {
        let mut engine = Engine::with_seed("english_200", 5);
        engine.reset(TestMode::Words, 5);
        engine.handle_key('z');
        engine.handle_key(' ');
        assert!(engine.ghost_correction_chars() > 0);
        engine.repeat();
        assert_eq!(engine.ghost_correction_chars(), 0);
        engine.handle_key('z');
        engine.handle_key(' ');
        assert!(engine.ghost_correction_chars() > 0);
        engine.reset(TestMode::Words, 5);
        assert_eq!(engine.ghost_correction_chars(), 0);
    }

    #[test]
    fn kogasa_consistency_should_return_100_for_zero_variance() {
        assert!((Engine::kogasa(0.0) - 100.0).abs() < 1e-6);
    }

    #[test]
    fn punctuation_and_numbers_should_terminate_last_word() {
        let mut engine = Engine::with_seed("english_1k", 123);
        engine.set_punctuation(true, false);
        engine.set_numbers(true, false);
        engine.reset(TestMode::Words, 25);
        let last = engine.words.last().unwrap().text.as_ref();
        assert!(last.ends_with(['.', '?', '!']));
    }

    #[test]
    fn layout_version_should_bump_only_when_display_width_changes() {
        let mut engine = Engine::with_seed("english_200", 7);
        engine.reset(TestMode::Words, 10);
        let v0 = engine.layout_version;
        let w_len = engine.words[0].text_char_count();
        for _ in 0..w_len {
            engine.handle_key('x');
        }
        assert_eq!(engine.layout_version, v0);

        engine.handle_key('y');
        assert_eq!(engine.layout_version, v0 + 1);
        engine.handle_key('z');
        assert_eq!(engine.layout_version, v0 + 2);

        engine.handle_backspace(false);
        assert_eq!(engine.layout_version, v0 + 3);
        engine.handle_backspace(true);
        assert_eq!(engine.layout_version, v0 + 4);
    }

    #[test]
    fn unknown_language_should_fall_back_to_english_200() {
        let engine = Engine::new("klingon");
        assert_eq!(engine.language, "english_200");
        assert_eq!(load_dictionary("klingon"), load_dictionary("english_200"));
    }

    #[test]
    fn confidence_mode_should_restrict_backspace_as_configured() {
        // Off: can backspace inside current word and back into previous wrong word.
        let mut off = Engine::with_seed("english_200", 5);
        off.reset(TestMode::Words, 5);
        off.handle_key('!');
        off.handle_key(' ');
        assert_eq!(off.current_word_index, 1);
        off.handle_backspace(false);
        assert_eq!(off.current_word_index, 0);

        // On: can backspace inside current word, cannot return to previous wrong word.
        let mut on = Engine::with_seed("english_200", 5);
        on.confidence_mode = ConfidenceMode::On;
        on.reset(TestMode::Words, 5);
        on.handle_key('!');
        on.handle_key(' ');
        assert_eq!(on.current_word_index, 1);
        on.handle_backspace(false);
        assert_eq!(on.current_word_index, 1);
        on.handle_backspace(true);
        assert_eq!(on.current_word_index, 1);
        on.handle_key('a');
        on.handle_key('b');
        assert_eq!(on.words[1].typed, "ab");
        on.handle_backspace(false);
        assert_eq!(on.words[1].typed, "a");

        // Max: disables backspace and Ctrl+Backspace completely.
        let mut max = Engine::with_seed("english_200", 5);
        max.confidence_mode = ConfidenceMode::Max;
        max.reset(TestMode::Words, 5);
        max.handle_key('a');
        max.handle_key('b');
        max.handle_backspace(false);
        assert_eq!(max.words[0].typed, "ab");
        max.handle_backspace(true);
        assert_eq!(max.words[0].typed, "ab");
        max.handle_key(' ');
        assert_eq!(max.current_word_index, 1);
        max.handle_backspace(false);
        assert_eq!(max.current_word_index, 1);
    }
}
