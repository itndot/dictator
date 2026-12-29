#!/bin/bash
# Получает исходники tinyasr в vendor/tinyasr на коммите, закреплённом в репозитории (gitlink), БЕЗ моделей и истории:
# в самом tinyasr лежат ~1,4 ГБ моделей, а для сборки нужны только src/ и include/. Поэтому submodule помечен update=none.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
D=vendor/tinyasr
SHA=$(git rev-parse HEAD:$D)
if [ -f "$D/Cargo.toml" ] && [ "$(git -C $D rev-parse HEAD 2>/dev/null || true)" = "$SHA" ]; then echo "tinyasr $SHA уже на месте"; exit 0; fi
mkdir -p "$D"
[ -e "$D/.git" ] || git clone --quiet --filter=blob:none --no-checkout https://github.com/dkaraush/tinyasr "$D"
git -C "$D" sparse-checkout set --no-cone /Cargo.toml /Cargo.lock /src /include /LICENSE /README.md
git -C "$D" fetch --quiet origin "$SHA" 2>/dev/null || true
git -C "$D" checkout --quiet "$SHA"
echo "tinyasr $SHA → $D"
