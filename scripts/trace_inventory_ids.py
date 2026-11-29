#!/usr/bin/env python3
"""Assign persistent opaque IDs and migrate the former trace inventory."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = ROOT / "docs/process/log-inventory-ids.json"
MANIFEST = ROOT / "docs/process/log-inventory-review.json"
HISTORY = ROOT / "docs/process/log-inventory-review-history-2026-11-29.json"
FIELDS = ("file", "scope", "kind", "name", "conditions", "occurrence")
OLD_ID = re.compile(r"[\w./-]+\.rs#[0-9a-f]{64}:\d+")
FILE_HASH = re.compile(r"[0-9a-f]{64}")


def write_json(path: Path, value: object) -> None:
    """Write formatted deterministic JSON.

    Parameters
    ----------
    path : Path
        Destination.
    value : object
        Serializable value.
    """
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def write_registry(registry: dict) -> None:
    """Write one compact, readable registry entry per line.

    Parameters
    ----------
    registry : dict
        Persistent IDs and the next available number.
    """
    rows = ",\n".join("    " + json.dumps(row, ensure_ascii=False)
                       for row in registry["entries"])
    REGISTRY.write_text(
        f'{{\n  "schema": 1,\n  "next_id": {registry["next_id"]},\n'
        f'  "entries": [\n{rows}\n  ]\n}}\n'
    )


def raw_entries() -> list[dict]:
    """Obtain unregistered syntax entries from the Rust inventory.

    Returns
    -------
    list[dict]
        Unregistered entries in source traversal order.
    """
    result = subprocess.run(["cargo", "xtask", "log-inventory-raw"], cwd=ROOT,
                            check=True, capture_output=True, text=True)
    return [row for row in json.loads(result.stdout)["entries"] if row["id"] is None]


def update_registry() -> tuple[dict, list[dict]]:
    """Assign IDs without changing or reusing previously assigned IDs.

    Returns
    -------
    tuple[dict, list[dict]]
        Updated registry and the newly registered raw entries.
    """
    registry = json.loads(REGISTRY.read_text()) if REGISTRY.exists() else {
        "schema": 1, "next_id": 1, "entries": []}
    raw = raw_entries()
    for row in raw:
        row["id"] = f'T{registry["next_id"]:06d}'
        registry["next_id"] += 1
        registry["entries"].append({key: row[key] for key in (*FIELDS, "id")})
    return registry, raw


def replace_tree(value: object, ids: dict[str, str]) -> object:
    """Replace legacy IDs and remove file fingerprints recursively.

    Parameters
    ----------
    value : object
        JSON value.
    ids : dict[str, str]
        Temporary mapping of old to opaque IDs.

    Returns
    -------
    object
        Migrated JSON value.
    """
    if isinstance(value, dict):
        return {k: replace_tree(v, ids) for k, v in value.items()
                if k not in {"source_sha256", "evidence_sha256", "archived_manifest_sha256"}}
    if isinstance(value, list):
        return [replace_tree(v, ids) for v in value]
    if isinstance(value, str):
        value = OLD_ID.sub(lambda m: ids[m.group()], value)
        value = re.sub(r"\s*sha256=[0-9a-f]{64};?", "", value)
        return FILE_HASH.sub("[impronta rimossa]", value)
    return value


def migrate(old_path: Path, raw: list[dict]) -> None:
    """Convert the old snapshot and historical references once.

    Parameters
    ----------
    old_path : Path
        Inventory generated immediately before the migration.
    raw : list[dict]
        New structural entries in the same source traversal order.
    """
    old = json.loads(old_path.read_text())["entries"]
    if len(old) != len(raw):
        raise ValueError("Il numero di voci è cambiato: migrazione interrotta")
    ids = {}
    by_location = {}
    for before, after in zip(old, raw, strict=True):
        if any(before[k] != after[k] for k in ("file", "kind", "name", "ordinal")):
            raise ValueError(f"Ordine sorgente cambiato: {before['id']}")
        ids[before["id"]] = after["id"]
        by_location[(before["file"], before["ordinal"])] = after["id"]
    paths = [MANIFEST, HISTORY, *sorted((ROOT / "docs/process/verification").glob("2026-11-29-*.md"))]
    contents = {path: path.read_text() for path in paths}
    historical = sorted({match.group() for content in contents.values()
                         for match in OLD_ID.finditer(content)} - ids.keys())
    ids.update({old_id: f"H{index:06d}" for index, old_id in enumerate(historical, 1)})
    for path in (MANIFEST, HISTORY):
        data = replace_tree(json.loads(contents[path]), ids)
        if path == MANIFEST:
            data["schema"] = 3
        write_json(path, data)
    names = {"aifa": "aifa.rs", "frontend": "frontend.rs", "dicom": "dicom.rs",
             "build": "build.rs", "linux-volume": "linux_volume.rs"}
    for path in paths[2:]:
        content = contents[path]
        name = next((name for name in names if f"-{name}-individual-review" in path.name), None)
        if name:
            current = names[name]
            lines = []
            for line in content.splitlines(keepends=True):
                if name == "build" and "ID inventory (`database.rs`)" in line:
                    current = "database.rs"
                def replace_short(match: re.Match[str]) -> str:
                    location = (f"crates/sanikey-core/src/{current}", int(match.group(1)))
                    return f'`{by_location[location]}`' if location in by_location else match.group()
                lines.append(re.sub(r"`(?:\.\.\.)?:(\d+)`", replace_short, line))
            content = "".join(lines)
        content = OLD_ID.sub(lambda m: ids[m.group()], content)
        content = FILE_HASH.sub("[impronta rimossa]", content)
        if content != contents[path]:
            title, separator, rest = content.partition("\n")
            content = (title + separator + "\n> Nota: ricevuta storica convertita a ID opachi; "
                       "i vecchi controlli sulle impronte non sono più applicati.\n" + rest)
            path.write_text(content)


def main() -> None:
    """Update the registry or migrate an inventory snapshot once."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--migrate", type=Path, metavar="INVENTORY_JSON")
    args = parser.parse_args()
    if args.migrate and REGISTRY.exists():
        parser.error("La migrazione richiede un registro non ancora esistente")
    registry, raw = update_registry()
    if args.migrate:
        migrate(args.migrate, raw)
    write_registry(registry)
    print(f"Registrate {len(raw)} nuove voci")


if __name__ == "__main__":
    main()
