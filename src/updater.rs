use std::cmp::Ordering;
#[cfg(target_os = "linux")]
use std::env;
#[cfg(target_os = "linux")]
use std::fs::{self, File, OpenOptions};
#[cfg(target_os = "linux")]
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

use rune::Waker;

pub const REPO: &str = "fahadshahbaz/pace";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(target_os = "linux")]
const ICON_SIZE_DIR: &str = "1024x1024";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub html_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Unavailable(String),
}

pub type UpdateSlot = Arc<Mutex<Option<UpdateStatus>>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateInstallState {
    Idle,
    Updating,
    Ready { version: String, exe_path: PathBuf },
    Failed(String),
}

pub type UpdateInstallSlot = Arc<Mutex<Option<UpdateInstallState>>>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Str(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Str(_)) => Ordering::Less,
            (Self::Str(_), Self::Num(_)) => Ordering::Greater,
            (Self::Str(a), Self::Str(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreId>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn is_valid_semver_ident(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn parse_semver(s: &str) -> Option<SemVer> {
    if s.is_empty()
        || s.bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return None;
    }
    let trimmed = s.strip_prefix(['v', 'V']).unwrap_or(s);
    let (without_build, build_meta) = match trimmed.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (trimmed, None),
    };
    if let Some(build) = build_meta
        && (build.is_empty() || !build.split('.').all(is_valid_semver_ident))
    {
        return None;
    }
    let (core, pre_str) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major_str = parts.next()?;
    if major_str.is_empty() || !major_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let major = major_str.parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(m) if !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()) => {
            m.parse::<u64>().ok()?
        }
        Some(_) => return None,
        None => 0,
    };
    let patch = match parts.next() {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            p.parse::<u64>().ok()?
        }
        Some(_) => return None,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    let mut pre = Vec::new();
    if let Some(p) = pre_str {
        if p.is_empty() {
            return None;
        }
        for id in p.split('.') {
            if !is_valid_semver_ident(id) {
                return None;
            }
            if id.bytes().all(|b| b.is_ascii_digit()) {
                if id.len() > 1 && id.starts_with('0') {
                    return None;
                }
                pre.push(PreId::Num(id.parse::<u64>().ok()?));
            } else {
                pre.push(PreId::Str(id.to_owned()));
            }
        }
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

struct JsonScanner<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            src: s.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let bytes = self.src.get(self.pos..self.pos + 4)?;
        let s = std::str::from_utf8(bytes).ok()?;
        let val = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.bump()? != b'"' {
            return None;
        }
        let start = self.pos;
        let mut out = String::new();
        let mut seg_start = start;
        while let Some(b) = self.bump() {
            match b {
                b'"' => {
                    let tail = std::str::from_utf8(&self.src[seg_start..self.pos - 1]).ok()?;
                    out.push_str(tail);
                    return Some(out);
                }
                b'\\' => {
                    let seg = std::str::from_utf8(&self.src[seg_start..self.pos - 1]).ok()?;
                    out.push_str(seg);
                    match self.bump()? {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bump()? != b'\\' || self.bump()? != b'u' {
                                    return None;
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                let cp = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                out.push(char::from_u32(cp)?);
                            } else {
                                out.push(char::from_u32(u32::from(code))?);
                            }
                        }
                        _ => return None,
                    }
                    seg_start = self.pos;
                }
                0x00..=0x1F => return None,
                _ => {}
            }
        }
        None
    }

    fn skip_value(&mut self) -> Option<()> {
        self.skip_ws();
        match self.peek()? {
            b'"' => {
                self.parse_string()?;
                Some(())
            }
            b'{' => {
                self.bump();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.bump();
                    return Some(());
                }
                loop {
                    self.skip_ws();
                    self.parse_string()?;
                    self.skip_ws();
                    if self.bump()? != b':' {
                        return None;
                    }
                    self.skip_value()?;
                    self.skip_ws();
                    match self.bump()? {
                        b',' => continue,
                        b'}' => return Some(()),
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.bump();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.bump();
                    return Some(());
                }
                loop {
                    self.skip_value()?;
                    self.skip_ws();
                    match self.bump()? {
                        b',' => continue,
                        b']' => return Some(()),
                        _ => return None,
                    }
                }
            }
            b't' => self.consume_literal(b"true"),
            b'f' => self.consume_literal(b"false"),
            b'n' => self.consume_literal(b"null"),
            b'-' | b'0'..=b'9' => {
                while matches!(
                    self.peek(),
                    Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                ) {
                    self.pos += 1;
                }
                Some(())
            }
            _ => None,
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> Option<()> {
        let slice = self.src.get(self.pos..self.pos + lit.len())?;
        if slice == lit {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }
}

fn is_allowed_release_url(url: &str) -> bool {
    let prefix = format!("https://github.com/{REPO}/");
    url.starts_with(&prefix)
        && !url.contains('\\')
        && !url
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
}

pub fn parse_latest_release(json: &str) -> Option<ReleaseInfo> {
    let mut sc = JsonScanner::new(json);
    sc.skip_ws();
    if sc.bump()? != b'{' {
        return None;
    }

    let mut tag: Option<String> = None;
    let mut html_url: Option<String> = None;
    sc.skip_ws();
    if sc.peek() != Some(b'}') {
        loop {
            sc.skip_ws();
            let key = sc.parse_string()?;
            sc.skip_ws();
            if sc.bump()? != b':' {
                return None;
            }
            sc.skip_ws();
            match key.as_str() {
                "tag_name" => {
                    if tag.is_some() {
                        return None;
                    }
                    tag = Some(sc.parse_string()?);
                }
                "html_url" => {
                    if html_url.is_some() {
                        return None;
                    }
                    html_url = Some(sc.parse_string()?);
                }
                _ => sc.skip_value()?,
            }
            sc.skip_ws();
            match sc.bump()? {
                b',' => continue,
                b'}' => break,
                _ => return None,
            }
        }
    }

    let tag = tag?;
    parse_semver(&tag)?;
    let version = tag.strip_prefix(['v', 'V']).unwrap_or(&tag).to_owned();
    if version.is_empty() {
        return None;
    }
    let html_url = html_url
        .filter(|u| is_allowed_release_url(u))
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/tag/{tag}"));
    Some(ReleaseInfo {
        version,
        tag,
        html_url,
    })
}

pub fn check_latest_release() -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let ua = format!("pace/{CURRENT_VERSION}");
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            "--",
            &url,
        ])
        .output()
        .map_err(|_| "curl not available".to_owned())?;

    if !out.status.success() {
        return Err("could not reach GitHub releases".to_owned());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_latest_release(&body).ok_or_else(|| "invalid release response".to_owned())
}

pub fn spawn_update_check(slot: UpdateSlot, waker: Option<Waker>) {
    thread::spawn(move || {
        let status = match check_latest_release() {
            Ok(info) if is_newer_version(&info.version, CURRENT_VERSION) => {
                UpdateStatus::Available(info)
            }
            Ok(_) => UpdateStatus::UpToDate,
            Err(msg) => UpdateStatus::Unavailable(msg),
        };
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(status);
        }
        if let Some(w) = waker {
            w();
        }
    });
}

pub fn spawn_self_update(slot: UpdateInstallSlot, waker: Option<Waker>) {
    thread::spawn(move || {
        let state = match install_latest_release(false) {
            Ok(Some((version, exe_path))) => UpdateInstallState::Ready { version, exe_path },
            Ok(None) => UpdateInstallState::Failed("already up to date".to_owned()),
            Err(msg) => UpdateInstallState::Failed(msg),
        };
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(state);
        }
        if let Some(w) = waker {
            w();
        }
    });
}

pub fn relaunch(exe_path: &Path) -> Result<(), String> {
    Command::new(exe_path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to restart {}: {e}", exe_path.display()))
}

pub fn open_url(url: &str) {
    if !is_allowed_release_url(url) {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").args(["--", url]).spawn();
}

#[cfg(target_os = "linux")]
fn linux_arch() -> Result<&'static str, String> {
    match env::consts::ARCH {
        "x86_64" => Ok("x86_64"),
        other => Err(format!("unsupported architecture: {other}")),
    }
}

#[cfg(target_os = "linux")]
struct TempDirGuard {
    path: PathBuf,
}

#[cfg(target_os = "linux")]
impl TempDirGuard {
    fn create(prefix: &str) -> Result<Self, String> {
        let base = env::temp_dir();
        let template = base.join(format!("{prefix}-XXXXXX"));
        let mut bytes = template
            .as_os_str()
            .to_string_lossy()
            .into_owned()
            .into_bytes();
        bytes.push(0);
        // SAFETY: `bytes` is a valid NUL-terminated mutable buffer ending in XXXXXX.
        let ptr = unsafe { libc::mkdtemp(bytes.as_mut_ptr().cast::<libc::c_char>()) };
        if ptr.is_null() {
            return Err("cannot create private temp dir".to_owned());
        }
        bytes.pop();
        let path_str = String::from_utf8_lossy(&bytes).into_owned();
        Ok(Self {
            path: PathBuf::from(path_str),
        })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(target_os = "linux")]
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(target_os = "linux")]
struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

#[cfg(target_os = "linux")]
impl TempFileGuard {
    fn create(dir: &Path, prefix: &str) -> Result<(Self, File), String> {
        let template = dir.join(format!("{prefix}-XXXXXX"));
        let mut bytes = template
            .as_os_str()
            .to_string_lossy()
            .into_owned()
            .into_bytes();
        bytes.push(0);
        // SAFETY: `bytes` is a valid NUL-terminated mutable buffer ending in XXXXXX.
        let fd = unsafe { libc::mkstemp(bytes.as_mut_ptr().cast::<libc::c_char>()) };
        if fd < 0 {
            return Err(format!(
                "cannot create temp file in {}: {}",
                dir.display(),
                std::io::Error::last_os_error()
            ));
        }
        bytes.pop();
        let path = PathBuf::from(String::from_utf8_lossy(&bytes).into_owned());
        // SAFETY: `mkstemp` returned a valid, owned file descriptor.
        let file = unsafe {
            use std::os::unix::io::FromRawFd;
            File::from_raw_fd(fd)
        };
        Ok((Self { path, armed: true }, file))
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

#[cfg(target_os = "linux")]
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(target_os = "linux")]
fn is_dir_writable(dir: &Path) -> bool {
    TempFileGuard::create(dir, ".pace-probe").is_ok()
}

#[cfg(target_os = "linux")]
fn open_regular_nofollow(path: &Path) -> Result<File, String> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("refusing non-regular file {}", path.display()));
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW);
    }
    opts.open(path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))
}

#[cfg(any(target_os = "linux", test))]
fn expected_sha256(sums: &str, asset: &str) -> Option<String> {
    for raw_line in sums.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            continue;
        };
        let name = raw_name.trim_start_matches('*');
        if name == asset && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn compute_sha256(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg("--")
        .arg(path)
        .output()
        .map_err(|_| "sha256sum not found".to_owned())?;
    if !out.status.success() {
        return Err("failed to compute sha256 checksum".to_owned());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .next()
        .map(|h| h.to_ascii_lowercase())
        .ok_or_else(|| "empty sha256sum output".to_owned())
}

#[cfg(any(target_os = "linux", test))]
fn escape_desktop_exec_path(exe: &Path) -> String {
    let s = exe.to_string_lossy();
    let needs_quotes = s.chars().any(|c| {
        matches!(
            c,
            ' ' | '\t'
                | '\n'
                | '"'
                | '\''
                | '\\'
                | '>'
                | '<'
                | '~'
                | '|'
                | '&'
                | ';'
                | '$'
                | '*'
                | '?'
                | '#'
                | '('
                | ')'
                | '`'
        )
    });
    if !needs_quotes {
        return s.into_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(any(target_os = "linux", test))]
fn render_desktop_entry(template: &str, exe_path: &Path) -> String {
    let exec_val = escape_desktop_exec_path(exe_path);
    let mut out = String::with_capacity(template.len() + exec_val.len());
    let mut replaced = false;
    for line in template.lines() {
        if !replaced && line.starts_with("Exec=") {
            out.push_str("Exec=");
            out.push_str(&exec_val);
            replaced = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if !replaced {
        out.push_str("Exec=");
        out.push_str(&exec_val);
        out.push('\n');
    }
    out
}

#[cfg(target_os = "linux")]
fn write_file_atomic(dst: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let parent = dst
        .parent()
        .ok_or_else(|| format!("invalid destination {}", dst.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    let (mut guard, mut file) = TempFileGuard::create(parent, ".pace-asset")?;
    file.write_all(bytes)
        .map_err(|e| format!("cannot write {}: {e}", dst.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(guard.path(), fs::Permissions::from_mode(mode));
    }
    drop(file);
    fs::rename(guard.path(), dst).map_err(|e| format!("cannot install {}: {e}", dst.display()))?;
    guard.disarm();
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_data_asset(src: &Path, dst: &Path) {
    let Ok(mut file) = open_regular_nofollow(src) else {
        return;
    };
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_ok() {
        let _ = write_file_atomic(dst, &buf, 0o644);
    }
}

#[cfg(target_os = "linux")]
fn install_desktop_entry(src: &Path, dst: &Path, exe_path: &Path) {
    let Ok(mut file) = open_regular_nofollow(src) else {
        return;
    };
    let mut template = String::new();
    if file.read_to_string(&mut template).is_ok() {
        let rendered = render_desktop_entry(&template, exe_path);
        let _ = write_file_atomic(dst, rendered.as_bytes(), 0o644);
    }
}

#[cfg(target_os = "linux")]
const MAX_SUMS_BYTES: usize = 1024 * 1024;

#[cfg(target_os = "linux")]
fn read_sums_bounded(path: &Path) -> Result<String, String> {
    let file = open_regular_nofollow(path)?;
    let mut buf = Vec::new();
    file.take((MAX_SUMS_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed to read SHA256SUMS: {e}"))?;
    if buf.len() > MAX_SUMS_BYTES {
        return Err("SHA256SUMS exceeds maximum allowed size".to_owned());
    }
    String::from_utf8(buf).map_err(|_| "SHA256SUMS is not valid UTF-8".to_owned())
}

pub fn run_cli_update() -> Result<(), String> {
    install_latest_release(true).map(|_| ())
}

#[cfg(not(target_os = "linux"))]
fn install_latest_release(_verbose: bool) -> Result<Option<(String, PathBuf)>, String> {
    Err("`pace update` is currently supported on Linux only".to_owned())
}

#[cfg(target_os = "linux")]
fn install_latest_release(verbose: bool) -> Result<Option<(String, PathBuf)>, String> {
    let arch = linux_arch()?;
    if verbose {
        println!("Checking for updates (current: v{CURRENT_VERSION})...");
    }
    let release = check_latest_release()?;

    if !is_newer_version(&release.version, CURRENT_VERSION) {
        if verbose {
            println!("Pace is already up to date (v{CURRENT_VERSION}).");
        }
        return Ok(None);
    }

    let exe_path = env::current_exe().map_err(|e| format!("cannot locate current binary: {e}"))?;
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "cannot determine install directory".to_owned())?;

    if !is_dir_writable(exe_dir) {
        return Err(format!(
            "v{} is available, but {} is not writable by your user.\nUpdate using your package manager or download from {}",
            release.version,
            exe_path.display(),
            release.html_url
        ));
    }

    let asset = format!("pace-linux-{arch}.tar.gz");
    let base_url = format!(
        "https://github.com/{REPO}/releases/download/{}",
        release.tag
    );

    let tmp_dir = TempDirGuard::create("pace-update")?;
    let archive = tmp_dir.path().join(&asset);
    let sums_path = tmp_dir.path().join("SHA256SUMS");

    if verbose {
        println!("Downloading Pace {} ({asset})...", release.tag);
    }
    let dl_archive = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "-o",
        ])
        .arg(&archive)
        .args(["--", &format!("{base_url}/{asset}")])
        .status()
        .map_err(|_| "curl not available".to_owned())?;
    if !dl_archive.success() {
        return Err("failed to download release archive".to_owned());
    }

    let dl_sums = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "-o",
        ])
        .arg(&sums_path)
        .args(["--", &format!("{base_url}/SHA256SUMS")])
        .status()
        .map_err(|_| "curl not available".to_owned())?;
    if !dl_sums.success() {
        return Err("failed to download SHA256SUMS".to_owned());
    }

    let sums = read_sums_bounded(&sums_path)?;
    let expected = expected_sha256(&sums, &asset)
        .ok_or_else(|| format!("checksum entry for {asset} not found"))?;
    let actual = compute_sha256(&archive)?;
    if expected != actual {
        return Err("SHA-256 checksum mismatch, aborting update".to_owned());
    }

    let untar = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .args(["--no-same-owner", "--no-same-permissions", "-C"])
        .arg(tmp_dir.path())
        .status()
        .map_err(|_| "tar not available".to_owned())?;
    if !untar.success() {
        return Err("failed to extract release archive".to_owned());
    }

    let new_bin = tmp_dir.path().join("pace");
    let mut src_file = open_regular_nofollow(&new_bin)
        .map_err(|_| "extracted archive did not contain regular 'pace' binary".to_owned())?;

    let (mut stage_guard, mut stage_file) = TempFileGuard::create(exe_dir, ".pace-new")?;
    std::io::copy(&mut src_file, &mut stage_file)
        .map_err(|e| format!("failed to stage new binary: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(stage_guard.path(), fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("failed to set permissions on staged binary: {e}"))?;
    }
    stage_file
        .sync_all()
        .map_err(|e| format!("failed to sync staged binary: {e}"))?;
    drop(stage_file);

    fs::rename(stage_guard.path(), &exe_path)
        .map_err(|e| format!("failed to replace {}: {e}", exe_path.display()))?;
    stage_guard.disarm();

    if let Some(data) = crate::paths::data_dir() {
        install_desktop_entry(
            &tmp_dir.path().join("pace.desktop"),
            &data.join("applications/pace.desktop"),
            &exe_path,
        );
        install_data_asset(
            &tmp_dir.path().join("pace.png"),
            &data.join(format!("icons/hicolor/{ICON_SIZE_DIR}/apps/pace.png")),
        );
    }

    if verbose {
        println!(
            "Updated Pace to {} ({}). Restart Pace to see what's new.",
            release.tag,
            exe_path.display()
        );
    }
    Ok(Some((release.version, exe_path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_newer_version_should_compare_semver_and_prereleases() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("0.1.1", "0.1.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));

        assert!(is_newer_version("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer_version("0.2.0-rc.1", "0.2.0"));
        assert!(is_newer_version("0.2.0-alpha.10", "0.2.0-alpha.2"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0-alpha.9"));
        assert!(is_newer_version("0.2.0-rc.1", "0.1.0"));
        assert!(!is_newer_version("0.2.0-rc.1", "0.2.0-rc.1"));
    }

    #[test]
    fn parse_latest_release_should_handle_escapes_nesting_duplicates_and_origin() {
        let json = r#"{
            "author": { "html_url": "https://evil.example/author", "tag_name": "v9.9.9" },
            "assets": [{ "tag_name": "v8.8.8", "html_url": "https://evil.example/asset" }],
            "tag_name": "v0.2.0",
            "html_url": "https:\/\/github.com\/fahadshahbaz\/pace\/releases\/tag\/v0.2.0",
            "body": "Notes with \"quotes\" and \\slash\\ and \u0021"
        }"#;
        let info = parse_latest_release(json).expect("valid release JSON");
        assert_eq!(info.tag, "v0.2.0");
        assert_eq!(info.version, "0.2.0");
        assert_eq!(
            info.html_url,
            "https://github.com/fahadshahbaz/pace/releases/tag/v0.2.0"
        );

        let evil_origin = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://evil.example/fahadshahbaz/pace/releases/tag/v0.2.0"
        }"#;
        let info_evil =
            parse_latest_release(evil_origin).expect("valid release with untrusted url");
        assert_eq!(
            info_evil.html_url,
            "https://github.com/fahadshahbaz/pace/releases/tag/v0.2.0"
        );

        let dup_key = r#"{
            "tag_name": "v0.2.0",
            "tag_name": "v9.9.9"
        }"#;
        assert!(parse_latest_release(dup_key).is_none());
    }

    #[test]
    fn parse_semver_and_url_should_reject_unsafe_characters() {
        assert!(parse_semver("v1.2.3-rc.1").is_some());
        assert!(parse_semver("1.2.3+build.42").is_some());
        for bad in [
            "v1.0.0-../../evil",
            "v1.0.0-rc?foo=bar",
            "v1.0.0-rc#frag",
            "v1.0.0-rc\x1b[31m",
            "v1.0.0-rc 1",
            " v1.0.0",
            "v1.0.0+bad/meta",
            "v1.0.0-01",
            "v1.a.0",
        ] {
            assert!(parse_semver(bad).is_none(), "expected reject for {bad:?}");
        }
        assert!(is_allowed_release_url(
            "https://github.com/fahadshahbaz/pace/releases/tag/v0.5.0"
        ));
        assert!(!is_allowed_release_url("https://example.com/evil"));
        assert!(!is_allowed_release_url(
            "https://github.com/fahadshahbaz/pace/releases/tag/v0.5.0\\x"
        ));
        assert!(!is_allowed_release_url(
            "https://github.com/fahadshahbaz/pace/releases/tag/v0.5.0\n"
        ));
    }

    #[test]
    fn expected_sha256_should_skip_blank_comments_and_invalid_hashes() {
        let sums = "\n# checksums\nmalformed-line\nzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz  pace-linux-x86_64.tar.gz\nshort  pace-linux-x86_64.tar.gz\nAABBCCDDEEFF00112233445566778899AABBCCDDEEFF00112233445566778899  *pace-linux-x86_64.tar.gz\n";
        assert_eq!(
            expected_sha256(sums, "pace-linux-x86_64.tar.gz").as_deref(),
            Some("aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899")
        );
        assert!(expected_sha256(sums, "other.tar.gz").is_none());
    }

    #[test]
    fn render_desktop_entry_should_use_resolved_exec_path() {
        let template = "[Desktop Entry]\nName=Pace\nExec=pace\nIcon=pace\n";
        let rendered = render_desktop_entry(template, Path::new("/home/user/.local/bin/pace"));
        assert!(rendered.contains("Exec=/home/user/.local/bin/pace\n"));
        assert!(!rendered.contains("Exec=pace\n"));

        let spaced = render_desktop_entry(template, Path::new("/opt/my apps/pace"));
        assert!(spaced.contains("Exec=\"/opt/my apps/pace\"\n"));
    }
}
