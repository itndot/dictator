# Dictator for Windows and Linux (beta)

Rust shell around [`dictator-core`](../../core): tray icon, global hotkey, microphone, the pill overlay and paste. The recognition engine, the state machine (`idle → recording → finalizing → inserting`) and the language registry are the same code the macOS app uses; this crate only implements what the core asks the shell to do (see [docs/PORTING.md](../../docs/PORTING.md)).

> **Status: beta, 0.4.2-beta.N.** Built and tested on GitHub Actions only. It has **not** been checked by a person on a real Windows or Linux desktop yet. Details below.

## What works where

| | Windows 10/11 | Linux, X11 | Linux, Wayland |
|---|---|---|---|
| Tray icon + menu | yes (built-in tray) | needs a StatusNotifier host (KDE, XFCE, Cinnamon, MATE: yes; GNOME: AppIndicator extension) | same as X11 |
| Global hotkey | `RegisterHotKey` | `XGrabKey` | XDG GlobalShortcuts portal where the compositor has it (KDE Plasma, GNOME 48+); **untested**. Otherwise bind a compositor shortcut to `dictator --toggle` |
| Microphone | WASAPI | ALSA → PulseAudio/PipeWire | same |
| Overlay pill | topmost, no focus | override-redirect, no focus | shown through XWayland if present; may be hidden by the compositor |
| Paste into the active window | `SendInput` Ctrl+V | XTEST Ctrl+V, Ctrl+Shift+V in known terminals | via `wtype` or `ydotool` if installed, else **copy only** + notification |
| Restore clipboard | text only | text only | text only |
| Launch at login | `HKCU\…\Run` | `~/.config/autostart` | same |

Not implemented: password-field detection (text is pasted wherever focus is), pasting into elevated Windows windows (blocked by UIPI), automatic updates, tray icon state on GNOME without AppIndicator.

The menu shows the current mode, so the app never promises a paste it cannot do. When pasting is impossible the text is left in the clipboard and the pill says "Copied — press Ctrl+V".

## Hotkey

Default **F6**. Menu → *Assign key…* opens a small window; press the new key or combination (Esc cancels). Plain letters, digits, Space, Enter, Tab, Backspace and arrows are rejected without Ctrl/Alt/Win. Modifier-only keys (a lone right Alt) are not supported on these platforms. The setting is stored in the config file as e.g. `Ctrl+Alt+Space`.

## Files

| | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\Dictator\settings.json` | `~/.config/Dictator/settings.json` |
| Log (rotated, ≤ 1 MB, no dictated text) | `%LOCALAPPDATA%\Dictator\dictator.log` | `~/.local/share/Dictator/dictator.log` |
| Extra models | `%LOCALAPPDATA%\Dictator\models` | `~/.local/share/Dictator/models` |

Models: `en-ru-uk` + the VAD and paragraph models ship inside the package. Other languages are downloaded when you pick them (pinned tinyasr commit, size and sha1 verified — the manifest is `apps/macos/Resources/models-manifest.json`). `DICTATOR_MODELS=<dir>` overrides the model directory.

UI language (ru/en) follows the system locale.

## Install

CI artifacts of the `Desktop (Windows, Linux)` workflow (not published as releases):
- Windows: `Dictator-<version>-windows-x64-setup.exe` (per-user, no admin rights) or the `.zip` (unpack and run `dictator.exe`). The binary is **not code-signed**, SmartScreen will warn.
- Linux: `Dictator-<version>-<arch>.AppImage` or `dictator_<version>_<arch>.deb` (x86_64 and arm64). The AppImage needs a system `libasound2`; Wayland paste needs `wtype` or `ydotool` (`apt install wtype`).

## Build

```sh
scripts/fetch-tinyasr.sh                      # from the repository root
MODELS_DIR=$HOME/models scripts/fetch-models.sh
cd apps/desktop
cargo build --release                         # Linux: needs libasound2-dev, pkg-config
DICTATOR_MODELS=$HOME/models target/release/dictator
```
Linux runtime libraries: `libasound2`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libxcb1`. No GTK is needed (the tray speaks D-Bus directly).

## Test options (no global hotkey, no clipboard)

```sh
dictator --input-file ../../testdata/ru1.f32 --lang ru --no-hotkey --no-tray \
         --auto-dictate --insert stdout --exit-after --allow-multiple --stderr-log --no-sound
```
`--input-file` takes 16 kHz mono little-endian float32 and replaces the microphone; `--insert stdout` prints the text instead of pasting; `--auto-dictate` presses the hotkey twice by itself. `dictator --toggle` sends "hotkey" to the running instance.

## How it is tested (CI)

- Unit tests (`cargo test`), `cargo deny check licenses`, `dictator-core` tests on Windows and Linux.
- Linux, x86_64 and arm64: Xvfb + openbox + PulseAudio with a virtual microphone. an XTEST helper (python-xlib; `xdotool key F6` is used for window handling only, because on some systems it holds Alt to reach a higher keymap level) presses F6, `paplay` plays `testdata/ru1.f32` into the virtual mic, F6 again, and the test asserts that a Tk text field received the Russian sentence (five key words checked), that the log does not contain the text, and stores screenshots of the pill.
- Windows (`windows-latest`, which has an interactive desktop): the whole pipeline from a file (tray + overlay created, recognition, state machine), and a paste with `SendInput` into a WinForms text box; the screenshot with the pill and the pasted text is in the run's `smoke-windows` artifact. The paste step is `continue-on-error` because it depends on the runner's desktop and had harness-timing flakes while it was being developed; read its log, not just the job colour.

## Crates and licences

All dependencies are checked by `cargo deny` against `deny.toml` (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense, MPL-2.0, GPL-3.0). Main ones: `winit` + `softbuffer` + `tiny-skia` + `ab_glyph` (overlay), `cpal` (audio), `global-hotkey` + `muda` + `tray-icon` (Windows), `x11rb` + `ksni` + `zbus` (Linux), `arboard` (clipboard), `ureq` (model download). The overlay font is Noto Sans (SIL OFL 1.1, `assets/OFL.txt`).

## Known limitations

- Overlay: no blur/Mica, no shadow, the enter animation has no scale; on X11 without a compositing manager the corners are square.
- Recognition happens once after you stop (as on macOS), 15 minutes maximum.
- One language at a time; no automatic detection.
- Wayland support is partial by design: compositors do not let ordinary applications grab keys or type into other windows.
