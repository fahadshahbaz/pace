<div align="center">
  <img src="assets/pace.png" alt="Pace" width="128" height="128" />

  # Pace

  **A minimalistic, keyboard-centric typing experience**

  GPU-accelerated desktop app written in Rust with [Rune](https://github.com/anomalyco/rune), inspired by [Monkeytype](https://monkeytype.com).
  Rebuilt from the [original Vala/GTK4 app](https://github.com/fahadshahbaz/pace-vala) in Rust for fast native performance on Linux (`x86_64`), with macOS and Windows planned for later.
</div>

<p align="center">
  <img src="assets/showcase.jpg" alt="Pace running in Monochrome theme" width="100%" />
</p>

## Features

- **Keyboard-Centric Workflow**: Control modes, themes, languages, and actions from the floating Command Palette (`Tab` or `Ctrl+K`) without leaving the home row.
- **GPU-Accelerated Typing Canvas**: 3-line rolling paragraph layout with crisp subpixel typography, fluid smooth caret glide with subtle motion blur, soft line scroll transitions with edge fades, and Line, Block, or Underline cursor styles.
- **Minimal Interface & Native Window Chrome**: Split borderless mode bar, optional stacked shortcut hints (`esc` / `tab`, toggleable in Settings), focus-mode fade while typing, floating circular GTK/Qt-style window controls on Linux, and native caption controls on macOS and Windows.
- **Modes & Modifiers**:
  - Word limits: `10`, `25`, `50`, `100` words.
  - Timed limits: `15`, `30`, `60`, `120` seconds.
  - Punctuation modifier: capitalization, periods, commas, quotes, and semicolons.
  - Numbers modifier: real-world numeric tokens interspersed naturally.
  - Minimum accuracy fail threshold: `Off`, `90%`, `95%`, `98%`, `100%`.
  - Embedded dictionaries: `English 200`, `English 1k`, `English 5k`, and `English 10k`.
- **Minimal Results & Stats Dashboard**:
  - Clean Results view showing Net WPM, inline PB badge, Accuracy, interactive WPM/Raw/error chart, character breakdown (`ok / err / ext / miss`), Consistency, Time, icon actions, and themed footer.
  - Full Stats dashboard with overview strip, split `words` / `time` personal bests, 52-week activity heatmap, Momentum & History tables, filter pills, and CSV export stored locally in SQLite.
  - Targeted practice: press `p` on the Results screen to immediately drill missed words.
- **Searchable Settings**:
  - Centered two-column layout with instant cross-category search, `Preferences`, `Appearance`, `Typing`, `Sound`, `Shortcuts`, and `About`.
  - Live Caret Style preview cards, anchored theme/font/option dropdowns, round pill toggles (including `Shortcut hints`), and 5-stop stepped sliders for **Font size** and **Volume**.
- **Themes, Fonts & Display Scaling**:
  - 15 built-in themes with contrast-safe ink tokens: Monochrome (default), Serika Dark, Tokyo Night, Catppuccin Mocha, One Dark Pro, Dracula, Nord, Gruvbox Dark, Everforest, Rosé Pine, GitHub Dark, Iceberg Dark, Lime, Superuser, and Terminal.
  - Live system monospace **Font family** picker (defaulting to `JetBrainsMono Nerd Font`) with TTF/OTF/TTC advance-width measurement so the caret and line layout stay pixel-locked for any chosen font.
  - Automatic OS text-size scaling (`Auto`) plus manual `UI scale` overrides (`100%`, `110%`, `125%`, `150%`) via device-scale zoom so glyphs, icons, and hairlines stay razor-sharp.
  - Arena font scaling from `26px` to `52px`, configurable alignment (`Left`, `Center`, `Right`, and Knuth-Plass balanced `Justify`), and width presets (`Normal`, `Wide`, `Max`).
- **Keypress Audio Feedback**: NovelKeys Cream, Akko Lavender, and Rubber Keys sound packs with embedded WAV assets and a pure-Rust cross-platform audio backend (`cpal`: PipeWire/ALSA on Linux, CoreAudio on macOS, WASAPI on Windows).

## Keybindings

### Global

- `Ctrl+,`: Open or close Settings
- `Shift+Tab`: Cycle to next theme
- `Ctrl+=` / `Ctrl+-` / `Ctrl+0`: Increase, decrease, or reset typing font size

### While Typing

- `Tab` or `Ctrl+K`: Open Command Palette
- `Escape`: Restart test with new words
- `Ctrl+Backspace`: Delete entire word
- `Backspace`: Delete character

### On Results Screen

- `Enter`: Repeat same test
- `Escape`: Start new test
- `p`: Practice missed words
- `s`: Open Stats dashboard

### In Settings

- `Escape`: Close open dropdown, clear search query, or return to app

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

> **Platform status:** Linux (`x86_64`, Wayland, Vulkan) is the only supported and tested target today. X11 is currently untested. macOS and Windows are planned future targets (currently unbuilt and untested; time formatting, fonts, clipboard/URL actions, self-update, and config paths still use Linux/POSIX APIs).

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

Create `~/.config/pace/colors.ini` (or `$XDG_CONFIG_HOME/pace/colors.ini`) to override the built-in theme without modifying `config.ini` (useful for wallpaper theming tools like `matugen`, `wallust`, `pywal`, or Noctalia). If the file exists, Pace loads it on startup as the `Custom` theme; missing files, omitted keys, or invalid values fall back to your selected built-in theme.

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

## Acknowledgements & Credits

Heavily inspired by [Monkeytype](https://monkeytype.com) and its community. Detailed attribution for audio recordings, dictionaries, icons, and libraries is in [CREDITS.md](CREDITS.md).

## Contributing

Contributions, bug reports, and feature ideas are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions, checks, and pull request guidelines.

## License

Pace is free software licensed under the [GNU General Public License v3.0](LICENSE) (GPL-3.0).
