#!/usr/bin/env python3
"""Writes the tables in docs/design-document.md: the units (Appendix A) from data/units.toml, and the
constants (Appendix B) from the simulation's source.

    python3 scripts/design_tables.py            # rewrite the tables in place
    python3 scripts/design_tables.py --check    # say whether they are up to date, and change nothing

Everything between each pair of `design tables` markers is replaced. A unit, weapon or enhancement
with a key this script does not know stops it, and so does a constant that is gone, so that no number
is ever left out of the tables, or kept in them, unsaid.
"""
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOCUMENT = ROOT / "docs/design-document.md"
BEGIN = "<!-- design tables: {} (scripts/design_tables.py writes what follows) -->"
END = "<!-- design tables: end -->"
TICKS = 10

UNIT_KEYS = set(
    "id name class tier mass energy build_time health speed turn_rate turn_radius radius room footprint vision movement "
    "build_power build_range builds weapon extra_weapons own factions radar sonar deep_scan upkeep flight upgrades_to "
    "factory_kind support adjacency adjacency_size on_water field_built mass_income energy_income mass_storage "
    "energy_storage death_explosion shield missile_defense torpedo_defense transport max_stock requires_deposit "
    "requires_vent discharge stealth_field jammer airfield".split()
)
WEAPON_KEYS = set(
    "range min_range reload_ticks projectile_speed damage splash_radius inner_damage inner_radius spread turn_rate kind "
    "targets artillery energy_per_shot automatic homing mount aft setup_ticks arc salvo broadside lobbed arc_permille "
    "pierces_shields rings cruise_height".split()
)
ENHANCEMENT_KEYS = set(
    "id name units slot requires mass energy build_time weapon_range weapon_damage weapon_splash weapon_reload_ticks "
    "build_power build_tier health regen shield mass_income energy_income stealth_upkeep vision deep_scan".split()
)
FACTIONS = {"garrison": "Garrison", "breakers": "Breakers", "directorate": "Directorate"}
MOVEMENT = {"land": "land", "naval": "ship", "submarine": "submarine", "hover": "hover", "seabed": "land and seabed"}
KINDS = {None: "gun", "laser": "laser", "flak": "flak", "bomb": "bomb", "tactical_missile": "tactical missile", "strategic_missile": "strategic missile"}
TARGETS = {None: "surface", "air": "aircraft", "naval": "ships and submarines", "submarines": "submarines"}


def number(value):
    """A stat as people write it: 12,500, and no more decimals than it needs."""
    if value is None:
        return ""
    value = float(value)
    return f"{value:,.0f}" if value == int(value) else f"{value:,.2f}".rstrip("0").rstrip(".")


def table(head, rows):
    return "\n".join(["| " + " | ".join(head) + " |", "|" + " --- |" * len(head)] + ["| " + " | ".join(row) + " |" for row in rows])


def known(thing, keys, what):
    strange = set(thing) - keys
    if strange:
        sys.exit(f"scripts/design_tables.py does not know {what}'s {', '.join(sorted(strange))}: add it to a table")


def whose(unit):
    return ", ".join(FACTIONS[name] for name in unit["factions"]) if "factions" in unit else "all"


def cost(thing):
    return [number(thing["mass"]), number(thing["energy"]), number(thing["build_time"])]


def senses(unit):
    words = {"radar": "radar", "sonar": "sonar", "deep_scan": "deep scan"}
    return ", ".join(f"{word} {number(unit[key])}" for key, word in words.items() if key in unit)


def mobile(units):
    rows = []
    for unit in units:
        flight = unit.get("flight", {})
        turn = number(flight.get("turn_rate", unit.get("turn_rate")))
        if "turn_radius" in unit:
            turn += f" / {number(unit['turn_radius'])}"
        moves = "air" if flight else MOVEMENT[unit.get("movement", "land")]
        rows.append([unit["name"], str(unit["tier"]), whose(unit), *cost(unit), number(unit["health"]), number(float(unit["speed"]) * TICKS), turn, number(unit["radius"]), number(unit.get("room", unit["radius"])), moves, number(unit["vision"]), senses(unit)])
    return table(["Unit", "Tier", "Factions", "Materiel", "Energy", "Work", "Health", "Speed", "Turning", "Radius", "Room", "Moves", "Sight", "Other sensors"], rows)


def structures(units, names):
    rows = []
    for unit in units:
        notes = [senses(unit)] if senses(unit) else []
        for key, words in [("mass_income", "+{} materiel a second"), ("energy_income", "+{} energy a second"), ("upkeep", "uses {} energy a second"), ("mass_storage", "stores {} materiel"), ("energy_storage", "stores {} energy")]:
            if key in unit:
                notes.append(words.format(number(unit[key])))
        for key, words in [("requires_deposit", "on a deposit"), ("requires_vent", "on a vent"), ("on_water", "on water"), ("support", "needs its headquarters")]:
            if unit.get(key):
                notes.append(words)
        if "upgrades_to" in unit:
            notes.append(f"becomes {names[unit['upgrades_to']]}")
        rows.append([unit["name"], str(unit["tier"]), whose(unit), *cost(unit), number(unit["health"]), number(unit["footprint"]), number(unit["vision"]), ", ".join(notes)])
    return table(["Structure", "Tier", "Factions", "Materiel", "Energy", "Work", "Health", "Cells a side", "Sight", "Notes"], rows)


def weapon_row(name, weapon):
    known(weapon, WEAPON_KEYS, f"a weapon of {name}")
    reach = number(weapon["range"])
    if "min_range" in weapon:
        reach = f"{number(weapon['min_range'])} to {reach}"
    notes = []
    if "salvo" in weapon:
        notes.append(f"{weapon['salvo']['shots']} shots over {number(weapon['salvo']['ticks'] / TICKS)} s")
    if "inner_damage" in weapon:
        notes.append(f"{number(weapon['inner_damage'])} more within {number(weapon['inner_radius'])}")
    if "energy_per_shot" in weapon:
        notes.append(f"{number(weapon['energy_per_shot'])} energy a shot")
    if "setup_ticks" in weapon:
        notes.append(f"stands still {number(weapon['setup_ticks'] / TICKS)} s first")
    if "arc" in weapon:
        notes.append(f"fixed to the nose, within {number(weapon['arc'])} degrees")
    for ring in weapon.get("rings", []):
        notes.append(f"{ring['shells']} shells at {number(ring['radius'])}")
    if "cruise_height" in weapon:
        notes.append(f"flies {number(weapon['cruise_height'])} high")
    for key, words in [("artillery", "artillery"), ("lobbed", "lobbed"), ("homing", "homes in"), ("automatic", "fires by itself"), ("broadside", "fires with the main weapon"), ("aft", "faces astern"), ("pierces_shields", "passes through shields")]:
        if weapon.get(key):
            notes.append(words)
    if "arc_permille" in weapon:
        notes.append(f"arc as high as {number(weapon['arc_permille'] / 1000)} of the distance")
    if "mount" in weapon:
        across, along = weapon["mount"]
        if across:
            sys.exit(f"scripts/design_tables.py: a weapon of {name} sits off the middle line, which the tables do not say")
        notes.append(f"sits {number(abs(along))} {'behind' if along < 0 else 'ahead of'} the middle")
    kind = KINDS[weapon.get("kind")]
    if weapon.get("targets") in ("naval", "submarines"):
        kind = "torpedo"
    elif kind == "gun" and weapon.get("homing"):
        kind = "missile"
    # A bomb falls and a laser arrives at once: what is written as a bomb's speed is its fall's.
    speed = number(float(weapon["projectile_speed"]) * TICKS) if "projectile_speed" in weapon else "at once"
    return [name, kind, TARGETS[weapon.get("targets")], reach, number(weapon["reload_ticks"] / TICKS), number(weapon["damage"]), number(weapon.get("splash_radius")), speed, number(weapon.get("spread")), number(weapon.get("turn_rate")), ", ".join(notes)]


def weapons(units):
    rows = []

    def add(name, holder):
        found = ([holder["weapon"]] if "weapon" in holder else []) + holder.get("extra_weapons", [])
        made = [weapon_row(name, weapon) for weapon in found]
        for row in {tuple(row): row for row in made}.values():
            alike = made.count(row)
            rows.append([row[0], f"{alike} × {row[1]}" if alike > 1 else row[1], *row[2:]])

    for unit in units:
        add(unit["name"], unit)
        for faction, own in unit.get("own", {}).items():
            add(f"{unit['name']} ({FACTIONS[faction]})", own)
    return table(["Unit", "Weapon", "Hits", "Reach", "Reload, s", "Damage", "Blast", "Shot speed", "Scatter", "Turret", "Notes"], rows)


def shield_row(name, shield):
    known(shield, set("radius height health regen recharge_seconds upkeep".split()), f"the shield of {name}")
    return [name, number(shield["radius"]), number(shield.get("height", shield["radius"])), number(shield["health"]), number(shield["regen"]), number(shield["recharge_seconds"]), number(shield["upkeep"])]


def special(units):
    """The tables of what only some units have."""
    flying = [unit for unit in units if "flight" in unit]
    for unit in flying:
        known(unit["flight"], set("elevation turn_rate min_speed break_off fuel hovers dive".split()), f"the flight of {unit['name']}")
    parts = ["**Flight.** Fuel is in seconds of flight, and the slowest speed is what it turns at.\n"]
    parts.append(table(["Aircraft", "Height", "Fuel", "Flies on past its target", "Slowest", "Notes"], [[unit["name"], number(unit["flight"]["elevation"]), number(unit["flight"]["fuel"]), number(unit["flight"].get("break_off")), number(float(unit["flight"]["min_speed"]) * TICKS) if "min_speed" in unit["flight"] else "", "hovers" if unit["flight"].get("hovers") else f"dives to {number(unit['flight']['dive'])} to let go" if "dive" in unit["flight"] else ""] for unit in flying]))
    parts.append("\n**Shields.** Regeneration and upkeep are a second, and a fallen dome is back after its recharge.\n")
    parts.append(table(["Unit", "Radius", "Height", "Health", "Regeneration", "Recharge, s", "Energy"], [shield_row(unit["name"], unit["shield"]) for unit in units if "shield" in unit]))
    parts.append("\n**Missile and torpedo defenses.**\n")
    rows = []
    for unit in units:
        for key, stops in [("missile_defense", None), ("torpedo_defense", "torpedoes")]:
            if key in unit:
                defense = unit[key]
                rows.append([unit["name"], stops or f"{defense['kind']} missiles", number(defense["range"]), number(defense["reload_ticks"] / TICKS) if "reload_ticks" in defense else "from its stock", str(defense.get("mounts", 1))])
    parts.append(table(["Unit", "Stops", "Reach", "Reload, s", "Launchers"], rows))
    parts.append("\n**Missile stocks.**\n")
    parts.append(table(["Unit", "Holds at most"], [[unit["name"], number(unit["max_stock"])] for unit in units if "max_stock" in unit]))
    parts.append("\n**Transports.** How many of one size fit alone.\n")
    parts.append(table(["Transport", "Small", "Medium", "Large"], [[unit["name"], *(str(unit["transport"][size]) for size in ("small", "medium", "large"))] for unit in units if "transport" in unit]))
    parts.append("\n**Explosions on death.**\n")
    parts.append(table(["Unit", "Damage", "Radius", "When"], [[unit["name"], number(unit["death_explosion"]["damage"]), number(unit["death_explosion"]["radius"]), "only while running" if unit["death_explosion"].get("only_while_running") else "always"] for unit in units if "death_explosion" in unit]))
    for unit in units:
        if "airfield" in unit:
            field = unit["airfield"]
            parts.append(f"\n**{unit['name']}**: room for {field['slots']} T1 aircraft (a T2 one takes two places, and a T3 one four). Each mends {number(field['repair'])} health a second for {number(field['repair_energy'])} energy a second.")
        if "stealth_field" in unit:
            parts.append(f"\n**{unit['name']}**: hides what is within {number(unit['stealth_field'])} from radar and sonar, and shows {unit['jammer']['decoys']} false contacts within {number(unit['jammer']['radius'])}.")
    return "\n".join(parts)


def enhancements(found, names):
    titles = {one["id"]: one["name"] for one in found}
    rows = []
    for one in found:
        known(one, ENHANCEMENT_KEYS, one["name"])
        gives = []
        for key, words in [("weapon_range", "reach {}"), ("weapon_damage", "damage {}"), ("weapon_splash", "blast {}"), ("build_power", "build power {}"), ("build_tier", "builds tier {}"), ("health", "+{} health"), ("regen", "+{} health a second"), ("mass_income", "+{} materiel a second"), ("energy_income", "+{} energy a second"), ("stealth_upkeep", "hidden from radar for {} energy a second"), ("vision", "sight {}"), ("deep_scan", "deep scan {}")]:
            if key in one:
                gives.append(words.format(number(one[key])))
        if "weapon_reload_ticks" in one:
            gives.append(f"reload {number(one['weapon_reload_ticks'] / TICKS)} s")
        if "shield" in one:
            shield = one["shield"]
            gives.append(f"shield of {number(shield['health'])}, radius {number(shield['radius'])}, +{number(shield['regen'])} a second, back in {number(shield['recharge_seconds'])} s, {number(shield['upkeep'])} energy a second")
        rows.append([", ".join(names[unit] for unit in one["units"]), one["slot"], one["name"], titles.get(one.get("requires"), ""), *cost(one), ", ".join(gives)])
    return table(["Rig", "Slot", "Enhancement", "Needs", "Materiel", "Energy", "Work", "Gives"], rows)


def builders(units, names):
    rows = [[unit["name"], number(unit.get("build_power")), ", ".join(names[built] for built in unit["builds"])] for unit in units if "builds" in unit]
    return table(["Builder", "Build power", "Builds"], rows)


def tables():
    data = tomllib.loads((ROOT / "data/units.toml").read_text())
    units = data["unit"]
    names = {unit["id"]: unit["name"] for unit in units}
    for unit in units:
        known(unit, UNIT_KEYS, unit["name"])
    order = {unit["id"]: place for place, unit in enumerate(units)}
    units = sorted(units, key=lambda unit: (unit["tier"], order[unit["id"]]))
    moving = [unit for unit in units if "speed" in unit]
    builds = ("commander", "engineer", "field_rig")
    groups = [
        ("Builders", lambda unit: unit["class"] in builds),
        ("Land units", lambda unit: unit["class"] not in builds and "flight" not in unit and unit.get("movement") not in ("naval", "submarine")),
        ("Ships and submarines", lambda unit: unit.get("movement") in ("naval", "submarine")),
        ("Aircraft", lambda unit: "flight" in unit),
    ]
    ammunition = [unit for unit in units if unit["class"] == "ammo"]
    fixed = [unit for unit in units if "footprint" in unit]
    if len(moving) + len(fixed) + len(ammunition) != len(units):
        sys.exit("scripts/design_tables.py: a unit neither moves, nor stands, nor is ammunition")
    parts = ["### A.1 Mobile units"]
    for title, wanted in groups:
        parts += [f"**{title}**", mobile([unit for unit in moving if wanted(unit)])]
    parts += ["**Ammunition**", table(["Missile", "Materiel", "Energy", "Work"], [[unit["name"], *cost(unit)] for unit in ammunition])]
    parts += ["### A.2 Structures", structures(fixed, names)]
    parts += ["### A.3 Weapons", weapons(units)]
    parts += ["### A.4 Flight, shields, defenses and the rest", special(units)]
    parts += ["### A.5 Enhancements", enhancements(data["enhancement"], names)]
    parts += ["### A.6 Who builds what", builders(units, names)]
    return "\n\n".join(parts)


# What Appendix B lists: what it is, where it is written (under crates/sim-core/src), and its unit.
# A `{}` in the unit is where the number goes; ticks are also given in seconds.
CONSTANTS = [
    ("The ground and the grids", [
        ("Side of a terrain cell", "sim/config.rs", "TERRAIN_CELL_UNITS", "{} units"),
        ("Cells along a pathfinding sector", "sim/config.rs", "SECTOR_CELLS", "{}"),
        ("Largest map", "sim/config.rs", "MAX_MAP_UNITS", "{} units across"),
        ("Spatial grid's cell", "sim/config.rs", "SPATIAL_CELL_UNITS", "{} units"),
        ("Visibility grid's cell", "sim/config.rs", "VISIBILITY_CELL_UNITS", "{} units"),
        ("Water deep enough for ships", "sim/terrain.rs", "NAVAL_DEPTH_UNITS", "{} units"),
        ("Depth of the open sea", "sim/terrain.rs", "SEA_DEPTH_UNITS", "{} units"),
        ("Gravity", "sim/config.rs", "GRAVITY_RAW", "{}/4096 units a tick, each tick"),
    ]),
    ("Finding a way and moving", [
        ("Flow fields built at most", "sim/config.rs", "MAX_FIELD_BUILDS_PER_TICK", "{} a tick"),
        ("Flow fields kept at most", "sim/config.rs", "MAX_CACHED_FIELDS", "{}"),
        ("A chase looks for a new route every", "sim/config.rs", "REROUTE_INTERVAL_TICKS", "ticks"),
        ("Radius from which a unit needs wide routes", "sim/config.rs", "WIDE_UNIT_RADIUS", "{} units"),
        ("How far ahead a unit looks to steer round friends", "sim/world/movement.rs", "LOOK_AHEAD_TICKS", "ticks"),
        ("Spacing in a land formation", "sim/formation.rs", "FORMATION_SPACING_RADII", "{} halves of its widest unit's room"),
        ("Spacing in an air formation", "sim/formation.rs", "AIR_FORMATION_SPACING_RADII", "{} times its widest unit's room"),
        ("Rally stops a factory holds", "sim/components.rs", "MAX_RALLY_STOPS", "{}"),
    ]),
    ("Fighting", [
        ("Weapons look for a target every", "sim/config.rs", "TARGET_SEARCH_INTERVAL", "ticks"),
        ("A target whose shot is blocked is passed over for", "sim/world.rs", "BLOCKED_TARGET_TICKS", "ticks"),
        ("Height of a lobbed shell's arc", "sim/combat.rs", "ARC_PERMILLE", "{} thousandths of the distance"),
        ("Highest arc", "sim/combat.rs", "ARC_HEIGHT_MAX_UNITS", "{} units"),
        ("A flak shell bursts by itself after", "sim/combat.rs", "FLAK_MAX_TICKS", "ticks"),
        ("Highest veteran rank", "sim/world/veterancy.rs", "MAX_RANK", "{}"),
        ("Health a rank adds", "sim/world/veterancy.rs", "RANK_HEALTH_PERMILLE", "{} thousandths"),
        ("Self-destruct counts down", "sim/enhancements.rs", "SELF_DESTRUCT_TICKS", "ticks"),
    ]),
    ("Sight", [
        ("Sight is worked out again every", "sim/visibility.rs", "VISION_REFRESH_TICKS", "ticks"),
        ("A cloaked unit is seen within", "sim/world.rs", "CLOAK_REVEAL_UNITS", "{} units"),
    ]),
    ("Building and reclaiming", [
        ("Health a site starts with", "sim/production/placing.rs", "SITE_STARTING_HEALTH_PERMILLE", "{} thousandths"),
        ("An engineer's arms unfold in", "sim/production.rs", "ENGINEER_ARM_TICKS", "ticks"),
        ("Materiel reclaimed by a point of build power", "sim/config.rs", "RECLAIM_MASS_PER_POWER", "{} a second"),
        ("Energy reclaimed by a point of build power", "sim/config.rs", "RECLAIM_ENERGY_PER_POWER", "{} a second"),
        ("Materiel in a wreck, of what the unit cost", "sim/config.rs", "WRECK_MASS_PERMILLE", "{} thousandths, before the next row"),
        ("And of that, by the unit's tier, T1 to T4", "sim/config.rs", "WRECK_TECH_PERMILLE", "{} thousandths"),
        ("What is left of that in a wreck that sank", "sim/config.rs", "WRECK_SUNK_PERMILLE", "{} thousandths"),
        ("A tree", "sim/config.rs", "TREE_MASS", "{} materiel"),
        ("and", "sim/config.rs", "TREE_ENERGY", "{} energy"),
        ("A rock", "sim/config.rs", "ROCK_MASS_PER_RADIUS", "{} materiel a unit of its radius"),
        ("A patrolling builder looks for work within", "sim/config.rs", "PATROL_SEARCH_RADIUS_UNITS", "{} units"),
    ]),
    ("Aircraft and transports", [
        ("An aircraft goes to refuel with this much left", "sim/air.rs", "REFUEL_SHARE_PERCENT", "{}%"),
        ("Landing takes", "sim/air.rs", "LANDING_TICKS", "ticks"),
        ("A transport picks up from within", "sim/transport.rs", "BOARDING_REACH_UNITS", "{} units"),
    ]),
]


def constant(path, name):
    """A constant's numbers, read from its line of the source: one, or a list for an array."""
    found = re.search(rf"\bconst {name}: [^=]+= ([^;]+);", (ROOT / "crates/sim-core/src" / path).read_text())
    if not found:
        sys.exit(f"scripts/design_tables.py: {path} has no constant {name} any more")
    value = found[1].replace("_", "").replace("TICKSPERSECOND as u32", str(TICKS)).strip("[] ")
    numbers = []
    for part in value.split(","):
        if not re.fullmatch(r"[\d\s*]+", part):
            sys.exit(f"scripts/design_tables.py cannot read {name} in {path}: {found[1]}")
        product = 1
        for factor in part.split("*"):
            product *= int(factor)
        numbers.append(product)
    return numbers


def constants():
    parts = []
    for title, rows in CONSTANTS:
        written = []
        for what, path, name, unit in rows:
            values = constant(path, name)
            if unit == "ticks":
                shown = f"{number(values[0])} tick{'s' if values[0] != 1 else ''}, {number(values[0] / TICKS)} s"
            else:
                shown = unit.format(", ".join(number(value) for value in values))
            written.append([what, shown, f"`{name}`"])
        parts += [f"**{title}**", table(["What", "Value", "In the code"], written)]
    return "\n\n".join(parts)


def main():
    text = DOCUMENT.read_text()
    written = text
    for name, made in [("units", tables), ("constants", constants)]:
        begin = BEGIN.format(name)
        before, rest = written.split(begin)
        written = f"{before}{begin}\n\n{made()}\n\n{END}{rest.split(END, 1)[1]}"
    if "--check" in sys.argv[1:]:
        if written != text:
            sys.exit("The tables in docs/design-document.md are out of date: run scripts/design_tables.py")
        print("The tables are up to date.")
        return
    DOCUMENT.write_text(written)
    print(f"Wrote the tables in {DOCUMENT.relative_to(ROOT)}.")


if __name__ == "__main__":
    main()
