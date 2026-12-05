#!/usr/bin/env python3
"""Remove gate runs under .artifacts/interface-parity that no document cites.

A run is kept when its id (2026-..T..Z-pid) appears in docs/, agent_docs/,
tools/ or progress.json, when it is younger than --days, or when its name
has no run id (a0, site and other fixed folders).
Usage: prune-artifacts.py [--days N] [--dry-run]
"""
import os, re, shutil, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
BASE = os.path.join(ROOT, ".artifacts/interface-parity")
ID = re.compile(r"20\d\d-\d\d-\d\dT[0-9-]+Z-\d+")
days = 3.0
dry = "--dry-run" in sys.argv
if "--days" in sys.argv:
    days = float(sys.argv[sys.argv.index("--days") + 1])

cited = set()
for top in ("docs", "agent_docs", "tools", "progress.json"):
    path = os.path.join(ROOT, top)
    files = [path] if os.path.isfile(path) else (
        os.path.join(r, f) for r, _, fs in os.walk(path) for f in fs)
    for f in files:
        try:
            with open(f, "r", errors="ignore") as h:
                cited.update(ID.findall(h.read()))
        except OSError:
            pass

def size(p):
    t = 0
    for r, _, fs in os.walk(p):
        for f in fs:
            try:
                t += os.lstat(os.path.join(r, f)).st_size
            except OSError:
                pass
    return t

now, freed, removed, kept = time.time(), 0, 0, 0
for name in sorted(os.listdir(BASE)):
    path = os.path.join(BASE, name)
    run = ID.search(name)
    if not run or not os.path.isdir(path) or os.path.islink(path):
        continue
    if run.group(0) in cited or now - os.path.getmtime(path) < days * 86400:
        kept += 1
        continue
    s = size(path)
    if not dry:
        shutil.rmtree(path, ignore_errors=True)
    freed += s
    removed += 1
print(f"prune: {'would remove' if dry else 'removed'} {removed} runs, "
      f"{freed / 1e9:.1f} GB; kept {kept} (cited or < {days:g} days)")
