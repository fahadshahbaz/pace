use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::UNIX_EPOCH;

use rune::Waker;
use rune::tok::{Family, TextStyle};

#[derive(Clone, Debug, Default)]
pub struct SystemFonts {
    pub mono: Vec<String>,
    pub ui: Vec<String>,
}

pub type FontListSlot = Arc<Mutex<Option<SystemFonts>>>;

pub const DEFAULT_FONT_STACK: &str =
    "\"JetBrainsMono Nerd Font\", \"JetBrains Mono\", ui-monospace, monospace";
pub const DEFAULT_FONT_LABEL: &str = "Default (JetBrainsMono NF)";
pub const DEFAULT_UI_FONT_STACK: &str = "system-ui, ui-sans-serif, sans-serif";
pub const DEFAULT_UI_FONT_LABEL: &str = "Default (System UI)";
pub const MATCH_TYPING_FONT_VALUE: &str = "@typing";
pub const MATCH_TYPING_FONT_LABEL: &str = "Match typing font";
pub const DEFAULT_CHAR_WIDTH_RATIO: f32 = 0.60;

const FALLBACK_MONO_FONTS: &[&str] = &[
    "Cascadia Mono",
    "Consolas",
    "DejaVu Sans Mono",
    "Fira Code",
    "Iosevka",
    "JetBrains Mono",
    "JetBrainsMono Nerd Font",
    "Liberation Mono",
    "Menlo",
    "SF Mono",
];

const FALLBACK_UI_FONTS: &[&str] = &[
    "Cantarell",
    "DejaVu Sans",
    "Geist",
    "Inter",
    "Liberation Sans",
    "Noto Sans",
    "Roboto",
    "Segoe UI",
    "SF Pro Text",
    "Ubuntu",
];

#[inline]
pub fn style(family: Family, size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(family)
}

pub fn sanitize_font_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\'' | ',' | '\\' | ';'))
        .take(96)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn family_for(configured: &str) -> Family {
    let clean = sanitize_font_name(configured);
    if clean.is_empty() {
        Family::Mono
    } else {
        Family::intern(&format!("\"{clean}\", {DEFAULT_FONT_STACK}"))
    }
}

pub fn display_label(configured: &str) -> String {
    let clean = sanitize_font_name(configured);
    if clean.is_empty() {
        DEFAULT_FONT_LABEL.to_owned()
    } else {
        clean
    }
}

pub fn ui_family_for(configured: &str, typing_family: Family) -> Family {
    let clean = sanitize_font_name(configured);
    if clean.is_empty() {
        Family::Sans
    } else if clean == MATCH_TYPING_FONT_VALUE {
        typing_family
    } else {
        Family::intern(&format!("\"{clean}\", {DEFAULT_UI_FONT_STACK}"))
    }
}

pub fn ui_display_label(configured: &str) -> String {
    let clean = sanitize_font_name(configured);
    if clean.is_empty() {
        DEFAULT_UI_FONT_LABEL.to_owned()
    } else if clean == MATCH_TYPING_FONT_VALUE {
        MATCH_TYPING_FONT_LABEL.to_owned()
    } else {
        clean
    }
}

fn is_non_text_font(name: &str) -> bool {
    let lower = name.to_lowercase();
    const SKIP: &[&str] = &[
        "emoji",
        "signwriting",
        "material design",
        "icons",
        "symbol",
        "wingding",
        "webding",
        "braille",
        "mtx",
    ];
    SKIP.iter().any(|bad| lower.contains(bad))
}

fn parse_fc_list_output(stdout: &str) -> Vec<String> {
    let mut unique: BTreeMap<String, String> = BTreeMap::new();
    for line in stdout.lines() {
        let first = line.split(',').next().unwrap_or("");
        let clean = sanitize_font_name(first);
        if clean.is_empty() || is_non_text_font(&clean) {
            continue;
        }
        unique.entry(clean.to_lowercase()).or_insert(clean);
    }
    unique.into_values().collect()
}

pub fn list_system_mono_fonts() -> Vec<String> {
    if let Ok(output) = Command::new("fc-list")
        .args([":spacing=100", "family"])
        .output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        let parsed = parse_fc_list_output(&text);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    FALLBACK_MONO_FONTS
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

pub fn list_system_ui_fonts() -> Vec<String> {
    if let Ok(output) = Command::new("fc-list").args([":", "family"]).output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        let parsed = parse_fc_list_output(&text);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    FALLBACK_UI_FONTS.iter().map(|s| (*s).to_owned()).collect()
}

pub fn spawn_list_system_fonts(slot: FontListSlot, waker: Option<Waker>) {
    thread::spawn(move || {
        let fonts = SystemFonts {
            mono: list_system_mono_fonts(),
            ui: list_system_ui_fonts(),
        };
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(fonts);
        }
        if let Some(w) = waker {
            w();
        }
    });
}

fn escape_fc_value(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '\\' | ':' | '=' | ',' | '-') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn build_fc_match_query(family: &str) -> Option<String> {
    let clean = sanitize_font_name(family);
    if clean.is_empty() {
        return None;
    }
    // Reject names composed solely of fontconfig delimiter punctuation.
    if clean
        .chars()
        .all(|c| matches!(c, ':' | '=' | ',' | '-' | '\\'))
    {
        return None;
    }
    Some(format!(
        "{}:spacing=100:style=Regular",
        escape_fc_value(&clean)
    ))
}

fn match_font_file(query: &str) -> Option<String> {
    Command::new("fc-match")
        .args(["-f", "%{file}\n", query])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|p| !p.is_empty())
}

const MAX_CMAP_BYTES: usize = 2 * 1024 * 1024;
const MAX_FONT_CACHE_ENTRIES: usize = 16;

#[derive(Clone, Debug, PartialEq)]
struct FontRatioCacheEntry {
    key: String,
    path: String,
    mtime_secs: u64,
    mtime_nanos: u32,
    len: u64,
    ratio: f32,
}

fn default_font_ratio_cache_path() -> Option<PathBuf> {
    crate::paths::pace_cache_dir().map(|d| d.join("font-ratio.cache"))
}

fn file_meta_stamp(path: &Path) -> Option<(u64, u32, u64)> {
    let meta = fs::metadata(path).ok()?;
    let dur = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((dur.as_secs(), dur.subsec_nanos(), meta.len()))
}

fn valid_ratio(ratio: f32) -> bool {
    ratio.is_finite() && (0.35..=0.85).contains(&ratio)
}

fn load_font_ratio_cache(path: &Path) -> Vec<FontRatioCacheEntry> {
    let Ok(content) = crate::config::read_text_bounded(path, crate::config::MAX_TEXT_FILE_BYTES)
    else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in content.lines() {
        let mut parts = line.split('\t');
        let (Some(key), Some(font_path), Some(secs), Some(nanos), Some(len), Some(ratio)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        if parts.next().is_some() {
            continue;
        }
        let (Ok(mtime_secs), Ok(mtime_nanos), Ok(len), Ok(ratio)) = (
            secs.parse::<u64>(),
            nanos.parse::<u32>(),
            len.parse::<u64>(),
            ratio.parse::<f32>(),
        ) else {
            continue;
        };
        if valid_ratio(ratio) {
            entries.push(FontRatioCacheEntry {
                key: key.to_owned(),
                path: font_path.to_owned(),
                mtime_secs,
                mtime_nanos,
                len,
                ratio,
            });
        }
    }
    entries
}

fn save_font_ratio_cache(path: &Path, entries: &[FontRatioCacheEntry]) {
    if path.parent().is_none() {
        return;
    }
    let mut body = String::new();
    for e in entries.iter().take(MAX_FONT_CACHE_ENTRIES) {
        body.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{:.6}\n",
            e.key, e.path, e.mtime_secs, e.mtime_nanos, e.len, e.ratio
        ));
    }
    let _ = crate::paths::atomic_write(path, body.as_bytes());
}

fn cache_key_for(clean: &str) -> &str {
    if clean.is_empty() { "<default>" } else { clean }
}

fn lookup_cached_ratio(cache_path: &Path, key: &str) -> Option<f32> {
    let entries = load_font_ratio_cache(cache_path);
    let entry = entries.into_iter().find(|e| e.key == key)?;
    let (secs, nanos, len) = file_meta_stamp(Path::new(&entry.path))?;
    (secs == entry.mtime_secs && nanos == entry.mtime_nanos && len == entry.len)
        .then_some(entry.ratio)
}

fn store_cached_ratio(cache_path: &Path, key: &str, font_path: &str, ratio: f32) {
    if font_path.contains(['\t', '\n', '\r']) || key.contains(['\t', '\n', '\r']) {
        return;
    }
    let Some((mtime_secs, mtime_nanos, len)) = file_meta_stamp(Path::new(font_path)) else {
        return;
    };
    let mut entries = load_font_ratio_cache(cache_path);
    entries.retain(|e| e.key != key);
    entries.insert(
        0,
        FontRatioCacheEntry {
            key: key.to_owned(),
            path: font_path.to_owned(),
            mtime_secs,
            mtime_nanos,
            len,
            ratio,
        },
    );
    save_font_ratio_cache(cache_path, &entries);
}

fn measure_char_width_ratio_with_cache(configured: &str, cache_path: Option<&Path>) -> f32 {
    let clean = sanitize_font_name(configured);
    let key = cache_key_for(&clean);
    if let Some(cp) = cache_path
        && let Some(cached) = lookup_cached_ratio(cp, key)
    {
        return cached;
    }
    let path = if clean.is_empty() {
        match_font_file("JetBrainsMono Nerd Font:spacing=100:style=Regular")
            .or_else(|| match_font_file("monospace:style=Regular"))
    } else {
        build_fc_match_query(&clean).and_then(|q| match_font_file(&q))
    };
    let Some(path) = path else {
        return DEFAULT_CHAR_WIDTH_RATIO;
    };
    let Ok(mut file) = File::open(&path) else {
        return DEFAULT_CHAR_WIDTH_RATIO;
    };
    let ratio = parse_advance_ratio_from_reader(&mut file, 'n').unwrap_or(DEFAULT_CHAR_WIDTH_RATIO);
    if let Some(cp) = cache_path
        && valid_ratio(ratio)
    {
        store_cached_ratio(cp, key, &path, ratio);
    }
    ratio
}

/// Measures the `'n'` advance-width-to-em ratio for the selected monospace font so
/// the typing caret and Justify breaker stay locked to rendered glyph positions.
pub fn measure_char_width_ratio(configured: &str) -> f32 {
    let cache_path = default_font_ratio_cache_path();
    measure_char_width_ratio_with_cache(configured, cache_path.as_deref())
}

fn read_exact_at<R: Read + Seek>(r: &mut R, offset: u64, buf: &mut [u8]) -> Option<()> {
    r.seek(SeekFrom::Start(offset)).ok()?;
    r.read_exact(buf).ok()
}

fn find_font_table_offset<R: Read + Seek>(
    r: &mut R,
    file_len: u64,
    dir_off: u64,
    target: &[u8; 4],
) -> Option<(u64, u64)> {
    let mut header = [0u8; 12];
    read_exact_at(r, dir_off, &mut header)?;
    let num_tables = read_u16_be(&header, 4)? as usize;
    let records_len = num_tables.checked_mul(16)?;
    let records_off = dir_off.checked_add(12)?;
    if records_off.checked_add(records_len as u64)? > file_len {
        return None;
    }
    let mut records = vec![0u8; records_len];
    read_exact_at(r, records_off, &mut records)?;
    font_table_offset_from_records(&records, num_tables, file_len, target)
}

fn font_table_offset_from_records(
    records: &[u8],
    num_tables: usize,
    file_len: u64,
    target: &[u8; 4],
) -> Option<(u64, u64)> {
    for i in 0..num_tables {
        let rec = i.checked_mul(16)?;
        let tag = records.get(rec..rec.checked_add(4)?)?;
        if tag == target {
            let offset = read_u32_be(records, rec.checked_add(8)?)? as u64;
            let len = read_u32_be(records, rec.checked_add(12)?)? as u64;
            if offset.checked_add(len)? <= file_len {
                return Some((offset, len));
            }
            return None;
        }
    }
    None
}

fn read_u16_be(bytes: &[u8], off: usize) -> Option<u16> {
    let end = off.checked_add(2)?;
    let slice = bytes.get(off..end)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], off: usize) -> Option<u32> {
    let end = off.checked_add(4)?;
    let slice = bytes.get(off..end)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i16_be(bytes: &[u8], off: usize) -> Option<i16> {
    let end = off.checked_add(2)?;
    let slice = bytes.get(off..end)?;
    Some(i16::from_be_bytes([slice[0], slice[1]]))
}

fn cmap_glyph_id(cmap: &[u8], ch: char) -> Option<u16> {
    let code = ch as u32;
    let num_subtables = read_u16_be(cmap, 2)? as usize;
    let mut format4_off = None;
    let mut format12_off = None;
    for i in 0..num_subtables {
        let rec = 4usize.checked_add(i.checked_mul(8)?)?;
        let platform = read_u16_be(cmap, rec)?;
        let encoding = read_u16_be(cmap, rec.checked_add(2)?)?;
        let sub_off = read_u32_be(cmap, rec.checked_add(4)?)? as usize;
        let Some(sub_end) = sub_off.checked_add(2) else {
            continue;
        };
        if sub_end > cmap.len() {
            continue;
        }
        let is_unicode = platform == 0 || (platform == 3 && matches!(encoding, 1 | 10));
        if !is_unicode {
            continue;
        }
        let fmt = read_u16_be(cmap, sub_off)?;
        if fmt == 12 {
            format12_off = Some(sub_off);
        } else if fmt == 4 && format4_off.is_none() {
            format4_off = Some(sub_off);
        }
    }

    if let Some(sub) = format12_off {
        let num_groups = read_u32_be(cmap, sub.checked_add(12)?)? as usize;
        let groups_base = sub.checked_add(16)?;
        for g in 0..num_groups {
            let rec = groups_base.checked_add(g.checked_mul(12)?)?;
            let start = read_u32_be(cmap, rec)?;
            let end = read_u32_be(cmap, rec.checked_add(4)?)?;
            let start_gid = read_u32_be(cmap, rec.checked_add(8)?)?;
            if code >= start && code <= end {
                let delta = code.checked_sub(start)?;
                let gid = start_gid.checked_add(delta)?;
                return u16::try_from(gid).ok();
            }
        }
    }

    if let Some(sub) = format4_off
        && code <= 0xFFFF
    {
        let c = code as u16;
        let seg_count = (read_u16_be(cmap, sub.checked_add(6)?)? / 2) as usize;
        let seg_bytes = seg_count.checked_mul(2)?;
        let end_codes_off = sub.checked_add(14)?;
        let start_codes_off = end_codes_off.checked_add(seg_bytes)?.checked_add(2)?;
        let id_deltas_off = start_codes_off.checked_add(seg_bytes)?;
        let id_range_off = id_deltas_off.checked_add(seg_bytes)?;
        for i in 0..seg_count {
            let step = i.checked_mul(2)?;
            let end = read_u16_be(cmap, end_codes_off.checked_add(step)?)?;
            if c > end {
                continue;
            }
            let start = read_u16_be(cmap, start_codes_off.checked_add(step)?)?;
            if c < start {
                return None;
            }
            let delta = read_i16_be(cmap, id_deltas_off.checked_add(step)?)?;
            let range_pos = id_range_off.checked_add(step)?;
            let range = read_u16_be(cmap, range_pos)?;
            if range == 0 {
                return Some(c.wrapping_add_signed(delta));
            }
            let char_off = (c.checked_sub(start)? as usize).checked_mul(2)?;
            let glyph_off = range_pos
                .checked_add(range as usize)?
                .checked_add(char_off)?;
            let gid = read_u16_be(cmap, glyph_off)?;
            if gid == 0 {
                return None;
            }
            return Some(gid.wrapping_add_signed(delta));
        }
    }
    None
}

fn parse_advance_ratio_from_reader<R: Read + Seek>(r: &mut R, ch: char) -> Option<f32> {
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    let mut tag = [0u8; 4];
    read_exact_at(r, 0, &mut tag)?;
    let dir_off = if &tag == b"ttcf" {
        let mut off_bytes = [0u8; 4];
        read_exact_at(r, 12, &mut off_bytes)?;
        u32::from_be_bytes(off_bytes) as u64
    } else if &tag == b"\x00\x01\x00\x00" || &tag == b"OTTO" || &tag == b"true" {
        0
    } else {
        return None;
    };

    let (head_off, head_len) = find_font_table_offset(r, file_len, dir_off, b"head")?;
    let (hhea_off, hhea_len) = find_font_table_offset(r, file_len, dir_off, b"hhea")?;
    let (cmap_off, cmap_len) = find_font_table_offset(r, file_len, dir_off, b"cmap")?;
    let (hmtx_off, hmtx_len) = find_font_table_offset(r, file_len, dir_off, b"hmtx")?;
    if head_len < 20 || hhea_len < 36 || cmap_len == 0 || cmap_len > MAX_CMAP_BYTES as u64 {
        return None;
    }

    let mut units_buf = [0u8; 2];
    read_exact_at(r, head_off.checked_add(18)?, &mut units_buf)?;
    let units_per_em = u16::from_be_bytes(units_buf) as f32;

    let mut hmetrics_buf = [0u8; 2];
    read_exact_at(r, hhea_off.checked_add(34)?, &mut hmetrics_buf)?;
    let num_hmetrics = u16::from_be_bytes(hmetrics_buf) as usize;
    if units_per_em <= 0.0 || num_hmetrics == 0 {
        return None;
    }

    let mut cmap = vec![0u8; cmap_len as usize];
    read_exact_at(r, cmap_off, &mut cmap)?;
    let gid = cmap_glyph_id(&cmap, ch)? as usize;
    let metric_idx = gid.min(num_hmetrics - 1);
    let advance_rel = metric_idx.checked_mul(4)? as u64;
    if advance_rel.checked_add(2)? > hmtx_len {
        return None;
    }
    let mut advance_buf = [0u8; 2];
    read_exact_at(r, hmtx_off.checked_add(advance_rel)?, &mut advance_buf)?;
    let advance = u16::from_be_bytes(advance_buf) as f32;
    let ratio = advance / units_per_em;
    valid_ratio(ratio).then_some(ratio)
}

#[cfg(test)]
fn parse_advance_ratio(bytes: &[u8], ch: char) -> Option<f32> {
    parse_advance_ratio_from_reader(&mut std::io::Cursor::new(bytes), ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_family_and_label_should_handle_default_match_and_custom() {
        assert_eq!(ui_family_for("", Family::Mono), Family::Sans);
        assert_eq!(
            ui_family_for(MATCH_TYPING_FONT_VALUE, Family::Mono),
            Family::Mono
        );
        assert_eq!(ui_display_label(""), DEFAULT_UI_FONT_LABEL);
        assert_eq!(
            ui_display_label(MATCH_TYPING_FONT_VALUE),
            MATCH_TYPING_FONT_LABEL
        );
        assert_eq!(ui_display_label("  Inter  "), "Inter");
    }

    #[test]
    fn parse_fc_list_should_deduplicate_and_filter_non_text_fonts() {
        let sample = "\
JetBrainsMono Nerd Font,JetBrainsMono NF
jetbrainsmono nerd font
Material Design Icons Desktop
Noto Color Emoji
Maple Mono,Maple Mono Light
";
        let list = parse_fc_list_output(sample);
        assert_eq!(list, vec!["JetBrainsMono Nerd Font", "Maple Mono"]);
    }

    #[test]
    fn sanitize_font_name_should_strip_css_delimiters() {
        assert_eq!(
            sanitize_font_name("  \"Maple Mono\", sans-serif;\n"),
            "Maple Mono sans-serif"
        );
    }

    #[test]
    fn parse_advance_ratio_should_reject_invalid_and_truncated_headers() {
        assert_eq!(parse_advance_ratio(b"not a font", 'n'), None);
        assert_eq!(parse_advance_ratio(&[], 'n'), None);
        // Truncated TTC header.
        assert_eq!(parse_advance_ratio(b"ttcf\x00\x01\x00\x00", 'n'), None);
        // Huge TTC directory offset must return None instead of overflowing.
        let mut ttc = b"ttcf\x00\x01\x00\x00\x00\x00\x00\x01".to_vec();
        ttc.extend_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(parse_advance_ratio(&ttc, 'n'), None);
    }

    #[test]
    fn cmap_format12_should_reject_overflowing_glyph_id_and_offsets() {
        let mut cmap = Vec::new();
        cmap.extend_from_slice(&0u16.to_be_bytes()); // version
        cmap.extend_from_slice(&1u16.to_be_bytes()); // numTables
        cmap.extend_from_slice(&3u16.to_be_bytes()); // platformID (Windows)
        cmap.extend_from_slice(&10u16.to_be_bytes()); // encodingID (Unicode full)
        cmap.extend_from_slice(&12u32.to_be_bytes()); // subtable offset = 12
        // format 12 subtable at offset 12
        cmap.extend_from_slice(&12u16.to_be_bytes()); // format
        cmap.extend_from_slice(&0u16.to_be_bytes()); // reserved
        cmap.extend_from_slice(&28u32.to_be_bytes()); // length
        cmap.extend_from_slice(&0u32.to_be_bytes()); // language
        cmap.extend_from_slice(&1u32.to_be_bytes()); // numGroups
        cmap.extend_from_slice(&0u32.to_be_bytes()); // startCharCode
        cmap.extend_from_slice(&200u32.to_be_bytes()); // endCharCode
        cmap.extend_from_slice(&(u32::MAX - 5).to_be_bytes()); // overflowing startGlyphID
        assert_eq!(cmap_glyph_id(&cmap, 'n'), None);

        // Huge subtable offset must not overflow.
        let mut bad_off = vec![0u8, 0, 0, 1, 0, 3, 0, 1];
        bad_off.extend_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(cmap_glyph_id(&bad_off, 'n'), None);
    }

    #[test]
    fn build_fc_match_query_should_escape_or_reject_delimiters() {
        assert_eq!(
            build_fc_match_query("Foo:file=/etc/passwd"),
            Some(r"Foo\:file\=/etc/passwd:spacing=100:style=Regular".to_owned())
        );
        assert_eq!(
            build_fc_match_query("JetBrains-Mono"),
            Some(r"JetBrains\-Mono:spacing=100:style=Regular".to_owned())
        );
        assert_eq!(build_fc_match_query(":=-"), None);
    }

    #[test]
    fn font_ratio_cache_should_round_trip_and_invalidate_on_change() {
        let dir = std::env::temp_dir().join(format!("pace-font-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let font_file = dir.join("fake.ttf");
        let cache_file = dir.join("font-ratio.cache");

        fs::write(&font_file, b"initial-font-bytes").unwrap();
        let font_path_str = font_file.to_string_lossy();
        store_cached_ratio(&cache_file, "Test Mono", &font_path_str, 0.58);
        assert_eq!(lookup_cached_ratio(&cache_file, "Test Mono"), Some(0.58));
        assert_eq!(lookup_cached_ratio(&cache_file, "Other Mono"), None);

        // Changing file length invalidates the cached entry immediately.
        fs::write(&font_file, b"updated-longer-font-bytes").unwrap();
        assert_eq!(lookup_cached_ratio(&cache_file, "Test Mono"), None);

        // Out-of-range ratios are never trusted from disk.
        let (secs, nanos, len) = file_meta_stamp(&font_file).unwrap();
        fs::write(
            &cache_file,
            format!("Bad Mono\t{font_path_str}\t{secs}\t{nanos}\t{len}\t9.99\n"),
        )
        .unwrap();
        assert_eq!(lookup_cached_ratio(&cache_file, "Bad Mono"), None);

        let _ = fs::remove_dir_all(&dir);
    }
}
