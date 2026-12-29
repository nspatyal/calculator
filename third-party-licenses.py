#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: the licenses of every library built into the app."""
import json, pathlib, subprocess

cargo = str(pathlib.Path.home() / ".cargo/bin/cargo")
used = set()
for target in ("aarch64-linux-android", "armv7-linux-androideabi"):
    tree = [cargo, "tree", "--locked", "--target", target, "-e", "normal", "--prefix", "none", "-f", "{p}"]
    for line in subprocess.check_output(tree, text=True).splitlines():
        if len(line.split()) > 1:
            used.add(tuple(line.split()[:2]))
meta = json.loads(subprocess.check_output([cargo, "metadata", "--locked", "--format-version", "1"]))
texts, missing = {}, []
for p in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
    if (p["name"], "v" + p["version"]) not in used or p["source"] is None:
        continue
    root = pathlib.Path(p["manifest_path"]).parent
    names = ("license", "licence", "copying", "notice", "unlicense", "ofl", "ufl")
    files = [f for f in sorted(root.rglob("*")) if f.is_file() and f.suffix.lower() in ("", ".txt", ".md")
             and any(n in f.name.lower() for n in names)]
    label = f'{p["name"]} {p["version"]} ({p["license"]})'
    if not files:
        missing.append(f'{label} {p["repository"] or ""}'.strip())
    for f in files:
        texts.setdefault(f.read_text(errors="replace").strip(), []).append(label)
out = ["This app includes the libraries below. Their licenses follow.\n"]
for text, labels in texts.items():
    out.append("=" * 78 + "\nUsed by: " + ", ".join(dict.fromkeys(labels)) + "\n\n" + text + "\n")
if missing:
    out.append("=" * 78 + "\nThese libraries ship no license file; they use the license named here:\n\n" + "\n".join(missing) + "\n")
pathlib.Path("THIRD-PARTY-LICENSES.txt").write_text("\n".join(out))
print(f"{len(used)} packages, {len(texts)} license texts, without a file: {missing}")
