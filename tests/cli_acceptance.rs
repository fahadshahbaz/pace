use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_pace");

struct TempHome {
    dir: PathBuf,
}

impl TempHome {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pace-cli-accept-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create isolated temp home");
        Self { dir }
    }

    fn run(&self, args: &[&str], empty_path: bool) -> Output {
        let mut cmd = Command::new(BIN);
        cmd.args(args)
            .env("HOME", &self.dir)
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("XDG_DATA_HOME", self.dir.join("data"))
            .env("XDG_CACHE_HOME", self.dir.join("cache"));
        if empty_path {
            let empty_bin = self.dir.join("empty-bin");
            fs::create_dir_all(&empty_bin).expect("create empty bin dir");
            cmd.env("PATH", empty_bin);
        }
        cmd.output().expect("execute pace binary")
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn cli_version_flags_print_package_version_and_exit_zero() {
    let home = TempHome::new("version");
    let expected = format!("pace {}\n", env!("CARGO_PKG_VERSION"));

    for flag in ["--version", "-V", "-v", "version"] {
        let out = home.run(&[flag], false);
        assert!(out.status.success(), "{flag} failed: {:?}", out.status);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            expected,
            "unexpected stdout for {flag}"
        );
        assert!(
            out.stderr.is_empty(),
            "unexpected stderr for {flag}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn cli_help_flags_print_usage_and_exit_zero() {
    let home = TempHome::new("help");
    let expected_header = format!(
        "pace {} - minimalist, keyboard-centric typing test",
        env!("CARGO_PKG_VERSION")
    );

    for flag in ["--help", "-h", "help"] {
        let out = home.run(&[flag], false);
        assert!(out.status.success(), "{flag} failed: {:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.starts_with(&expected_header),
            "missing header for {flag}: {stdout}"
        );
        for needle in ["Usage:", "pace update", "-v, --version", "-h, --help"] {
            assert!(
                stdout.contains(needle),
                "missing {needle:?} in help output for {flag}: {stdout}"
            );
        }
        assert!(
            out.stderr.is_empty(),
            "unexpected stderr for {flag}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn cli_update_reports_error_and_exits_nonzero_when_curl_missing() {
    let home = TempHome::new("update-err");
    let out = home.run(&["update"], true);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with("error: "),
        "expected 'error: ...' on stderr, got: {stderr:?}"
    );
}
