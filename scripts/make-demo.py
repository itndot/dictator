#!/usr/bin/env python3
"""Пересборка демо-GIF для README: docs/media/demo/demo.html (кадр по времени) → headless Chrome → ffmpeg → docs/media/*.gif.
  python3 -I scripts/make-demo.py [имя ...]   имена: demo-multi, demo-multi.ru, demo-en, demo-ru (по умолчанию все)
Нужны Google Chrome (CHROME=путь) и ffmpeg. Кадры рисуются в 2x и сжимаются до 760 px — текст чёткий."""
import concurrent.futures, os, shutil, subprocess, sys, tempfile, threading, urllib.parse
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
PAGE = os.path.join(root, "docs/media/demo/demo.html")
FPS = 12
JOBS = {"demo-multi": ("en", "multi"), "demo-multi.ru": ("ru", "multi"), "demo-en": ("en", "single"), "demo-ru": ("ru", "single")}

def frame(args):
    n, ms, ui, mode, out = args
    q = urllib.parse.urlencode({"t": ms, "ui": ui, "mode": mode})
    png = os.path.join(out, f"f{n:04d}.png")
    prof = os.path.join(out, "prof-%d" % (threading.get_ident() % 100000))   # свой профиль на поток — иначе параллельные Chrome мешают друг другу
    for attempt in range(3):
      r = subprocess.run([CHROME, "--headless=new", f"--user-data-dir={prof}", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2", "--window-size=760,380",
                    "--default-background-color=121318FF", f"--screenshot={png}", f"file://{PAGE}?{q}"], capture_output=True)
      if r.returncode == 0 and os.path.exists(png): return png
    raise RuntimeError("Chrome не снял кадр " + png)

def main():
    names = sys.argv[1:] or list(JOBS)
    for name in names:
        ui, mode = JOBS[name]
        # длительность цикла берём из страницы: она кладёт window.TOTAL в title
        probe = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--virtual-time-budget=200", "--dump-dom",
                                f"file://{PAGE}?" + urllib.parse.urlencode({"t": 0, "ui": ui, "mode": mode, "probe": 1})], capture_output=True, text=True).stdout
        import re
        m = re.search(r'data-total="(\d+)"', probe)
        total = int(m.group(1))
        tmp = tempfile.mkdtemp(prefix="demo-")
        n = total * FPS // 1000
        jobs = [(k, int(k * 1000 / FPS), ui, mode, tmp) for k in range(n)]
        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex: list(ex.map(frame, jobs))
        gif = os.path.join(root, "docs/media", name + ".gif")
        flt = "scale=760:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=48:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(FPS), "-i", os.path.join(tmp, "f%04d.png"), "-vf", flt, "-loop", "0", gif], check=True)
        shutil.rmtree(tmp)
        print(f"{name}: {n} кадров, {os.path.getsize(gif)//1024} КБ → {gif}")
main()
