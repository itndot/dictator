#!/usr/bin/env python3
"""design/tokens.json -> apps/macos/Sources/Generated/Tokens.swift. Запуск: python3 -I scripts/gen-tokens.py"""
import json, os
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
d = json.load(open(os.path.join(root, "design/tokens.json"), encoding="utf-8"))
out = ["// СГЕНЕРИРОВАНО scripts/gen-tokens.py из design/tokens.json — не править руками.", "import Foundation", "", "enum T {"]
def cap(s): return s[0].upper() + s[1:]
def emit(name, v, ind):
    p = "    " * ind
    if isinstance(v, dict):
        out.append(f"{p}enum {cap(name)} {{")
        for k, x in v.items():
            if not k.startswith("_"): emit(k, x, ind + 1)
        out.append(f"{p}}}")
    elif isinstance(v, str):
        out.append(f'{p}static let {name} = {json.dumps(v, ensure_ascii=False)}')
    elif isinstance(v, list):
        out.append(f"{p}static let {name}: [Double] = {json.dumps(v)}")
    else:
        out.append(f"{p}static let {name}: Double = {float(v)}")
def emit_strings(tr):
    """strings: {"ru": {...}, "en": {...}} -> T.Strings.<key> выбирает язык интерфейса через Loc.pick."""
    out.append("    enum Strings {")
    for k in tr["ru"]:
        out.append(f"        static var {k}: String {{ Loc.pick(ru: {json.dumps(tr['ru'][k], ensure_ascii=False)}, en: {json.dumps(tr['en'][k], ensure_ascii=False)}) }}")
    out.append("    }")
for k, v in d.items():
    if k.startswith("_"): continue
    if k == "strings":
        assert set(v["ru"]) == set(v["en"]), "ru/en strings differ"
        emit_strings(v)
    else: emit(k, v, 1)
out.append("}")
dst = os.path.join(root, "apps/macos/Sources/Generated/Tokens.swift")
os.makedirs(os.path.dirname(dst), exist_ok=True)
open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")
print("tokens ->", dst)
