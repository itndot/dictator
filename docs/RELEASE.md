# Релиз и обновления Dictator
- Bundle id: `ru.itndot.dictator` (старый `local.dictator`; настройки пользователя переносятся при первом запуске, `Migration.swift`). Пути Application Support/Logs — по имени «Dictator».
- Версия — файл `VERSION`. `CFBundleVersion` = MA*10000+MI*100+PA (0.4.0 → 400): монотонно.
- Адрес appcast — только `apps/macos/update.conf` → `https://dl.itndot.ru/dictator/appcast.xml`. Приватный ключ EdDSA — в связке ключей (`vendor/sparkle/bin/generate_keys -x` для бэкапа делай сам); потеряешь — старые установки не обновить.
- Подпись: Developer ID из `apps/macos/signing.conf`, hardened runtime, entitlements только audio-input; нет identity → самоподписанный фолбэк.

## Выпуск следующей версии
1. Поднять `VERSION`.
2. `NOTARY_PROFILE=<profile> NOTARIZE=1 scripts/release.sh` — universal-сборка, нотаризация и staple .app, DMG (подпись, нотаризация, staple), `dist/Dictator-<v>.dmg`, `dist/Dictator.dmg` (стабильное имя), `dist/appcast.xml`, `dist/УСТАНОВКА.txt`. Старые `Dictator-<v>.dmg` держи в `dist/` (appcast строится по ним).
3. Проверка: `spctl --assess --type execute -vv` на карантинной копии .app из DMG → `accepted, source=Notarized Developer ID`; `xcrun stapler validate dist/Dictator-<v>.dmg`.
4. `scripts/publish.sh` (rsync на раздачу; appcast.xml заливается последним). Не трогает `index.html` и `assets/` лендинга.
5. Проверить снаружи: `curl -sI https://dl.itndot.ru/dictator/appcast.xml` (200, версия), DMG (200, размер/sha256 как локально), `Dictator.dmg`.
6. Проверить, что прилетает: тестовая копия со старой версией и другим bundle id: `VERSION_OVERRIDE=0.0.9 BUNDLE_ID_OVERRIDE=ru.itndot.dictator.updtest AUTO_INSTALL=1 APP_OUT=<tmp>/Dictator.app apps/macos/build.sh`, запуск с `DICTATOR_NO_HOTKEY=1 DICTATOR_TEST_UPDATE=1 DICTATOR_TEST_QUIT_AFTER=25`; обновление ставится при выходе. Потом удалить копию и её defaults.

## Логи и отчёт
`~/Library/Logs/Dictator/dictator.log` (+ `.1`), ротация 512 КБ, итого ≤ 1 МБ; пишется по событиям, без таймеров. Не пишутся: текст диктовки, буфер обмена, коды букв/цифр, имена окон. Меню → «Собрать отчёт…» кладёт на Рабочий стол zip (логи + summary.txt), «Показать лог в Finder». Описание версии для окна обновления — `dist-extra/release-notes/<версия>.md` (release.sh кладёт его в dist и встраивает в appcast).

## Модели
Бандл: en-ru-uk + VAD + tinypar + tinylid. Остальные докачиваются по выбору языка (манифест `apps/macos/Resources/models-manifest.json`, закреплённый коммит tinyasr). Рядом с докачанным `.tzf` лежит `.tzf.meta` («размер sha» из манифеста); если манифест новой версии приложения отличается — модель перекачивается при следующем выборе языка. Моделей без `.meta` (положены вручную) это не касается.

## Тестовые хуки (только переменные окружения)
`DICTATOR_NO_HOTKEY`, `DICTATOR_TEST_UPDATE`, `DICTATOR_TEST_QUIT_AFTER`, `DICTATOR_MODELS_DIR`, `DICTATOR_TEST_DOWNLOAD`; при сборке: `ATS_LOCAL=1` (http://localhost), `AUTO_INSTALL=1`, `BUNDLE_ID_OVERRIDE`, `VERSION_OVERRIDE`, `FEED_URL_OVERRIDE`.
