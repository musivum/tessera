"""The sides of each process of a step of `cargo clickbench readers`, by the
median of their cycles: sides.py <readers.json>"""
import json
import statistics
import sys


def name(side):
    if "Ours" in side:
        ours = side["Ours"]
        return f"ours {'snap' if ours['snap'] else 'own'} {','.join(ours['order'])}"
    # "Mixed" is the recipe over Tessera's pages.
    mixed = "Mixed" in side
    way = side["Mixed" if mixed else "Apache"]
    strings = "dictionary" if way["dictionary"] else "views"
    return (
        f"{'over our pages, ' if mixed else ''}{way['kind']} {','.join(way['order'])} before {way['before']}"
        f" rows {way['rows']} {strings} {way['policy']}"
    )


def median(readings, count):
    return statistics.median(reading[count] for reading in readings)


for process in json.load(open(sys.argv[1]))["processes"]:
    sides = sorted(
        (median(readings, "cycles"), median(readings, "instructions"), name(side))
        for side, readings in zip(process["sides"], process["readings"])
    )
    print(f"Q{process['query']}, {len(sides)} sides, {len(process['readings'][0])} readings")
    for cycles, instructions, side in sides:
        print(f"{cycles / 1e6:10.1f} {instructions / 1e6:10.1f} {cycles / sides[0][0]:6.3f} {side}")
