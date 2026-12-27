use std::time::Duration;

use crate::config::GhostCursorMode;
use crate::engine::{EngineState, TestMode};
use crate::state::AppState;

const GHOST_WRAP_SECS: f64 = 0.115;

#[derive(Clone, Copy, PartialEq, Eq)]
struct GhostKey {
    line_idx: usize,
    line_x: i32,
    line_end_x: i32,
    line_y: i32,
    correction: usize,
}

#[derive(Clone, Copy)]
struct GhostAnchor {
    line_idx: usize,
    x: f32,
    x_end: f32,
    ly: f32,
    rem_chars: f64,
    at_or_past_end: bool,
    key: GhostKey,
}

#[derive(Clone)]
pub struct GhostTrack {
    pub line_idx: usize,
    key: GhostKey,
    pub next_wrap_secs: f64,
    pub tween: rune::Tween<[f32; 2]>,
    from_x: f32,
    to_x: f32,
    from_y: f32,
    to_y: f32,
    start_elapsed: f64,
    duration_secs: f64,
    /// Set while the ghost is catching up/rewinding after a correction or wrapping lines.
    settle_at: Option<f64>,
}

impl GhostTrack {
    fn progress(&self, elapsed: f64) -> f32 {
        if self.duration_secs <= 0.0 {
            return 1.0;
        }
        ((elapsed - self.start_elapsed) / self.duration_secs).clamp(0.0, 1.0) as f32
    }

    fn x_at(&self, elapsed: f64) -> f32 {
        let t = self.progress(elapsed);
        self.from_x + (self.to_x - self.from_x) * t
    }

    fn y_at(&self, elapsed: f64) -> f32 {
        let t = self.progress(elapsed);
        self.from_y + (self.to_y - self.from_y) * t
    }
}

impl AppState {
    pub fn refresh_ghost_cursor(&mut self) {
        if self.config.mode == TestMode::Zen {
            self.ghost_cursor_wpm = 0.0;
            self.ghost_track = None;
            return;
        }
        let limit = self.config.active_limit();
        self.ghost_cursor_wpm = self.stats.ghost_cursor_wpm(
            self.config.ghost_cursor,
            self.config.ghost_cursor_speed,
            self.config.mode.as_str(),
            limit,
            &self.config.language,
            self.config.punctuation,
            self.config.numbers,
        );
        self.ghost_track = None;
    }

    fn ghost_anchor_at(
        &self,
        target_chars: f64,
        effective_margin: f32,
        char_w: f32,
    ) -> Option<GhostAnchor> {
        let cache = &self.layout_cache;
        let line_pitch = cache.line_pitch;
        let cur_idx = self.engine.current_word_index;
        let correction = self.engine.ghost_correction_chars();
        let mut remaining = target_chars.max(0.0);

        for (l_idx, line) in cache.lines.iter().enumerate() {
            let is_last_line = l_idx + 1 == cache.lines.len();
            let lx = cache.line_x(line, self.config.text_align, effective_margin);
            let ly = l_idx as f32 * line_pitch;
            let space_add = cache.justify_space_add(line, l_idx, self.config.text_align);

            let mut line_chars = 0.0_f64;
            let mut line_rendered_w = 0.0_f32;
            let word_count = line.end_word - line.start_word + 1;
            for (rel_idx, w) in self.engine.words[line.start_word..=line.end_word]
                .iter()
                .enumerate()
            {
                let w_idx = line.start_word + rel_idx;
                let base_len = w.text_char_count();
                let rendered_len = if w_idx < cur_idx {
                    base_len.max(w.typed_char_count())
                } else {
                    base_len
                };
                let is_last_word_in_line = rel_idx + 1 == word_count;
                let trailing_space = if is_last_line && is_last_word_in_line {
                    0.0
                } else {
                    1.0
                };
                line_chars += base_len as f64 + trailing_space;
                line_rendered_w += rendered_len as f32 * char_w;
                if !is_last_word_in_line {
                    line_rendered_w += char_w + space_add;
                }
            }

            if remaining < line_chars || is_last_line {
                let clamped = remaining.min(line_chars);
                let x_end = lx + line_rendered_w;
                let at_or_past_end = is_last_line && remaining >= line_chars;

                // Compute exact X on this line at `clamped` target characters.
                let mut walk = clamped;
                let mut char_offset = 0usize;
                let mut x_now = x_end;
                for (rel_idx, w) in self.engine.words[line.start_word..=line.end_word]
                    .iter()
                    .enumerate()
                {
                    let w_idx = line.start_word + rel_idx;
                    let base_len = w.text_char_count();
                    let rendered_len = if w_idx < cur_idx {
                        base_len.max(w.typed_char_count())
                    } else {
                        base_len
                    };
                    let step = (base_len + 1) as f64;
                    let extra_x = rel_idx as f32 * space_add;
                    if walk < step {
                        let frac = walk.min(base_len as f64) as f32;
                        x_now = lx + (char_offset as f32 + frac) * char_w + extra_x;
                        break;
                    }
                    walk -= step;
                    char_offset += rendered_len + 1;
                }

                let key = GhostKey {
                    line_idx: l_idx,
                    line_x: (lx * 10.0).round() as i32,
                    line_end_x: (x_end * 10.0).round() as i32,
                    line_y: (ly * 10.0).round() as i32,
                    correction,
                };
                return Some(GhostAnchor {
                    line_idx: l_idx,
                    x: if at_or_past_end { x_end } else { x_now },
                    x_end,
                    ly,
                    rem_chars: (line_chars - clamped).max(0.0),
                    at_or_past_end,
                    key,
                });
            }
            remaining -= line_chars;
        }
        None
    }

    pub fn sync_ghost_track(&mut self) {
        self.sync_ghost_track_at(self.engine.elapsed_seconds());
    }

    fn sync_ghost_track_at(&mut self, elapsed: f64) {
        if self.config.ghost_cursor == GhostCursorMode::Off
            || self.engine.mode == TestMode::Zen
            || self.ghost_cursor_wpm <= 0.0
            || self.engine.state != EngineState::Running
            || self.layout_cache.lines.is_empty()
        {
            self.ghost_track = None;
            return;
        }
        let arena_w = self.arena_width();
        let remaining_space = arena_w - self.layout_cache.max_line_w;
        let effective_margin = if remaining_space > 0.0 && self.layout_cache.max_line_w > 0.0 {
            (remaining_space / 2.0).floor().max(4.0)
        } else {
            4.0
        };
        let char_w = self
            .layout_cache
            .char_width
            .max(self.config.effective_font_size() as f32 * self.char_width_ratio);
        let chars_per_sec = self.ghost_cursor_wpm / 12.0;
        let correction = self.engine.ghost_correction_chars();
        let target_chars = (elapsed * chars_per_sec).max(0.0) + correction as f64;
        let Some(anchor) = self.ghost_anchor_at(target_chars, effective_margin, char_w) else {
            self.ghost_track = None;
            return;
        };
        let rem_secs = if anchor.at_or_past_end {
            0.0
        } else {
            (anchor.rem_chars / chars_per_sec).max(0.0)
        };

        if let Some(existing) = self.ghost_track.as_mut() {
            let keep = existing.key == anchor.key
                && match existing.settle_at {
                    Some(t) => elapsed < t,
                    None => true,
                };
            if keep {
                existing.next_wrap_secs = match existing.settle_at {
                    Some(t) => (t - elapsed).max(0.02),
                    None => rem_secs,
                };
                return;
            }
        }

        let old = self.ghost_track.take();
        let spc = 1.0 / chars_per_sec;
        let mut transition: Option<(f32, f32, f32, f32, f64)> = None;
        if let Some(old_track) = old.as_ref() {
            if old_track.line_idx == anchor.line_idx
                && old_track.key.correction != anchor.key.correction
                && let Some(next_anchor) =
                    self.ghost_anchor_at(target_chars + 1.0, effective_margin, char_w)
                && next_anchor.line_idx == anchor.line_idx
            {
                transition = Some((
                    old_track.x_at(elapsed),
                    old_track.y_at(elapsed),
                    next_anchor.x,
                    anchor.ly,
                    spc,
                ));
            } else if self.config.smooth_caret
                && old_track.line_idx + 1 == anchor.line_idx
                && old_track.key.correction == anchor.key.correction
                && !anchor.at_or_past_end
                && (old_track.to_x - old_track.x_at(elapsed)).abs() <= char_w * 1.5
                && let Some(next_anchor) = self.ghost_anchor_at(
                    target_chars + GHOST_WRAP_SECS * chars_per_sec,
                    effective_margin,
                    char_w,
                )
                && next_anchor.line_idx == anchor.line_idx
            {
                // Glide diagonally from the end of the previous line to the live spot on the next line.
                transition = Some((
                    old_track.x_at(elapsed),
                    old_track.y_at(elapsed),
                    next_anchor.x,
                    anchor.ly,
                    GHOST_WRAP_SECS,
                ));
            }
        }

        if let Some((from_x, from_y, to_x, to_y, dur_secs)) = transition {
            self.ghost_track = Some(GhostTrack {
                line_idx: anchor.line_idx,
                key: anchor.key,
                next_wrap_secs: dur_secs,
                tween: rune::Tween::linear(
                    [from_x, from_y],
                    [to_x, to_y],
                    Duration::from_secs_f64(dur_secs),
                ),
                from_x,
                to_x,
                from_y,
                to_y,
                start_elapsed: elapsed,
                duration_secs: dur_secs,
                settle_at: Some(elapsed + dur_secs),
            });
            return;
        }

        let dur = if anchor.at_or_past_end {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(rem_secs)
        };
        let start_x = if dur.is_zero() {
            anchor.x_end
        } else {
            anchor.x
        };
        self.ghost_track = Some(GhostTrack {
            line_idx: anchor.line_idx,
            key: anchor.key,
            next_wrap_secs: rem_secs,
            tween: rune::Tween::linear([start_x, anchor.ly], [anchor.x_end, anchor.ly], dur),
            from_x: start_x,
            to_x: anchor.x_end,
            from_y: anchor.ly,
            to_y: anchor.ly,
            start_elapsed: elapsed,
            duration_secs: dur.as_secs_f64(),
            settle_at: None,
        });
    }

    pub(crate) fn next_running_delay(&self) -> Duration {
        let base = self.engine.next_timer_delay();
        if let Some(track) = &self.ghost_track
            && track.next_wrap_secs > 0.0
        {
            base.min(Duration::from_secs_f64(track.next_wrap_secs.max(0.02)))
        } else {
            base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, TestWidth, TextAlign};
    use crate::state::make_test_state;
    use crate::views;

    #[test]
    fn ghost_track_should_glide_across_line_wrap_when_smooth_caret_enabled() {
        let mut cfg = Config::with_defaults(std::path::PathBuf::from("/tmp/unused-ghost.ini"));
        cfg.ghost_cursor = GhostCursorMode::Custom;
        cfg.ghost_cursor_speed = 60;
        cfg.font_size = 42;
        cfg.ui_scale = 125;
        cfg.test_width = TestWidth::Wide;
        cfg.text_align = TextAlign::Justify;
        cfg.smooth_caret = true;

        let mut state = make_test_state(cfg);
        state.engine.reset(TestMode::Words, 50);
        state.window_w = 1200.0;
        state.ghost_cursor_wpm = 60.0; // 5 chars/sec
        state.engine.state = EngineState::Running;
        state.refresh_layout();
        assert!(state.layout_cache.lines.len() >= 3);

        // Layout cache must match the exact zoomed arena width that typing_page renders.
        assert!(state.layout_cache.matches(
            &state.engine,
            state.config.effective_font_size(),
            views::typing_arena_width(1200.0 / 1.25, TestWidth::Wide),
            state.config.text_align,
            state.char_width_ratio,
        ));

        state.sync_ghost_track_at(0.0);
        let line0 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line0.line_idx, 0);
        let wrap_at = line0.next_wrap_secs;
        assert!(wrap_at > 0.0);

        // Advancing right to the end of line 0 triggers a smooth cross-line glide from line 0 end to line 1.
        state.sync_ghost_track_at(wrap_at + 0.001);
        let wrap_track = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(wrap_track.line_idx, 1);
        assert!((wrap_track.from_x - line0.to_x).abs() < 1e-3);
        assert!((wrap_track.from_y - line0.to_y).abs() < 1e-3);
        assert!(wrap_track.to_y > line0.to_y);
        assert!(wrap_track.settle_at.is_some());

        // After the wrap glide settles, the track resumes steady horizontal gliding along line 1.
        state.sync_ghost_track_at(wrap_at + 0.001 + GHOST_WRAP_SECS);
        let line1 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line1.line_idx, 1);
        assert!((line1.from_y - wrap_track.to_y).abs() < 1e-3);
        assert!((line1.to_y - line1.from_y).abs() < 1e-3);
        assert!((line1.from_x - wrap_track.to_x).abs() < 1.0);
        assert!(line1.settle_at.is_none());

        // Turning smooth_caret off snaps directly to line 2 on wrap.
        state.config.smooth_caret = false;
        let wrap_at_2 = wrap_at + 0.001 + GHOST_WRAP_SECS + line1.next_wrap_secs + 0.001;
        state.sync_ghost_track_at(wrap_at_2);
        let line2 = state.ghost_track.as_ref().unwrap().clone();
        assert_eq!(line2.line_idx, 2);
        assert!((line2.from_y - line2.to_y).abs() < 1e-3);
        assert!(line2.settle_at.is_none());

        // Narrowing the window mid-line snaps cleanly rather than gliding diagonally from a stale end.
        state.config.smooth_caret = true;
        state.window_w = 1000.0;
        state.layout_cache.ensure(
            &state.engine,
            state.config.effective_font_size(),
            state.arena_width(),
            state.config.text_align,
            state.char_width_ratio,
        );
        state.sync_ghost_track_at(wrap_at_2 + 0.05);
        let resized = state.ghost_track.as_ref().unwrap().clone();
        assert!((resized.from_y - resized.to_y).abs() < 1e-3);
        assert!(resized.settle_at.is_none());
    }
}
