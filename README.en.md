<p align="center"><img src="packaging/recorte.svg" alt="Recorte logo" width="96"></p>

# Recorte

[![CI](https://github.com/semzebra/recorte/actions/workflows/ci.yml/badge.svg)](https://github.com/semzebra/recorte/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/semzebra/recorte)](https://github.com/semzebra/recorte/releases/latest)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

[Português](README.md) · **English**

A lightweight screenshot tool for Linux, written in Rust, with a Flameshot-style annotation editor:
arrows, text, numbered markers, highlighter, redaction and more. It is a single executable, keeps no
background process running and needs no development libraries on your system.

![Recorte editor with the toolbar, the arrow options panel, numbered markers and a dashed ellipse](docs/img/editor.png)

_Editor over a demo image (`RECORTE_DEMO=1`)._

> **Status:** a personal project, developed and tested on Debian 12 + GNOME + Wayland. X11 capture
> and installation on Ubuntu/Mint are implemented but **not yet validated on real machines**
> (see [Compatibility](#compatibility)). Reports are very welcome.

## Features

- **Region capture** with a pixel magnifier (shows the color in hex) and multi-monitor support.
- **Full screen** capture with no selection, and a configurable **delay** before capturing.
- **Editor:** pencil, line, arrow, rectangle, circle, highlighter, text (with a "label" background),
  numbered marker and redact (solid bar or pixelate); dashed or dotted strokes; shadow; move, delete, undo and redo.
- **Sensitive data:** suggests solid bars over emails, passwords, tokens and more, reading the capture on your own computer (optional, needs Tesseract).
- **After capturing:** copy and/or save (PNG, JPG or WebP), with a flash and shutter sound,
  a notification with a thumbnail and buttons.
- **Settings** in their own window, light/dark theme, and global shortcuts on GNOME.
- **Take the capture further:** **pin it on screen** (floating window, `Ctrl+P`) or **open it with**
  another program (`Ctrl+O`).
- **Languages:** Portuguese (Brazil), English (US) and Spanish (Spain), in Settings > General.
  "Automatic" follows the system language.
- **Wayland and X11:** on Wayland the capture comes from the system portal; on X11 the screen is
  read directly from the server.

## Installation

### .deb package (Debian, Ubuntu, Mint)

Download the `.deb` from the [Releases](https://github.com/semzebra/recorte/releases) page and install it:

```bash
sudo apt install ./recorte_*_amd64.deb
```

Then bind the Print key to Recorte. On GNOME, use **Settings > Shortcuts** inside Recorte
(`recorte --settings`). On other desktops (Mint's Cinnamon, XFCE, KDE), create the shortcut in your
system's keyboard settings with the command `recorte` (or `recorte --fullscreen`).

### From source

You need [Rust](https://rustup.rs) 1.95 or newer.

```bash
git clone https://github.com/semzebra/recorte.git
cd recorte
./install.sh --shortcut    # builds, installs to ~/.local/bin and binds Print (GNOME)
```

Other installer options: `./install.sh` (no shortcut), `--update [BRANCH]` (fetches the latest
version of the branch from GitHub, rebuilds and reinstalls; default: the current branch),
`--remove-shortcut` and `--uninstall`.

To build the `.deb` yourself:

```bash
cargo install cargo-deb --locked
./packaging/build-deb.sh   # output in target/dist/debian/
```

## Compatibility

| Environment | Status |
|---|---|
| Debian 12, GNOME, Wayland | tested |
| X11 session (Mint/Cinnamon, Ubuntu on Xorg) | direct capture from the X server, no portal; implemented, **still being validated** |
| Ubuntu 22.04+ and Linux Mint 21+ | expected (the executable needs glibc 2.35), not tested yet |
| KDE and others on Wayland | capture uses the system portal; the global shortcut is not set up automatically |
| Windows | not supported yet |

The global shortcuts that Recorte configures exist only for GNOME; on other desktops you create the
shortcut by hand (see above). Test reports from other environments are welcome in the
[issues](https://github.com/semzebra/recorte/issues).

## Capture modes

```bash
recorte                    # pick a region and open the editor (Print key)
recorte --fullscreen       # capture the whole screen and copy/save directly, no selection
recorte --delay [SECONDS]  # wait before capturing (0 = now; no number: the configured delay, or 3 s)
recorte --fullscreen --delay 5
recorte --settings         # settings window
recorte --version
```

On GNOME you can bind each mode to a key in **Settings > Shortcuts** (suggestions: `Shift+Print` for
full screen and `Ctrl+Print` for a region with a delay). The modes are also in the app menu
(right-click the icon).

- **Full screen** captures all monitors together and acts right away, following **Settings > General**,
  without going through the editor.
- **Delay** applies to every capture: set it in **Settings > General** (0 = now, the default). It shows
  "Capturing in N s" and removes the notice before the capture so it does not appear in the image.
  Useful for menus and tooltips. `recorte --delay N` uses N seconds just that once.

## Notification

After copying or saving, Recorte shows a notification with a thumbnail and buttons: **Open** and
**Open folder** (if it saved) or **Save** (if it only copied). The buttons respond for about 12
seconds, then the process exits. The notification is not kept in the GNOME list. You can turn it off,
or just the thumbnail, in **Settings > General**.

## Editor

Open Recorte (Print key) and **drag** to choose the region. With several monitors, each gets its own
window. Once you choose, the toolbar appears next to the selection. Each tool remembers its own
color, thickness and style, shown in the panel right below the toolbar (click the color dot to open
or close it).

| Tool | Key | Notes |
|---|---|---|
| Move | 1 or M | drag elements, the selection (from inside) or the handles; click selects, `Delete` removes |
| Pencil | 2 | freehand drawing |
| Line | 3 | solid, dashed or dotted |
| Arrow | 4 | same |
| Rectangle | 5 | same |
| Circle | 6 | same |
| Highlighter | 7 | |
| Text | 8 | click and type, Enter confirms; the "Label" style adds a colored background |
| Number | 9 | markers 1, 2, 3… on each click |
| Redact | 0 | solid bar (default), for sensitive information; the "Pixelate" style is only a visual effect, since pixelated text can be recovered |

Text, numbers and strokes accept a **shadow**.

**Sensitive data:** with the optional `tesseract-ocr` package installed, the editor reads the chosen region in
the background, outlines emails, Brazilian IDs (CPF, CNPJ), cards, phone numbers, IPs, tokens, passwords, Pix
keys and license plates, and offers to **Cover** them (`T` key) with solid bars or **Ignore** them. Nothing
leaves the computer. Reading can miss data: check the image before sharing. Turn it off in Settings >
General. For an existing file, use `recorte --scan image.png -o output.png`.

Keys: `Enter` or `Ctrl+C` copies and exits · `Ctrl+S` saves · `Ctrl+P` pins on screen · `Ctrl+O` opens
in another program · `Ctrl+Z` undoes · `Ctrl+Shift+Z` or `Ctrl+Y` redoes · `Esc` cancels (asks for a second `Esc` if there are annotations). While
dragging: `Space` moves the whole selection · `Shift` keeps proportions (square, or lines in
multiples of 45°).

**Pinned captures** open in a regular window with a title bar: move it, resize it (the image fits the
window and keeps its proportions), scroll to zoom, and close it with `Esc` or the title bar button. On GNOME with Wayland the system ignores "always on top"; use the window
menu (Alt+Space > Always on Top).

## Settings

Open them from the app menu (right-click the icon), from the gear in the editor toolbar, or with
`recorte --settings`. Changes are saved immediately to `~/.config/recorte/config.toml`.
`Esc` or `Ctrl+W` closes the window.

![Recorte settings window, General tab](docs/img/configuracoes.png)

- **General:** interface language, flash and sound on confirm, copy, auto-save, open (or not) the
  editor, notification and thumbnail, and the delay before capturing.
- **Shortcuts:** binds and changes the three global shortcuts on GNOME (region, full screen, region
  with delay) and lists the editor keys.
- **Tools:** starting color, thickness, style and shadow of each tool.
- **Appearance:** theme (system, dark, light), accent color, dimming, magnifier and measurements.
- **Files:** folder, file name template (`{data}`, `{hora}`, `{contador}`), PNG, JPG or WebP, and quality.

## How it works

- **Capture:** on Wayland, through the `xdg-desktop-portal` portal. In a pure X11 session (no
  `WAYLAND_DISPLAY`), it reads the root window straight from the X server, which skips the portal; if
  that fails, it falls back to the portal. Under XWayland the root window comes back empty, so this
  path is used only on real X11.
- **Monitors:** the layout comes from the xdg-output protocol (Wayland) or RandR (X11), and the single
  captured image is cropped per monitor.
- **Clipboard and notification (Linux):** the clipboard owner must stay alive, so when copying, a tiny
  child process (`recorte --post`) holds the image until you copy something else. That same process
  shows the notification.
- **Rendering:** the preview and the final file use the same drawing code (tiny-skia + the same font),
  so the PNG looks exactly like what you see.
- **Look:** a custom theme on top of [egui](https://github.com/emilk/egui), the
  [Inter](https://github.com/rsms/inter) font embedded, and icons drawn in code.

## Development

```bash
cargo test                           # unit tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
RECORTE_DEBUG=1 cargo run --release  # prints the monitor layout and the time of each phase
```

Only one capture runs at a time: pressing the shortcut while Recorte is open is ignored. To open
several (for example, to document the interface itself), use `RECORTE_ALLOW_MULTIPLE=1`.

`RECORTE_DEMO=1` opens a full-screen synthetic image (for visual tests only; close with `Esc`).

New interface texts go in `src/i18n/catalog.rs` (Portuguese, English and Spanish; the key is the
Portuguese text); `cargo test` fails if a translation is missing. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Recorte is free software, distributed under the **GNU General Public License, version 3 or later**
(GPL-3.0-or-later). See the [LICENSE](LICENSE) file.

The Inter font, embedded in the program, is distributed under the SIL Open Font License 1.1. Third-party
library notices are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) (generated by
`packaging/gen-third-party.py`).
