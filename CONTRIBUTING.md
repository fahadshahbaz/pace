# Contributing to Pace

Thanks for taking the time to contribute to Pace! Bug reports, feature ideas, docs improvements, and pull requests are all welcome.

## Guiding Principles

Pace aims to stay fast, minimal, and low-overhead:

- **Keep dependencies lean:** Avoid adding new crates unless they solve a real need cleanly. Keep `rune` at `default-features = false` unless a feature is essential.
- **Keep PRs focused:** One logical change per pull request makes review and testing easier.
- **Respect the GPL-3.0 license:** Any third-party assets (fonts, sound packs, word lists, icons) must be license-compatible (credit them in [CREDITS.md](CREDITS.md) when required).
- **Platform focus:** Linux (`x86_64`, Wayland, Vulkan) is the primary supported and tested target today. Please mention if a change affects X11, macOS, or Windows.

## Reporting Bugs & Suggesting Features

- **Bugs:** Use the [Bug Report template](.github/ISSUE_TEMPLATE/bug_report.yml). Include your Pace version, distro/compositor, steps to reproduce, and any logs or screenshots.
- **Features:** Use the [Feature Request template](.github/ISSUE_TEMPLATE/feature_request.yml). Before starting a large feature or refactor, please open an issue first so we can agree on scope and design.

## Development Setup

1. Install the system dependencies listed in [README.md](README.md#prerequisites).
2. Fork the repository and create a branch from `main`:
   ```sh
   git checkout -b feat/short-description
   ```
3. Rust's pinned nightly toolchain (`rust-toolchain.toml`) is picked up automatically by `rustup`, including `clippy` and `rustfmt`.
4. Run the app locally:
   ```sh
   cargo run
   ```

## Before Opening a Pull Request

Run the same checks that CI enforces in [.github/workflows/ci.yml](.github/workflows/ci.yml):

```sh
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --no-default-features
```

If you edit `install.sh`, also run:

```sh
sh -n install.sh
shellcheck install.sh
```

Add unit tests for new logic or bug fixes when practical, and include a screenshot or short clip for UI changes.

## Commit Messages

Use [Conventional Commits](https://www.conventionalcommits.org/) with a clear subject line and, for non-trivial changes, a short description explaining **why**:

```text
feat(theme): load optional colors.ini overrides

Allows external wallpaper theming tools to override colors without
touching config.ini. Falls back to the selected built-in theme if
the file or any key is missing.
```

Common prefixes: `feat`, `fix`, `docs`, `refactor`, `style`, `test`, `chore`.

## License

By contributing to Pace, you agree that your contributions will be licensed under the [GNU General Public License v3.0](LICENSE).
