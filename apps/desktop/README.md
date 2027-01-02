# Dictator for Windows and Linux (beta)

Rust shell around [`dictator-core`](../../core): tray icon, global hotkey, microphone, the pill overlay and paste. The recognition engine, the state machine (`idle → recording → finalizing → inserting`) and the language registry are the same code the macOS app uses; this crate only implements what the core asks the shell to do (see [docs/PORTING.md](../../docs/PORTING.md)).

> **Status: beta, 0.5.1-beta.N** (feature parity with the macOS 0.5.1 app, see the table below). Built and tested on GitHub Actions only. It has **not** been checked by a person on a real Windows or Linux desktop yet. Details below.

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

Not implemented: password-field detection (text is pasted wherever focus is), pasting into elevated Windows windows (blocked by UIPI), tray icon state on GNOME without AppIndicator, Authenticode signing.

The menu shows the current mode, so the app never promises a paste it cannot do. When pasting is impossible the text is left in the clipboard and the pill says "Copied — press Ctrl+V".

## Features (parity with macOS 0.5.1)

The tray menu has the same compact layout as on macOS: *Start dictation*, *Transcribe file…*, *Recent*, *Settings* (language, punctuation, file language, transcript format, interface language, space after text, sounds, launch at login, automatic update check, assign key, collect a report, show log), *Check for updates…*, *About*, *Quit*.

| | macOS 0.5.1 | Windows | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Dictation, language menu, recents | yes | yes | yes | yes (paste: see above) |
| Punctuation presets and checkboxes | yes | yes | yes | yes |
| Transcribe file… (streaming, txt/md/srt/vtt/json, timestamps) | yes | yes | yes | yes |
| File language: Auto (among downloaded models) or any downloaded language | yes | yes | yes | yes |
| Interface language (auto / Russian / English) | yes | yes | yes | yes |
| Collect a report (zip with the log and a summary) | yes | yes | yes | yes |
| Update check and install | Sparkle | own updater | own updater | own updater |
| Sound sets (walkie, click, glass) | yes | no (one synthesised set, on/off) | no | no |
| Drag-and-drop window, result window, "open with Dictator" | yes | no (dialog + saved file) | no | no |
| Permission screens | yes | not needed | not needed | portal dialogs |

### Transcribe a file

Tray → *Transcribe file…* opens the system file dialog (Windows: the standard dialog; Linux: the XDG FileChooser portal through `libdbus`, loaded at run time, no GTK; without a portal `kdialog` or `zenity`). The result is saved **next to the source file** with the new extension (`talk.mp3` → `talk.txt`; an existing name gets ` (2)`, never overwritten; a read-only folder → *Documents*). Progress is shown on the pill and in the tray tooltip in percent; the menu item becomes *Cancel transcription*; when it is done there is a system notification (Linux) and *Show last result* in the menu. Dictation and file jobs exclude each other (same as on macOS: one engine).

- Decoding is streaming, so memory does not grow with the length of the file (a one-hour file peaks at about 260 MB, as a ten-minute one). `symphonia` reads wav, mp3, flac, ogg/vorbis, aac, m4a/mp4, mkv/webm, aiff, caf. Anything else (opus, ac3, wma, …) goes through `ffmpeg` if it is in `PATH`; ffmpeg is never bundled, without it you get "the format isn't supported".
- Formats: Settings → *Transcript format* (txt by default; markdown can have timestamps). Punctuation settings apply to files too.
- Language: Settings → *File language*: *Auto* (default) or any language whose model is on disk. Auto looks only at downloaded models; when it is not sure it uses the dictation language and says so in the notification. The dictation language does not change.

Command line (for scripts and tests; no window, no tray, does not need a desktop session):
```
dictator --transcribe FILE [--format txt|md|srt|vtt|json] [--lang auto|CODE] [--out PATH|-] [--timestamps] [--models-dir DIR]
```
Progress goes to stderr, the saved path to stdout (`--out -` prints the transcript to stdout). Exit code: 0 ok, 1 error, 2 usage, 3 no speech found, 4 file not found.

## Updates

Desktop builds check `https://dl.itndot.ru/dictator/desktop.json` (a static file) about 45 s after start and then, at most once in 24 h, after a dictation or a file job — no timers while idle. *Settings → Check for updates automatically* (on by default) and *Check for updates…* in the menu. The request carries no identifier, only `User-Agent: Dictator/<version> (<os>; <arch>)`. An update is used only if the size, the sha256 and the **ed25519 signature** (the key is built in; the private key is on the owner's Mac only) match, the file is on `github.com/itndot/dictator/releases/download/…`, and the version is newer (pre-releases order correctly; never a downgrade). Format and release process: [docs/RELEASE.md](../../docs/RELEASE.md).

| Installation | What *Install* does |
|---|---|
| Windows, NSIS installer | downloads, verifies, runs `setup.exe /S /UPDATE` (installs over, closes the running copy, starts the new one) |
| Windows, portable zip | opens the release page |
| Linux AppImage | downloads next to the file, verifies, replaces it atomically, offers a restart; no write access → release page |
| Linux deb | saves the verified `.deb` to Downloads and opens it with the system installer (no root is requested) |
| anything else | opens the release page |

*Skip this version* and *Later* are in the *Version … is available* submenu. `dictator --check-update` prints the result and installs nothing.

## Hotkey

Default **F6**. Menu → *Assign key…* opens a small window; press the new key or combination (Esc cancels). Plain letters, digits, Space, Enter, Tab, Backspace and arrows are rejected without Ctrl/Alt/Win. Modifier-only keys (a lone right Alt) are not supported on these platforms. The setting is stored in the config file as e.g. `Ctrl+Alt+Space`.

## Files

| | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\Dictator\settings.json` | `~/.config/Dictator/settings.json` |
| Log (rotated, ≤ 1 MB, no dictated text) | `%LOCALAPPDATA%\Dictator\dictator.log` | `~/.local/share/Dictator/dictator.log` |
| Extra models | `%LOCALAPPDATA%\Dictator\models` | `~/.local/share/Dictator/models` |

Models: `en-ru-uk` + the VAD, paragraph and language-detection (`tinylid.bin`) models ship inside the package. Other languages are downloaded when you pick them (pinned tinyasr commit, size and sha1 verified — the manifest is `apps/macos/Resources/models-manifest.json`). `DICTATOR_MODELS=<dir>` overrides the model directory.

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

- Unit tests (`cargo test`), including the updater (signatures, versions, manifest, refusals, and an integration test against a local HTTP server; the test server address and key exist only in `cfg(test)`), `cargo deny check licenses`, `dictator-core` tests on Windows and Linux.
- `dictator --transcribe` on Windows and Linux (`tests/transcribe-cli.sh`): wav, mp3, m4a, flac (and opus through ffmpeg on Linux), every output format, language auto, file naming, errors, a six-minute file with a memory limit; and the file job inside the GUI shell (`--open-file`).
- Windows: the NSIS installer is run silently, then again as `/S /UPDATE` over a running copy (it must close the old one and start a new one).
- Linux, x86_64 and arm64: Xvfb + openbox + PulseAudio with a virtual microphone. an XTEST helper (python-xlib; `xdotool key F6` is used for window handling only, because on some systems it holds Alt to reach a higher keymap level) presses F6, `paplay` plays `testdata/ru1.f32` into the virtual mic, F6 again, and the test asserts that a Tk text field received the Russian sentence (five key words checked), that the log does not contain the text, and stores screenshots of the pill.
- Windows (`windows-latest`, which has an interactive desktop): the whole pipeline from a file (tray + overlay created, recognition, state machine), and a paste with `SendInput` into a WinForms text box; the screenshot with the pill and the pasted text is in the run's `smoke-windows` artifact. The paste step is `continue-on-error` because it depends on the runner's desktop and had harness-timing flakes while it was being developed; read its log, not just the job colour.

## Crates and licences

All dependencies are checked by `cargo deny` against `deny.toml` (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense, MPL-2.0, GPL-3.0). Main ones: `winit` + `softbuffer` + `tiny-skia` + `ab_glyph` (overlay), `cpal` (audio), `global-hotkey` + `muda` + `tray-icon` (Windows), `x11rb` + `ksni` + `zbus` (Linux), `arboard` (clipboard), `ureq` (model and update download), `symphonia` (audio/video decoding, MPL-2.0), `rfd` (file dialog), `ed25519-dalek` + `sha2` + `base64` (update verification). The overlay font is Noto Sans (SIL OFL 1.1, `assets/OFL.txt`).

## Known limitations

- Overlay: no blur/Mica, no shadow, the enter animation has no scale; on X11 without a compositing manager the corners are square.
- Recognition happens once after you stop (as on macOS), 15 minutes maximum.
- Dictation uses one language at a time (automatic detection exists for files only).
- No drag-and-drop and no result window: the transcript is saved to a file. The *Transcribe file…* dialog on Linux needs a running XDG portal (or `kdialog`/`zenity`); if there is none, use `dictator --transcribe`.
- Wayland support is partial by design: compositors do not let ordinary applications grab keys or type into other windows.
