# HaumeaDock

A small floating dock for Windows 10/11, written in Rust. A dark capsule sits
centred above the taskbar with your pinned and running apps, plus a clock.

![HaumeaDock](docs/screenshot.png)

## Features

- Pinned apps and running apps with their real icons (Store apps included)
- Click to switch, click again to minimise, click repeatedly to cycle windows;
  middle-click opens a new window
- Right-click menu: open, pin/unpin, close / close all
- Drag pinned apps to reorder them
- Status dots: grey = running, accent = active
- Never steals focus; clicks around the capsule go to the window underneath
- Hides while a fullscreen app (game, video) is in front
- Tray icon: open/reload settings, start with Windows, quit
- Settings in a plain `config.toml`, picked up live while the dock runs
- Light on resources: starts in ~130 ms, idle CPU ≈ 0 %, updates within ~100 ms
  of a window opening or closing, no GDI/USER handle growth

## Install

1. Download `HaumeaDock-<version>-windows-x64.zip` from
   [Releases](../../releases) and unzip it anywhere.
2. Run `HaumeaDock.exe`. To start it with Windows, use the tray icon's
   **เปิดพร้อม Windows** item.

Only one dock runs at a time; starting it again does nothing.

## Settings

`%APPDATA%\HaumeaDock\config.toml` is created on first run. Edit it in any text
editor (tray → **เปิดไฟล์ตั้งค่า**); changes apply within a couple of seconds.

```toml
version = 1
accent = "#f5b54a"          # status-dot colour, #rrggbb
show_clock = true
clock_format = "%H:%M"      # chrono strftime, e.g. "%-I:%M %p"
bottom_margin = 12          # gap above the taskbar, 0–200
hide_on_fullscreen = true
start_with_windows = false

[[pinned]]
path = 'C:\Windows\explorer.exe'
name = "ไฟล์"               # optional; read from the app otherwise

[[pinned]]                  # Store apps are pinned by their AppUserModelID
aumid = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
name = "Calculator"
```

Easiest way to pin something: right-click it on the dock while it runs → **ปักหมุด**.

If the file can't be parsed, it is kept as `config.toml.broken` and the dock
starts with defaults, so nothing you wrote is lost.

Logs (release build): `%APPDATA%\HaumeaDock\logs\haumeadock.log`.

## Command line

| Flag | What it does |
|---|---|
| `--dump-windows` | Print every top-level window and why it is shown or hidden, then exit |
| `--fake` | Use built-in sample windows instead of the real ones (UI work, non-Windows) |
| `--config <path>` | Use another config file |
| `--debug` | Reserved for the debug panel |

Set `RUST_LOG=debug` (or `trace`) for more log detail.

## Building

Requires Rust 1.98+ (edition 2024).

```sh
cargo run              # debug build, logs to the console
cargo run -- --fake    # sample data; also works on Linux for UI work
cargo test             # core logic runs anywhere; icon tests need Windows
cargo build --release  # target/release/haumea-dock.exe
```

`cargo run --example make_icon` regenerates `assets/icon.ico` from the
code-drawn logo (`src/icon_art.rs`).

Design and development notes (in Thai) are in [`plan.md`](plan.md).

## Known issues

- **Primary monitor only.** Multi-monitor support is planned for later.
- **Elevated apps:** if an app runs as administrator and the dock doesn't,
  Windows won't let the dock switch to it (UIPI). Run the dock elevated if you need that.
- **Store apps pinned by exe:** pinning `calc.exe` gives a separate button from the
  running Calculator. Pin Store apps by `aumid` (or right-click → ปักหมุด while running).
- **Memory:** about 55 MB private / 80 MB working set, mostly the OpenGL driver;
  above the 40 MB goal in `plan.md`.
- **Tooltips and the right-click menu** are separate small windows above the dock;
  on some systems the first one may appear a frame late.
- No window thumbnails on hover, no macOS-style magnification (not planned for v1).

## License

MIT — see [`LICENSE`](LICENSE). Bundled fonts (Inter, Noto Sans Thai) are under
the SIL Open Font License; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
