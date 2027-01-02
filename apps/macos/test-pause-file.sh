#!/bin/bash
# Проверка паузы расшифровки файла на время диктовки (нужны собранное приложение, модели и системный голос для `say`).
#   apps/macos/test-pause-file.sh <Dictator.app> [каталог для файлов]
# Приложение — ТОЛЬКО тестовая сборка с другим bundle id (BUNDLE_ID_OVERRIDE=ru.itndot.dictator.pausetest APP_OUT=… apps/macos/build.sh).
# Что проверяется (без микрофона и вставки, клавиша и буфер обмена пользователя не трогаются):
#   1. Два прогона файла без пауз дают побайтно одинаковые результаты во всех форматах (иначе сравнивать нечего).
#   2. Тот же файл с 8 «диктовками» в разных местах (самое начало, середина, подряд без зазора, перед самым концом): результаты
#      файла побайтно те же, каждая диктовка дала текст, файл вставал на паузу.
#   3. То же, когда язык диктовки требует другой модели, чем язык файла (файл ru, диктовка de).
#   4. Отмена файла во время паузы: выходит сразу, диктовка всё равно получает текст.
# Звук файла — 16 кГц mono WAV: AVFoundation пересчитывает другие частоты дискретизации недетерминированно (число сэмплов плавает
# на единицы), и два прогона одного и того же AIFF отличаются даже без пауз.
set -e
APP="$1"; [ -d "$APP" ] || { echo "usage: $0 <Dictator.app> [workdir]"; exit 2; }
W="${2:-$(mktemp -d)}"; mkdir -p "$W"
BIN="$APP/Contents/MacOS/Dictator"
BID="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP/Contents/Info.plist")"
[ "$BID" != "ru.itndot.dictator" ] || { echo "refusing: that is the release bundle id; build a test copy with BUNDLE_ID_OVERRIDE"; exit 2; }
[ -f "$HOME/Library/Application Support/Dictator/models/en-ru-uk.tzf" ] || [ -f "$APP/Contents/Resources/models/en-ru-uk.tzf" ] || { echo "no models, skipping"; exit 0; }
say -v '?' | grep -q '^Milena ' || { echo "voice Milena not installed, skipping"; exit 0; }
defaults write "$BID" language ru
trap 'defaults delete "$BID" >/dev/null 2>&1 || true' EXIT

if [ ! -f "$W/file.wav" ]; then
  python3 -I - "$W" <<'PY'
import sys
s = ["Сегодня мы поговорим о том, как устроена локальная диктовка на компьютере. Она работает без интернета и не отправляет слова на сервер.",
     "Первый шаг — нажать горячую клавишу и начать говорить. Программа записывает звук и аккуратно обрезает тишину в начале и в конце.",
     "Затем модель распознавания речи превращает звук в текст. Это занимает несколько секунд, даже если фраза длинная и сложная.",
     "Когда текст готов, он вставляется в активное поле ввода. Если фокус сменился, текст остаётся в буфере обмена.",
     "Для длинных файлов есть отдельная расшифровка. Она режет запись по паузам и выдаёт сегменты с таймкодами для субтитров.",
     "Важно, чтобы результат не зависел от того, сколько раз вы прерывали работу. Каждый кусок распознаётся ровно один раз."]
open(sys.argv[1] + "/speech.txt", "w").write("\n\n".join(" ".join(s[(i + j) % len(s)] for j in range(3)) for i in range(16)))
open(sys.argv[1] + "/dict_ru.txt", "w").write("Напомни мне завтра в десять утра позвонить в банк и отправить документы.")
open(sys.argv[1] + "/dict_de.txt", "w").write("Bitte erinnere mich morgen um zehn Uhr daran, die Bank anzurufen.")
PY
  say -v Milena -f "$W/speech.txt" -o "$W/file.aiff"
  say -v Milena -f "$W/dict_ru.txt" -o "$W/dict_ru.aiff"
  say -v Anna -f "$W/dict_de.txt" -o "$W/dict_de.aiff" 2>/dev/null || cp "$W/dict_ru.aiff" "$W/dict_de.aiff"
  afconvert -f WAVE -d LEF32@16000 -c 1 "$W/file.aiff" "$W/file.wav"
fi
DUR=$(afinfo "$W/file.wav" | awk '/estimated duration/ {print int($3)}'); echo "file: $DUR s"
[ "$DUR" -ge 300 ] || { echo "FAIL: test speech is shorter than 5 minutes"; exit 1; }

run() {   # <каталог результата> <журнал> [переменные…]
  local out="$1" log="$2"; shift 2
  rm -rf "$out"
  env DICTATOR_NO_HOTKEY=1 DICTATOR_TEST_TRANSCRIBE="$W/file.wav" DICTATOR_TEST_TRANSCRIBE_OUT="$out" DICTATOR_TEST_TRANSCRIBE_LANG=ru "$@" "$BIN" > "$log" 2>&1
}
same() { for f in "$1"/result.*; do cmp -s "$f" "$2/$(basename "$f")" || { echo "FAIL: $(basename "$f") differs ($1 vs $2)"; return 1; }; done; [ "$(ls "$1" | wc -l | tr -d " ")" = 5 ] || { echo "FAIL: not all formats written"; return 1; }; }
AT="0,0,30,90,150,150,$((DUR - 60)),-2"

echo "1/4 no pauses, twice"
run "$W/o_a" "$W/a.log"; run "$W/o_b" "$W/b.log"
same "$W/o_a" "$W/o_b"; grep -E "processed in" "$W/a.log"

echo "2/4 eight dictations while the file is transcribed"
run "$W/o_p" "$W/p.log" DICTATOR_TEST_DICTATE_PCM="$W/dict_ru.aiff" DICTATOR_TEST_DICTATE_AT="$AT"
same "$W/o_a" "$W/o_p"; grep -E "^dictation #|^dictations:|paused [0-9]+ time|processed in" "$W/p.log"
grep -q "^dictations: fired 8 of 8, with text 8, failed 0, all texts identical: true" "$W/p.log" || { echo "FAIL: dictations"; exit 1; }
N=$(sed -n 's/^file job paused \([0-9]*\) time.*/\1/p' "$W/p.log"); [ "${N:-0}" -ge 5 ] || { echo "FAIL: the file job paused only ${N:-0} times"; exit 1; }

echo "3/4 dictation language needs another model than the file"
run "$W/o_l" "$W/l.log" DICTATOR_TEST_DICTATE_PCM="$W/dict_de.aiff" DICTATOR_TEST_DICTATE_LANG=de DICTATOR_TEST_DICTATE_AT="0,60,$((DUR - 30))"
defaults write "$BID" language ru
same "$W/o_a" "$W/o_l"; grep -E "^dictations:|^dictation text" "$W/l.log"
grep -q "^dictations: fired 3 of 3, with text 3, failed 0, all texts identical: true" "$W/l.log" || { echo "FAIL: dictations (de)"; exit 1; }

echo "4/4 cancel the file while it is paused"
run "$W/o_c" "$W/c.log" DICTATOR_TEST_DICTATE_PCM="$W/dict_ru.aiff" DICTATOR_TEST_DICTATE_AT="40" DICTATOR_TEST_DICTATE_CANCEL_FILE=1
grep -E "^CANCELLED|^dictations:" "$W/c.log"
grep -q "^CANCELLED" "$W/c.log" && grep -q "^dictations: fired 1 of 1, with text 1, failed 0" "$W/c.log" || { echo "FAIL: cancel while paused"; exit 1; }
echo "OK: identical results with and without pauses"
