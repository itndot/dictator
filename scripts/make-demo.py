#!/usr/bin/env python3
"""Пересборка демо-GIF для README: docs/media/demo/demo.html (кадр по времени) → WKWebView (scripts/demo-frames.swift) → ffmpeg → docs/media/*.gif.
  python3 -I scripts/make-demo.py [имя ...]   имена: demo-multi, demo-multi.ru, demo-en, demo-ru (по умолчанию все)
Нужны macOS с Swift и ffmpeg. Кадры рисуются в 2x и сжимаются до 760 px — текст чёткий."""
import os, shutil, subprocess, sys, tempfile
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGE = os.path.join(root, "docs/media/demo/demo.html")
FPS = 12
JOBS = {"demo-multi": ("en", "multi"), "demo-multi.ru": ("ru", "multi"), "demo-en": ("en", "single"), "demo-ru": ("ru", "single")}

BIN = os.path.join(tempfile.mkdtemp(prefix="demo-bin-"), "demo-frames")
subprocess.run(["swiftc", "-O", os.path.join(root, "scripts/demo-frames.swift"), "-o", BIN], check=True)
for name in (sys.argv[1:] or list(JOBS)):
    ui, mode = JOBS[name]
    tmp = tempfile.mkdtemp(prefix="demo-")
    n = int(subprocess.run([BIN, PAGE, ui, mode, str(FPS), tmp], check=True, capture_output=True, text=True).stdout.strip().splitlines()[-1])
    gif = os.path.join(root, "docs/media", name + ".gif")
    flt = "scale=760:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=48:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(FPS), "-i", os.path.join(tmp, "f%04d.png"), "-vf", flt, "-loop", "0", gif], check=True)
    shutil.rmtree(tmp)
    print(f"{name}: {n} кадров, {os.path.getsize(gif)//1024} КБ → {gif}")
