#!/usr/bin/env python3
"""Синтез звуков по design/tokens.json -> apps/macos/Resources/sounds/*.wav (короткие синусы с огибающей)."""
import json, math, os, struct, wave
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = json.load(open(os.path.join(root, "design/tokens.json")))["sounds"]
SR = 44100
def write(name, samples):
    d = os.path.join(root, "apps/macos/Resources/sounds"); os.makedirs(d, exist_ok=True)
    with wave.open(os.path.join(d, name + ".wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, s)) * 32767)) for s in samples))
def env(i, n, fade):
    f = int(SR * fade / 1000)
    return min(1, i / f if f else 1, (n - i) / f if f else 1)
def sweep(a, b, ms, db):
    n = int(SR * ms / 1000); amp = 10 ** (db / 20); ph = 0; out = []
    for i in range(n):
        f = a + (b - a) * i / n; ph += 2 * math.pi * f / SR
        out.append(amp * env(i, n, S["fadeMs"]) * math.sin(ph))
    return out
write("start", sweep(S["start"]["from"], S["start"]["to"], S["start"]["ms"], S["start"]["db"]))
write("stop", sweep(S["stop"]["from"], S["stop"]["to"], S["stop"]["ms"], S["stop"]["db"]))
e = S["error"]; pulse = int(e["ms"] / (e["pulses"] * 2 - 1)); out = []
for k in range(e["pulses"]):
    out += sweep(e["freq"], e["freq"], pulse, e["db"]); out += [0.0] * int(SR * pulse / 1000)
write("error", out[: int(SR * e["ms"] / 1000)])
print("sounds ok")
