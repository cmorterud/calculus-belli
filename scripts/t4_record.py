#!/usr/bin/env python3
"""Adds up what each T4 land unit did in the matches of `roster_trial --t4`.

    python3 scripts/t4_record.py trial.tsv [more.tsv ...] [--by foe] [--killers] [--units]

For each T4 land unit: how many were built and lost, the mass it destroyed for each mass spent on
it, by its veterancy (as scripts/roster_trial.py gives it) and by what its hits really took, what
those struck, the share of its life it stood idle and the time it fought, and the army round it.
`--by` splits the units by another field (foe, map); `--killers` adds what took their health;
`--units` what every other unit's hits took for its mass. The files may be logs from GitHub.
"""
import collections
import pathlib
import random
import re
import sys
import tomllib

KINDS = ["army", "t4", "defense", "structure", "commander", "navy", "air"]


def read(files):
    """Each T4 unit as a dictionary, and what each faction's units cost and took."""
    giants, units, names = [], collections.defaultdict(lambda: [0, 0, 0.0]), None
    for name in files:
        for line in pathlib.Path(name).read_text().splitlines():
            parts = re.sub(r"^\S+Z ", "", line).split("\t")
            if parts[0] == "t4_fields":
                names = parts[1:]
            elif parts[0] == "t4":
                row = dict(zip(names, parts[1:]))
                for key, value in row.items():
                    if key not in ("map", "faction", "foe", "unit", "taken"):
                        row[key] = float(value)
                giants.append(row)
            elif parts[0] == "unit":
                record = units[parts[4], parts[5]]
                record[0] += int(parts[6])
                record[1] += int(parts[8])
                record[2] += float(parts[9]) if len(parts) > 9 else 0.0
    return giants, units


def masses():
    data = tomllib.loads((pathlib.Path(__file__).parent.parent / "data/units.toml").read_text())
    return {unit["id"]: unit["mass"] for unit in data["unit"]}


def took(row):
    return sum(row[f"dealt_{kind}"] for kind in KINDS)


def main():
    arguments, files, by = iter(sys.argv[1:]), [], None
    flags = set()
    for argument in arguments:
        if argument == "--by":
            by = next(arguments)
        elif argument.startswith("--"):
            flags.add(argument)
        else:
            files.append(argument)
    giants, units = read(files)
    mass = masses()
    groups = collections.defaultdict(list)
    for row in giants:
        groups[(row["faction"], row["unit"]) + ((row[by],) if by else ())].append(row)
    print(f"{'':34} built lost  vet  took (95%)        army   t4 def struct com navy air | life idle fight s shots | health gone | first with/against  mean with/against")
    for key, rows in sorted(groups.items()):
        cost = mass[key[1]]
        count = len(rows)
        mean = lambda field: sum(row[field] for row in rows) / count
        each = [took(row) / cost for row in rows]
        dice = random.Random(1)
        drawn = sorted(sum(dice.choices(each, k=count)) / count for _ in range(1000))
        fought = [row for row in rows if row["fighting"] > 0]
        of_fought = lambda field: sum(row[field] for row in fought) / max(len(fought), 1)
        life = sum(row["last"] - row["born"] for row in rows) / count
        print(
            f"{' '.join(key):34} {count:5} {mean('died'):4.0%} {mean('credited') / cost:5.2f} {sum(each) / count:5.2f} ({drawn[25]:.2f}-{drawn[974]:.2f}) "
            + " ".join(f"{mean('dealt_' + kind) / cost:5.2f}" for kind in KINDS)
            + f" | {life / 600:4.1f} {mean('idle') / max(life, 1):4.0%} {mean('fighting') / 10:6.0f} {mean('shots'):5.0f} | {1 - mean('health'):4.0%} | fought {len(fought) / count:4.0%} {of_fought('first_with'):6.0f} {of_fought('first_against'):6.0f} {of_fought('with'):6.0f} {of_fought('against'):6.0f}"
        )
        if "--killers" in flags:
            killers = collections.Counter()
            for row in rows:
                for item in filter(None, row["taken"].split(",")):
                    killer, share = item.split("=")
                    killers[killer] += float(share)
            total = sum(killers.values()) or 1
            print("    " + ", ".join(f"{killer} {share / total:.0%}" for killer, share in killers.most_common(10)))
    if "--units" in flags:
        for (faction, unit), (built, credited, dealt) in sorted(units.items(), key=lambda item: -item[1][0] * mass.get(item[0][1], 0)):
            spent = built * mass.get(unit, 0)
            if dealt > 0 and spent > 100_000:
                print(f"{faction:12} {unit:30} {built:6} built, {spent:9} mass, {credited / spent:5.2f} by veterancy, {dealt / spent:5.2f} took")


if __name__ == "__main__":
    main()
