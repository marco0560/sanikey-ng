#!/usr/bin/env python3
"""Record functions without recognizable trace syntax in the migration ledger."""

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs/migration/ledger.md"
START = "<!-- trace-gap-report:start -->"
END = "<!-- trace-gap-report:end -->"


def main() -> None:
    """Generate a reproducible snapshot using the existing Rust syntax inventory."""
    report = json.loads(subprocess.run(
        ["cargo", "xtask", "log-inventory"], cwd=ROOT, check=True,
        stdout=subprocess.PIPE, text=True,
    ).stdout)
    hints = {(site["file"], site["scope"]) for key in (
        "trace_current_call_sites", "trace_macro_call_sites", "trace_function_call_sites"
    ) for site in report[key]}
    hints.update((site["file"], site["scope"]) for site in report["opaque_macros"]
                 if site["kind"] == "invocation" and site["path"].split("::")[-1].startswith("trace_"))
    gaps = []
    for entry in report["entries"]:
        if entry["kind"] not in ("function", "method"):
            continue
        if (entry["file"] == "crates/sanikey-core/src/logging.rs"
                or entry["file"].startswith("crates/sanikey-core/src/logging/")
                or entry["name"].startswith(("redact_", "sanitize_trace_", "classify_cli_"))):
            continue
        scope = "::".join(filter(None, (entry["scope"], entry["name"])))
        recognized = (entry.get("instrumented") is True or entry.get("instrument_attribute")
                      or entry.get("outer_trace_macro") or entry.get("outer_trace_wrapper")
                      or (entry["file"], scope) in hints)
        if entry.get("instrumented") is False or not recognized:
            gaps.append(entry)
    gaps.sort(key=lambda e: (e["file"], e["scope"], e["name"], e["id"]))
    unreviewed = [entry for entry in gaps if entry["coverage"]["status"] == "unreviewed"]

    def lines(entries: list[dict]) -> list[str]:
        return [f"- `{e['id']}` `{e['file']}::{e['scope']+'::' if e['scope'] else ''}{e['name']}`"
                for e in entries] or ["- Nessuna."]

    text = "\n".join([
        START,
        "## Ricognizione deterministica delle funzioni senza trace riconosciuto — 2026-12-02",
        "",
        "Eseguire `python3 -B scripts/report_trace_gaps.py` dalla radice. Il conteggio esclude le funzioni `const`, i file di test, le closure e gli interni di logging e redazione. Include tutti i target presenti nei sorgenti, anche quelli non compilati su Linux. Una funzione è elencata se marcata esplicitamente non strumentata oppure se l'inventario sintattico non riconosce istruzioni di trace nel suo corpo. Il rilevamento dei nomi di macro e wrapper è euristico: può mancare trace effettivo o attribuirlo a una funzione senza provarne il funzionamento. Non è una verifica della correttezza, delle uscite o della copertura dei test.",
        "",
        f"Funzioni senza trace riconosciuto: **{len(gaps)}**.",
        "",
        *lines(gaps),
        "",
        f"Intersezione con le funzioni prive di una voce di revisione attiva nell'inventario (`coverage.status = unreviewed`): **{len(unreviewed)}**. Questo stato non indica se un test sia stato eseguito.",
        "",
        *lines(unreviewed),
        "",
        END,
    ])
    original = LEDGER.read_text(encoding="utf-8")
    if START in original:
        before, tail = original.split(START, 1)
        _, after = tail.split(END, 1)
        updated = before + text + after
    else:
        updated = original.rstrip() + "\n\n" + text + "\n"
    LEDGER.write_text(updated, encoding="utf-8")
    print(f"no recognized instrumentation: {len(gaps)}; also without review record: {len(unreviewed)}")


if __name__ == "__main__":
    main()
