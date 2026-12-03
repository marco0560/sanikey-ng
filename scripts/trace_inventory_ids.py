#!/usr/bin/env python3
"""Merge legacy trace records and update opaque inventory identifiers."""

from __future__ import annotations

import argparse
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = ROOT / "docs/process/log-inventory.json"
LEGACY_IDS = ROOT / "docs/process/log-inventory-ids.json"
LEGACY_REVIEWS = ROOT / "docs/process/log-inventory-review.json"
FIELDS = ("file", "scope", "kind", "name", "conditions", "occurrence")


def merge_inventory(registry: dict, reviews: dict) -> dict:
    """Merge ID entries and reviews without changing their content.

    Parameters
    ----------
    registry : dict
        Legacy ID registry, including retired entries.
    reviews : dict
        Legacy review records keyed by opaque ID.

    Returns
    -------
    dict
        Unified inventory in the original deterministic ID order.

    Raises
    ------
    ValueError
        If a schema, identifier, or review link is invalid.
    """
    if registry.get("schema") != 1 or reviews.get("schema") != 3:
        raise ValueError("unsupported legacy schema")
    entries = registry.get("entries")
    records = reviews.get("reviews")
    if not isinstance(entries, list) or not isinstance(records, list):
        raise ValueError("entries and reviews must be arrays")
    next_id = registry.get("next_id")
    if type(next_id) is not int or next_id < 1:
        raise ValueError("next_id must be a positive integer")
    copied = [entry.copy() for entry in entries]
    by_id = {}
    keys = set()
    for entry in copied:
        entry_id = entry.get("id")
        if (not isinstance(entry_id, str) or not entry_id.startswith("T")
                or not entry_id[1:].isascii() or not entry_id[1:].isdigit()
                or int(entry_id[1:]) >= next_id or entry_id in by_id):
            raise ValueError(f"missing or duplicate ID: {entry_id!r}")
        if not all(field in entry for field in FIELDS):
            raise ValueError(f"incomplete structural key: {entry_id}")
        key = tuple(tuple(entry[field]) if field == "conditions" else entry[field]
                    for field in FIELDS)
        if key in keys:
            raise ValueError(f"duplicate structural key: {entry_id}")
        keys.add(key)
        if "review" in entry:
            raise ValueError(f"unexpected existing review: {entry_id}")
        by_id[entry_id] = entry
    seen = set()
    for review in records:
        entry_id = review.get("id")
        if entry_id not in by_id or entry_id in seen:
            raise ValueError(f"missing or duplicate review ID: {entry_id!r}")
        seen.add(entry_id)
        by_id[entry_id]["review"] = {key: value for key, value in review.items() if key != "id"}
    return {"schema": 1, "next_id": next_id, "entries": copied}


def write_inventory(path: Path, inventory: dict) -> None:
    """Write stable JSON with one inventory entry per line.

    Parameters
    ----------
    path : Path
        Output file.
    inventory : dict
        Unified IDs and optional reviews.

    Returns
    -------
    None
        The output is written to ``path``.
    """
    rows = ",\n".join("    " + json.dumps(row, ensure_ascii=False) for row in inventory["entries"])
    path.write_text(f'{{\n  "schema": 1,\n  "next_id": {inventory["next_id"]},\n'
                    f'  "entries": [\n{rows}\n  ]\n}}\n')


def update_inventory(path: Path) -> int:
    """Assign new IDs while preserving all existing entries and reviews.

    Parameters
    ----------
    path : Path
        Existing unified inventory consumed by the Rust inventory command.

    Returns
    -------
    int
        Number of newly assigned identifiers.
    """
    inventory = json.loads(path.read_text())
    result = subprocess.run(["cargo", "xtask", "log-inventory-raw"], cwd=ROOT,
                            check=True, capture_output=True, text=True)
    raw = [row for row in json.loads(result.stdout)["entries"] if row["id"] is None]
    for row in raw:
        row["id"] = f'T{inventory["next_id"]:06d}'
        inventory["next_id"] += 1
        inventory["entries"].append({key: row[key] for key in (*FIELDS, "id")})
    write_inventory(path, inventory)
    return len(raw)


def main() -> None:
    """Run the deterministic merge or update the unified inventory.

    Parameters
    ----------
    None
        Arguments are read from the command line.

    Returns
    -------
    None
        Writes the requested inventory and prints the outcome.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unify", action="store_true", help="merge the two legacy files")
    parser.add_argument("--ids", type=Path, default=LEGACY_IDS)
    parser.add_argument("--reviews", type=Path, default=LEGACY_REVIEWS)
    parser.add_argument("--output", type=Path, default=INVENTORY)
    args = parser.parse_args()
    if args.unify:
        if args.output.exists():
            parser.error(f"output already exists: {args.output}")
        write_inventory(args.output, merge_inventory(json.loads(args.ids.read_text()),
                                                     json.loads(args.reviews.read_text())))
        print("Unified inventory written")
    else:
        if args.output != INVENTORY:
            parser.error("--output is only valid with --unify")
        print(f"Registered {update_inventory(INVENTORY)} new entries")


if __name__ == "__main__":
    main()
