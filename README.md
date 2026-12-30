<div align="center">
  <img src="assets/pace.png" alt="Pace" width="128" height="128" />

  # Pace

  **A native, offline typing test built for speed and focus**

  No browser tab, no account, no cloud sync. Pace is a GPU-accelerated desktop app in Rust + [Rune](https://github.com/anomalyco/rune) with local SQLite history, live-reloading `colors.ini` theming for Wayland setups, and a keyboard-first workflow.
  Rebuilt from the [original Vala/GTK4 app](https://github.com/fahadshahbaz/pace-vala) for Linux (`x86_64`), with macOS and Windows planned later.
</div>

<p align="center">
  <img src="assets/showcase.jpg" alt="Pace running in Monochrome theme" width="100%" />
</p>

## Features

- **Keyboard-first workflow**: Switch modes, themes, dictionaries, and settings from the Command Palette without leaving the home row.
- **Smooth typing canvas**: GPU-rendered 3-line view with smooth caret glide, line transitions, focus mode, and Line, Block, or Underline styles.
- **Ghost cursor**: Race your PB, recent average, daily best, last test, or a custom WPM target (committed mistakes push it ahead, matching Monkeytype).
- **Modes & modifiers**: Word (`10` to `100`) and timed (`15` to `120`s) tests, punctuation, numbers, difficulty (`expert`, `master`), blind mode, confidence mode (`on`, `max`), min speed/accuracy limits, 4 English lists (`200` to `10k`), and `Ctrl+Click` to turn off active mode badges.
- **Results & local stats**: Net/raw WPM, accuracy, consistency, interactive chart, 52-week heatmap, personal bests, CSV export, and missed-word drills, stored locally in SQLite.
- **Themes, fonts & scaling**: 19 built-in themes plus live-reloading `colors.ini` overrides, system monospace font picker, auto/manual UI scaling, alignment presets, and searchable settings.
- **Keypress audio**: NovelKeys Cream, Akko Lavender, and Rubber Keys sound packs with pure-Rust native playback.

## Keyboard-First Workflow

Pace is built to keep your hands on the keyboard from start to finish:

- **Command Palette** handles modes, dictionaries, themes, and actions without hunting through menus.
- **Fast test loop** lets you restart, repeat the same run, drill missed words, or open stats right after finishing.
- **In-app reference** lives under **Settings → Shortcuts** whenever you want to look up or revisit a binding.

## Install (Linux x86_64)

Install the latest release into `~/.local/bin/pace` (no `sudo` required, SHA-256 verified):

```sh
curl -fsSL https://raw.githubusercontent.com/fahadshahbaz/pace/main/install.sh | sh
```

Update anytime from the terminal:

```sh
pace update
```

Or download `pace-linux-x86_64.tar.gz` and `SHA256SUMS` directly from [GitHub Releases](https://github.com/fahadshahbaz/pace/releases).

## Building from Source

### Prerequisites

- Rust **nightly** toolchain (pinned via `rust-toolchain.toml`)
- A C compiler (`clang` or `$CC`) and `pkg-config`
- Linux dev headers for audio (`alsa-lib`), Wayland, `libxkbcommon`, and Vulkan (SQLite is bundled)

**Arch Linux / CachyOS:**
```sh
sudo pacman -S rustup clang pkgconf alsa-lib wayland libxkbcommon vulkan-headers vulkan-icd-loader
```

**Fedora:**
```sh
sudo dnf install clang pkgconf-pkg-config alsa-lib-devel wayland-devel libxkbcommon-devel vulkan-loader-devel
```

**Ubuntu / Debian:**
```sh
sudo apt install clang pkg-config libasound2-dev libwayland-dev libxkbcommon-dev libvulkan-dev
```

> **Platform status:** Linux (`x86_64`, Wayland, Vulkan) is the only supported and tested target today. X11 is currently untested. **macOS** support is in progress (`direct-metal`, macOS paths, polling fallback for `colors.ini`, and `open` for release links, checked in CI but untested on real hardware) and **Windows** is planned next. If you want to help test on macOS or Windows, please open an issue on [GitHub Issues](https://github.com/fahadshahbaz/pace/issues) with your OS version, hardware/GPU, and any rendering, font, audio, or shortcut issues.

### Build & Run

```sh
# Debug build and run
cargo run

# Lean release build (without devtools)
cargo build --release --no-default-features
./target/release/pace
```

### Tests & Lint

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Configuration & Data

Pace uses the same paths as `pace-vala`, so existing configs and test history carry over automatically:

- Config file: `~/.config/pace/config.ini`
- Custom color overrides (optional): `~/.config/pace/colors.ini`
- Stats database: `~/.local/share/pace/pace.db`

### Custom Colors (`colors.ini`)

Create `~/.config/pace/colors.ini` (or `$XDG_CONFIG_HOME/pace/colors.ini`) to override the built-in theme without modifying `config.ini` (useful for wallpaper theming tools like `matugen`, `wallust`, `pywal`, or [Noctalia](https://github.com/noctalia-dev/community-templates/tree/main/pace)). On Linux, Pace watches the file via `inotify` (with a 1-second polling fallback elsewhere) and live-reloads changes as the `Custom` theme with no restart needed; missing files, omitted keys, or invalid values fall back to your selected built-in theme.

**Noctalia users:** Pace has an official [community template](https://github.com/noctalia-dev/community-templates/tree/main/pace) that generates `colors.ini` automatically for both dark and light modes.

Supported formats: `#RGB`, `#RRGGBB`, and `#RRGGBBAA` (leading `#` and quotes are optional). Comment lines starting with `#` or `;` and `[section]` headers are ignored.

```ini
bg = #121622
surface = #1b2233
sub_surface = #242e44
border = #7aa2f7
# border_alpha = 0.18
text = #e6edf3
text_muted = #6b768c
text_subtle = #8fa3c7
accent = #ff7a93
error = #f7768e
overflow = #db4b4b
```

Derived shades (cards, hover fills, and contrast ink) are recomputed automatically. You can still switch back to built-in themes from Settings, the Command Palette, or `Shift+Tab`.

## Why Rust & Rune

- **Moving off Vala/GTK4**: Switching to Rust + Rune gave direct Vulkan rendering control, tighter caret and line-scroll motion, and a single self-contained binary with bundled SQLite and pure-Rust audio (`cpal`, embedded WAV packs, 16-voice mixer).
- **Exact monospace layout**: Pace reads only the needed font tables to measure glyph width (caching the ratio in `$XDG_CACHE_HOME/pace/font-ratio.cache`) and uses Knuth-Plass line breaking with zero letter spacing so the caret stays locked to the grid.
- **Responsive keystroke path**: Audio stream opening and recovery run off the typing thread, sound packs decode lazily, system font discovery runs in the background, and layout geometry is cached across scaled frames.
- **Ghost cursor & UI scaling**: The ghost cursor tracks Rune's zoomed coordinate space, glides smoothly across line wraps, and mirrors Monkeytype-style penalty pacing when wrong words are committed.

## Acknowledgements & Credits

Heavily inspired by [Monkeytype](https://monkeytype.com) and its community. Detailed attribution for audio recordings, dictionaries, icons, and libraries is in [CREDITS.md](CREDITS.md).

## Contributing

Contributions, bug reports, and feature ideas are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions, checks, and pull request guidelines.

## License

Pace is free software licensed under the [GNU General Public License v3.0](LICENSE) (GPL-3.0).
