#!/usr/bin/env python3
"""Infer the class of `this` for functions that no vtable places in a class.

A function's class is known when a vtable introduces or overrides it
(class-slots.tsv, slot 0 excluded), when class-methods.tsv lists it, when
it is `Class_<vtable>_Ctor/Dtor`, or when its name starts with a class name
from classes.tsv (`Fleet_...`, `Class_<vtable>_...`). A function that some
known-class caller enters with the caller's own `this` (DumpThisCalls.java
kinds `entry` and `saved`) is that class, or the lowest common ancestor of
all such callers' classes; the step repeats until nothing changes. Only
callees that Ghidra decompiles as __thiscall/__fastcall (ECX used) count.

Name prefixes agreed with the inference for 171 of 184 named functions;
most of the rest inferred a subclass of the prefix's class.

Output: function<TAB>class for inferred functions whose class has fields in
class-fields.tsv and that are still in the global namespace, the input of
ApplyClassTypes.java.

Usage: infer_this_classes.py GENERATED_DIR FUNCTION_RANGES.tsv CALLS.tsv
       DECOMPILED_DIR OUT.tsv
"""
import collections
import csv
import pathlib
import re
import sys

generated, ranges_path, calls_path, decompiled, out_path = map(pathlib.Path, sys.argv[1:6])


def rows(path):
    return list(csv.DictReader(open(path), delimiter="\t"))


name = {r["function"]: r["name"] for r in rows(ranges_path)}
classes = {r["vtable"]: r for r in rows(generated / "classes.tsv")}
parent = {v: r["parent_vtable"] for v, r in classes.items()}
by_name = {r["class"]: v for v, r in classes.items()}
PLACEHOLDER = re.compile(r"^(FUN_[0-9a-f]+|[A-Za-z0-9]+(_[0-9a-f]{8})?_vt[0-9a-f]+)$")


def ancestors(v):
    out, seen = [], set()
    while v and v not in seen:
        seen.add(v)
        out.append(v)
        v = parent.get(v)
    return out


def common_ancestor(vtables):
    vtables = list(vtables)
    common = ancestors(vtables[0])
    for v in vtables[1:]:
        mine = set(ancestors(v))
        common = [x for x in common if x in mine]
    return common[0] if common else None


known = {}
introduced = collections.defaultdict(set)
for r in rows(generated / "class-slots.tsv"):
    if r["status"] in ("new", "overridden") and int(r["slot"], 16) != 0:
        introduced[r["function"]].add(r["vtable"])
for function, vtables in introduced.items():
    owner = common_ancestor(vtables)
    if owner:
        known[function] = owner
for function, n in name.items():
    m = re.match(r"^Class_([0-9a-f]{8})_(Ctor|Dtor)", n)
    if m and m.group(1) in classes:
        known.setdefault(function, m.group(1))
for r in rows(generated / "class-methods.tsv"):
    if r["class"] in by_name:
        known.setdefault(r["function"], by_name[r["class"]])
for function, n in name.items():
    if PLACEHOLDER.match(n):
        continue
    m = re.match(r"^([A-Za-z0-9]+(?:_[0-9a-f]{8})?)_[A-Z]", n)
    if m and m.group(1) in by_name:
        known.setdefault(function, by_name[m.group(1)])
    m = re.match(r"^Class_([0-9a-f]{8})_[A-Z]", n)
    if m and m.group(1) in classes:
        known.setdefault(function, m.group(1))


def head(function):
    try:
        return (decompiled / f"FUN_{function}.c").read_text()[:400]
    except FileNotFoundError:
        return ""


callers = collections.defaultdict(set)
for line in open(calls_path):
    caller, callee, _, kind = line.rstrip("\n").split("\t")
    if kind in ("entry", "saved"):
        callers[callee].add(caller)

inferred = {}
while True:
    changed = False
    for callee, passing in callers.items():
        if callee in known and callee not in inferred:
            continue
        owners = [known[c] for c in passing if c in known]
        if not owners or not re.search(r"__(thiscall|fastcall)", head(callee)):
            continue
        owner = common_ancestor(owners)
        if owner and inferred.get(callee) != owner:
            inferred[callee] = owner
            known[callee] = owner
            changed = True
    if not changed:
        break

with_fields = {r["class"] for r in rows(generated / "class-fields.tsv")}
with open(out_path, "w") as out:
    out.write("function\tclass\n")
    for function, owner in sorted(inferred.items()):
        cls = classes[owner]["class"]
        if cls in with_fields and "::" not in head(function).split("(")[0]:
            out.write(f"{function}\t{cls}\n")
print(f"inferred {len(inferred)}")
