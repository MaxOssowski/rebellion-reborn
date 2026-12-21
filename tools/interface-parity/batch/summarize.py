#!/usr/bin/env python3
"""Reads a batch.sh output and says whether the batch is green.

Usage: summarize.py <batch-all.out> [summary.md]
Writes a Markdown table of the results (text only: the gates' screenshots
show the original game's art and stay on the owner's machine) and exits 1
when a part failed, a gate failed or the batch did not finish.
"""
import re, sys

lines = open(sys.argv[1], errors="replace").read().splitlines()
problems, gates, rows = [], [], []

def find(pattern):
    for line in lines:
        m = re.match(pattern, line)
        if m:
            return m
    return None

m = find(r"check (\d+)$")
# The check line is grep's exit code: 1 means no compiler error was printed.
if not m or m.group(1) != "1":
    problems.append("cargo check printed errors")
for part in ("workspace", "fixture"):
    m = find(rf"{part} passed (\d+) failed (\d+)$")
    if not m:
        problems.append(f"no {part} test result")
    else:
        rows.append((f"{part} tests", f"{m.group(1)} passed, {m.group(2)} failed"))
        if m.group(2) != "0":
            problems.append(f"{part} tests failed: {m.group(2)}")
m = find(r"(ok|error|FAIL).*(uncited|baseline).*")
if not m or not m.group(0).startswith("ok:"):
    problems.append("provenance scan did not pass")
m = find(r"itw (\d+)$")
if not m or m.group(1) != "0":
    problems.append("the interface-test WASM did not build")
for line in lines:
    m = re.match(r"gate (\S+) (\d+)$", line)
    if m:
        gates.append((m.group(1), int(m.group(2))))
failed = [name for name, code in gates if code != 0]
if failed:
    problems.append("gates failed: " + ", ".join(failed))
for marker in ("ALLDONE", "BATTLEDONE"):
    if marker not in lines:
        problems.append(f"the batch stopped before {marker}")

out = ["## Gate batch", ""]
out.append("**Green**" if not problems else "**Not green**: " + "; ".join(problems))
out += ["", "| part | result |", "|---|---|"]
out += [f"| {a} | {b} |" for a, b in rows]
out.append(f"| gates | {len(gates) - len(failed)} of {len(gates)} passed |")
out += [f"| gate {name} | exit {code} |" for name, code in gates if code != 0]
text = "\n".join(out) + "\n"
print(text)
if len(sys.argv) > 2:
    with open(sys.argv[2], "a") as h:
        h.write(text)
sys.exit(1 if problems else 0)
