#!/usr/bin/env python3
"""Синтез звуков (без чужих сэмплов) -> apps/macos/Resources/sounds/<набор>/{start,stop,error}.wav.
Наборы: default (параметры из design/tokens.json), walkie, click, glass. Громкость новых наборов приводится к RMS набора default,
пик ограничен; у всех звуков плавные края (нет щелчков). Таблица уровней печатается в конце."""
import json, math, os, random, struct, wave
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = json.load(open(os.path.join(root, "design/tokens.json")))["sounds"]
SR = 44100
OUT = os.path.join(root, "apps/macos/Resources/sounds")
PEAK_CAP = 0.30

def write(sset, name, samples):
    d = os.path.join(OUT, sset); os.makedirs(d, exist_ok=True)
    with wave.open(os.path.join(d, name + ".wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, s)) * 32767)) for s in samples))

def fade(x, ms):
    n = int(SR * ms / 1000); x = list(x)
    for i in range(min(n, len(x))):
        g = 0.5 - 0.5 * math.cos(math.pi * i / n)
        x[i] *= g; x[-1 - i] *= g
    return x

def mix(*parts):
    n = max(off + len(p) for off, p in parts); out = [0.0] * n
    for off, p in parts:
        for i, v in enumerate(p): out[off + i] += v
    return out

def ms(v): return int(SR * v / 1000)

# ---- default (как в 0.4.1) ----
def sweep(a, b, dur, db):
    n = ms(dur); amp = 10 ** (db / 20); ph = 0; out = []
    for i in range(n):
        f = a + (b - a) * i / n; ph += 2 * math.pi * f / SR
        out.append(amp * math.sin(ph))
    return fade(out, S["fadeMs"])

def default_set():
    e = S["error"]; pulse = int(e["ms"] / (e["pulses"] * 2 - 1)); err = []
    for k in range(e["pulses"]):
        err += sweep(e["freq"], e["freq"], pulse, e["db"]); err += [0.0] * ms(pulse)
    return {"start": sweep(S["start"]["from"], S["start"]["to"], S["start"]["ms"], S["start"]["db"]),
            "stop": sweep(S["stop"]["from"], S["stop"]["to"], S["stop"]["ms"], S["stop"]["db"]),
            "error": err[: ms(e["ms"])]}

# ---- «Рация»: короткий чирп на старте, двойной на стопе ----
def chirp(f0, f1, dur, amp=1.0):
    n = ms(dur); ph = 0; out = []
    for i in range(n):
        f = f0 + (f1 - f0) * i / n; ph += 2 * math.pi * f / SR
        out.append(amp * (math.sin(ph) + 0.25 * math.sin(3 * ph)))   # чуть «рации» от третьей гармоники
    return fade(out, 6)

def walkie_set(err):
    return {"start": chirp(1000, 1700, 65), "stop": mix((0, chirp(1700, 1300, 45)), (ms(45 + 35), chirp(1700, 1300, 45))), "error": err}

# ---- «Щелчок»: сухой, почти незаметный ----
def click_set(err):
    rnd = random.Random(7)
    def tick(f, tau_ms, dur):
        n = ms(dur); out = []
        for i in range(n):
            t = i / SR; env = math.exp(-t / (tau_ms / 1000))
            out.append(env * (0.8 * math.sin(2 * math.pi * f * t) + 0.35 * (rnd.random() * 2 - 1)))
        return fade(out, 2)
    return {"start": tick(2600, 2.2, 22), "stop": tick(1700, 2.6, 24), "error": err}

# ---- «Стекло»: мягкий перезвон вверх на старте, вниз на стопе ----
def bell(f, dur, amp=1.0):
    n = ms(dur); out = []
    for i in range(n):
        t = i / SR
        env = (1 - math.exp(-t / 0.003)) * math.exp(-t / 0.055)
        out.append(amp * env * (math.sin(2 * math.pi * f * t) + 0.18 * math.sin(2 * math.pi * f * 2.76 * t) * math.exp(-t / 0.02)))
    return fade(out, 8)

def glass_set(err):
    up = mix((0, bell(784, 170)), (ms(55), bell(1175, 185)))
    dn = mix((0, bell(1175, 170)), (ms(55), bell(784, 185)))
    return {"start": up, "stop": dn, "error": err}

def stats(x):
    pk = max(abs(v) for v in x); rms = math.sqrt(sum(v * v for v in x) / len(x)); return pk, rms

def normalize(x, target_rms):
    pk, rms = stats(x); g = target_rms / rms
    if pk * g > PEAK_CAP: g = PEAK_CAP / pk
    return [v * g for v in x]

sets = {"default": default_set()}
ref_rms = stats(sets["default"]["start"])[1]
err = sets["default"]["error"]
for name, fn in (("walkie", walkie_set), ("click", click_set), ("glass", glass_set)):
    s = fn(err)
    sets[name] = {k: (v if k == "error" else normalize(v, ref_rms)) for k, v in s.items()}
print(f"{'set':8} {'sound':6} {'ms':>4} {'peak dBFS':>10} {'rms dBFS':>9} {'edge':>8}")
for sn, s in sets.items():
    for k, x in s.items():
        write(sn, k, x); pk, rms = stats(x)
        assert len(x) / SR <= 0.25, (sn, k)
        edge = max(abs(x[0]), abs(x[-1]))
        assert edge < 1e-3, (sn, k, edge)
        print(f"{sn:8} {k:6} {len(x)*1000//SR:4d} {20*math.log10(pk):10.1f} {20*math.log10(rms):9.1f} {edge:8.5f}")
