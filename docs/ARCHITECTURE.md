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

## Пауза расшифровки файла на время диктовки
Расшифровка файла и диктовка работают на РАЗНЫХ движках: у диктовки `Controller.engine` и `asrQueue`, у файла свой `CoreEngine` и `fileQueue` (вторая копия модели, десятки МБ, живёт только пока идёт задание; язык файла может требовать другой модели, чем язык диктовки — пересборки модели и общих структур нет). Поэтому диктовка ничего не ждёт: запись, звук старта и вставка не зависят от файла.
- **Механизм** — `core/src/pause.rs` (`PauseGate`, C API `dc_pause_*`, `dc_transcribe_stream_gated`). Хозяин паузы один — оболочка. Рабочий поток файла проходит `checkpoint()` между шагами tinyasr (чтение порции звука ≤ 2 с, выдача очередного куска): пока пауза запрошена, спит на условной переменной (ноль процессора). Начатый вызов tinyasr не прерывается и не отбрасывается, поэтому вычисление не меняется: результат с любым числом пауз в любых местах побайтно равен результату без них. Отмена (`cancel`) будит спящий поток; `finish` освобождает ждущих на любом пути выхода из задания.
- **Когда пауза** — `Controller.syncFilePause()`, единственное место: файл стоит, пока машина состояний диктовки не в покое (запись, разбор, вставка); вызывается из `send` после каждого события ядра. Любой выход из диктовки (успех, ошибка, лимит, отмена, смена устройства, смена фокуса) приводит машину в покой и тем самым возобновляет файл; отдельных вызовов «возобновить» нет.
- **Распознавание диктовки** перед запуском ждёт `wait_parked` (лимит `limits.pauseWaitSeconds`), чтобы не делить процессор с файлом; если файл не встал за лимит (один кусок считается очень долго), распознаёт всё равно — движки независимы, текст не теряется.
- **Интерфейс:** окно («Пауза: идёт диктовка», полоса и позиция остаются, оценка остатка не считает паузу) и строка в меню.
- **Для оболочек Windows/Linux:** своё задание на своём потоке с собственным `DcEngine`; `dc_pause_new` на задание; `dc_transcribe_stream_gated(…, gate, …)`; при входе машины диктовки в состояние не-Idle — `dc_pause_set(g, 1)`, при возврате в Idle — `dc_pause_set(g, 0)` (одно место, после каждого `dc_machine_handle`); перед `dc_engine_transcribe` — `dc_pause_wait_parked(g, 8000)`; отмена — `dc_pause_cancel`; по выходу из задания — `dc_pause_finish`, потом `dc_pause_free`.

## Models
`en-ru-uk` (Russian, English, Ukrainian), the Silero VAD, `tinypar` (paragraphs) and `tinylid` ship inside the app bundle. The other models are downloaded when the language is first selected. tinyasr API notes: [tinyasr-api.md](tinyasr-api.md).
