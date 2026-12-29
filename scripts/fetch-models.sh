#!/bin/bash
# Скачивает модели tinyasr с закреплённого коммита (apps/macos/Resources/models-manifest.json), проверяет размер и git-blob sha1,
# распаковывает в ~/Library/Application Support/Dictator/models. По умолчанию — набор для бандла (ru/en/uk + VAD + tinypar + tinylid).
#   scripts/fetch-models.sh          только набор для бандла (~46 МБ)
#   scripts/fetch-models.sh --all    все языки (~1,5 ГБ)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ALL=0; [ "${1:-}" = "--all" ] && ALL=1
DEST="${MODELS_DIR:-$HOME/Library/Application Support/Dictator/models}"
mkdir -p "$DEST"
python3 -I - "$ROOT/apps/macos/Resources/models-manifest.json" "$DEST" "$ALL" <<'PY'
import gzip, hashlib, json, os, shutil, sys, urllib.request
manifest, dest, all_ = sys.argv[1], sys.argv[2], sys.argv[3] == "1"
m = json.load(open(manifest))
bundle = {"en-ru-uk.tzf.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz", "tinylid.bin.gz"}
for name, e in sorted(m["files"].items()):
    if not all_ and name not in bundle: continue
    out = os.path.join(dest, name[:-3])
    if os.path.exists(out): print("уже есть", out); continue
    tmp = out + ".gz.part"
    with urllib.request.urlopen(m["base"] + name, timeout=120) as r, open(tmp, "wb") as f: shutil.copyfileobj(r, f)
    data = open(tmp, "rb").read()
    assert len(data) == e["size"], f"{name}: размер {len(data)} ≠ {e['size']}"
    assert hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() == e["sha"], f"{name}: sha1 не совпал"
    with gzip.open(tmp, "rb") as g, open(out + ".part", "wb") as o: shutil.copyfileobj(g, o)
    os.replace(out + ".part", out); os.remove(tmp)
    print("ok", out)
PY
