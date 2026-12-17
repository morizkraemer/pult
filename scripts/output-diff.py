#!/usr/bin/env python3
"""Compare two recordings of crates/pult-core/examples/output_diff.rs.

Usage: scripts/output-diff.py old.jsonl new.jsonl [--max N]
Prints every scenario/frame/universe whose DMX differs (channel, old, new)
and exits 1 when anything differs, 0 when the output is identical.
"""
import json
import sys


def load(path):
    out = {}
    with open(path) as f:
        for line in f:
            r = json.loads(line)
            out[(r["s"], r["t"])] = r["u"]
    return out


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    limit = 40
    if "--max" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--max") + 1])
        args = [a for a in args if a != str(limit)]
    old, new = load(args[0]), load(args[1])
    diffs = 0
    shown = 0
    for k in sorted(set(old) | set(new)):
        if k not in old or k not in new:
            diffs += 1
            if shown < limit:
                print(f"{k[0]} @{k[1]}: only in {'new' if k in new else 'old'}")
                shown += 1
            continue
        for u in sorted(set(old[k]) | set(new[k])):
            a = bytes.fromhex(old[k].get(u, "00" * 512))
            b = bytes.fromhex(new[k].get(u, "00" * 512))
            if a == b:
                continue
            diffs += 1
            if shown < limit:
                chans = [(i + 1, a[i], b[i]) for i in range(512) if a[i] != b[i]]
                print(f"{k[0]} @{k[1]} universe {u}: {len(chans)} ch differ, e.g. {chans[:6]}")
                shown += 1
    print(f"{len(old)} frames old, {len(new)} new, {diffs} differing frame/universes")
    sys.exit(1 if diffs else 0)


if __name__ == "__main__":
    main()
