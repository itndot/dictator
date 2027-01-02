<p align="center"><img src="docs/media/icon.png" width="96" alt="Иконка Dictator"></p>
<h1 align="center">Dictator</h1>
<p align="center">by <a href="https://itndot.ru"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/itand-dark.svg"><img src="docs/media/itand-light.svg" height="22" alt="it&amp;."></picture></a></p>
<p align="center"><b>Локальная диктовка для macOS.</b> Нажал клавишу, сказал, нажал ещё раз — текст появился там, где курсор. Ничего не уходит с твоего Мака.</p>
<p align="center">
  <a href="https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg"><b>⬇ Скачать для macOS</b></a> · <a href="https://dl.itndot.ru/dictator/">Сайт</a> · <a href="README.md">English</a>
</p>
<p align="center">
  <img alt="Лицензия: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="Платформа: macOS 15+" src="https://img.shields.io/badge/platform-macOS%2015%2B-lightgrey">
</p>
<p align="center"><img src="docs/media/demo-multi.ru.gif" width="720" alt="Dictator слушает и по очереди печатает фразу на русском, немецком, французском, испанском, японском и английском"></p>

## Зачем
Штатная диктовка macOS плохо тянет быструю русскую речь с английскими терминами. Dictator запускает открытые модели [TinyASR](https://github.com/dkaraush/tinyasr) (Telegram) прямо на Маке и вставляет результат в поле, где стоит курсор. Живёт в строке меню, а в простое ничего не делает.

## Что умеет
<p align="center"><img src="docs/media/demo-ru.gif" width="560" alt="Плашка записи с волнами, затем вставка текста"></p>

- Одна клавиша: нажал → внизу экрана плашка с волнами по уровню звука → говоришь → нажал ещё раз → текст вставлен в активное поле.
- Десятки языков (38 моделей; русский и английский — из коробки, десятки других по требованию: докачиваются при выборе). Активен один язык; автоопределения языка пока нет.
- Пунктуация, заглавные и абзацы — от модели.
- Меню: язык, «Последние» (10 диктовок, только в памяти), пробел после текста и звуки, автозапуск, назначение клавиши, проверка обновлений.
- Буфер обмена перед вставкой сохраняется и после возвращается; в поля паролей ничего не вставляется (текст копируется).
- Обновляется сам через [Sparkle](https://sparkle-project.org); кнопка «Собрать отчёт» для багов (zip с логом, без сети).

## Расшифровка файла
Меню → **Расшифровать файл…** (или перетащи файл в окно, или открой его в Dictator из Finder). Подходит всё, что читает macOS: wav, mp3, m4a, aac, flac, mp4, mov, m4v и другое; у видео берётся звуковая дорожка. Всё считается на твоём Маке, ничего не выгружается, часовые записи — не проблема: звук декодируется и распознаётся потоком с нарезкой по паузам, поэтому память не растёт с длиной файла.

Небольшое окно показывает прогресс (с кнопкой «Отмена»), а потом текст. Выбери формат, **Скопировать** или **Сохранить…**:
- **Текст** (`.txt`) — абзацы по длинным паузам;
- **Markdown** (`.md`) — заголовок с именем файла, длительностью и датой, дальше абзацы; можно с таймкодом `[mm:ss]` перед каждым абзацем;
- субтитры **SRT** и **WebVTT** — по фразам, не больше двух строк примерно по 42 символа;
- **JSON** — `{file, duration_sec, language, segments: [{start, end, text}]}`.

В окне есть список **Язык файла**: **Авто** (по умолчанию) или любой язык, модель которого уже скачана. «Авто» слушает несколько коротких кусков из разных мест файла (около десятой доли секунды) и выбирает только среди скачанных языков; если не уверен или скачана одна модель — берёт язык диктовки и пишет об этом под именем файла. Выбор языка для файла не меняет язык диктовки, а после расшифровки можно выбрать другой язык и расшифровать тот же файл заново. Знаки препинания из меню применяются и к результату. Диктовать можно и во время расшифровки файла: файл сразу встаёт на паузу, диктовка распознаётся и вставляется как обычно, а файл продолжается с того же места и даёт тот же результат, что и без паузы (в окне и в меню написано «Пауза: идёт диктовка».) На M1 Max у автора запись в 23 минуты заняла около 22 секунд.

## Цифры (с оговорками)
Замерено автором на M1 Max, 8 потоков, встроенная модель русский/английский:
- ≈ 0,2 с на 10 с речи, ≈ 0,9 с на 60 с.
- В простое 0,0 % CPU и 0 пробуждений в секунду (`top`, приложение простаивает, модель загружена); через 10 минут простоя модель выгружается.
- ≈ 70 МБ памяти с загруженной моделью.

На другом железе будет иначе. На Intel не мерили.

## Приватность
Звук обрабатывается в памяти и на диск не пишется (файл для расшифровки только читается, результат пишется лишь туда, куда ты сам его сохранишь). В логе нет распознанного текста, содержимого буфера и кодов букв/цифр. Сеть — только для (1) проверки обновлений раз в сутки и (2) докачки модели выбранного языка с закреплённого коммита tinyasr, с проверкой размера и хеша.

## Платформы

| Платформа | Статус | Скачать |
|---|---|---|
| macOS 15+ (Apple Silicon) | стабильно | [Dictator.dmg](https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg) · `brew install --cask itndot/tap/dictator` |
| Windows 10/11 x64 | **бета** | [Установщик](<https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-windows-x64-setup.exe>) · [zip](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-windows-x64.zip) |
| Linux, X11 | **бета** | x86_64: [AppImage](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-x86_64.AppImage) · [.deb](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-x86_64.deb); arm64: [AppImage](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-aarch64.AppImage) · [.deb](https://github.com/itndot/dictator/releases/download/desktop-v0.4.3-beta.1/Dictator-linux-aarch64.deb) |
| Linux, Wayland | экспериментально | те же пакеты, не проверялось |

Сборки под Windows и Linux покрыты автотестами, но на живых машинах ещё не пробовались, автообновления нет, установщик Windows не подписан (SmartScreen предупредит). [Описание релиза](https://github.com/itndot/dictator/releases/tag/desktop-v0.4.3-beta.1) · [сообщить о проблеме](https://github.com/itndot/dictator/issues).

## Установка
1. Скачай [Dictator.dmg](https://github.com/itndot/dictator/releases/latest/download/Dictator.dmg), перетащи Dictator в «Программы». Подписан и нотаризован Apple.
   Или через Homebrew: `brew install --cask itndot/tap/dictator`
2. При первом запуске выдай **Микрофон** и **Универсальный доступ** (чтобы видеть клавишу и вставлять текст).
3. Выбери клавишу (ниже) и говори.

## Клавиша
По умолчанию F6, но на MacBook F5/F6 принадлежат системе (диктовка / «Не беспокоить»), и macOS не отдаёт их приложениям. Меню → **Назначить клавишу…** и нажми другую:
- **правый ⌥** или **правый ⌘** одиночным нажатием (нажал и отпустил),
- **тильда `** (пока Dictator запущен, она не печатает свой символ),
- любое сочетание с ⌃, ⌥ или ⌘ (например ⌥+`),
- функциональные клавиши внешней клавиатуры.

Обычные буквы, цифры, пробел, Return, Tab и Delete отклоняются намеренно. ⌃⌥Пробел работает всегда как запасной вариант. Если поле пароля (или программа вроде Терминала) включила «защищённый ввод», глобальные клавиши блокируются во всей системе; меню покажет, какая программа его держит.

## Честные ограничения
- macOS 15 и новее. Собирается и проверяется на Apple Silicon; universal-сборка (Intel) делается, но на Intel не запускалась.
- Диктовка распознаётся один раз после остановки (без живого предпросмотра) и ограничена 15 минутами. Лимит касается только живой диктовки: **Расшифровать файл…** работает с записями любой длины.
- Модели хорошие, но не идеальные: IT-жаргон и имена собственные бывают искажены.
- Нужен Универсальный доступ — для клавиши и вставки (имитируется ⌘V).
- Порты под Windows и Linux в бете (см. «Платформы» выше).

## Сборка из исходников
Нужны: macOS 15+, Xcode command-line tools (Swift), Rust через [rustup](https://rustup.rs), Python 3.
```sh
git clone https://github.com/itndot/dictator
cd dictator
scripts/fetch-tinyasr.sh     # исходники tinyasr на закреплённом коммите (без моделей, ~1 МБ)
scripts/fetch-sparkle.sh     # Sparkle 2.x (проверка контрольной суммы)
scripts/fetch-models.sh      # модели для бандла (~46 МБ) → ~/Library/Application Support/Dictator/models
(cd core && cargo test --release)
apps/macos/build.sh          # → build/Dictator.app (подпись ad-hoc)
apps/macos/run-tests.sh
```
Ad-hoc подпись меняется при каждой сборке, поэтому macOS заново спрашивает Микрофон и Универсальный доступ. Чтобы этого не было, скопируй `apps/macos/signing.conf.example` в `signing.conf` и впиши свой Developer ID. Выпуск релиза: [docs/RELEASE.md](docs/RELEASE.md).

## Архитектура в пяти строках
1. `core/` — Rust-крейт `dictator-core`: кольцевой буфер, ресемплер, распознавание на tinyasr, реестр языков, машина состояний; C API в `core/include/`.
2. `apps/macos/` — Swift/AppKit-оболочка: перехват клавиши, звук, плашка, вставка, обновления.
3. `design/tokens.json` — общие размеры, цвета, тайминги и строки для всех оболочек.
4. Машина состояний превращает события оболочки в команды, поэтому новой платформе нужна только оболочка ([docs/PORTING.md](docs/PORTING.md)).
5. Простой бесплатный по замыслу: ни таймеров, ни опроса, микрофон закрыт. Подробнее: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/DESIGN.md](docs/DESIGN.md).

## Благодарности и лицензии
- [tinyasr](https://github.com/dkaraush/tinyasr) и модели TinyASR — Telegram, GPL-3.0-or-later. Модели обучены в основном на [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)).
- [Silero VAD](https://github.com/snakers4/silero-vad) — MIT.
- [Sparkle](https://sparkle-project.org) — MIT.

Dictator распространяется под **GNU GPL v3** — см. [LICENSE](LICENSE) и [NOTICE](NOTICE). Как помочь: [CONTRIBUTING.md](CONTRIBUTING.md).

---
Сделано командой <a href="https://itndot.ru"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/itand-dark.svg"><img src="docs/media/itand-light.svg" height="22" alt="it&amp;."></picture></a>
