use crate::config::{TestWidth, TextAlign};
use crate::engine::{Engine, TestMode};

#[derive(Clone, Debug)]
pub struct CanvasLine {
    pub start_word: usize,
    pub end_word: usize,
    pub width: f32,
}

pub fn typing_arena_width(window_w: f32, test_width: TestWidth) -> f32 {
    (window_w - 160.0).min(test_width.pixels()).max(420.0)
}

#[derive(Clone, Debug, Default)]
pub struct LayoutCache {
    layout_version: u64,
    available_width: f32,
    font_size: u32,
    char_width_milli: u32,
    text_align: Option<TextAlign>,
    force_left: bool,
    widths: Vec<f32>,
    justify_scratch: crate::justify::JustifyScratch,
    pub lines: Vec<CanvasLine>,
    pub word_to_line: Vec<usize>,
    pub max_line_w: f32,
    pub char_width: f32,
    pub line_height: f32,
    pub line_spacing: f32,
    pub line_pitch: f32,
}

impl LayoutCache {
    fn metrics(font_size: u32, container_w: f32, char_width_ratio: f32) -> (u32, f32, f32) {
        let ratio_milli = (char_width_ratio * 1000.0).round() as u32;
        let char_width = font_size as f32 * char_width_ratio;
        let buffer = char_width * 2.5;
        let avail = (container_w - 8.0 - buffer).max(char_width * 4.0);
        (ratio_milli, char_width, avail)
    }

    fn matches_metrics(
        &self,
        engine: &Engine,
        font_size: u32,
        avail: f32,
        ratio_milli: u32,
        align: TextAlign,
    ) -> bool {
        let force_left = engine.mode == TestMode::Zen;
        self.layout_version == engine.layout_version
            && (self.available_width - avail).abs() < 1.0
            && self.font_size == font_size
            && self.char_width_milli == ratio_milli
            && self.text_align == Some(align)
            && self.force_left == force_left
            && self.word_to_line.len() == engine.words.len()
            && !self.lines.is_empty()
    }

    pub fn matches(
        &self,
        engine: &Engine,
        font_size: u32,
        container_w: f32,
        align: TextAlign,
        char_width_ratio: f32,
    ) -> bool {
        let (ratio_milli, _, avail) = Self::metrics(font_size, container_w, char_width_ratio);
        self.matches_metrics(engine, font_size, avail, ratio_milli, align)
    }

    pub fn ensure(
        &mut self,
        engine: &Engine,
        font_size: u32,
        container_w: f32,
        align: TextAlign,
        char_width_ratio: f32,
    ) {
        let (ratio_milli, char_width, avail) =
            Self::metrics(font_size, container_w, char_width_ratio);
        if self.matches_metrics(engine, font_size, avail, ratio_milli, align) {
            return;
        }
        let fs = font_size as f32;
        let line_height = (fs * 1.28).round();
        let line_spacing = (line_height * 0.26).round();
        let line_pitch = line_height + line_spacing;

        self.layout_version = engine.layout_version;
        self.available_width = avail;
        self.font_size = font_size;
        self.char_width_milli = ratio_milli;
        self.text_align = Some(align);
        self.force_left = engine.mode == TestMode::Zen;
        self.char_width = char_width;
        self.line_height = line_height;
        self.line_spacing = line_spacing;
        self.line_pitch = line_pitch;

        self.lines.clear();
        self.word_to_line.clear();
        self.word_to_line.resize(engine.words.len(), 0);
        self.max_line_w = 0.0;

        if align == TextAlign::Justify && !self.force_left {
            let target_w = avail.floor();
            self.widths.clear();
            self.widths.extend(
                engine
                    .words
                    .iter()
                    .map(|w| w.display_char_count() as f32 * char_width),
            );
            let breaks = crate::justify::break_lines_balanced_with_scratch(
                &self.widths,
                char_width,
                target_w,
                &mut self.justify_scratch,
            );
            for (line_idx, br) in breaks.iter().enumerate() {
                self.lines.push(CanvasLine {
                    start_word: br.start_word,
                    end_word: br.end_word,
                    width: br.width,
                });
                for slot in &mut self.word_to_line[br.start_word..=br.end_word] {
                    *slot = line_idx;
                }
                self.max_line_w = self.max_line_w.max(br.width);
            }
            if self.lines.len() >= 2 {
                self.max_line_w = target_w;
            }
            return;
        }

        let mut line_idx = 0usize;
        let mut line_start = 0usize;
        let mut cur_w = 0.0_f32;

        for (i, w) in engine.words.iter().enumerate() {
            let ww = w.display_char_count() as f32 * char_width;
            if i == line_start {
                cur_w = ww;
                self.word_to_line[i] = line_idx;
            } else {
                let needed = char_width + ww;
                if cur_w + needed <= avail {
                    cur_w += needed;
                    self.word_to_line[i] = line_idx;
                } else {
                    self.lines.push(CanvasLine {
                        start_word: line_start,
                        end_word: i - 1,
                        width: cur_w,
                    });
                    self.max_line_w = self.max_line_w.max(cur_w);
                    line_idx += 1;
                    line_start = i;
                    cur_w = ww;
                    self.word_to_line[i] = line_idx;
                }
            }
        }
        if line_start < engine.words.len() {
            self.lines.push(CanvasLine {
                start_word: line_start,
                end_word: engine.words.len() - 1,
                width: cur_w,
            });
            self.max_line_w = self.max_line_w.max(cur_w);
        }
    }

    pub fn effective_margin(&self, arena_w: f32) -> f32 {
        if self.force_left {
            return 4.0;
        }
        let remaining_space = arena_w - self.max_line_w;
        if remaining_space > 0.0 && self.max_line_w > 0.0 {
            (remaining_space / 2.0).floor().max(4.0)
        } else {
            4.0
        }
    }

    pub fn line_x(&self, line: &CanvasLine, align: TextAlign, effective_margin: f32) -> f32 {
        if self.force_left {
            return effective_margin;
        }
        let diff = self.max_line_w - line.width;
        match align {
            TextAlign::Center if diff > 0.0 => (effective_margin + diff / 2.0).floor(),
            TextAlign::Right if diff > 0.0 => (effective_margin + diff).floor(),
            _ => effective_margin,
        }
    }

    pub fn justify_space_add(&self, line: &CanvasLine, line_idx: usize, align: TextAlign) -> f32 {
        if self.force_left || align != TextAlign::Justify || line_idx + 1 >= self.lines.len() {
            return 0.0;
        }
        let num_spaces = line.end_word.saturating_sub(line.start_word);
        crate::justify::balanced_space_add(line.width, self.max_line_w, num_spaces, self.char_width)
    }
}
