# Architecture

Dictator is a local push-to-talk dictation app: press a key, speak, press again, and the recognised text is pasted into the active field. Nothing leaves the machine.

- **`core/` — Rust crate `dictator-core`** (platform-free). Audio capture primitives (lock-free ring buffer, resampler to 16 kHz mono, RMS), the recognition engine on top of [tinyasr](https://github.com/dkaraush/tinyasr) (model load/unload, one final full-context pass), the language registry (generated from the models themselves) and the **state machine** `idle → recording → finalizing → inserting`. The shell sends events, the machine returns commands. Exposed to shells through a C API (`core/include/dictator_core.h`).
- **`apps/macos/` — Swift/AppKit shell** (menu-bar app, no Dock icon). Global hotkey through a `CGEventTap` (atomics only inside the callback), `AVAudioEngine` that runs only while recording, a non-activating overlay panel, paste via the pasteboard with full save/restore, secure-input detection, Sparkle updates, model downloads, logging.
- **`design/tokens.json`** — sizes, colours, timings and UI strings shared by every shell; `scripts/gen-tokens.py` turns it into Swift. See [DESIGN.md](DESIGN.md).
- **`apps/windows/`, `apps/linux/`** — placeholders; see [PORTING.md](PORTING.md). No ports exist yet.

## Design rules
- **Idle costs nothing:** no timers or polling while idle, the microphone is closed, the model is unloaded after 10 idle minutes when a cold load is cheap, no power assertions. Animations run only while the overlay is visible.
- **No streaming:** recognition runs once over the finished recording (beam 4) — better accuracy than live partials, simpler state.
- **Recording is padded** with 300 ms of silence before and 200 ms after, so the first and last words are not clipped.
- **Privacy:** audio and text stay in memory. The log never contains recognised text, clipboard contents or letter/digit key codes.
- **Network:** only Sparkle update checks (once a day) and on-demand model downloads from a pinned tinyasr commit (size and git-blob SHA-1 verified).

## Models
`en-ru-uk` (Russian, English, Ukrainian), the Silero VAD, `tinypar` (paragraphs) and `tinylid` ship inside the app bundle. The other models are downloaded when the language is first selected. tinyasr API notes: [tinyasr-api.md](tinyasr-api.md).
