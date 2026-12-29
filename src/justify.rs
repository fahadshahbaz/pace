//! Optimal paragraph line breaking using Knuth-Plass dynamic programming
//! with balanced word-spacing stretch and shrink.
//!
//! Letter spacing is kept at zero so monospace typing characters stay locked to
//! their exact `char_width` grid and the caret never drifts.

const STRETCH_RATIO: f32 = 0.60;
const SHRINK_RATIO: f32 = 0.25;
const COMPRESSION_PENALTY: f32 = 2.0;
const EMERGENCY_STRETCH: f32 = 0.15;
const ADJACENT_PENALTY: f32 = 100.0;
const LAST_LINE_FILL: f32 = 0.33;
const FITNESS_CLASSES: usize = 4;
const CUBE_ROOT_OF_TWO: f32 = 1.259_921;

#[derive(Clone, Debug, Default)]
pub struct JustifyScratch {
    costs: Vec<f32>,
    prev: Vec<usize>,
    line_w: Vec<f32>,
    prefix: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakRange {
    pub start_word: usize,
    pub end_word: usize,
    /// Natural width including single unadjusted spaces (`char_width`).
    pub width: f32,
}

fn cube(x: f32) -> f32 {
    x * x * x
}

fn fitness_class(unbounded: f32) -> usize {
    if unbounded < -0.5 {
        0
    } else if unbounded <= 0.5 {
        1
    } else if unbounded <= 1.0 {
        2
    } else {
        3
    }
}

fn line_cost(
    natural: f32,
    spaces: usize,
    space_w: f32,
    target_w: f32,
    is_last: bool,
    is_continued: bool,
    emergency: bool,
) -> Option<(f32, usize)> {
    let delta = if is_last && natural <= target_w {
        0.0
    } else {
        target_w - natural
    };
    let budget = (spaces as f32)
        * space_w
        * if delta >= 0.0 {
            STRETCH_RATIO
        } else {
            SHRINK_RATIO
        };

    if !is_last || natural > target_w {
        if delta < 0.0 {
            if !emergency && -delta > budget + 0.01 {
                return None;
            }
            if emergency && spaces == 0 && -delta > 0.01 {
                // Single word wider than the measure — still permit it as an emergency break.
                let over = -delta;
                return Some((1e6 + over * over * 1e4, 0));
            }
            if emergency && -delta > budget + 0.01 {
                let over = -delta - budget;
                return Some((1e6 + over * over * 1e4, 0));
            }
        } else if !emergency && delta > budget * CUBE_ROOT_OF_TWO + 0.01 {
            return None;
        }
    }

    let ratio = if budget > 0.0 {
        (delta.abs() / budget).min(1.0)
    } else if delta == 0.0 {
        0.0
    } else {
        1.0
    };
    let unbounded = if budget > 0.0 {
        delta / budget
    } else if delta == 0.0 {
        0.0
    } else if delta > 0.0 {
        f32::INFINITY
    } else {
        f32::NEG_INFINITY
    };

    let strain = if emergency && delta > 0.0 && delta > budget * CUBE_ROOT_OF_TWO + 0.01 {
        let denom =
            space_w.max(budget + (target_w * EMERGENCY_STRETCH).min(spaces as f32 * space_w));
        100.0 * cube(delta / denom)
    } else {
        100.0 * cube(ratio)
    };

    let ending_cost = if is_last && is_continued {
        let shortfall = (LAST_LINE_FILL * target_w - natural).max(0.0);
        let denom = space_w.max((spaces as f32) * space_w * STRETCH_RATIO);
        (100.0 * cube(shortfall / denom)).min(10_000.0)
    } else {
        0.0
    };

    let dir_mult = if delta < 0.0 {
        COMPRESSION_PENALTY
    } else {
        1.0
    };
    Some((
        1.0 + strain * dir_mult + ending_cost,
        fitness_class(unbounded),
    ))
}

fn solve_pass(
    word_widths: &[f32],
    space_w: f32,
    target_w: f32,
    emergency: bool,
    scratch: &mut JustifyScratch,
) -> Option<Vec<BreakRange>> {
    let n = word_widths.len();
    let stride = FITNESS_CLASSES;
    let total_states = (n + 1) * stride;
    scratch.costs.clear();
    scratch.costs.resize(total_states, f32::INFINITY);
    scratch.prev.clear();
    scratch.prev.resize(total_states, usize::MAX);
    scratch.line_w.clear();
    scratch.line_w.resize(total_states, 0.0_f32);

    // Seed position 0 with decent fitness (1).
    scratch.costs[1] = 0.0;

    scratch.prefix.clear();
    scratch.prefix.reserve(n + 1);
    scratch.prefix.push(0.0_f32);
    for &w in word_widths {
        let next = scratch.prefix[scratch.prefix.len() - 1] + w;
        scratch.prefix.push(next);
    }

    for start in 0..n {
        let start_base = start * stride;
        let reachable = (0..stride).any(|f| scratch.costs[start_base + f].is_finite());
        if !reachable {
            continue;
        }
        let is_continued = start > 0;

        for end in (start + 1)..=n {
            let spaces = end - start - 1;
            let words_sum = scratch.prefix[end] - scratch.prefix[start];
            let natural = words_sum + (spaces as f32) * space_w;
            let min_possible = words_sum + (spaces as f32) * space_w * (1.0 - SHRINK_RATIO);
            let is_last = end == n;

            // Even maximally shrunk spaces exceed the target width.
            if min_possible > target_w + 0.01 && !(emergency && spaces == 0) {
                break;
            }

            let Some((base_demerits, fit)) = line_cost(
                natural,
                spaces,
                space_w,
                target_w,
                is_last,
                is_continued,
                emergency,
            ) else {
                continue;
            };

            let target_idx = end * stride + fit;
            for src_fit in 0..stride {
                let src_idx = start_base + src_fit;
                let src_cost = scratch.costs[src_idx];
                if !src_cost.is_finite() {
                    continue;
                }
                let adj = if is_continued && src_fit.abs_diff(fit) > 1 {
                    ADJACENT_PENALTY
                } else {
                    0.0
                };
                let total = src_cost + base_demerits + adj;
                if total < scratch.costs[target_idx] {
                    scratch.costs[target_idx] = total;
                    scratch.prev[target_idx] = src_idx;
                    scratch.line_w[target_idx] = natural;
                }
            }
        }
    }

    let end_base = n * stride;
    let mut best_state = usize::MAX;
    let mut best_cost = f32::INFINITY;
    for f in 0..stride {
        let idx = end_base + f;
        if scratch.costs[idx] < best_cost {
            best_cost = scratch.costs[idx];
            best_state = idx;
        }
    }
    if best_state == usize::MAX {
        return None;
    }

    let mut out = Vec::new();
    let mut cur = best_state;
    while cur / stride > 0 {
        let p = scratch.prev[cur];
        if p == usize::MAX {
            return None;
        }
        out.push(BreakRange {
            start_word: p / stride,
            end_word: cur / stride - 1,
            width: scratch.line_w[cur],
        });
        cur = p;
    }
    out.reverse();
    Some(out)
}

/// Computes globally balanced line breaks for justified monospace text, reusing `scratch` buffers.
/// Falls back to emergency stretch if strict `(shrink, stretch)` limits are infeasible.
pub fn break_lines_balanced_with_scratch(
    word_widths: &[f32],
    space_w: f32,
    target_w: f32,
    scratch: &mut JustifyScratch,
) -> Vec<BreakRange> {
    if word_widths.is_empty() {
        return Vec::new();
    }
    if let Some(lines) = solve_pass(word_widths, space_w, target_w, false, scratch) {
        return lines;
    }
    solve_pass(word_widths, space_w, target_w, true, scratch).unwrap_or_else(|| {
        // Unreachable in practice, kept as a safe last-resort single-word-per-line fallback.
        word_widths
            .iter()
            .enumerate()
            .map(|(i, &w)| BreakRange {
                start_word: i,
                end_word: i,
                width: w,
            })
            .collect()
    })
}

/// Clamped per-space delta for a justified non-last line (positive stretches, negative shrinks).
pub fn balanced_space_add(line_width: f32, target_w: f32, num_spaces: usize, space_w: f32) -> f32 {
    if num_spaces == 0 {
        return 0.0;
    }
    let raw = (target_w - line_width) / num_spaces as f32;
    raw.max(-space_w * SHRINK_RATIO)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn break_lines_balanced(word_widths: &[f32], space_w: f32, target_w: f32) -> Vec<BreakRange> {
        let mut scratch = JustifyScratch::default();
        break_lines_balanced_with_scratch(word_widths, space_w, target_w, &mut scratch)
    }

    fn greedy_max_gap(word_widths: &[f32], space_w: f32, target_w: f32) -> f32 {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut w = 0.0_f32;
        for (i, &ww) in word_widths.iter().enumerate() {
            if i == start {
                w = ww;
            } else if w + space_w + ww <= target_w {
                w += space_w + ww;
            } else {
                lines.push((start, i - 1, w));
                start = i;
                w = ww;
            }
        }
        lines.push((start, word_widths.len() - 1, w));
        lines
            .iter()
            .take(lines.len().saturating_sub(1))
            .map(|&(s, e, lw)| {
                let sp = e.saturating_sub(s);
                if sp > 0 {
                    (target_w - lw) / sp as f32
                } else {
                    0.0
                }
            })
            .fold(0.0_f32, |a, b| a.max(b))
    }

    #[test]
    fn knuth_plass_should_beat_greedy_on_uneven_words() {
        let space = 10.0;
        let words = [30.0, 50.0, 40.0, 80.0, 30.0, 90.0, 40.0, 40.0, 30.0, 20.0];
        let target = 180.0;
        let greedy_gap = greedy_max_gap(&words, space, target);
        let kp = break_lines_balanced(&words, space, target);
        assert!(kp.len() >= 2);
        let kp_max_gap = kp
            .iter()
            .take(kp.len().saturating_sub(1))
            .map(|l| balanced_space_add(l.width, target, l.end_word - l.start_word, space).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            kp_max_gap <= greedy_gap,
            "expected balanced max |delta| {kp_max_gap} <= greedy {greedy_gap}"
        );
    }

    #[test]
    fn knuth_plass_should_shrink_space_to_avoid_large_gap() {
        // Total natural width is 204 vs target 200 (4px over across 3 spaces = -1.33px/space, well inside -2.5px limit).
        let space = 10.0;
        let words = [40.0, 40.0, 44.0, 50.0, 60.0, 60.0];
        let kp = break_lines_balanced(&words, space, 200.0);
        let first = kp[0];
        let delta =
            balanced_space_add(first.width, 200.0, first.end_word - first.start_word, space);
        assert!(
            delta < 0.0 && delta >= -space * SHRINK_RATIO,
            "expected slight negative word spacing, got {delta}"
        );
    }

    #[test]
    fn knuth_plass_should_handle_emergency_long_word() {
        let words = [20.0, 300.0, 20.0, 30.0];
        let kp = break_lines_balanced(&words, 10.0, 120.0);
        assert!(!kp.is_empty());
        assert_eq!(kp.first().unwrap().start_word, 0);
        assert_eq!(kp.last().unwrap().end_word, words.len() - 1);
    }
}
