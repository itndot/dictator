#!/bin/bash
# scripts/update-tap.sh <версия> <sha256> [репозиторий tap] — обновляет Casks/dictator.rb в tap и пушит.
set -euo pipefail
V="${1:?версия}"; SHA="${2:?sha256}"; TAP="${3:-itndot/homebrew-tap}"
GIT_ID=(-c user.name=itndot -c user.email=199218226+itndot@users.noreply.github.com)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
gh repo clone "$TAP" "$T/tap" -- -q
F="$T/tap/Casks/dictator.rb"
sed -i '' -E "s/^  version \".*\"/  version \"$V\"/; s/^  sha256 \".*\"/  sha256 \"$SHA\"/" "$F"
if git -C "$T/tap" diff --quiet; then echo "tap: без изменений"; exit 0; fi
git -C "$T/tap" add -A; git -C "$T/tap" "${GIT_ID[@]}" commit -q -m "chore: dictator $V"
git -C "$T/tap" push -q origin HEAD
echo "tap: обновлён до $V"
