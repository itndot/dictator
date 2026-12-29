#!/usr/bin/env python3
"""Сборка лендинга под два хоста из site/ → build/site/dl и build/site/pages. Запуск: python3 -I scripts/build-site.py
  dl     — для dl.itndot.ru/dictator/: русская страница в корне, /en/ — заглушка с canonical и мгновенным переходом на английский сайт;
  pages  — для GitHub Pages (https://dictator.itndot.com/): английская страница в корне, ассеты рядом, CNAME, 404.html, robots.txt, sitemap.xml.
Все пути в страницах относительные, поэтому Pages-версия работает и в подкаталоге (itndot.github.io/dictator/), и в корне домена."""
import os, re, shutil
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(root, "build/site")
COM = "https://dictator.itndot.com/"   # адрес английского сайта — единственное место в сборке
RU = "https://dl.itndot.ru/dictator/"
CNAME = "dictator.itndot.com"

def read(p): return open(os.path.join(root, p), encoding="utf-8").read()
def write(base, p, t):
    f = os.path.join(OUT, base, p); os.makedirs(os.path.dirname(f), exist_ok=True); open(f, "w", encoding="utf-8").write(t)

shutil.rmtree(OUT, ignore_errors=True)
for base in ("dl", "pages"): shutil.copytree(os.path.join(root, "site/assets"), os.path.join(OUT, base, "assets"))

# ---- dl.itndot.ru
write("dl", "index.html", read("site/index.html"))
write("dl", "en/index.html", f'''<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Dictator — private, on-device dictation for macOS</title>
<link rel="canonical" href="{COM}">
<meta http-equiv="refresh" content="0; url={COM}">
<meta name="robots" content="noindex">
<style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#121318;color:#f4efe6;font:17px -apple-system,system-ui,sans-serif}}a{{color:#ffb06a}}</style>
</head><body><p>The English site has moved: <a href="{COM}">{COM}</a></p></body></html>
''')

# ---- Pages (dictator.itndot.com)
en = read("site/en/index.html").replace("../assets/", "assets/")
write("pages", "index.html", en)
write("pages", "CNAME", CNAME + "\n")
write("pages", "robots.txt", f"User-agent: *\nAllow: /\nSitemap: {COM}sitemap.xml\n")
write("pages", "sitemap.xml", f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n  <url><loc>{COM}</loc>\n    <xhtml:link rel="alternate" hreflang="en" href="{COM}"/>\n    <xhtml:link rel="alternate" hreflang="ru" href="{RU}"/></url>\n</urlset>\n')
write("pages", "404.html", f'''<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Page not found — Dictator</title><meta name="robots" content="noindex">
<style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#121318;color:#f4efe6;font:17px -apple-system,system-ui,sans-serif;text-align:center}}a{{color:#ffb06a}}h1{{font-size:42px;margin:0 0 8px}}</style>
</head><body><div><h1>404</h1><p>This page does not exist. <a href="./">Back to Dictator</a></p></div></body></html>
''')
print("site → build/site/{dl,pages}")
