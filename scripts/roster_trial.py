#!/usr/bin/env python3
"""Adds up what crates/sim-balance/examples/roster_trial.rs printed, or the logs of CI's Roster trial jobs.

    python3 scripts/roster_trial.py trial.tsv [more.tsv ...] [--units]

Wins for each pair of factions, by map, with the 95% range of the true share. `--units` adds, for
each faction, what each kind of unit cost, how much was lost, and the mass destroyed for each mass
spent on it.
"""
import collections
import math
import pathlib
import re
import sys
import tomllib


def wilson(wins, played):
    """The 95% range a share of `wins` in `played` leaves for the true one (Wilson's)."""
    if not played:
        return 0.0, 1.0
    z, share = 1.96, wins / played
    middle = share + z * z / (2 * played)
    spread = z * math.sqrt(share * (1 - share) / played + z * z / (4 * played * played))
    return tuple((middle + sign * spread) / (1 + z * z / played) for sign in (-1, 1))


def main():
    files = [name for name in sys.argv[1:] if not name.startswith("--")]
    pairs, minutes, broken = collections.defaultdict(lambda: collections.defaultdict(collections.Counter)), [], []
    units = collections.defaultdict(lambda: [0, 0, 0])
    for name in files:
        for line in pathlib.Path(name).read_text().splitlines():
            # A line of a log from GitHub starts with the time.
            line = re.sub(r"^\S+Z ", "", line)
            parts = line.split("\t")
            if parts[0] == "match":
                _, chart, seed, blue, red, winner, ticks, *_, rules = parts
                pairs[blue, red][chart][winner] += 1
                minutes.append(int(ticks) / 600)
                if rules or winner == "none":
                    broken.append(f"{chart} seed {seed} {blue} v {red}: {rules or 'unfinished'}")
            elif parts[0] == "unit":
                record = units[parts[4], parts[5]]
                for index, value in enumerate(parts[6:9]):
                    record[index] += int(value)
    for (blue, red), charts in pairs.items():
        total = sum(charts.values(), collections.Counter())
        decided = total["0"] + total["1"]
        low, high = wilson(total["0"], decided)
        print(f"{blue} v {red}: {total['0']} to {total['1']}, {total['draw']} drawn, {total['none']} unfinished; {blue} {total['0'] / max(decided, 1):.0%} (95% range {low:.0%} to {high:.0%})")
        print("  " + ", ".join(f"{chart} {count['0']}-{count['1']}" for chart, count in charts.items()))
    if minutes:
        minutes.sort()
        print(f"{len(minutes)} matches, median {minutes[len(minutes) // 2]:.0f} minutes, longest {minutes[-1]:.0f}")
    print(f"broke a rule or did not finish: {len(broken)}")
    for line in broken:
        print("  " + line)
    if "--units" in sys.argv:
        data = tomllib.loads((pathlib.Path(__file__).parent.parent / "data/units.toml").read_text())
        mass = {unit["id"]: unit["mass"] for unit in data["unit"]}
        for faction in sorted({key[0] for key in units}):
            print(faction)
            rows = [(count[0] * mass.get(unit, 0), unit, count) for (owner, unit), count in units.items() if owner == faction]
            for spent, unit, (built, lost, destroyed) in sorted(rows, reverse=True):
                print(f"  {unit:32} {built:6} built, {spent:9} mass, {lost / max(built, 1):4.0%} lost, {destroyed / max(spent, 1):5.2f} destroyed a mass")


if __name__ == "__main__":
    main()
