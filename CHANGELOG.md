# Changelog

## 0.6.0

- Added Zen free-type mode (`mode bar`, Settings, and Command Palette) with `Shift+Enter` to finish, live word count HUD, left-anchored greedy wrapping, locked/hidden inactive align and length controls, and disabled repeat test.
- Matched Monkeytype Zen scoring: trimmed trailing pauses under 7 seconds before `Shift+Enter` (capping timeline buckets to the adjusted end), counted word-separator spaces in character breakdown, and saved valid results (`>= 15s`, non-AFK, `0..=350` WPM/raw) to stats history with a new `zen` history filter pill.
- Reduced allocations and UI rebuild work across typing, charts, stats, engine, palette, and theme parsing by reusing layout/justify buffers, coalescing adjacent typing spans, adding ASCII fast paths, caching hot SQLite statements, streaming CSV exports, guarding no-op hover events, and using a constant circle lookup table.
- Shared `atomic_write` and config helpers, removed minor dead code, disabled optimization on build-override profiles to speed up builds, and added CLI acceptance tests for version, help, and update flags.

## 0.5.2

- Fixed Linux `inotify` watching stopping after parent directory deletion or replacement so `colors.ini` live reload survives dotfile manager swaps (falling back to polling if re-arming fails).
- Improved local stats query performance by aligning SQLite indexes with personal bests queries, removing the redundant `idx_results_mode` index, avoiding duplicate date evaluation in `daily_activity`, and caching hot statements.
- Centralized XDG directory resolution and ignored empty or relative `XDG_*` paths per the XDG Base Directory spec.
- Split internal app state, ghost cursor tracking, and snapshot scenes out of `src/main.rs` with no behavior change.
- Linked the official Noctalia community template in the README and updated the `colors.ini` watching note.

## 0.5.1

- Replaced 1-second `colors.ini` polling with Linux `inotify` watching to avoid idle wakeups while keeping polling fallback on other platforms.
- Added `/` shortcut to focus the Settings search bar, reset search focus when leaving Settings, and made `Escape` blur an empty focused search field before closing Settings.
- Fixed block caret height and horizontal padding so descenders like `g` sit cleanly inside the block.
- Fixed the About update button overlapping its spinner and label when switching back to `Check again`.
- Fixed the footer theme label and version jumping when switching themes.
- Softened drop shadows on dropdowns, modals, and the command palette, and polished What's New modal enter/exit motion and backdrop.
- Hardened security and I/O: upgraded `rusqlite` to `0.41` (patching SQLite WAL CVE `RUSTSEC-2026-0459`), tightened updater/install validation (strict semver, HTTPS-only `curl`, URL checks, safe `tar` flags), bounded config/theme/cache reads with atomic cache writes, and neutralized spreadsheet formulas in CSV exports.
- Added weekly `cargo-audit` CI checks and GitHub Artifact Attestations for release builds.

## 0.5.0

- Added live reload for `~/.config/pace/colors.ini` so palette changes apply automatically while Pace is open without restarting.
- Added Blind mode to hide error colors, underlines, and overflow highlights while typing (results still grade accurately).
- Added Confidence mode (`Off`, `On`, `Max`) to prevent backspacing into previous words or disable backspace completely while typing.
- Added `Ctrl+Click` on active mode badges to turn them off directly while keeping normal click cycling intact.
- Fixed the ghost cursor jumping across line wraps and mismatched arena width when UI scale is zoomed, and reused `LayoutCache` across scaled frames.
- Improved startup performance by caching monospace character width ratios in `$XDG_CACHE_HOME/pace/font-ratio.cache` and seeking only needed font tables.
- Removed unused no-op `wayland-csd-frame` and `wayland-csd-title` Rune features from `Cargo.toml`.

## 0.4.0

- Added Ghost cursor pacing with personal best, last 10 average, daily best, last test, and custom WPM targets, style options, idle badge cycling, Settings controls, and Command Palette commands.
- Matched Monkeytype-style pacing correction: committing a wrong word pushes the ghost cursor ahead, and fixing and resubmitting it removes the penalty.
- Added 4 new themes (19 total): Lumon (dark) plus Paper, Serika Light, and Catppuccin Latte (first light themes).
- Added adaptive `ink_overlay` hairlines and hover fills so Stats and Typing views stay crisp on light themes.
- Indexed all themes in the Command Palette with `dark` and `light` search keywords (including custom `colors.ini` overrides) and raised the palette result cap to 20.
- Fixed the Command Palette list clipping the 9th row by sizing the scroll container to 8 exact rows.
- Dropped unused `headless` and `png` Rune features from lean release builds (removing `rune-codecs`).
- Streamlined the README Features and Keyboard-First Workflow sections.

## 0.3.0

- Added optional custom color palette overrides via `~/.config/pace/colors.ini` for wallpaper theming tools and personal palettes.
- Surfaced active `colors.ini` overrides as `Custom` in the footer, Settings theme row/dropdown, and Command Palette while keeping built-in theme switching and automatic fallback intact.
- Added the Rubber Keys sound pack.
- Added Difficulty modes (`Normal`, `Expert`, `Master`), minimum speed fail threshold, and active mode notices above the typing arena.
- Enforced HTTPS-only TLS 1.2+ on updater requests.

## 0.2.1

- Unified toast notifications (success, info, warning, error) into the bottom-center pill across every page, including the typing screen.
- Pinned the Settings section header above the scroll area so scrolled content no longer shows behind it.
- Deferred slider config saves until drag release for smoother dragging and fewer disk writes.
- Sped up startup by loading config once, discovering system fonts in the background, and decoding sound packs lazily.
- Moved audio stream opening and recovery off the keystroke path to keep typing responsive.
- Indexed the stats activity query, cut duplicate personal best queries, and surfaced database read errors instead of ignoring them.
- Properly escaped CSV exports, stopped silently skipping bad rows, and removed blocking `VACUUM` when clearing history.
- Precomputed command palette search keys and reset selection to the first match when typing a new query.
- Fixed the font family dropdown accessibility label, cleaned up stale About/fallback text, and dropped the unused `embedded-sans` Rune feature.

## 0.2.0

- Added in-app self-update directly from the update notification with one-click update and restart.
- Replaced the update popup with a minimal bottom-center pill with smooth enter, morph, and click-to-dismiss animations.
- Added a live Transparent background toggle and Background opacity slider in Settings (blur controlled by your compositor).
- Hid opaque typing canvas fade strips while Transparent background is enabled.
- Added the Everforest dark theme (15 built-in themes).
- Exposed all non-slider settings, system monospace fonts, UI scale, and update actions in the command palette.
- Adopted a 12-spoke classic radial spinner across update checks and loading states.
- Set the Wayland `app_id` to `pace` so compositor window rules match reliably.
- Eliminated startup layout settling by snapping outer containers and footer geometry on launch.

## 0.1.1

- Added `pace -v`, `version`, `-h`, `--help`, and `help` CLI flags.
- Wrapped typing lines dynamically when extra letters overflow so trailing words never clip.
- Positioned the language badge right above test text without shifting the arena.
- Fixed instant layout updates on Stats, Settings, and Results (including `load more`).
- Filtered short legacy tests (<10 words / <15s) out of Momentum and best WPM stats.
- Added a rotating loader and smooth transitions for update checks, modals, toasts, and PB crown.
- Restrained button press scale, unified toggle switches, and fixed dropdown/overlay exit animations.
- Saved and restored window size and maximized state across restarts.
- Hardened SQLite errors, atomic config saves, scoped personal bests, audio recovery, and WCAG contrast.
- Added accessible roles/labels, hardened the self-updater and desktop install, and tightened font parsing.

## 0.1.0

- First Linux release (Wayland, Vulkan), built in Rust + Rune for zero-lag GPU rendering.
- Fluid smooth caret with subtle motion blur, soft line scroll, and Line, Block, or Underline styles.
- Live system monospace font picker with glyph-width measurement and Knuth-Plass balanced Justify.
- Split borderless mode bar, optional shortcut hints, and focus-mode fade while typing.
- Instant Tab / Ctrl+K command palette and searchable two-column Settings.
- Pure-Rust mechanical switch audio (cpal / PipeWire & ALSA) with two embedded switch packs.
- Bundled SQLite stats: interactive chart, 52-week heatmap, split PBs, practice mode, and CSV export.
- Frameless GTK/Qt-style Linux controls, 14 themes, Auto OS scaling, and pace update CLI.
