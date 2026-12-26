use std::time::Duration;

use crate::engine::TestMode;
use crate::state::{AppState, Page};
use crate::updater;

pub type SceneEntry = (&'static str, fn(&mut AppState));

pub const SCENES: &[SceneEntry] = &[
    ("typing", |_| {}),
    ("typing-wrap", scene_typing_wrap),
    ("results", scene_results),
    ("stats", scene_stats),
    ("palette", scene_palette),
    ("settings", scene_settings),
    ("settings-about", scene_settings_about),
    ("changelog", scene_changelog),
    ("update-popup", scene_update_popup),
];

fn scene_results(s: &mut AppState) {
    s.config.mode = TestMode::Words;
    s.config.word_limit = 10;
    s.config.punctuation = false;
    s.config.numbers = false;
    s.engine.set_punctuation(false, false);
    s.engine.set_numbers(false, false);
    s.engine.reset(TestMode::Words, 10);
    let t0 = std::time::Instant::now();
    for i in 0..s.engine.words.len() {
        let word = s.engine.words[i].text.to_string();
        let step_ms = (i as u64) * 520;
        for (j, c) in word.chars().enumerate() {
            let ch = if i == 2 && j == 0 { 'x' } else { c };
            s.engine
                .handle_key_at(ch, t0 + Duration::from_millis(step_ms + j as u64 * 70));
        }
        if i + 1 < s.engine.words.len() {
            s.engine
                .handle_key_at(' ', t0 + Duration::from_millis(step_ms + 420));
        }
        s.engine.tick_at(t0 + Duration::from_millis(step_ms + 500));
    }
    s.engine.finish_test_at(t0 + Duration::from_millis(5600));
    s.last_result_is_pb = true;
    s.last_result_pb_ref = 72.5;
    s.page = Page::Results;
}

fn scene_typing_wrap(s: &mut AppState) {
    s.engine.reset(TestMode::Words, 50);
    s.refresh_layout();
    let target_word = s.layout_cache.lines.get(2).map_or(10, |l| l.start_word + 1);
    let t0 = std::time::Instant::now();
    for i in 0..target_word.min(s.engine.words.len()) {
        let word = s.engine.words[i].text.to_string();
        let step_ms = (i as u64) * 400;
        for (j, c) in word.chars().enumerate() {
            let ch = if i == 3 && j == 1 { 'z' } else { c };
            s.engine
                .handle_key_at(ch, t0 + Duration::from_millis(step_ms + j as u64 * 50));
        }
        s.engine
            .handle_key_at(' ', t0 + Duration::from_millis(step_ms + 320));
    }
    // Type half of the active word plus an extra overflow character on a previous word check
    if let Some(cur) = s.engine.current_word() {
        let half: Vec<char> = cur.text.chars().take(2).collect();
        for c in half {
            s.engine.handle_key(c);
        }
    }
    s.caret_visible = true;
    s.page = Page::Typing;
    s.refresh_layout();
}

fn scene_stats(s: &mut AppState) {
    s.refresh_stats_snapshot();
    s.page = Page::Stats;
}

fn scene_palette(s: &mut AppState) {
    s.palette.open = true;
    s.palette.query.insert("theme");
    s.palette.selected = 0;
}

fn scene_settings(s: &mut AppState) {
    s.page = Page::Settings;
}

fn scene_settings_about(s: &mut AppState) {
    s.settings_ui.category = "about";
    s.page = Page::Settings;
}

fn scene_changelog(s: &mut AppState) {
    s.changelog_open = true;
}

fn scene_update_popup(s: &mut AppState) {
    s.updater.status = updater::UpdateStatus::Available(updater::ReleaseInfo {
        version: "0.2.0".to_owned(),
        tag: "v0.2.0".to_owned(),
        html_url: "https://github.com/fahadshahbaz/pace/releases/tag/v0.2.0".to_owned(),
    });
    s.updater.dismissed = false;
}
