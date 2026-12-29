#!/usr/bin/env python3
"""Press and release one key through the XTEST extension by plain keycode, with no modifiers.
(`xdotool key F6` may hold Alt to reach a higher keymap level on some systems, which a real keyboard would not.)
usage: xtest_key.py F6"""
import sys
import time
from Xlib import X, XK, display
from Xlib.ext import xtest

d = display.Display()
sym = XK.string_to_keysym(sys.argv[1])
code = d.keysym_to_keycode(sym)
if not code:
    sys.exit("keysym not on the keyboard: " + sys.argv[1])
xtest.fake_input(d, X.KeyPress, code)
d.sync()
time.sleep(0.05)
xtest.fake_input(d, X.KeyRelease, code)
d.sync()
