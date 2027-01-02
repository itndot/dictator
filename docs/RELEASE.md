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

## Windows и Linux (apps/desktop, бета)
Сборки делает CI (`.github/workflows/desktop.yml`, версия `0.5.1-beta.<номер прогона>`): Windows — `Dictator-<v>-windows-x64-setup.exe` (NSIS, на пользователя) и `.zip`; Linux (x86_64 и aarch64) — `Dictator-<v>-<arch>.AppImage` и `dictator_<v>_<arch>.deb`. Подписи Authenticode нет (SmartScreen предупреждает). **Подпись обновлений — только на Маке владельца**: тем же ключом EdDSA, что у Sparkle (`SUPublicEDKey` = `apps/macos/update-public-key.txt`, он вшит в desktop-приложение); в GitHub Secrets ключей нет и быть не должно.

**Выпуск** (ничего не уходит наружу, пока не указаны явные флаги):
1. Дождаться зелёного прогона `desktop.yml` на нужном коммите; написать `dist-extra/release-notes/desktop-<версия>.md` (только по-английски; `<версия>` — как в именах артефактов, например `0.5.1-beta.7`).
2. `cd apps/desktop && cargo build --release` (нужен собранный `dictator` для проверки подписей на Маке).
3. Проверка без подписи и без публикации: `scripts/release-desktop.sh --run <id прогона> --dry-run` — скачивает артефакты (`gh run download`), считает размер и sha256, собирает `dist/desktop-<версия>/` с `desktop.json` (подписи-заглушки) и `SHA256SUMS.txt`.
4. Настоящий выпуск: `scripts/release-desktop.sh --run <id>` подписывает каждый файл `vendor/sparkle/bin/sign_update` (спросит доступ к связке ключей), сверяет длину, а потом проверяет все подписи тем кодом, что работает в приложении (`dictator --verify-manifest desktop.json <каталог>`: адрес, имя файла с версией, размер, sha256, ed25519 вшитым ключом). Не прошло — публиковать нельзя.
5. `--create-release` — `gh release create desktop-v<версия> --prerelease` (тег на коммит прогона) с файлами, заметками и проверкой, что `.exe`/`.deb` отдаются по ссылкам. Отдельно, последним, `--publish-manifest` — `rsync` `desktop.json` на раздачу (`scripts/publish.conf`, как `publish.sh`): его адрес `https://dl.itndot.ru/dictator/desktop.json` вшит в приложения, **менять нельзя**. Флаги можно давать вместе (`--create-release --publish-manifest`): манифест заливается, только если релиз создан и файлы скачиваются.
6. Проверить снаружи: `curl -s https://dl.itndot.ru/dictator/desktop.json`, `dictator --check-update` со старой сборки (печатает результат, ничего не ставит).

**Манифест `desktop.json`** (схема 1; статический файл, без счётчиков):
```json
{"schema": 1, "version": "0.5.1-beta.7", "notes_url": "https://github.com/itndot/dictator/releases/tag/desktop-v0.5.1-beta.7", "published": "2027-01-05T10:00:00Z",
 "assets": {"windows-x64-setup": {"url": "https://github.com/itndot/dictator/releases/download/desktop-v0.5.1-beta.7/Dictator-0.5.1-beta.7-windows-x64-setup.exe", "size": 123, "sha256": "…", "ed_signature": "<base64, ed25519 над байтами файла>"},
            "linux-x86_64-appimage": {…}, "linux-aarch64-appimage": {…}, "linux-x86_64-deb": {…}, "linux-aarch64-deb": {…}}}
```
Правила клиента (`apps/desktop/src/update.rs`): манифест берётся только по https с `dl.itndot.ru`; адрес файла — только `https://github.com/itndot/dictator/releases/download/…` (редиректы — на github.com и `*.githubusercontent.com`, по https); версия в манифесте должна быть новее установленной (semver с пререлизами, `0.5.1-beta.1 < 0.5.1-beta.2 < 0.5.1`; понижение не применяется) и входить в имя файла (старый подписанный файл нельзя выдать за новую версию); ставится файл, только если совпали размер, sha256 и подпись. Без таймеров в простое: проверка через ~45 с после запуска и «попутно» после диктовки или расшифровки файла, если прошло больше 24 ч; пункт меню «Проверить обновления…»; флажок «Проверять обновления автоматически» (по умолчанию вкл.). Идентификаторов нет; User-Agent `Dictator/<версия> (<os>; <arch>)`.

**Как ставится**: Windows (установлен NSIS-установщиком) — скачать, проверить, по согласию запустить `setup.exe /S /UPDATE` (ставит поверх, закрывает работающий экземпляр, запускает новый); zip — ссылка на страницу релиза. Linux AppImage (`$APPIMAGE`) — скачать рядом с файлом, проверить, `rename` поверх, предложить перезапуск; нет прав записи — ссылка на релиз. Linux deb — root не запрашивается: проверенный `.deb` кладётся в «Загрузки» и открывается системным установщиком. Остальное (сборка вручную) — ссылка на релиз. «Пропустить эту версию» и «Позже» — в подменю «Доступна версия …».

## Статистика
`scripts/stats.sh [дней]` — скачивания по релизам (GitHub API) и по логу раздачи: запросы `appcast.xml` по дням, уникальные клиенты (настоящий адрес — первый в `X-Forwarded-For`) и версии клиентов по User-Agent Sparkle. Лог контейнера ротируется (docker `json-file`, 5 × 20 МБ). Счётчиков в приложении и на страницах нет.

## Демо-анимации и знак
`scripts/make-demo.py` пересобирает `docs/media/demo-*.gif` из `docs/media/demo/demo.html`; `scripts/make-brand-svg.swift` — знак «it&.» (`docs/media/itand-*.svg`, амперсанд всегда `#00AEEF`); `scripts/dmg-bg.swift` рисует фон установщика.

## Логи и отчёт
`~/Library/Logs/Dictator/dictator.log` (+ `.1`), ротация 512 КБ, итого ≤ 1 МБ; пишется по событиям, без таймеров. Не пишутся: текст диктовки, буфер обмена, коды букв/цифр, имена окон. Меню → «Собрать отчёт…» кладёт на Рабочий стол zip (логи + summary.txt), «Показать лог в Finder». Описание версии для окна обновления — `dist-extra/release-notes/<версия>.md` (release.sh кладёт его в dist и встраивает в appcast).

## Модели
Бандл: en-ru-uk + VAD + tinypar + tinylid. Остальные докачиваются по выбору языка (манифест `apps/macos/Resources/models-manifest.json`, закреплённый коммит tinyasr). Рядом с докачанным `.tzf` лежит `.tzf.meta` («размер sha» из манифеста); если манифест новой версии приложения отличается — модель перекачивается при следующем выборе языка. Моделей без `.meta` (положены вручную) это не касается.

## Тестовые хуки (только переменные окружения)
`DICTATOR_NO_HOTKEY`, `DICTATOR_TEST_UPDATE`, `DICTATOR_TEST_QUIT_AFTER`, `DICTATOR_MODELS_DIR`, `DICTATOR_TEST_DOWNLOAD`, `DICTATOR_TEST_TRANSCRIBE=<файл>` (расшифровка без окна тем же путём, что «Расшифровать файл…»; `DICTATOR_TEST_TRANSCRIBE_OUT=<каталог>` — записать все форматы, `DICTATOR_TEST_TRANSCRIBE_CANCEL_AT=<сек>` — проверить отмену; `DICTATOR_TEST_TRANSCRIBE_LANG=<код|auto>` — язык файла: код из реестра или автоопределение среди скачанных моделей, печатает `language <код> (chosen|detected|fallback)`; печатает скорость и пиковую память); при сборке: `ATS_LOCAL=1` (http://localhost), `AUTO_INSTALL=1`, `BUNDLE_ID_OVERRIDE`, `VERSION_OVERRIDE`, `FEED_URL_OVERRIDE`.

## Автоопределение языка файла: как мерили

`core/examples/langid.rs` (`cargo run --release --example langid -- <models> <каталог с <код>__имя.f32> [порог]`) печатает точность по языкам и время. Тестовый набор в репозиторий не входит: речь синтезирована системным `say` (по три текста на язык, до двух голосов), раскладка — `<код>__<текст>_<голос>.f32`. Проверка на настоящем AVAssetReader: `DICTATOR_TEST_TRANSCRIBE_LANG=auto`. Порог уверенности (`langid::MIN_CONFIDENCE`) 0.6: ниже 0.5 на синтетике появляются ложные уверенные ответы (кхмерский на странных голосах).
