#!/usr/bin/env python3
"""Манифест моделей для докачки: имя -> размер gz и git-blob sha1 (из GitHub API), закреплённый коммит.
python3 -I scripts/gen-manifest.py <commit> -> apps/macos/Resources/models-manifest.json (нужна сеть, запускается вручную)."""
import json, os, sys, urllib.request
commit = sys.argv[1]
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
url = f"https://api.github.com/repos/dkaraush/tinyasr/contents/models?ref={commit}"
d = json.load(urllib.request.urlopen(url, timeout=60))
m = {"commit": commit, "base": f"https://raw.githubusercontent.com/dkaraush/tinyasr/{commit}/models/", "files": {f["name"]: {"size": f["size"], "sha": f["sha"]} for f in d}}
dst = os.path.join(root, "apps/macos/Resources/models-manifest.json")
os.makedirs(os.path.dirname(dst), exist_ok=True)
json.dump(m, open(dst, "w"), indent=1, sort_keys=True)
print(len(m["files"]), "files ->", dst)
