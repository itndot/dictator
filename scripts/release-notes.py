#!/usr/bin/env python3
"""Описание версии dist-extra/release-notes/<v>.md (секции <!-- ru --> и <!-- en -->).
  release-notes.py combined <v>          → markdown для окна обновления Sparkle и GitHub Release (ru, затем en)
  release-notes.py site <v> <html> <ru|en> → подставляет версию, дату и «Что нового» между маркерами <!--REL:…--> в странице сайта"""
import datetime, html, os, re, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MONTHS_RU = "января февраля марта апреля мая июня июля августа сентября октября ноября декабря".split()
MONTHS_EN = "January February March April May June July August September October November December".split()

def sections(v):
    t = open(os.path.join(root, "dist-extra/release-notes", v + ".md"), encoding="utf-8").read()
    m = re.search(r"<!--\s*ru\s*-->(.*?)<!--\s*en\s*-->(.*)", t, re.S)
    if not m: sys.exit("в файле описания нужны секции <!-- ru --> и <!-- en -->")
    return {"ru": m.group(1).strip(), "en": m.group(2).strip()}

def bullets(md): return [re.sub(r"^-\s+", "", l) for l in md.splitlines() if l.startswith("- ")]
def inline(s):
    s = html.escape(s, quote=False)
    return re.sub(r"`([^`]+)`", r"<code>\1</code>", s)

def combined(v):
    s = sections(v); return s["ru"] + "\n\n---\n\n" + s["en"] + "\n"

def site(v, path, lang):
    d = datetime.date.today()
    date = f"{d.day} {MONTHS_RU[d.month-1]} {d.year}" if lang == "ru" else f"{MONTHS_EN[d.month-1]} {d.day}, {d.year}"
    ver = (f"Версия {v} · {date}" if lang == "ru" else f"Version {v} · {date}")
    items = "".join(f"<li>{inline(b)}</li>" for b in bullets(sections(v)[lang])[:3])
    t = open(path, encoding="utf-8").read()
    for key, val in (("ver", ver), ("notes", f"<ul>{items}</ul>")):
        t, n = re.subn(rf"(<!--REL:{key}-->).*?(<!--/REL:{key}-->)", lambda m: m.group(1) + val + m.group(2), t, flags=re.S)
        if n != 1: sys.exit(f"в {path} нет маркера REL:{key}")
    open(path, "w", encoding="utf-8").write(t)

if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "combined": sys.stdout.write(combined(a[1]))
    elif a[0] == "site": site(a[1], a[2], a[3])
    else: sys.exit(__doc__)
