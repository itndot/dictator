#!/bin/bash
# `dictator --transcribe` on real files: formats, auto language, naming, errors, long input.
#   tests/transcribe-cli.sh <dictator binary> <models dir> <testdata dir> <scratch dir>
# Works in Git Bash on Windows too. Needs python3 (makes a WAV and a long WAV from testdata/ru1.f32).
set -uo pipefail
BIN="$1"; MODELS="$2"; DATA="$(cd "$3" && pwd)"; mkdir -p "$4"; WORK="$(cd "$4" && pwd)"
export DICTATOR_MODELS="$MODELS"
PY="$(command -v python3 || command -v python)"; [ -n "$PY" ] || { echo "no python"; exit 1; }
mkdir -p "$WORK"; cd "$WORK"
fail=0
bad() { echo "FAIL: $*"; fail=1; }
# word helper in a UTF-8 file: no Cyrillic on the command line (Windows code pages), no locale-dependent tr/grep
cat > words.py <<'PY'
import sys
W = {'privet': 'привет', 'logi': 'логи'}
text = sys.stdin.buffer.read().decode('utf-8', 'replace').lower()
n = text.count(W[sys.argv[1]])
print(n)
sys.exit(0 if n else 1)
PY
have() { printf '%s' "$1" | "$PY" words.py "$2" >/dev/null; }

"$PY" - "$DATA/ru1.f32" <<'PY'
import struct, sys, wave
raw = open(sys.argv[1], 'rb').read()
n = len(raw) // 4
pcm = struct.unpack('<%df' % n, raw[:n * 4])
def write(path, reps):
    w = wave.open(path, 'wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
    frames = b''.join(struct.pack('<h', max(-32768, min(32767, int(x * 32767)))) for x in pcm)
    for _ in range(reps): w.writeframes(frames)
    w.close()
write('ru1.wav', 1)
write('long.wav', 20)
PY
cp "$DATA"/ru1.mp3 "$DATA"/ru1.m4a "$DATA"/ru1.flac "$DATA"/ru1.opus .

echo "== formats the built-in decoder reads, language auto"
for f in ru1.wav ru1.mp3 ru1.m4a ru1.flac; do
  out=$("$BIN" --transcribe "$f" --lang auto --out - 2> "$f.err"); rc=$?
  echo "$f -> rc=$rc: ${out:0:90}"
  [ $rc -eq 0 ] || { bad "$f exit $rc"; cat "$f.err"; continue; }
  have "$out" privet || bad "$f: no 'привет'"
  have "$out" logi || bad "$f: no 'логи'"
  grep -q "language: ru (detected)" "$f.err" || bad "$f: language was not detected as ru: $(grep language "$f.err")"
done

echo "== opus (needs ffmpeg in PATH; without it a clear error)"
if command -v ffmpeg >/dev/null 2>&1; then
  out=$("$BIN" --transcribe ru1.opus --lang ru --out - 2>opus.err); rc=$?
  [ $rc -eq 0 ] && have "$out" privet && echo "opus via ffmpeg ok" || { bad "opus via ffmpeg: rc=$rc"; cat opus.err; }
else
  "$BIN" --transcribe ru1.opus --lang ru --out - 2>opus.err >/dev/null; rc=$?
  [ $rc -eq 1 ] && grep -qi "couldn't read" opus.err && echo "opus without ffmpeg: clear error ok" || bad "opus without ffmpeg: rc=$rc $(cat opus.err)"
fi

echo "== output formats and names"
mkdir -p fmt && cp ru1.mp3 fmt/talk.mp3
for f in txt md srt vtt json; do
  p=$("$BIN" --transcribe fmt/talk.mp3 --format $f --lang ru 2>/dev/null); rc=$?
  [ $rc -eq 0 ] && [ -s "fmt/talk.$f" ] || bad "format $f: rc=$rc, path '$p'"
done
grep -q -- "-->" fmt/talk.srt || bad "srt has no cues"
head -1 fmt/talk.vtt | grep -q WEBVTT || bad "vtt has no header"
grep -q '"language": "ru"' fmt/talk.json || bad "json has no language"
p=$("$BIN" --transcribe fmt/talk.mp3 --format txt --lang ru 2>/dev/null)
[ -s "fmt/talk (2).txt" ] || bad "second run did not make 'talk (2).txt' (got '$p')"
[ "$(cat fmt/talk.txt)" = "$(cat "fmt/talk (2).txt")" ] || bad "two runs differ"

echo "== errors"
"$BIN" --transcribe ru1.wav --format docx >/dev/null 2>&1; [ $? -eq 2 ] || bad "bad format must exit 2"
"$BIN" --transcribe no-such-file.wav >/dev/null 2>&1; [ $? -eq 4 ] || bad "missing file must exit 4"
echo "not audio" > junk.txt
"$BIN" --transcribe junk.txt >/dev/null 2>&1; [ $? -eq 1 ] || bad "junk must exit 1"

echo "== long input (about 6 minutes): streaming, memory"
if [ -x /usr/bin/time ] && /usr/bin/time -v true >/dev/null 2>&1; then
  /usr/bin/time -v "$BIN" --transcribe long.wav --lang ru --out long.txt 2> long.err >/dev/null; rc=$?
  rss=$(grep "Maximum resident" long.err | awk '{print $NF}')
  echo "rc=$rc peak RSS ${rss} kB"
  [ $rc -eq 0 ] || bad "long file exit $rc"
  [ "${rss:-0}" -lt 900000 ] || bad "peak RSS too high: $rss kB"
else
  "$BIN" --transcribe long.wav --lang ru --out long.txt 2> long.err >/dev/null || bad "long file failed"
fi
[ "$("$PY" words.py privet < long.txt)" -ge 15 ] || bad "long file: the greeting was found fewer than 15 times of 20"

[ $fail -eq 0 ] && echo "ALL OK" || { echo "SOME CHECKS FAILED"; exit 1; }
