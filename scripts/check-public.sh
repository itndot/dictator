#!/bin/bash
# Перед пушем: ищет в отслеживаемых файлах внутренние адреса, домашние пути, ключи и похожее. Код возврата 1 — есть находки.
cd "$(dirname "$0")/.."
PAT='192\.168\.|(^|[^0-9.])10\.[0-9]+\.[0-9]+\.[0-9]+|/Users/|BEGIN [A-Z ]*PRIVATE KEY|sk-[A-Za-z0-9]{20}|ghp_[A-Za-z0-9]{20}|gho_[A-Za-z0-9]{20}|AKIA[0-9A-Z]{16}|xox[bp]-'
if git grep -n -I -E "$PAT" -- . ':!scripts/check-public.sh'; then echo "check-public: найдено выше — исправь до пуша" >&2; exit 1; fi
echo "check-public: чисто"
