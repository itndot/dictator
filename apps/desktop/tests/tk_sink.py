#!/usr/bin/env python3
"""Test receiver for the Linux end-to-end test: a plain Tk text field that mirrors its content to a file."""
import sys
import tkinter as tk

out = sys.argv[1]
root = tk.Tk()
root.title("DictatorSink")
root.geometry("640x240+100+100")
text = tk.Text(root, font=("DejaVu Sans", 14), wrap="word")
text.pack(fill="both", expand=True)

def dump():
    with open(out, "w", encoding="utf-8") as f:
        f.write(text.get("1.0", "end-1c"))
    root.after(250, dump)

root.update()
root.focus_force()
text.focus_force()
dump()
root.mainloop()
