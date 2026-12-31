use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use crate::config::GhostCursorMode;
use crate::engine::{Engine, TIME_LIMITS, TestMode, WORD_LIMITS};

#[derive(Clone, Copy, Debug)]
pub struct TestScope<'a> {
    pub mode: TestMode,
    pub limit: u32,
    pub language: &'a str,
    pub punctuation: bool,
    pub numbers: bool,
}

#[derive(Clone, Debug)]
pub struct TestResultItem {
    pub timestamp: i64,
    pub mode: String,
    pub mode_limit: i32,
    pub wpm: f64,
    pub raw_wpm: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub correct_chars: i32,
    pub incorrect_chars: i32,
    pub extra_chars: i32,
    pub missed_chars: i32,
}

#[derive(Clone, Debug)]
pub struct PersonalBestItem {
    pub mode: &'static str,
    pub mode_limit: i32,
    pub wpm: f64,
    pub accuracy: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DetailedOverview {
    pub total_tests: i32,
    pub total_time_secs: f64,
    pub total_words_typed: i64,
    pub current_streak_days: i32,
    pub best_streak_days: i32,
    pub best_wpm: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MomentumStats {
    pub best_wpm: f64,
    pub avg_wpm: f64,
    pub recent_wpm: f64,
    pub best_raw: f64,
    pub avg_raw: f64,
    pub recent_raw: f64,
    pub best_acc: f64,
    pub avg_acc: f64,
    pub recent_acc: f64,
    pub best_con: f64,
    pub avg_con: f64,
    pub recent_con: f64,
    pub total_completed: i32,
}

#[derive(Clone, Debug)]
pub struct DayActivityItem {
    pub date_str: String,
    pub count: i32,
    pub day_of_week: usize,
    pub week_index: usize,
    pub is_future: bool,
    pub month: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedResult {
    pub is_pb: bool,
    pub prev_best_wpm: f64,
}

#[derive(Clone, Debug, Default)]
pub struct StatsSnapshot {
    pub overview: DetailedOverview,
    pub momentum: MomentumStats,
    pub personal_bests: Vec<PersonalBestItem>,
    pub activity: Vec<DayActivityItem>,
    pub period_tests: i32,
    pub history: Vec<TestResultItem>,
    pub total_filtered: i32,
}

pub struct StatsStore {
    conn: Option<Connection>,
    last_error: Option<String>,
}

macro_rules! standard_result_filter {
    () => {
        "((mode = 'words' AND mode_limit >= 10) OR (mode = 'time' AND mode_limit >= 15))"
    };
}

const STANDARD_RESULT_FILTER: &str = standard_result_filter!();
const ACTIVITY_TZ_BUFFER_SECS: i64 = 2 * 86_400;
const DAILY_ACTIVITY_SQL: &str = "SELECT date(timestamp, 'unixepoch', 'localtime') AS day, COUNT(*) \
     FROM test_results \
     WHERE timestamp >= ?1 \
     GROUP BY day \
     HAVING day >= ?2;";
const PERSONAL_BESTS_SQL: &str = "SELECT mode, mode_limit, wpm, accuracy FROM (\
     SELECT mode, mode_limit, wpm, accuracy, \
     ROW_NUMBER() OVER (PARTITION BY mode, mode_limit ORDER BY wpm DESC, accuracy DESC, id ASC) as rn \
     FROM test_results \
     WHERE language = ?1 AND punctuation = ?2 AND numbers = ?3) WHERE rn = 1;";

impl StatsStore {
    pub fn default_path() -> PathBuf {
        crate::paths::pace_data_dir().join("pace.db")
    }

    pub fn open_default() -> Self {
        let path = Self::default_path();
        if let Some(parent) = path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            let msg = format!(
                "Failed to create data directory {}: {err}",
                parent.display()
            );
            eprintln!("pace: {msg}");
            return Self {
                conn: None,
                last_error: Some(msg),
            };
        }
        Self::open_at(path)
    }

    pub fn open_at(path: PathBuf) -> Self {
        match Connection::open(&path) {
            Ok(conn) => match init_schema(&conn) {
                Ok(()) => Self {
                    conn: Some(conn),
                    last_error: None,
                },
                Err(err) => {
                    let msg = format!("Database migration failed: {err}");
                    eprintln!("pace: {msg}");
                    Self {
                        conn: None,
                        last_error: Some(msg),
                    }
                }
            },
            Err(err) => {
                let msg = format!("Failed to open database {}: {err}", path.display());
                eprintln!("pace: {msg}");
                Self {
                    conn: None,
                    last_error: Some(msg),
                }
            }
        }
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    #[cfg(test)]
    pub fn open_memory() -> Self {
        match Connection::open_in_memory() {
            Ok(conn) => match init_schema(&conn) {
                Ok(()) => Self {
                    conn: Some(conn),
                    last_error: None,
                },
                Err(err) => Self {
                    conn: None,
                    last_error: Some(err.to_string()),
                },
            },
            Err(err) => Self {
                conn: None,
                last_error: Some(err.to_string()),
            },
        }
    }

    fn require_conn(&self) -> Result<&Connection, String> {
        self.conn.as_ref().ok_or_else(|| {
            self.last_error
                .clone()
                .unwrap_or_else(|| "Database unavailable".to_owned())
        })
    }

    pub fn record_result(&self, engine: &Engine) -> Result<RecordedResult, String> {
        let conn = self.require_conn()?;
        let mode_str = engine.mode.as_str();
        let limit = engine.mode_limit as i32;
        let wpm = engine.net_wpm();
        let raw_wpm = engine.raw_wpm();
        let accuracy = engine.accuracy();
        let consistency = engine.consistency();
        let elapsed = engine.elapsed_seconds();
        let chars = engine.character_breakdown();
        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0i64, |d| d.as_secs() as i64);
        let punc = i32::from(engine.punctuation_enabled);
        let num = i32::from(engine.numbers_enabled);

        let mut max_stmt = conn
            .prepare_cached(
                "SELECT MAX(wpm) FROM test_results WHERE mode = ?1 AND mode_limit = ?2 AND language = ?3 AND punctuation = ?4 AND numbers = ?5;",
            )
            .map_err(|e| format!("Failed to prepare personal best query: {e}"))?;
        let prev_max: f64 = max_stmt
            .query_row(
                params![mode_str, limit, engine.language, punc, num],
                |row| row.get::<_, Option<f64>>(0),
            )
            .map_err(|e| format!("Failed to read personal best: {e}"))?
            .unwrap_or(0.0);

        let is_pb = wpm > 0.0 && (prev_max <= 0.0 || wpm > prev_max);

        let mut insert_stmt = conn
            .prepare_cached(
                "INSERT INTO test_results \
                 (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15);",
            )
            .map_err(|e| format!("Failed to prepare save test result query: {e}"))?;
        insert_stmt
            .execute(params![
                now_sec,
                mode_str,
                limit,
                engine.language,
                wpm,
                raw_wpm,
                accuracy,
                consistency,
                elapsed,
                chars.correct as i32,
                chars.incorrect as i32,
                chars.extra as i32,
                chars.missed as i32,
                punc,
                num,
            ])
            .map_err(|e| format!("Failed to save test result: {e}"))?;

        Ok(RecordedResult {
            is_pb,
            prev_best_wpm: prev_max,
        })
    }

    pub fn ghost_cursor_wpm(
        &self,
        target_mode: GhostCursorMode,
        custom_wpm: u32,
        scope: TestScope<'_>,
    ) -> f64 {
        match target_mode {
            GhostCursorMode::Off => 0.0,
            GhostCursorMode::Custom => f64::from(custom_wpm),
            GhostCursorMode::Pb => {
                let Ok(conn) = self.require_conn() else {
                    return 0.0;
                };
                let Ok(mut stmt) = conn.prepare_cached(
                    "SELECT MAX(wpm) FROM test_results \
                     WHERE mode = ?1 AND mode_limit = ?2 AND language = ?3 AND punctuation = ?4 AND numbers = ?5;",
                ) else {
                    return 0.0;
                };
                stmt.query_row(
                    params![
                        scope.mode.as_str(),
                        scope.limit as i32,
                        scope.language,
                        i32::from(scope.punctuation),
                        i32::from(scope.numbers)
                    ],
                    |row| row.get::<_, Option<f64>>(0),
                )
                .ok()
                .flatten()
                .unwrap_or(0.0)
            }
            GhostCursorMode::Average => {
                let Ok(conn) = self.require_conn() else {
                    return 0.0;
                };
                let Ok(mut stmt) = conn.prepare_cached(concat!(
                    "SELECT AVG(wpm) FROM (SELECT wpm FROM test_results WHERE ",
                    standard_result_filter!(),
                    " ORDER BY id DESC LIMIT 10);"
                )) else {
                    return 0.0;
                };
                stmt.query_row([], |row| row.get::<_, Option<f64>>(0))
                    .ok()
                    .flatten()
                    .unwrap_or(0.0)
            }
            GhostCursorMode::Daily => {
                let Ok(conn) = self.require_conn() else {
                    return 0.0;
                };
                let since = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0i64, |d| d.as_secs() as i64)
                    .saturating_sub(86_400);
                let Ok(mut stmt) = conn.prepare_cached(concat!(
                    "SELECT MAX(wpm) FROM test_results WHERE ",
                    standard_result_filter!(),
                    " AND timestamp >= ?1;"
                )) else {
                    return 0.0;
                };
                stmt.query_row(params![since], |row| row.get::<_, Option<f64>>(0))
                    .ok()
                    .flatten()
                    .unwrap_or(0.0)
            }
            GhostCursorMode::Last => {
                let Ok(conn) = self.require_conn() else {
                    return 0.0;
                };
                let Ok(mut stmt) = conn.prepare_cached(concat!(
                    "SELECT wpm FROM test_results WHERE ",
                    standard_result_filter!(),
                    " ORDER BY id DESC LIMIT 1;"
                )) else {
                    return 0.0;
                };
                stmt.query_row([], |row| row.get::<_, f64>(0))
                    .ok()
                    .unwrap_or(0.0)
            }
        }
    }

    pub fn snapshot_for(
        &self,
        filter_mode: &str,
        history_limit: usize,
        language: &str,
        punctuation: bool,
        numbers: bool,
    ) -> Result<StatsSnapshot, String> {
        let overview = self.detailed_overview()?;
        let momentum = self.momentum_stats()?;
        let personal_bests = self.personal_bests_for(language, punctuation, numbers)?;
        let (activity, period_tests) = self.daily_activity(52)?;
        let (history, total_filtered) = self.filtered_results(filter_mode, history_limit, 0)?;
        Ok(StatsSnapshot {
            overview,
            momentum,
            personal_bests,
            activity,
            period_tests,
            history,
            total_filtered,
        })
    }

    pub fn detailed_overview(&self) -> Result<DetailedOverview, String> {
        let conn = self.require_conn()?;
        let mut overview_stmt = conn
            .prepare_cached(
                "SELECT COUNT(*), SUM(elapsed_seconds), SUM(correct_chars) FROM test_results;",
            )
            .map_err(|e| format!("Failed to prepare overview stats query: {e}"))?;
        let mut o = overview_stmt
            .query_row([], |row| {
                Ok(DetailedOverview {
                    total_tests: row.get::<_, i32>(0)?,
                    total_time_secs: row.get::<_, Option<f64>>(1)?.unwrap_or(0.0),
                    total_words_typed: row.get::<_, Option<i64>>(2)?.unwrap_or(0) / 5,
                    ..DetailedOverview::default()
                })
            })
            .map_err(|e| format!("Failed to read overview stats: {e}"))?;
        let best_wpm_sql =
            format!("SELECT MAX(wpm) FROM test_results WHERE {STANDARD_RESULT_FILTER};");
        let mut best_stmt = conn
            .prepare_cached(&best_wpm_sql)
            .map_err(|e| format!("Failed to prepare best WPM query: {e}"))?;
        o.best_wpm = best_stmt
            .query_row([], |row| row.get::<_, Option<f64>>(0))
            .map_err(|e| format!("Failed to read best WPM: {e}"))?
            .unwrap_or(0.0);
        let (cur, best) = self.calculate_streaks()?;
        o.current_streak_days = cur;
        o.best_streak_days = best;
        Ok(o)
    }

    pub fn momentum_stats(&self) -> Result<MomentumStats, String> {
        let conn = self.require_conn()?;
        let agg_sql = format!(
            "SELECT COUNT(*), MAX(wpm), AVG(wpm), MAX(raw_wpm), AVG(raw_wpm), \
             MAX(accuracy), AVG(accuracy), MAX(consistency), AVG(consistency) \
             FROM test_results WHERE {STANDARD_RESULT_FILTER};"
        );
        let mut agg_stmt = conn
            .prepare_cached(&agg_sql)
            .map_err(|e| format!("Failed to prepare momentum stats query: {e}"))?;
        let mut m = agg_stmt
            .query_row([], |row| {
                let count: i32 = row.get(0)?;
                if count == 0 {
                    return Ok(MomentumStats::default());
                }
                Ok(MomentumStats {
                    total_completed: count,
                    best_wpm: row.get::<_, Option<f64>>(1)?.unwrap_or(0.0),
                    avg_wpm: row.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
                    best_raw: row.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                    avg_raw: row.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                    best_acc: row.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
                    avg_acc: row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                    best_con: row.get::<_, Option<f64>>(7)?.unwrap_or(0.0),
                    avg_con: row.get::<_, Option<f64>>(8)?.unwrap_or(0.0),
                    ..MomentumStats::default()
                })
            })
            .map_err(|e| format!("Failed to read momentum stats: {e}"))?;

        let recent_sql = format!(
            "SELECT AVG(wpm), AVG(raw_wpm), AVG(accuracy), AVG(consistency) FROM \
             (SELECT wpm, raw_wpm, accuracy, consistency FROM test_results \
              WHERE {STANDARD_RESULT_FILTER} ORDER BY id DESC LIMIT 10);"
        );
        if m.total_completed > 0 {
            let mut recent_stmt = conn
                .prepare_cached(&recent_sql)
                .map_err(|e| format!("Failed to prepare recent stats query: {e}"))?;
            let (rw, rr, ra, rc) = recent_stmt
                .query_row([], |row| {
                    Ok((
                        row.get::<_, Option<f64>>(0)?.unwrap_or(0.0),
                        row.get::<_, Option<f64>>(1)?.unwrap_or(0.0),
                        row.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
                        row.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                    ))
                })
                .map_err(|e| format!("Failed to read recent stats: {e}"))?;
            m.recent_wpm = rw;
            m.recent_raw = rr;
            m.recent_acc = ra;
            m.recent_con = rc;
        }
        Ok(m)
    }

    pub fn personal_bests_for(
        &self,
        language: &str,
        punctuation: bool,
        numbers: bool,
    ) -> Result<Vec<PersonalBestItem>, String> {
        let conn = self.require_conn()?;
        let mut map: HashMap<(String, i32), (f64, f64)> = HashMap::new();
        let mut stmt = conn
            .prepare_cached(PERSONAL_BESTS_SQL)
            .map_err(|e| format!("Failed to prepare personal bests query: {e}"))?;
        let rows = stmt
            .query_map(
                params![language, i32::from(punctuation), i32::from(numbers)],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i32>(1)?,
                        row.get::<_, f64>(2)?,
                        row.get::<_, f64>(3)?,
                    ))
                },
            )
            .map_err(|e| format!("Failed to query personal bests: {e}"))?;
        for row in rows {
            let r = row.map_err(|e| format!("Failed to read personal best row: {e}"))?;
            map.insert((r.0, r.1), (r.2, r.3));
        }

        let mut out = Vec::with_capacity(WORD_LIMITS.len() + TIME_LIMITS.len());
        for limit in WORD_LIMITS {
            let (wpm, accuracy) = map
                .get(&("words".to_owned(), limit as i32))
                .copied()
                .unwrap_or((0.0, 0.0));
            out.push(PersonalBestItem {
                mode: "words",
                mode_limit: limit as i32,
                wpm,
                accuracy,
            });
        }
        for limit in TIME_LIMITS {
            let (wpm, accuracy) = map
                .get(&("time".to_owned(), limit as i32))
                .copied()
                .unwrap_or((0.0, 0.0));
            out.push(PersonalBestItem {
                mode: "time",
                mode_limit: limit as i32,
                wpm,
                accuracy,
            });
        }
        Ok(out)
    }

    pub fn filtered_results(
        &self,
        filter_mode: &str,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<TestResultItem>, i32), String> {
        let conn = self.require_conn()?;
        let (count_sql, query_sql, filtered_mode) = match filter_mode {
            "words" | "time" | "zen" => (
                "SELECT COUNT(*) FROM test_results WHERE mode = ?1;",
                "SELECT timestamp, mode, mode_limit, wpm, raw_wpm, accuracy, consistency, \
                 correct_chars, incorrect_chars, extra_chars, missed_chars \
                 FROM test_results WHERE mode = ?1 ORDER BY id DESC LIMIT ?2 OFFSET ?3;",
                Some(filter_mode),
            ),
            _ => (
                "SELECT COUNT(*) FROM test_results;",
                "SELECT timestamp, mode, mode_limit, wpm, raw_wpm, accuracy, consistency, \
                 correct_chars, incorrect_chars, extra_chars, missed_chars \
                 FROM test_results ORDER BY id DESC LIMIT ?1 OFFSET ?2;",
                None,
            ),
        };

        let mut count_stmt = conn
            .prepare_cached(count_sql)
            .map_err(|e| format!("Failed to prepare history count query: {e}"))?;
        let total: i32 = match filtered_mode {
            Some(m) => count_stmt.query_row([m], |r| r.get(0)),
            None => count_stmt.query_row([], |r| r.get(0)),
        }
        .map_err(|e| format!("Failed to count test history: {e}"))?;

        let mapper = |row: &rusqlite::Row<'_>| {
            Ok(TestResultItem {
                timestamp: row.get(0)?,
                mode: row.get(1)?,
                mode_limit: row.get(2)?,
                wpm: row.get(3)?,
                raw_wpm: row.get(4)?,
                accuracy: row.get(5)?,
                consistency: row.get(6)?,
                correct_chars: row.get(7)?,
                incorrect_chars: row.get(8)?,
                extra_chars: row.get(9)?,
                missed_chars: row.get(10)?,
            })
        };

        let mut list = Vec::new();
        let mut stmt = conn
            .prepare_cached(query_sql)
            .map_err(|e| format!("Failed to prepare history query: {e}"))?;
        let rows = match filtered_mode {
            Some(m) => stmt.query_map(params![m, limit as i64, offset as i64], mapper),
            None => stmt.query_map(params![limit as i64, offset as i64], mapper),
        }
        .map_err(|e| format!("Failed to query test history: {e}"))?;
        for row in rows {
            list.push(row.map_err(|e| format!("Failed to read history row: {e}"))?);
        }
        Ok((list, total))
    }

    pub fn daily_activity(&self, num_weeks: usize) -> Result<(Vec<DayActivityItem>, i32), String> {
        let conn = self.require_conn()?;
        let today = today_local_ymd();
        let today_days = days_from_civil(today.0, today.1, today.2);
        // 1970-01-01 was Thursday (index 3 when Mon=0..Sun=6)
        let dow_today = (today_days + 3).rem_euclid(7);
        let grid_end = today_days + (6 - dow_today);
        let total_days = (num_weeks * 7) as i64;
        let grid_start = grid_end - (total_days - 1);
        let (sy, sm, sd) = civil_from_days(grid_start);
        let start_str = format!("{sy:04}-{sm:02}-{sd:02}");
        let min_ts = grid_start
            .saturating_mul(86_400)
            .saturating_sub(ACTIVITY_TZ_BUFFER_SECS);

        let mut counts: HashMap<String, i32> = HashMap::new();
        let mut period_total = 0;
        let mut stmt = conn
            .prepare_cached(DAILY_ACTIVITY_SQL)
            .map_err(|e| format!("Failed to prepare activity query: {e}"))?;
        let rows = stmt
            .query_map(params![min_ts, start_str], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?))
            })
            .map_err(|e| format!("Failed to query activity: {e}"))?;
        for row in rows {
            let (day, cnt) = row.map_err(|e| format!("Failed to read activity row: {e}"))?;
            period_total += cnt;
            counts.insert(day, cnt);
        }

        let mut items = Vec::with_capacity(num_weeks * 7);
        for w in 0..num_weeks {
            for dow in 0..7 {
                let d = grid_start + (w * 7 + dow) as i64;
                let (y, m, day) = civil_from_days(d);
                let date_str = format!("{y:04}-{m:02}-{day:02}");
                let count = counts.get(&date_str).copied().unwrap_or(0);
                items.push(DayActivityItem {
                    date_str,
                    count,
                    day_of_week: dow,
                    week_index: w,
                    is_future: d > today_days,
                    month: m,
                });
            }
        }
        Ok((items, period_total))
    }

    fn calculate_streaks(&self) -> Result<(i32, i32), String> {
        let conn = self.require_conn()?;
        let mut day_nums = Vec::new();
        let mut stmt = conn
            .prepare_cached(
                "SELECT DISTINCT date(timestamp, 'unixepoch', 'localtime') AS day \
                 FROM test_results ORDER BY day ASC;",
            )
            .map_err(|e| format!("Failed to prepare streak query: {e}"))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| format!("Failed to query streaks: {e}"))?;
        while let Some(row) = rows
            .next()
            .map_err(|e| format!("Failed to read streak row: {e}"))?
        {
            let s = row
                .get_ref(0)
                .and_then(|v| v.as_str().map_err(rusqlite::Error::from))
                .map_err(|e| format!("Failed to read streak row: {e}"))?;
            if let Some((y, m, d)) = parse_iso_date(s) {
                day_nums.push(days_from_civil(y, m, d));
            }
        }
        if day_nums.is_empty() {
            return Ok((0, 0));
        }

        let mut max_s = 1;
        let mut cur_s = 1;
        for pair in day_nums.windows(2) {
            if pair[1] == pair[0] + 1 {
                cur_s += 1;
                max_s = max_s.max(cur_s);
            } else if pair[1] != pair[0] {
                cur_s = 1;
            }
        }

        let (ty, tm, td) = today_local_ymd();
        let today = days_from_civil(ty, tm, td);
        let latest = *day_nums.last().unwrap_or(&0);
        if latest != today && latest != today - 1 {
            return Ok((0, max_s));
        }

        let mut active = 1;
        let mut expected = latest - 1;
        for &d in day_nums.iter().rev().skip(1) {
            if d == expected {
                active += 1;
                expected -= 1;
            } else if d == expected + 1 {
                continue;
            } else {
                break;
            }
        }
        Ok((active, max_s.max(active)))
    }

    pub fn export_csv(&self) -> Result<(PathBuf, usize), String> {
        self.require_conn()?;
        let dl_dir = crate::paths::downloads_dir().unwrap_or_else(|| PathBuf::from("."));
        fs::create_dir_all(&dl_dir).map_err(|e| {
            format!(
                "Failed to create export directory {}: {e}",
                dl_dir.display()
            )
        })?;

        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0i64, |d| d.as_secs() as i64);
        let stamp = format_local_timestamp(now_sec, "%Y%m%d_%H%M%S");
        let path = dl_dir.join(format!("pace_stats_{stamp}.csv"));
        let count = self.export_csv_to(&path)?;
        Ok((path, count))
    }

    pub fn export_csv_to(&self, path: &std::path::Path) -> Result<usize, String> {
        let conn = self.require_conn()?;
        let write_res = (|| -> Result<usize, String> {
            let file = File::create(path).map_err(|e| e.to_string())?;
            let mut writer = BufWriter::new(file);
            writeln!(
                writer,
                "id,timestamp,date,mode,mode_limit,language,punctuation,numbers,wpm,raw_wpm,accuracy,consistency,elapsed_seconds,correct_chars,incorrect_chars,extra_chars,missed_chars"
            )
            .map_err(|e| e.to_string())?;

            let mut count = 0usize;
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, timestamp, mode, mode_limit, language, punctuation, numbers, \
                     wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, \
                     incorrect_chars, extra_chars, missed_chars FROM test_results ORDER BY id ASC;",
                )
                .map_err(|e| e.to_string())?;
            let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
            while let Some(r) = rows
                .next()
                .map_err(|e| format!("Failed to read export row: {e}"))?
            {
                let id: i64 = r
                    .get(0)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let timestamp: i64 = r
                    .get(1)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let mode = r
                    .get_ref(2)
                    .and_then(|v| v.as_str().map_err(rusqlite::Error::from))
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let mode_limit: i32 = r
                    .get(3)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let language = r
                    .get_ref(4)
                    .and_then(|v| v.as_str().map_err(rusqlite::Error::from))
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let punctuation: i32 = r
                    .get(5)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let numbers: i32 = r
                    .get(6)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let wpm: f64 = r
                    .get(7)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let raw_wpm: f64 = r
                    .get(8)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let accuracy: f64 = r
                    .get(9)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let consistency: f64 = r
                    .get(10)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let elapsed_seconds: f64 = r
                    .get(11)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let correct_chars: i32 = r
                    .get(12)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let incorrect_chars: i32 = r
                    .get(13)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let extra_chars: i32 = r
                    .get(14)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;
                let missed_chars: i32 = r
                    .get(15)
                    .map_err(|e| format!("Failed to read export row: {e}"))?;

                let date_str = format_local_timestamp(timestamp, "%Y-%m-%d %H:%M:%S");
                (|| -> std::io::Result<()> {
                    write!(writer, "{id},{timestamp},")?;
                    write_csv_field(&mut writer, &date_str)?;
                    writer.write_all(b",")?;
                    write_csv_field(&mut writer, mode)?;
                    write!(writer, ",{mode_limit},")?;
                    write_csv_field(&mut writer, language)?;
                    writeln!(
                        writer,
                        ",{punctuation},{numbers},{wpm:.2},{raw_wpm:.2},{accuracy:.2},{consistency:.2},{elapsed_seconds:.2},{correct_chars},{incorrect_chars},{extra_chars},{missed_chars}"
                    )
                })()
                .map_err(|e| e.to_string())?;
                count += 1;
            }
            writer.flush().map_err(|e| e.to_string())?;
            Ok(count)
        })();
        if write_res.is_err() {
            let _ = fs::remove_file(path);
        }
        write_res
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let conn = self.require_conn()?;
        conn.execute("DELETE FROM test_results;", [])
            .map_err(|e| format!("Failed to clear history: {e}"))?;
        Ok(())
    }
}

fn write_csv_field(w: &mut impl Write, field: &str) -> std::io::Result<()> {
    let needs_prefix = matches!(
        field.as_bytes().first(),
        Some(b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r')
    );
    if needs_prefix {
        w.write_all(b"\"'")?;
    } else {
        w.write_all(b"\"")?;
    }
    let bytes = field.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'"' {
            if i > start {
                w.write_all(&bytes[start..i])?;
            }
            w.write_all(b"\"\"")?;
            start = i + 1;
        }
    }
    if start < bytes.len() {
        w.write_all(&bytes[start..])?;
    }
    w.write_all(b"\"")
}

#[cfg(test)]
fn csv_escape_field(field: &str) -> String {
    let mut buf = Vec::with_capacity(field.len() + 3);
    let _ = write_csv_field(&mut buf, field);
    String::from_utf8(buf).unwrap_or_default()
}

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         CREATE TABLE IF NOT EXISTS test_results (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             timestamp INTEGER NOT NULL,
             mode TEXT NOT NULL,
             mode_limit INTEGER NOT NULL,
             language TEXT NOT NULL,
             wpm REAL NOT NULL,
             raw_wpm REAL NOT NULL,
             accuracy REAL NOT NULL,
             consistency REAL NOT NULL,
             elapsed_seconds REAL NOT NULL,
             correct_chars INTEGER NOT NULL,
             incorrect_chars INTEGER NOT NULL,
             extra_chars INTEGER NOT NULL,
             missed_chars INTEGER NOT NULL,
             punctuation INTEGER NOT NULL DEFAULT 0,
             numbers INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX IF NOT EXISTS idx_results_timestamp ON test_results (timestamp);
         DROP INDEX IF EXISTS idx_results_mode;",
    )?;
    ensure_modifier_columns(conn)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_results_mode_lang_mods \
         ON test_results (mode, mode_limit, language, punctuation, numbers);
         CREATE INDEX IF NOT EXISTS idx_results_lang_mods_mode \
         ON test_results (language, punctuation, numbers, mode, mode_limit, wpm DESC, accuracy DESC);",
    )?;
    Ok(())
}

fn ensure_modifier_columns(conn: &Connection) -> rusqlite::Result<()> {
    let mut has_punctuation = false;
    let mut has_numbers = false;
    {
        let mut stmt = conn.prepare("PRAGMA table_info(test_results);")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            match row.get_ref(1)?.as_str()? {
                "punctuation" => has_punctuation = true,
                "numbers" => has_numbers = true,
                _ => {}
            }
        }
    }
    if !has_punctuation {
        conn.execute_batch(
            "ALTER TABLE test_results ADD COLUMN punctuation INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    if !has_numbers {
        conn.execute_batch(
            "ALTER TABLE test_results ADD COLUMN numbers INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    Ok(())
}

pub fn parse_iso_date(date_str: &str) -> Option<(i32, u32, u32)> {
    if date_str.len() != 10 {
        return None;
    }
    let y = date_str.get(0..4)?.parse().ok()?;
    let m = date_str.get(5..7)?.parse().ok()?;
    let d = date_str.get(8..10)?.parse().ok()?;
    Some((y, m, d))
}

/// Howard Hinnant's civil-from-days / days-from-civil algorithms (UTC/local calendar arithmetic).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from(m) + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

fn local_tm(unix_secs: i64) -> libc::tm {
    let t = unix_secs as libc::time_t;
    let mut out = std::mem::MaybeUninit::<libc::tm>::zeroed();
    #[cfg(unix)]
    // SAFETY: `t` is a valid stack time_t and `out` is valid writable storage for libc::tm.
    unsafe {
        libc::localtime_r(&t, out.as_mut_ptr());
        out.assume_init()
    }
    #[cfg(windows)]
    // SAFETY: `t` is a valid stack time_t and `out` is valid writable storage for libc::tm.
    unsafe {
        libc::localtime_s(out.as_mut_ptr(), &t);
        out.assume_init()
    }
}

pub fn today_local_ymd() -> (i32, u32, u32) {
    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0i64, |d| d.as_secs() as i64);
    let tm = local_tm(now_sec);
    (
        tm.tm_year + 1900,
        (tm.tm_mon + 1).max(1) as u32,
        tm.tm_mday.max(1) as u32,
    )
}

pub fn format_local_short(unix_secs: i64) -> String {
    format_local_timestamp(unix_secs, "%b %d, %H:%M")
}

pub fn format_local_timestamp(unix_secs: i64, fmt: &str) -> String {
    #[cfg(unix)]
    use libc::strftime;
    #[cfg(windows)]
    unsafe extern "C" {
        fn strftime(
            s: *mut libc::c_char,
            max: usize,
            format: *const libc::c_char,
            tm: *const libc::tm,
        ) -> usize;
    }

    let tm = local_tm(unix_secs);
    let c_fmt = match std::ffi::CString::new(fmt) {
        Ok(c) => c,
        Err(_) => return unix_secs.to_string(),
    };
    let mut buf = [0u8; 64];
    // SAFETY: `buf` is a writable 64-byte buffer, `c_fmt` is NUL-terminated, and `tm` is initialized.
    let len = unsafe {
        strftime(
            buf.as_mut_ptr().cast::<libc::c_char>(),
            buf.len(),
            c_fmt.as_ptr(),
            &tm,
        )
    };
    String::from_utf8_lossy(&buf[..len]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::TestMode;
    use std::env;
    use std::time::{Duration, Instant};

    #[test]
    fn civil_date_roundtrip_should_match() {
        let days = days_from_civil(2026, 12, 18);
        assert_eq!(civil_from_days(days), (2026, 12, 18));
    }

    #[test]
    fn record_result_should_detect_personal_best() {
        let store = StatsStore::open_memory();
        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 2);
        let t0 = Instant::now();
        let w0 = engine.words[0].text.to_string();
        let w1 = engine.words[1].text.to_string();
        for c in w0.chars() {
            engine.handle_key_at(c, t0);
        }
        engine.handle_key_at(' ', t0 + Duration::from_secs(1));
        for c in w1.chars() {
            engine.handle_key_at(c, t0 + Duration::from_secs(2));
        }
        let first = store.record_result(&engine).unwrap();
        assert!(first.is_pb);
        assert_eq!(first.prev_best_wpm, 0.0);
        let second = store.record_result(&engine).unwrap();
        assert!(!second.is_pb);
        assert!((second.prev_best_wpm - engine.net_wpm()).abs() < 1e-6);
        assert_eq!(store.detailed_overview().unwrap().total_tests, 2);
    }

    #[test]
    fn filtered_results_should_include_and_filter_zen_mode() {
        let store = StatsStore::open_memory();
        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Zen, 0);
        let t0 = Instant::now();
        for s in 0..16u64 {
            for i in 0..5u64 {
                engine.handle_key_at('a', t0 + Duration::from_millis(s * 1000 + i * 180));
            }
            engine.tick_at(t0 + Duration::from_secs(s + 1));
        }
        assert!(engine.finish_zen_at(t0 + Duration::from_secs(16)));
        assert_eq!(engine.zen_invalid_reason(), None);

        let rec = store.record_result(&engine).unwrap();
        assert!(rec.is_pb);
        let (zen_rows, total) = store.filtered_results("zen", 10, 0).unwrap();
        assert_eq!(total, 1);
        assert_eq!(zen_rows[0].mode, "zen");
        assert_eq!(zen_rows[0].mode_limit, 0);
    }

    #[test]
    fn daily_activity_should_use_timestamp_index_and_respect_local_date_boundaries() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        let (ty, tm, td) = today_local_ymd();
        let today_days = days_from_civil(ty, tm, td);
        let dow_today = (today_days + 3).rem_euclid(7);
        let grid_end = today_days + (6 - dow_today);
        let grid_start = grid_end - (52 * 7 - 1);
        let (sy, sm, sd) = civil_from_days(grid_start);
        let start_str = format!("{sy:04}-{sm:02}-{sd:02}");

        // Find exact local midnight epoch second for `start_str` without mutating process TZ.
        let mut ts = grid_start * 86_400 - 24 * 3_600;
        while format_local_timestamp(ts, "%Y-%m-%d") < start_str {
            ts += 3_600;
        }
        while ts > grid_start * 86_400 - 24 * 3_600
            && format_local_timestamp(ts - 1, "%Y-%m-%d") == start_str
        {
            ts -= 1;
        }
        let first_sec_of_grid = ts;
        let last_sec_before_grid = ts - 1;
        assert_ne!(
            format_local_timestamp(last_sec_before_grid, "%Y-%m-%d"),
            start_str
        );
        assert_eq!(
            format_local_timestamp(first_sec_of_grid, "%Y-%m-%d"),
            start_str
        );

        for stamp in [
            grid_start * 86_400 - ACTIVITY_TZ_BUFFER_SECS - 1,
            last_sec_before_grid,
            first_sec_of_grid,
        ] {
            conn.execute(
                "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
                 VALUES (?1, 'words', 25, 'english_200', 70.0, 72.0, 98.0, 80.0, 20.0, 100, 2, 0, 0, 0, 0);",
                [stamp],
            )
            .unwrap();
        }

        let (activity, period_total) = store.daily_activity(52).unwrap();
        assert_eq!(period_total, 1);
        assert_eq!(activity[0].date_str, start_str);
        assert_eq!(activity[0].count, 1);

        let explain_sql = format!("EXPLAIN QUERY PLAN {DAILY_ACTIVITY_SQL}");
        let plan: String = conn
            .query_row(
                &explain_sql,
                params![grid_start * 86_400 - ACTIVITY_TZ_BUFFER_SECS, start_str],
                |r| r.get(3),
            )
            .unwrap();
        assert!(
            plan.contains("idx_results_timestamp"),
            "expected timestamp index in plan: {plan}"
        );
        assert_eq!(
            DAILY_ACTIVITY_SQL.matches("date(timestamp").count(),
            1,
            "expected single local date evaluation per row"
        );
    }

    #[test]
    fn stats_reads_should_return_errors_instead_of_silent_defaults() {
        let store = StatsStore::open_memory();
        store
            .conn
            .as_ref()
            .unwrap()
            .execute_batch("DROP TABLE test_results;")
            .unwrap();
        assert!(store.detailed_overview().is_err());
        assert!(store.momentum_stats().is_err());
        assert!(
            store
                .personal_bests_for("english_200", false, false)
                .is_err()
        );
        assert!(store.filtered_results("all", 25, 0).is_err());
        assert!(store.daily_activity(52).is_err());
        assert!(
            store
                .snapshot_for("all", 25, "english_200", false, false)
                .is_err()
        );
    }

    #[test]
    fn failed_storage_should_return_errors_and_never_award_pb() {
        let store = StatsStore::open_at(PathBuf::from("/proc/pace-cannot-open/pace.db"));
        assert!(store.last_error().is_some());
        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 2);
        assert!(store.record_result(&engine).is_err());
        assert!(store.clear_history().is_err());
    }

    #[test]
    fn record_result_should_fail_on_readonly_query_only_db() {
        let store = StatsStore::open_memory();
        store
            .conn
            .as_ref()
            .unwrap()
            .execute_batch("PRAGMA query_only = ON;")
            .unwrap();
        let mut engine = Engine::with_seed("english_200", 1);
        engine.reset(TestMode::Words, 2);
        assert!(store.record_result(&engine).is_err());
        assert!(store.clear_history().is_err());
    }

    #[test]
    fn legacy_schema_migration_should_add_modifier_columns() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE test_results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                mode TEXT NOT NULL,
                mode_limit INTEGER NOT NULL,
                language TEXT NOT NULL,
                wpm REAL NOT NULL,
                raw_wpm REAL NOT NULL,
                accuracy REAL NOT NULL,
                consistency REAL NOT NULL,
                elapsed_seconds REAL NOT NULL,
                correct_chars INTEGER NOT NULL,
                incorrect_chars INTEGER NOT NULL,
                extra_chars INTEGER NOT NULL,
                missed_chars INTEGER NOT NULL
            );",
        )
        .unwrap();
        init_schema(&conn).unwrap();
        let store = StatsStore {
            conn: Some(conn),
            last_error: None,
        };
        assert_eq!(
            store
                .personal_bests_for("english_200", true, false)
                .unwrap()[0]
                .wpm,
            0.0
        );
        let timeout: i64 = store
            .conn
            .as_ref()
            .unwrap()
            .query_row("PRAGMA busy_timeout;", [], |r| r.get(0))
            .unwrap();
        assert!(timeout >= 5000);
    }

    #[test]
    fn personal_bests_should_scope_by_language_and_mods_and_break_ties() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        // Same WPM in english_200 no mods: higher accuracy should win.
        conn.execute(
            "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
             VALUES (1000, 'words', 25, 'english_200', 80.0, 82.0, 94.0, 70.0, 15.0, 100, 2, 0, 0, 0, 0),
                    (1010, 'words', 25, 'english_200', 80.0, 82.0, 99.0, 75.0, 15.0, 100, 1, 0, 0, 0, 0),
                    (1020, 'words', 25, 'english_1k', 120.0, 120.0, 100.0, 90.0, 12.0, 100, 0, 0, 0, 0, 0),
                    (1030, 'words', 25, 'english_200', 110.0, 110.0, 98.0, 85.0, 13.0, 100, 0, 0, 0, 1, 0);",
            [],
        )
        .unwrap();

        let en200 = store
            .personal_bests_for("english_200", false, false)
            .unwrap();
        let w25 = en200
            .iter()
            .find(|p| p.mode == "words" && p.mode_limit == 25)
            .unwrap();
        assert!((w25.wpm - 80.0).abs() < 1e-6);
        assert!((w25.accuracy - 99.0).abs() < 1e-6);

        let en200_punc = store
            .personal_bests_for("english_200", true, false)
            .unwrap();
        let w25_punc = en200_punc
            .iter()
            .find(|p| p.mode == "words" && p.mode_limit == 25)
            .unwrap();
        assert!((w25_punc.wpm - 110.0).abs() < 1e-6);
    }

    #[test]
    fn calculate_streaks_should_track_active_and_best_runs() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        let (ty, tm, td) = today_local_ymd();
        let today = days_from_civil(ty, tm, td);
        let ts_for_day = |d: i64| d * 86_400 + 12 * 3_600;

        for offset in [-10, -9, -8, -7, -2, -1, 0] {
            let ts = ts_for_day(today + offset);
            conn.execute(
                "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
                 VALUES (?1, 'words', 25, 'english_200', 70.0, 72.0, 98.0, 80.0, 20.0, 100, 2, 0, 0, 0, 0);",
                [ts],
            )
            .unwrap();
        }
        let ov = store.detailed_overview().unwrap();
        assert_eq!(ov.current_streak_days, 3);
        assert_eq!(ov.best_streak_days, 4);
    }

    #[test]
    fn momentum_and_best_wpm_should_ignore_short_legacy_tests() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        conn.execute(
            "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
             VALUES (1000, 'words', 1, 'english_200', 117.34, 117.34, 100.0, 80.0, 0.51, 5, 0, 0, 0, 0, 0),
                    (1010, 'time', 10, 'english_200', 95.0, 95.0, 100.0, 75.0, 10.0, 50, 0, 0, 0, 0, 0),
                    (1020, 'words', 10, 'english_200', 87.99, 87.99, 100.0, 81.0, 6.82, 41, 0, 0, 0, 0, 0),
                    (1030, 'time', 15, 'english_200', 80.8, 83.2, 98.1, 83.8, 15.0, 82, 2, 0, 0, 0, 0);",
            [],
        )
        .unwrap();

        let ov = store.detailed_overview().unwrap();
        assert_eq!(ov.total_tests, 4);
        assert!((ov.best_wpm - 87.99).abs() < 1e-6);

        let mom = store.momentum_stats().unwrap();
        assert_eq!(mom.total_completed, 2);
        assert!((mom.best_wpm - 87.99).abs() < 1e-6);
        assert!((mom.avg_wpm - 84.395).abs() < 1e-6);
        assert!((mom.recent_wpm - 84.395).abs() < 1e-6);
    }

    #[test]
    fn csv_export_should_escape_quotes_delimiters_and_newlines() {
        assert_eq!(csv_escape_field("english_200"), "\"english_200\"");
        assert_eq!(csv_escape_field("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_escape_field("a,b\nc"), "\"a,b\nc\"");
        assert_eq!(csv_escape_field("=SUM(A1)"), "\"'=SUM(A1)\"");
        assert_eq!(csv_escape_field("+1+1"), "\"'+1+1\"");
        assert_eq!(csv_escape_field("-cmd"), "\"'-cmd\"");
        assert_eq!(csv_escape_field("@foo"), "\"'@foo\"");
        assert_eq!(csv_escape_field("\tbar"), "\"'\tbar\"");

        let store = StatsStore::open_memory();
        store
            .conn
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
                 VALUES (1700000000, 'words\"test', 25, 'lang,1\n\"quoted\"', 80.0, 82.0, 98.0, 85.0, 15.0, 100, 1, 0, 0, 0, 0);",
                [],
            )
            .unwrap();
        let path = env::temp_dir().join(format!("pace-csv-ok-{}.csv", std::process::id()));
        let _ = fs::remove_file(&path);
        let count = store.export_csv_to(&path).unwrap();
        assert_eq!(count, 1);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("\"words\"\"test\""));
        assert!(content.contains("\"lang,1\n\"\"quoted\"\"\""));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn csv_export_should_abort_and_remove_file_on_row_read_error() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        conn.execute(
            "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
             VALUES (1700000000, 'words', 25, 'english_200', 80.0, 82.0, 98.0, 85.0, 15.0, 100, 1, 0, 0, 0, 0),
                    (1700000010, 'words', 'not_an_int', 'english_200', 80.0, 82.0, 98.0, 85.0, 15.0, 100, 1, 0, 0, 0, 0);",
            [],
        )
        .unwrap();
        let path = env::temp_dir().join(format!("pace-csv-err-{}.csv", std::process::id()));
        let _ = fs::remove_file(&path);
        assert!(store.export_csv_to(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn ghost_cursor_wpm_should_resolve_all_modes() {
        let store = StatsStore::open_memory();
        let words_scope = TestScope {
            mode: TestMode::Words,
            limit: 25,
            language: "english_200",
            punctuation: false,
            numbers: false,
        };
        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Off, 90, words_scope),
            0.0
        );
        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Custom, 95, words_scope),
            95.0
        );
        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Pb, 95, words_scope),
            0.0
        );

        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let conn = store.conn.as_ref().unwrap();
        conn.execute(
            "INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars, punctuation, numbers)
             VALUES (?1, 'words', 25, 'english_200', 110.0, 112.0, 99.0, 90.0, 12.0, 120, 0, 0, 0, 0, 0),
                    (?2, 'words', 25, 'english_200', 90.0, 92.0, 98.0, 88.0, 14.0, 120, 1, 0, 0, 0, 0),
                    (?3, 'time', 30, 'english_200', 80.0, 82.0, 97.0, 85.0, 30.0, 200, 2, 0, 0, 0, 0);",
            params![now_sec - 2 * 86_400, now_sec - 600, now_sec - 60],
        )
        .unwrap();

        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Pb, 0, words_scope),
            110.0
        );
        let avg = store.ghost_cursor_wpm(GhostCursorMode::Average, 0, words_scope);
        assert!((avg - (280.0 / 3.0)).abs() < 1e-6);
        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Daily, 0, words_scope),
            90.0
        );
        assert_eq!(
            store.ghost_cursor_wpm(GhostCursorMode::Last, 0, words_scope),
            80.0
        );
    }

    #[test]
    fn personal_bests_query_should_use_covering_lang_mods_index() {
        let store = StatsStore::open_memory();
        let conn = store.conn.as_ref().unwrap();
        let explain_sql = format!("EXPLAIN QUERY PLAN {PERSONAL_BESTS_SQL}");
        let mut stmt = conn.prepare(&explain_sql).unwrap();
        let plans: Vec<String> = stmt
            .query_map(params!["english_200", 0, 0], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let joined = plans.join(" | ");
        assert!(
            joined.contains("idx_results_lang_mods_mode"),
            "expected new index in plan: {joined}"
        );
        assert!(
            joined.contains("COVERING INDEX"),
            "expected covering index in plan: {joined}"
        );
    }

    #[test]
    fn migration_should_drop_redundant_index_add_covering_index_and_preserve_rows() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE test_results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                mode TEXT NOT NULL,
                mode_limit INTEGER NOT NULL,
                language TEXT NOT NULL,
                wpm REAL NOT NULL,
                raw_wpm REAL NOT NULL,
                accuracy REAL NOT NULL,
                consistency REAL NOT NULL,
                elapsed_seconds REAL NOT NULL,
                correct_chars INTEGER NOT NULL,
                incorrect_chars INTEGER NOT NULL,
                extra_chars INTEGER NOT NULL,
                missed_chars INTEGER NOT NULL
            );
            CREATE INDEX idx_results_mode ON test_results (mode, mode_limit);
            CREATE INDEX idx_results_timestamp ON test_results (timestamp);
            INSERT INTO test_results (timestamp, mode, mode_limit, language, wpm, raw_wpm, accuracy, consistency, elapsed_seconds, correct_chars, incorrect_chars, extra_chars, missed_chars)
            VALUES (1000, 'words', 25, 'english_200', 88.5, 90.0, 99.0, 82.0, 15.0, 125, 1, 0, 0);",
        )
        .unwrap();

        init_schema(&conn).unwrap();

        let row_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM test_results;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(row_count, 1);

        let wpm: f64 = conn
            .query_row("SELECT wpm FROM test_results;", [], |r| r.get(0))
            .unwrap();
        assert!((wpm - 88.5).abs() < 1e-6);

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'test_results';")
            .unwrap();
        let indexes: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            !indexes.iter().any(|n| n == "idx_results_mode"),
            "expected idx_results_mode to be dropped: {indexes:?}"
        );
        assert!(
            indexes.iter().any(|n| n == "idx_results_lang_mods_mode"),
            "expected idx_results_lang_mods_mode to exist: {indexes:?}"
        );
        assert!(
            indexes.iter().any(|n| n == "idx_results_mode_lang_mods"),
            "expected idx_results_mode_lang_mods to remain: {indexes:?}"
        );
        assert!(
            indexes.iter().any(|n| n == "idx_results_timestamp"),
            "expected idx_results_timestamp to remain: {indexes:?}"
        );
    }
}
