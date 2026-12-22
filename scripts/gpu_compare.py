#!/usr/bin/env python3
"""Compares the frame times scripts/gpu_profile.sh took of two builds, as a Markdown table.

    python3 scripts/gpu_compare.py <dir with main-1.txt, main-2.txt, branch-1.txt, branch-2.txt>
"""

import pathlib
import sys

# A 60th of a second, the whole frame's budget (docs/frame-budget.md).
BUDGET_MS = 16.7


def tables(path):
    """What each view's row says, by view and column, from a run's `--profile` table."""
    rows, columns = {}, None
    for line in path.read_text(errors="replace").splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if line.startswith("| view |"):
            columns = cells
        elif columns and line.startswith("| ") and len(cells) == len(columns):
            rows[cells[0]] = {name: float(cell) for name, cell in zip(columns[1:], cells[1:]) if cell != "-"}
    return rows


def rounds(folder, build):
    return [table for path in sorted(folder.glob(f"{build}-*.txt")) if (table := tables(path))]


def average(runs, view, column):
    values = [run[view][column] for run in runs if column in run.get(view, {})]
    return sum(values) / len(values) if values else None


def show(value):
    return "-" if value is None else f"{value:.2f}"


def report(folder):
    main, branch = rounds(folder, "main"), rounds(folder, "branch")
    if not branch:
        raise SystemExit(f"no --profile table in {folder}/branch-*.txt")
    lines = ["## GPU profile (NVIDIA T4)", ""]
    lines.append(f"Milliseconds a frame, the average of {len(branch)} runs. The budget is {BUDGET_MS} ms on a laptop's own graphics, which are slower than a T4, so read the change, not the total. A Mac's `--profile` has the last word (docs/frame-budget.md).")
    lines += ["", "| view | main | branch | change | terrain | near | water | smoke |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    apart = []
    for view in branch[0]:
        before, after = average(main, view, "frame"), average(branch, view, "frame")
        change = f"{after - before:+.2f} ({(after / before - 1) * 100:+.0f}%)" if before else "-"
        parts = []
        for part in ("terrain", "near", "water", "smoke"):
            was, now = average(main, view, part), average(branch, view, part)
            parts.append(show(now) if was is None or now is None else f"{now - was:+.2f}")
        lines.append(f"| {view} | {show(before)} | {show(after)} | {change} | {' | '.join(parts)} |")
        for runs in (main, branch):
            frames = [run[view]["frame"] for run in runs if view in run]
            if len(frames) > 1:
                apart.append(max(frames) - min(frames))
    lines += ["", "The last four columns are how much that part changed." if main else "Main was not timed, so the last four columns are what each part takes."]
    if apart:
        lines.append(f"Two runs of the same build differed by {sum(apart) / len(apart):.2f} ms on average and {max(apart):.2f} ms at most: a change smaller than that says nothing.")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    print(report(pathlib.Path(sys.argv[1])), end="")
