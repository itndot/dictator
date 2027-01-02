<p align="center"><img src="docs/media/icon.png" width="96" alt="Dictator icon"></p>
<h1 align="center">Dictator</h1>
<p align="center">by <a href="https://itndot.ru"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/itand-dark.svg"><img src="docs/media/itand-light.svg" height="22" alt="it&amp;."></picture></a></p>
<p align="center"><b>Local push-to-talk dictation for macOS.</b> Press a key, speak, press again — the text appears where your cursor is. Nothing leaves your Mac.</p>
<p align="center">
  <a href="https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg"><b>⬇ Download for macOS</b></a> · <a href="https://dictator.itndot.com/">Website</a> · <a href="README.ru.md">Русский</a>
</p>
<p align="center">
  <img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="Platform: macOS 15+" src="https://img.shields.io/badge/platform-macOS%2015%2B-lightgrey">
</p>
<p align="center"><img src="docs/media/demo-multi.gif" width="720" alt="Dictator listening, then typing a phrase in English, Russian, German, French, Spanish and Japanese in turn"></p>

## Why
The built-in macOS dictation struggles with fast Russian speech mixed with English terms. Dictator runs the open [TinyASR](https://github.com/dkaraush/tinyasr) models (Telegram) fully on your Mac and pastes the result into whatever field has focus. It lives in the menu bar and, when idle, does nothing.

## What it does
<p align="center"><img src="docs/media/demo-en.gif" width="560" alt="The recording pill with level waves, then the text being inserted"></p>

- One hotkey: press → a small pill with live level waves appears at the bottom of the screen → speak → press again → the text is pasted into the active field.
- Dozens of languages (38 models; Russian and English out of the box, dozens more on demand — downloaded when you pick them). One language is active at a time; there is no automatic language detection yet.
- Punctuation, capitalisation and paragraphs come from the model.
- Menu-bar menu: language, "Recent" dictations (last 10, kept in RAM only), spacing and sounds, launch at login, key assignment, update check.
- Your clipboard is saved before pasting and restored afterwards; password fields are never pasted into (the text is copied instead).
- Self-updating through [Sparkle](https://sparkle-project.org) and a "Collect report" button for bug reports (a zip with the log, no network).

## Transcribe a file
Menu bar → **Transcribe file…** (or drop a file into its window, or open it with Dictator from Finder). Anything macOS can read works — wav, mp3, m4a, aac, flac, mp4, mov, m4v and more; for video the audio track is used. Everything happens on your Mac, nothing is uploaded, and hours-long recordings are fine: the audio is decoded and recognised in a stream, cut at pauses, so memory does not grow with the length of the file.

A small window shows progress (with Cancel), then the text. Pick a format, **Copy** or **Save…**:
- **Text** (`.txt`) — paragraphs split at long pauses;
- **Markdown** (`.md`) — file name, duration and date as a header, then paragraphs; optionally a `[mm:ss]` timestamp before each paragraph;
- **SRT** and **WebVTT** subtitles — one cue per phrase, at most two lines of about 42 characters;
- **JSON** — `{file, duration_sec, language, segments: [{start, end, text}]}`.

The window has a **File language** list: **Auto** (the default) or any language whose model is already downloaded. Auto listens to a few short pieces from different places of the file (about a tenth of a second) and picks among the downloaded languages only; if it is not sure, or only one model is downloaded, it uses your dictation language and says so under the file name. Choosing a language for a file never changes the dictation language, and you can pick another one afterwards and transcribe the same file again. The punctuation menu applies to the result too. You can dictate while a file is being transcribed: the file pauses at once, your dictation is recognised and pasted as usual, and the file carries on from the same place with exactly the same result as without the pause (the window and the menu say "Paused while you dictate"). On the author's M1 Max a 23-minute recording took about 22 seconds.

## Numbers (with caveats)
Measured by the author on an M1 Max with 8 threads, the bundled Russian/English model:
- ≈ 0.2 s to recognise 10 s of speech, ≈ 0.9 s for 60 s.
- 0.0 % CPU and 0 wakeups per second while idle (`top`, app idle, model loaded); the model is unloaded after 10 idle minutes.
- ≈ 70 MB memory footprint with the model loaded.

Your results will differ on other hardware. Intel Macs were not measured.

## Privacy
Audio is processed in memory and never written to disk (a file you transcribe is only read, and a result is written only where you choose to save it). The log never contains recognised text, clipboard contents or letter/digit key codes. The network is used only for (1) the once-a-day update check and (2) downloading a model for a language you select, from a pinned tinyasr commit, size- and hash-verified.

## Platforms

| Platform | Status | Download |
|---|---|---|
| macOS 15+ (Apple Silicon) | stable | [Dictator.dmg](https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg) · `brew install --cask itndot/tap/dictator` |
| Windows 10/11 x64 | **beta** | [Setup](<https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-windows-x64-setup.exe>) · [zip](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-windows-x64.zip) |
| Linux, X11 | **beta** | x86_64: [AppImage](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-x86_64.AppImage) · [.deb](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-x86_64.deb); arm64: [AppImage](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-aarch64.AppImage) · [.deb](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-aarch64.deb) |
| Linux, Wayland | experimental | same packages, not tested |

The Windows and Linux builds are covered by automated tests but have not been tried on real machines yet, have no auto-update, and the Windows installer is unsigned (SmartScreen will warn). [Release notes](https://github.com/itndot/dictator/releases/tag/desktop-v0.4.3-beta.1) · [report problems](https://github.com/itndot/dictator/issues).

## Install
1. Download [Dictator.dmg](https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg), drag Dictator to Applications. It is signed and notarised by Apple.
   Or with Homebrew: `brew install --cask itndot/tap/dictator`
2. On first launch grant **Microphone** and **Accessibility** (to see the hotkey and paste text).
3. Pick your key (below) and start talking.

## Hotkey
F6 is the default, but on a MacBook the F5/F6 keys belong to the system (dictation / Focus), and macOS does not hand them to apps. Open menu → **Assign key…** and press something else:
- a **right ⌥** or **right ⌘** pressed on its own (tap and release),
- the **backtick `** key (it stops typing its character while Dictator runs),
- any combination with ⌃, ⌥ or ⌘ (for example ⌥+`),
- function keys on external keyboards.

Plain letters, digits, Space, Return, Tab and Delete are rejected on purpose. ⌃⌥Space always works as a fallback. If a password field (or a program like Terminal) turns on macOS "secure input", global keys are blocked system-wide; the menu then shows which program holds it.

## Honest limitations
- macOS 15 or newer. Apple Silicon is what it is built and tested on; a universal (Intel) build is produced but has not been tested on Intel hardware.
- Dictation recognises once, after you stop (no live preview), and a dictation is limited to 15 minutes. The limit applies to live dictation only: **Transcribe file…** handles recordings of any length.
- The models are good, not perfect: IT jargon and proper names can be mangled.
- Needs Accessibility to catch the hotkey and paste. Pasting is a simulated ⌘V.
- Windows and Linux ports are in beta (see Platforms above).

## Build from source
Requirements: macOS 15+, Xcode command-line tools (Swift), Rust via [rustup](https://rustup.rs), Python 3.
```sh
git clone https://github.com/itndot/dictator
cd dictator
scripts/fetch-tinyasr.sh     # tinyasr sources at the pinned commit (no models, ~1 MB)
scripts/fetch-sparkle.sh     # Sparkle 2.x framework (checksum verified)
scripts/fetch-models.sh      # bundled models (~46 MB) → ~/Library/Application Support/Dictator/models
(cd core && cargo test --release)
apps/macos/build.sh          # → build/Dictator.app (ad-hoc signed)
apps/macos/run-tests.sh
```
An ad-hoc signature changes with every build, so macOS asks for Microphone/Accessibility again after each rebuild. To avoid that, copy `apps/macos/signing.conf.example` to `signing.conf` and put your own Developer ID identity in it. Releasing: [docs/RELEASE.md](docs/RELEASE.md).

## Architecture in five lines
1. `core/` — Rust crate `dictator-core`: capture ring buffer, resampler, recognition engine over tinyasr, language registry, state machine; C API in `core/include/`.
2. `apps/macos/` — Swift/AppKit shell: hotkey tap, audio, overlay, paste, updates.
3. `design/tokens.json` — shared sizes, colours, timings and strings for every shell.
4. The state machine turns shell events into commands, so a new platform only implements the shell ([docs/PORTING.md](docs/PORTING.md)).
5. Idle is free by design: no timers or polling, microphone closed. More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/DESIGN.md](docs/DESIGN.md).

## Credits and licences
- [tinyasr](https://github.com/dkaraush/tinyasr) and the TinyASR models — Telegram, GPL-3.0-or-later. The models were trained primarily on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)).
- [Silero VAD](https://github.com/snakers4/silero-vad) — MIT.
- [Sparkle](https://sparkle-project.org) — MIT.

Dictator is licensed under the **GNU GPL v3** — see [LICENSE](LICENSE) and [NOTICE](NOTICE). Contributions: [CONTRIBUTING.md](CONTRIBUTING.md).

---
Made by <a href="https://itndot.ru"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/itand-dark.svg"><img src="docs/media/itand-light.svg" height="22" alt="it&amp;."></picture></a>
