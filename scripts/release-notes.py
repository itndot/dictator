#!/usr/bin/env python3
"""Описание версии dist-extra/release-notes/<v>.md (секции <!-- ru --> и <!-- en -->).
  release-notes.py combined <v>          → markdown для окна обновления Sparkle и GitHub Release (только английский)
  release-notes.py site <v> <html> <ru|en> → подставляет версию, дату и «Что нового» между маркерами <!--REL:…--> в странице сайта"""
import datetime, html, os, re, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MONTHS_RU = "января февраля марта апреля мая июня июля августа сентября октября ноября декабря".split()
MONTHS_EN = "January February March April May June July August September October November December".split()

def sections(v):
    """Описание версии — только по-английски (<v>.md); русский текст нужен лишь лендингу (<v>.site-ru.md, в заметки не попадает)."""
    d = os.path.join(root, "dist-extra/release-notes")
    en = open(os.path.join(d, v + ".md"), encoding="utf-8").read()
    m = re.search(r"<!--\s*en\s*-->(.*)", en, re.S)   # старые описания (до 0.5.1) двуязычные
    en = (m.group(1) if m else en).strip()
    ru_path = os.path.join(d, v + ".site-ru.md")
    ru = open(ru_path, encoding="utf-8").read().strip() if os.path.exists(ru_path) else en
    return {"ru": ru, "en": en}

def bullets(md): return [re.sub(r"^-\s+", "", l) for l in md.splitlines() if l.startswith("- ")]
def inline(s):
    s = html.escape(s, quote=False)
    return re.sub(r"`([^`]+)`", r"<code>\1</code>", s)

def combined(v):
    return sections(v)["en"] + "\n"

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
