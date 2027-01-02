# Релиз и обновления Dictator
- Bundle id: `ru.itndot.dictator` (старый `local.dictator`; настройки пользователя переносятся при первом запуске, `Migration.swift`). Пути Application Support/Logs — по имени «Dictator».
- Версия — файл `VERSION`. `CFBundleVersion` = MA*10000+MI*100+PA (0.4.0 → 400): монотонно.
- Адрес appcast — только `apps/macos/update.conf` → `https://dl.itndot.ru/dictator/appcast.xml`. Приватный ключ EdDSA — в связке ключей (`vendor/sparkle/bin/generate_keys -x` для бэкапа делай сам); потеряешь — старые установки не обновить.
- Подпись: Developer ID из `apps/macos/signing.conf`, hardened runtime, entitlements только audio-input; нет identity → самоподписанный фолбэк.

## Выпуск следующей версии
Раздача разделена: **DMG лежат в GitHub Releases**, а на сервере (`dl.itndot.ru/dictator/`) остаются `appcast.xml` (его адрес вшит в установленные копии — не менять), описания версий и лендинг. Старые DMG (0.4.0, 0.4.1) и их файлы остаются на сервере: на них ссылаются старые записи appcast.
1. Поднять `VERSION`, написать `dist-extra/release-notes/<версия>.md` — **только по-английски** (это текст GitHub Release и окна обновления Sparkle); короткий русский текст для русского лендинга — в `<версия>.site-ru.md` (в заметки он не попадает), закоммитить и запушить в `main`. Дерево должно быть чистым, `HEAD == origin/main`.
2. `NOTARY_PROFILE=<профиль> NOTARIZE=1 scripts/release.sh` — проверки; universal-сборка, нотаризация и staple .app; DMG-окно «перетащи в Applications» (`scripts/make-dmg.sh`: подпись, нотаризация, staple); appcast без дельт (`generate_appcast --maximum-deltas 0`), ссылки новых версий переписываются на `github.com/<repo>/releases/download/v<версия>/`; `gh release create v<версия>` с `Dictator-<версия>.dmg` и `Dictator.dmg` (тег — на коммит сборки); версия/дата/«Что нового» подставляются в лендинг и коммитятся; обновляется Homebrew tap (`scripts/update-tap.sh`).
3. Проверка: `spctl --assess --type execute -vv` на карантинной копии .app из DMG → `accepted, source=Notarized Developer ID`; `xcrun stapler validate dist/Dictator-<v>.dmg`; скачать `https://github.com/<repo>/releases/latest/download/Dictator.dmg` и сверить sha256.
4. `scripts/publish.sh` — на раздачу уходят лендинг, описания версий и `appcast.xml` (последним). DMG туда не заливаются.
5. Проверить снаружи: `curl -sI https://dl.itndot.ru/dictator/appcast.xml` (200, новая версия, `url` ведёт на GitHub).
6. Проверить, что прилетает: тестовая копия со старой версией и другим bundle id: `VERSION_OVERRIDE=0.0.9 BUNDLE_ID_OVERRIDE=ru.itndot.dictator.updtest AUTO_INSTALL=1 APP_OUT=<tmp>/Dictator.app apps/macos/build.sh`, запуск с `DICTATOR_NO_HOTKEY=1 DICTATOR_TEST_UPDATE=1 DICTATOR_TEST_QUIT_AFTER=40`; обновление ставится при выходе. Потом удалить копию и её defaults. Никогда не ставь тестовые сборки в /Applications.

Подпись и нотаризация — только локально (сертификат и профиль notarytool в связке ключей, приватный ключ Sparkle там же). В GitHub Secrets и в workflow ничего секретного нет.

## Статистика
`scripts/stats.sh [дней]` — скачивания по релизам (GitHub API) и по логу раздачи: запросы `appcast.xml` по дням, уникальные клиенты (настоящий адрес — первый в `X-Forwarded-For`) и версии клиентов по User-Agent Sparkle. Лог контейнера ротируется (docker `json-file`, 5 × 20 МБ). Счётчиков в приложении и на страницах нет.

## Демо-анимации и знак
`scripts/make-demo.py` пересобирает `docs/media/demo-*.gif` из `docs/media/demo/demo.html`; `scripts/make-brand-svg.swift` — знак «it&.» (`docs/media/itand-*.svg`, амперсанд всегда `#00AEEF`); `scripts/dmg-bg.swift` рисует фон установщика.

## Логи и отчёт
`~/Library/Logs/Dictator/dictator.log` (+ `.1`), ротация 512 КБ, итого ≤ 1 МБ; пишется по событиям, без таймеров. Не пишутся: текст диктовки, буфер обмена, коды букв/цифр, имена окон. Меню → «Собрать отчёт…» кладёт на Рабочий стол zip (логи + summary.txt), «Показать лог в Finder». Описание версии для окна обновления — `dist-extra/release-notes/<версия>.md` (release.sh кладёт его в dist и встраивает в appcast).

## Модели
Бандл: en-ru-uk + VAD + tinypar + tinylid. Остальные докачиваются по выбору языка (манифест `apps/macos/Resources/models-manifest.json`, закреплённый коммит tinyasr). Рядом с докачанным `.tzf` лежит `.tzf.meta` («размер sha» из манифеста); если манифест новой версии приложения отличается — модель перекачивается при следующем выборе языка. Моделей без `.meta` (положены вручную) это не касается.

## Тестовые хуки (только переменные окружения)
`DICTATOR_NO_HOTKEY`, `DICTATOR_TEST_UPDATE`, `DICTATOR_TEST_QUIT_AFTER`, `DICTATOR_MODELS_DIR`, `DICTATOR_TEST_DOWNLOAD`, `DICTATOR_TEST_TRANSCRIBE=<файл>` (расшифровка без окна тем же путём, что «Расшифровать файл…»; `DICTATOR_TEST_TRANSCRIBE_OUT=<каталог>` — записать все форматы, `DICTATOR_TEST_TRANSCRIBE_CANCEL_AT=<сек>` — проверить отмену; `DICTATOR_TEST_TRANSCRIBE_LANG=<код|auto>` — язык файла: код из реестра или автоопределение среди скачанных моделей, печатает `language <код> (chosen|detected|fallback)`; печатает скорость и пиковую память; `DICTATOR_TEST_DICTATE_PCM=<звуковой файл>` + `DICTATOR_TEST_DICTATE_AT=<сек,сек,…>` — во время расшифровки симулировать диктовки без микрофона и вставки (позиция в файле, отрицательная — за столько секунд до конца; одинаковые числа — подряд; `DICTATOR_TEST_DICTATE_HOLD=<сек>` длительность «записи», `DICTATOR_TEST_DICTATE_LANG=<код>` язык диктовки, `DICTATOR_TEST_DICTATE_CANCEL_FILE=1` отменить файл, пока он на паузе; печатает задержки и итог; `DICTATOR_TEST_DICTATE_ONLY=<n>` — n диктовок без файла для сравнения; полный прогон «с паузами и без» — `apps/macos/test-pause-file.sh <тестовая .app>`: побайтное сравнение всех форматов, нужен `say` с голосом Milena; звук файла 16 кГц WAV, потому что AVFoundation пересчитывает другие частоты недетерминированно); при сборке: `ATS_LOCAL=1` (http://localhost), `AUTO_INSTALL=1`, `BUNDLE_ID_OVERRIDE`, `VERSION_OVERRIDE`, `FEED_URL_OVERRIDE`.

## Автоопределение языка файла: как мерили

`core/examples/langid.rs` (`cargo run --release --example langid -- <models> <каталог с <код>__имя.f32> [порог]`) печатает точность по языкам и время. Тестовый набор в репозиторий не входит: речь синтезирована системным `say` (по три текста на язык, до двух голосов), раскладка — `<код>__<текст>_<голос>.f32`. Проверка на настоящем AVAssetReader: `DICTATOR_TEST_TRANSCRIBE_LANG=auto`. Порог уверенности (`langid::MIN_CONFIDENCE`) 0.6: ниже 0.5 на синтетике появляются ложные уверенные ответы (кхмерский на странных голосах).
