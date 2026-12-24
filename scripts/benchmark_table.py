"""Prints the results of benchmark.sh as tables for docs/benchmark/README.md."""
import pathlib
import re
import sys

runs = {p.stem: p.read_text().splitlines() for p in sorted(pathlib.Path(sys.argv[1]).glob("*.txt"))}


def value(lines, key):
    return float(re.search(rf"\b{key}: ([\d.]+)", lines[-1])[1])


print("| Model, time per picture | Found | Exact | On icon | Jumps | Wrong hands | Gestures | False actions |")
print("|---|---|---|---|---|---|---|---|")
for name, lines in runs.items():
    v = {k: value(lines, k) for k in ("found", "exact", "control", "jerk", "wrong", "gestures", "all_gestures", "false_actions")}
    print(f"| {name.replace('-', ', ')} | {v['found']:.1f} % | {v['exact']:.1f} % | {v['control']:.1f} % | {v['jerk']:.0f} px "
          f"| {v['wrong']:.0f} | {v['gestures']:.0f} of {v['all_gestures']:.0f} | {v['false_actions']:.0f} |")

at = [n for n in runs if n.endswith("-25ms")]
print("\n| Scene | " + " | ".join(n[:-5] for n in at) + " |\n|---|" + "---|" * len(at))
for i in range(1, len(runs[at[0]]) - 1):
    cells = []
    for n in at:
        name, seen, tip, cursor, acts = (c.strip() for c in runs[n][i].split(" | "))
        found, exact = seen.split()[:2]
        icon = cursor.split()[-1]
        cells.append(acts if acts.startswith(("yes", "NO")) else f"{found} / {exact} / {icon}")
    print(f"| {name} | " + " | ".join(cells) + " |")
