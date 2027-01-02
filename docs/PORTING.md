# Dictator: портирование на Windows и Linux

Статус: **есть бета-порт для Windows и Linux в `apps/desktop/`** (один Rust-крейт-оболочка поверх `dictator-core`, ветка `feat/desktop-shell`); подробности и честная таблица «что где работает» — в [apps/desktop/README.md](../apps/desktop/README.md). Разделы «Windows» и «Linux» ниже — исходный план; реализованное отличается в деталях (см. «Что реализовано в бете»). «Проверено» = выполнено на macOS или в CI; «план» = не запускалось.

## Что уже платформенно-независимо (core/, Rust, `dictator-core`)
Проверено: `cargo test` (ring buffer SPSC, ресемплер, RMS/лимит, машина состояний, реестр языков, склейка слов); `cargo check` под Windows/Linux — см. раздел «Проверка таргетов» внизу.
- Реестр языков/моделей (`registry.rs`, генерируется из самих моделей: `scripts/gen-registry.swift`), русские и английские названия, регион.
- Распознавание (`engine.rs`): загрузка/выгрузка модели tinyasr, финальный проход full-context beam=4, склейка слов + абзацы tinypar.
- Захват (`capture.rs`): микс каналов, RMS, ресемплинг любой частоты в 16 кГц, lock-free SPSC ring, лимит записи.
- Машина состояний (`machine.rs`): события → команды оболочке; история «Последние» (10, RAM).
- C API: `core/include/dictator_core.h` (+ `libdictator_core.a`/`.dylib`/`.dll`/`.so`). Rust-оболочка может зависеть от крейта напрямую (`dictator-core` как rlib).
- Токены дизайна: `design/tokens.json` (размеры, цвета, тайминги, тексты) — общие для всех оболочек.

## Контракт оболочки (что обязана реализовать каждая платформа)
Оболочка шлёт события в машину и исполняет команды (`DC_CMD_*`):
| Команда ядра | Что делает оболочка |
|---|---|
| `PLAY_SOUND(start/stop/error)` | коротко проиграть звук (синтез по токенам, `scripts/gen-sounds.py`); звук старта играть ДО запуска захвата и подождать ~90 мс |
| `START_AUDIO` | открыть устройство ввода по умолчанию, из аудио-колбэка звать `dc_capture_push_*` (без аллокаций); после успеха — событие `AUDIO_STARTED`, при ошибке — `AUDIO_FAILED(код)` |
| `STOP_AUDIO` | остановить и освободить устройство, прочитать `dc_capture_read`, запустить `dc_engine_transcribe` в рабочем потоке → событие `RECOGNIZED(text)` или `FAILED` |
| `SHOW_OVERLAY(вид, код ошибки)` / `HIDE_OVERLAY` | плашка по DESIGN.md (click-through, без фокуса, поверх всего) |
| `INSERT_TEXT` | проверить, что фокус не сменился и поле не парольное; вставить; событие `INSERTED` либо `FOCUS_CHANGED` |
| `COPY_TEXT` | положить текст в буфер обмена |
События от оболочки: `HOTKEY`, `DEVICE_CHANGED` (смена устройства во время записи), `LIMIT_REACHED` (по `dc_capture_limit_reached`), `FOCUS_CHANGED`, `INSERTED`.
Остальное платформенное: глобальный хоткей, трей/меню (язык из `dc_lang_*`, «Последние» из `dc_recents_*`), права, автозапуск, подпись/установщик, каталог моделей (передаётся в `dc_engine_new`), число потоков tinyasr (`dc_engine_set_threads`: число быстрых ядер).

Требования к энергии (как на macOS): в простое ни таймеров, ни опроса, устройство ввода закрыто; анимации/таймеры только пока видна плашка; модель можно выгружать через 10 мин простоя, если холодная загрузка ≤0,3 с.

## Что реализовано в бете (`apps/desktop`)
Проверено в CI (GitHub Actions); человеком на настоящем рабочем столе — **не** проверено.
- Ядро подключено как Rust-зависимость (path), машина состояний и события используются как есть; оболочка исполняет команды `DC_CMD_*` (`src/main.rs`).
- Токены дизайна читаются из `design/tokens.json` во время компиляции (`include_str!`), манифест моделей — из `apps/macos/Resources/models-manifest.json`; строки ru/en — `src/i18n.rs`.
- Windows: `RegisterHotKey` (крейт global-hotkey), трей — tray-icon/muda, вставка — `SendInput`, звук — cpal/WASAPI, автозапуск — `HKCU\…\Run`. Плашка — winit + softbuffer + tiny-skia, окно `WS_EX_NOACTIVATE|TOOLWINDOW`, click-through.
- Linux X11: `XGrabKey` (x11rb, поток блокируется в `wait_for_event` — без опроса), вставка XTEST (Ctrl+V; Ctrl+Shift+V по `WM_CLASS` терминалов), плашка — override-redirect, трей — StatusNotifierItem (ksni, без GTK), звук — cpal/ALSA (через pulse/pipewire-alsa), автозапуск — `~/.config/autostart`.
- Linux Wayland: глобальная клавиша через XDG GlobalShortcuts portal (zbus; **не проверено** — в CI нет композитора), запасной путь — `dictator --toggle` (unix-сокет) по горячей клавише композитора; вставка — `wtype`/`ydotool`, иначе только копирование + уведомление.
- С 0.5.1-beta: паритет с macOS 0.5.1 — знаки препинания, компактное меню, «Расшифровать файл…» (`src/decode.rs`, `src/filejob.rs`, ядро `longform`/`transcript`), язык файла (автоопределение tinylid), язык интерфейса, отчёт, автообновление (`src/update.rs`, `src/install.rs`; подпись Ed25519 тем же ключом, что у Sparkle). Подробности и таблица — в [apps/desktop/README.md](../apps/desktop/README.md), выпуск — в [RELEASE.md](RELEASE.md).
- Не сделано: определение парольных полей, вставка в окна с повышенными правами (UIPI), подпись Authenticode, сохранение не-текстового содержимого буфера, blur/Mica и тень плашки, окно результата и перетаскивание файла (результат сохраняется рядом с файлом), наборы звуков macOS.

## Windows (план, не проверено)
- Язык: **Rust + windows-rs**, линковка с `dictator-core` как с крейтом (без FFI).
- Звук: WASAPI (shared mode, event-driven, loopback не нужен); формат — mix format устройства (обычно f32 48 кГц), передавать в `Capture` как есть. Освобождать клиент при остановке.
- Хоткей: `RegisterHotKey` (не глотает системные клавиши, но для F6/Ctrl+Alt+Space достаточно); если нужен перехват и подавление — низкоуровневый хук `WH_KEYBOARD_LL` (работает в потоке с message loop, колбэк обязан быть быстрым).
- Вставка: сохранить буфер (`OpenClipboard` — все форматы, включая отложенные; полное сохранение сложнее, чем на macOS), положить `CF_UNICODETEXT`, `SendInput` Ctrl+V, восстановить через ~400 мс. Альтернатива — `SendInput` с `KEYEVENTF_UNICODE` (не трогает буфер, но плохо с некоторыми приложениями).
- Фокус: `GetForegroundWindow` до/после; парольные поля — `UIAutomation` (`IsPassword`).
- Плашка: topmost layered window, `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW`, Mica/Acrylic (`DwmSetWindowAttribute`) там, где доступно.
- Трей: `Shell_NotifyIconW`. Автозапуск: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Подпись: Authenticode (иначе SmartScreen).
- Риск: интеграция с элевированными окнами (UIPI) — вставка в окна администратора не сработает без прав.

## Linux (план, не проверено)
- Звук: PipeWire (через `pipewire-rs`) или ALSA/PulseAudio-совместимый слой; формат — как отдаёт сервер.
- **X11**: хоткей — `XGrabKey` (xcb); вставка — `xclip`/XCB selection + XTEST Ctrl+V (`xdotool key ctrl+v`).
- **Wayland**: глобальные хоткеи — только через XDG Desktop Portal `org.freedesktop.portal.GlobalShortcuts` (зависит от композитора: GNOME ≥ 48, KDE поддерживают; не везде); вставка — `wl-clipboard` (`wl-copy`) + эмуляция ввода через `wtype` (нужен virtual-keyboard протокол, нет в GNOME) или `ydotool` (нужен uinput и права `input`); либо portal RemoteDesktop. Единого рабочего способа для всех композиторов нет — это главный риск порта.
- Трей: StatusNotifierItem (`ksni`/D-Bus); в GNOME нужен AppIndicator-extension.
- Автозапуск: `~/.config/autostart/dictator.desktop` или user-юнит systemd (`systemctl --user enable`).
- Плашка: layer-shell (`wlr-layer-shell`) на wlroots/KDE; на GNOME — обычное окно без фокуса (ограничения композитора), на X11 — override-redirect + input shape.

## Рекомендуемый порядок
1. Windows (проще всего: хук + SendInput + WASAPI, один язык с ядром). 2. Linux X11. 3. Linux Wayland (по композиторам).
