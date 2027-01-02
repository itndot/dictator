#!/bin/bash
# End-to-end test on a virtual display: Xvfb + window manager + PulseAudio virtual microphone.
# F6 (xdotool) → speech played into the virtual mic → F6 → the text must appear in a Tk text field.
#   tests/e2e-linux.sh <dictator binary> <models dir> <test audio .f32> <artifacts dir>
set -uo pipefail
BIN="$(readlink -f "$1")"; MODELS="$(readlink -f "$2")"; AUDIO="$(readlink -f "$3")"; ART="$4"
mkdir -p "$ART"; ART="$(cd "$ART" && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"
W="$(mktemp -d)"
export HOME="$W/home"; mkdir -p "$HOME/.config" "$HOME/.local/share"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_RUNTIME_DIR="$W/run"; mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
export DISPLAY=:99 DICTATOR_MODELS="$MODELS"
unset WAYLAND_DISPLAY; export XDG_SESSION_TYPE=x11
PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done; pulseaudio --kill 2>/dev/null || true; }
trap cleanup EXIT
fail() { echo "E2E FAIL: $*"; cp -r "$XDG_DATA_HOME/Dictator" "$ART/dictator-data" 2>/dev/null || true; exit 1; }
step() { echo "== $*"; }

step "virtual display"
Xvfb :99 -screen 0 1280x800x24 >"$ART/xvfb.log" 2>&1 & PIDS+=($!)
for i in $(seq 40); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.25; done
xdpyinfo >/dev/null 2>&1 || fail "Xvfb did not start"
openbox >"$ART/openbox.log" 2>&1 & PIDS+=($!)
sleep 1

step "virtual microphone"
printf 'pcm.!default { type pulse }\nctl.!default { type pulse }\n' > "$HOME/.asoundrc"
pulseaudio --start --exit-idle-time=-1 --log-target=file:"$ART/pulse.log" || fail "pulseaudio"
sleep 1
pactl load-module module-null-sink sink_name=speaker sink_properties=device.description=speaker >/dev/null || fail "null sink"
pactl load-module module-virtual-source source_name=vmic master=speaker.monitor >/dev/null || fail "virtual source"
pactl set-default-source vmic
pactl list short sources | tee "$ART/pa-sources.txt"

step "text receiver"
python3 "$HERE/tk_sink.py" "$W/sink.txt" >"$ART/sink.log" 2>&1 & PIDS+=($!)
for i in $(seq 40); do xdotool search --name DictatorSink >/dev/null 2>&1 && break; sleep 0.25; done
WIN=$(xdotool search --name DictatorSink | head -1)
[ -n "$WIN" ] || fail "test window not found"
xdotool windowactivate --sync "$WIN" 2>/dev/null || xdotool windowfocus "$WIN"
sleep 0.5

step "XTEST sanity (no Dictator yet)"
stdbuf -oL xev -root -event keyboard >"$ART/xev-pre.log" 2>&1 & XP=$!
sleep 0.7
xdotool key F6
sleep 0.5
kill $XP 2>/dev/null || true
grep -E "KeyPress|keycode" "$ART/xev-pre.log" | head -4 || true
echo "xev lines: $(wc -l < "$ART/xev-pre.log")"
xdotool windowfocus "$WIN"; sleep 0.3; xdotool type --delay 50 abc; sleep 0.8
echo "sink after typing: [$(cat "$W/sink.txt")]"
xdotool getwindowfocus getwindowname || true

step "start dictator"
"$BIN" --lang ru --stderr-log >"$ART/dictator.out" 2>&1 & DPID=$!; PIDS+=($DPID)
LOG="$XDG_DATA_HOME/Dictator/dictator.log"
for i in $(seq 60); do grep -q "model ready" "$LOG" 2>/dev/null && break; kill -0 $DPID 2>/dev/null || fail "dictator exited"; sleep 0.5; done
grep -q "model ready" "$LOG" || fail "model did not load"
grep -q "hotkey F6 registered" "$LOG" || fail "hotkey was not registered"
echo "idle wakeups check: process state"; ps -o pid,stat,pcpu,rss -p $DPID

step "F6 → recording"
xdotool windowfocus "$WIN"; sleep 0.3
xdpyinfo | grep -i -E "xtest|number of extensions" || true
xmodmap -pm 2>/dev/null | head -12 || true
xmodmap -pke 2>/dev/null | grep -w -E "F6|F5|F7" || true
xdotool key --window "$WIN" F9 2>&1 | head -2 || true
stdbuf -oL xinput test-xi2 --root >"$ART/xi.log" 2>&1 & XEVPID=$!; PIDS+=($XEVPID)
sleep 0.5
python3 "$HERE/xtest_key.py" F6
sleep 1.2
echo "--- xinput saw:"; grep -E "RawKey|detail|EVENT" "$ART/xi.log" | head -12
if ! grep -q "state Idle -> Recording" "$LOG"; then
  echo "NOTE: first F6 was not seen by the app; retrying once (diagnostic)"
  cat "$LOG" | tail -5
  python3 "$HERE/xtest_key.py" F6
  sleep 1.2
fi
import -window root "$ART/screen-recording.png" 2>/dev/null || xwd -root -silent | convert xwd:- "$ART/screen-recording.png"
step "speak into the virtual microphone"
paplay --raw --format=float32le --rate=16000 --channels=1 --device=speaker "$AUDIO" || fail "paplay"
sleep 0.5
step "F6 → stop"
python3 "$HERE/xtest_key.py" F6
sleep 0.4
import -window root "$ART/screen-processing.png" 2>/dev/null || true
for i in $(seq 60); do [ -s "$W/sink.txt" ] && break; sleep 0.5; done
sleep 0.5
import -window root "$ART/screen-final.png" 2>/dev/null || true
GOT="$(cat "$W/sink.txt" 2>/dev/null || true)"
echo "text field now contains: $GOT"
echo "$GOT" > "$ART/sink-content.txt"
cp "$LOG" "$ART/dictator.log" 2>/dev/null || true
[ -n "$GOT" ] || fail "nothing was pasted"
python3 -I - "$ART/sink-content.txt" <<'PY' || fail "expected words are missing"
import sys
t = open(sys.argv[1], encoding="utf-8").read().lower()
missing = [w for w in ("привет", "нужно", "бэкенд", "логи", "миграци") if w not in t]
if missing:
    print("missing:", missing); sys.exit(1)
PY
if grep -q -E "Привет|бэкенд" "$LOG"; then fail "dictated text leaked into the log"; fi

# The file job inside the running shell (overlay progress, saving next to the source). Two more copies: --allow-multiple.
step "file job in the GUI shell (the same path as the tray item, without the dialog)"
cp "$HERE/../../../testdata/ru1.mp3" "$W/voice.mp3"
FLOG="$ART/file-job.log"
timeout 120 "$BIN" --open-file "$W/voice.mp3" --no-tray --no-hotkey --no-sound --stderr-log --insert stdout --exit-after --allow-multiple > "$ART/file-job-stdout.txt" 2> "$FLOG"
grep -q "^TRANSCRIBED: " "$ART/file-job-stdout.txt" || { tail -20 "$FLOG"; fail "the file job did not finish"; }
[ -s "$W/voice.txt" ] || fail "transcript was not saved next to the source file"
python3 -I - "$W/voice.txt" <<'PY' || fail "file job: expected words are missing"
import sys
t = open(sys.argv[1], encoding="utf-8").read().lower()
missing = [w for w in ("привет", "логи", "миграци") if w not in t]
if missing:
    print("missing:", missing); sys.exit(1)
PY
cp "$W/voice.txt" "$ART/file-job-transcript.txt"
if grep -q -E "Привет|логи" "$FLOG"; then fail "transcript text leaked into the log"; fi
echo "E2E OK"
