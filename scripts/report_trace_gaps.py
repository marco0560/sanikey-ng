#!/usr/bin/env python3
"""Report Trace inventory hints, unresolved entries, and exact exceptions.

Parameters
----------
None

Returns
-------
None
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path
from typing import Mapping, Sequence

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs/migration/ledger.md"
START = "<!-- trace-gap-report:start -->"
END = "<!-- trace-gap-report:end -->"

# These entries cross the CLI bootstrap boundary. They remain unresolved gaps;
# this annotation is a diagnostic, not an accepted instrumentation exception.
BOOTSTRAP_LIMITATIONS: dict[tuple[str, str, str], str] = {
    (
        "crates/sanikey-cli/src/main.rs",
        "",
        "main",
    ): "L'ingresso del processo precede il parsing delle opzioni e la creazione della sessione Trace.",
    (
        "crates/sanikey-cli/src/main.rs",
        "",
        "execute_with_progress_notice",
    ): "Il metodo crea e chiude la sessione Trace; una span completa non può includere il proprio bootstrap e la chiusura.",
    (
        "crates/sanikey-cli/src/main.rs",
        "",
        "parse_log_arguments",
    ): "Il parsing determina se e come creare la sessione Trace, quindi la chiamata iniziale avviene prima della sessione.",
    (
        "crates/sanikey-cli/src/main.rs",
        "",
        "parse_log_level",
    ): "La funzione viene chiamata dal parsing delle opzioni prima della creazione della sessione Trace.",
}


def _mapping(value: object) -> Mapping[str, object]:
    """Return a mapping for structured inventory values, or an empty mapping.

    Parameters
    ----------
    value
        Value from parsed inventory JSON.

    Returns
    -------
    Mapping[str, object]
        The value when it is a dictionary, otherwise an empty mapping.
    """
    return value if isinstance(value, dict) else {}


def _entry_label(entry: Mapping[str, object]) -> str:
    """Format the stable inventory identity and readable source location.

    Parameters
    ----------
    entry
        One parsed inventory record.

    Returns
    -------
    str
        Markdown label containing the ID and source symbol.
    """
    scope = str(entry.get("scope", ""))
    name = str(entry.get("name", "<senza nome>"))
    symbol = f"{scope}::{name}" if scope else name
    return f"`{entry.get('id', '?')}` `{entry.get('file', '?')}::{symbol}`"


def _entry_key(entry: Mapping[str, object]) -> tuple[str, str, str]:
    """Return the file, scope, and symbol tuple used for exact local policies.

    Parameters
    ----------
    entry
        One parsed inventory record.

    Returns
    -------
    tuple[str, str, str]
        Exact source path, scope, and symbol identity.
    """
    return (
        str(entry.get("file", "")),
        str(entry.get("scope", "")),
        str(entry.get("name", "")),
    )


def _trace_hints(report: Mapping[str, object]) -> set[tuple[str, str]]:
    """Collect syntax-only trace hints without promoting them to coverage.

    Parameters
    ----------
    report
        Parsed trace inventory.

    Returns
    -------
    set[tuple[str, str]]
        Source path and scope pairs with a syntactic trace indication.
    """
    hints: set[tuple[str, str]] = set()
    for key in (
        "trace_current_call_sites",
        "trace_macro_call_sites",
        "trace_function_call_sites",
    ):
        sites = report.get(key, [])
        if not isinstance(sites, list):
            continue
        for raw_site in sites:
            site = _mapping(raw_site)
            hints.add((str(site.get("file", "")), str(site.get("scope", ""))))

    opaque_macros = report.get("opaque_macros", [])
    if isinstance(opaque_macros, list):
        for raw_site in opaque_macros:
            site = _mapping(raw_site)
            path = str(site.get("path", ""))
            if site.get("kind") == "invocation" and path.split("::")[-1].startswith("trace_"):
                hints.add((str(site.get("file", "")), str(site.get("scope", ""))))
    return hints


def _has_exact_exception(entry: Mapping[str, object], root: Path) -> bool:
    """Accept only a coverage exception whose evidence file is present.

    Parameters
    ----------
    entry
        Inventory record to inspect.
    root
        Repository root used to resolve the evidence path.

    Returns
    -------
    bool
        Whether the record has an ID, coverage rationale, and existing evidence.
    """
    coverage = _mapping(entry.get("coverage"))
    evidence_path = coverage.get("evidence_file")
    return bool(
        entry.get("id")
        and coverage.get("status") == "exception"
        and coverage.get("evidence")
        and coverage.get("rationale")
        and isinstance(evidence_path, str)
        and (root / evidence_path).is_file()
    )


def _partitions(
    report: Mapping[str, object], root: Path
) -> dict[str, object]:
    """Partition records without treating syntax hints as coverage.

    Parameters
    ----------
    report
        Parsed trace inventory.
    root
        Repository root used to verify evidence files.

    Returns
    -------
    dict[str, object]
        Per-category records and counts used to render the audit.
    """
    raw_entries = report.get("entries", [])
    if not isinstance(raw_entries, list):
        raw_entries = []
    entries = [
        _mapping(entry)
        for entry in raw_entries
        if isinstance(entry, dict)
    ]
    in_scope = [entry for entry in entries if entry.get("kind") in ("function", "method")]
    out_of_scope = Counter(
        str(entry.get("kind", "<kind assente>"))
        for entry in entries
        if entry.get("kind") not in ("function", "method")
    )
    hints = _trace_hints(report)
    gaps: list[Mapping[str, object]] = []
    exceptions: list[Mapping[str, object]] = []
    invalid_exceptions: list[Mapping[str, object]] = []
    hint_only: list[Mapping[str, object]] = []
    reviewed_covered: list[Mapping[str, object]] = []

    for entry in in_scope:
        coverage = _mapping(entry.get("coverage"))
        scope = str(entry.get("scope", ""))
        label = "::".join(filter(None, (scope, str(entry.get("name", "")))))
        indicated = (
            entry.get("instrumented") is True
            or bool(entry.get("instrument_attribute"))
            or bool(entry.get("outer_trace_macro"))
            or bool(entry.get("outer_trace_wrapper"))
            or (str(entry.get("file", "")), label) in hints
        )
        if coverage.get("status") == "exception":
            if _has_exact_exception(entry, root):
                exceptions.append(entry)
            else:
                invalid_exceptions.append(entry)
                gaps.append(entry)
            continue
        if entry.get("instrumented") is False or not indicated:
            gaps.append(entry)
        elif coverage.get("status") == "covered":
            reviewed_covered.append(entry)
        else:
            hint_only.append(entry)

    order = lambda entry: (
        str(entry.get("file", "")),
        str(entry.get("scope", "")),
        str(entry.get("name", "")),
        str(entry.get("id", "")),
    )
    for rows in (gaps, exceptions, invalid_exceptions, hint_only, reviewed_covered):
        rows.sort(key=order)

    status_counts = Counter(
        str(_mapping(entry.get("coverage")).get("status", "missing"))
        for entry in in_scope
    )
    opaque_macros = report.get("opaque_macros", [])
    if not isinstance(opaque_macros, list):
        opaque_macros = []
    opaque_macro_counts = Counter(
        str(_mapping(site).get("kind", "<kind assente>"))
        for site in opaque_macros
    )
    conditional_entries = sum(bool(entry.get("conditions")) for entry in in_scope)
    return {
        "entries": in_scope,
        "out_of_scope": out_of_scope,
        "opaque_macro_counts": opaque_macro_counts,
        "conditional_entries": conditional_entries,
        "gaps": gaps,
        "exceptions": exceptions,
        "invalid_exceptions": invalid_exceptions,
        "hint_only": hint_only,
        "reviewed_covered": reviewed_covered,
        "status_counts": status_counts,
    }


def _render_rows(rows: Sequence[Mapping[str, object]], root: Path) -> list[str]:
    """Render exact inventory identities and narrowly scoped annotations.

    Parameters
    ----------
    rows
        Inventory records for one report section.
    root
        Repository root used to check evidence file references.

    Returns
    -------
    list[str]
        Markdown list rows, or a single empty-state row.
    """
    rendered = []
    for entry in rows:
        line = f"- {_entry_label(entry)}"
        limitation = BOOTSTRAP_LIMITATIONS.get(_entry_key(entry))
        if limitation:
            line += f" — **confine bootstrap irrisolto, non eccezione approvata:** {limitation}"
        coverage = _mapping(entry.get("coverage"))
        evidence = coverage.get("evidence_file")
        if isinstance(evidence, str) and (root / evidence).is_file():
            line += f"; prova registrata: `{evidence}`"
        rendered.append(line)
    return rendered or ["- Nessuna."]


def render_report(
    report: Mapping[str, object], root: Path, generated_on: dt.date
) -> str:
    """Build the report block, keeping static hints separate from evidence.

    Parameters
    ----------
    report
        Parsed output from ``cargo xtask log-inventory``.
    root
        Repository root used to verify evidence file references.
    generated_on
        Date to print, passed explicitly to make rendering deterministic in tests.

    Returns
    -------
    str
        Complete report block bounded by the ledger markers.
    """
    parts = _partitions(report, root)
    entries = parts["entries"]
    assert isinstance(entries, list)
    gaps = parts["gaps"]
    exceptions = parts["exceptions"]
    invalid_exceptions = parts["invalid_exceptions"]
    hint_only = parts["hint_only"]
    reviewed_covered = parts["reviewed_covered"]
    assert isinstance(gaps, list)
    assert isinstance(exceptions, list)
    assert isinstance(invalid_exceptions, list)
    assert isinstance(hint_only, list)
    assert isinstance(reviewed_covered, list)
    status_counts = parts["status_counts"]
    out_of_scope = parts["out_of_scope"]
    opaque_macro_counts = parts["opaque_macro_counts"]
    conditional_entries = parts["conditional_entries"]
    assert isinstance(status_counts, Counter)
    assert isinstance(out_of_scope, Counter)
    assert isinstance(opaque_macro_counts, Counter)
    assert isinstance(conditional_entries, int)

    out_of_scope_lines = [f"- `{kind}`: {count}" for kind, count in sorted(out_of_scope.items())]
    if not out_of_scope_lines:
        out_of_scope_lines = ["- Nessuna."]
    opaque_lines = [f"- `{kind}`: {count}" for kind, count in sorted(opaque_macro_counts.items())]
    if not opaque_lines:
        opaque_lines = ["- Nessuna."]

    lines = [
        START,
        f"## Audit riproducibile delle indicazioni Trace — {generated_on.isoformat()}",
        "",
        "Il report usa l'inventario sintattico e il campo `coverage` dei record individuali. Una macro, un wrapper o `instrumented: true` sono indizi; non dimostrano che argomenti, risultati, errori e redazione siano corretti a runtime. Lo stato `covered` è la copertura registrata nell'inventario e non viene rivalutata da questo comando.",
        "",
        f"Funzioni e metodi nel perimetro: **{len(entries)}**. Record per stato `coverage`: "
        + ", ".join(f"`{name}` {count}" for name, count in sorted(status_counts.items()))
        + ".",
        f"Record con condizioni `cfg`: **{conditional_entries}**; sono inclusi nel perimetro e richiedono qualificazione sul target previsto.",
        f"Indizi sintattici senza stato `covered`: **{len(hint_only)}**; non sono copertura runtime.",
        f"Lacune o eccezioni non verificabili: **{len(gaps)}**.",
        f"Eccezioni approvate con ID individuale, motivazione e file prova presente: **{len(exceptions)}**.",
        f"Record marcati `exception` ma privi di prova completa: **{len(invalid_exceptions)}**; restano lacune.",
        "",
        "### Lacune da correggere o qualificare",
        "",
        *_render_rows(gaps, root),
        "",
        "### Eccezioni approvate per singolo record",
        "",
        *_render_rows(exceptions, root),
        "",
        "### Eccezioni registrate senza prova completa",
        "",
        *_render_rows(invalid_exceptions, root),
        "",
        "### Indizi sintattici senza verifica runtime registrata",
        "",
        f"Record: **{len(hint_only)}**. La presenza di un indizio non basta a marcare un record come coperto.",
        "",
        "### Tipi fuori dal denominatore funzioni/metodi",
        "",
        "Questi record non sono conteggiati come funzioni runtime dal report; restano visibili per revisione separata.",
        "",
        *out_of_scope_lines,
        "",
        "### Macro non espanse",
        "",
        "Le chiamate macro restano indizi; il report non deduce funzioni generate né comportamento espanso.",
        "",
        *opaque_lines,
        "",
        END,
    ]
    return "\n".join(lines)


def replace_report_block(original: str, report_block: str) -> str:
    """Replace the marked report section without altering surrounding text.

    Parameters
    ----------
    original
        Complete existing ledger text.
    report_block
        New content bounded by the report markers.

    Returns
    -------
    str
        Ledger text with only the marked section replaced or appended.

    Raises
    ------
    ValueError
        If the start marker exists but its matching end marker is missing.
    """
    if START in original:
        before, tail = original.split(START, 1)
        if END not in tail:
            raise ValueError(f"marcatore finale mancante: {END}")
        _, after = tail.split(END, 1)
        return before + report_block + after
    return original.rstrip() + "\n\n" + report_block + "\n"


def _load_inventory() -> Mapping[str, object]:
    """Run the inventory command and return its structured output.

    Parameters
    ----------
    None

    Returns
    -------
    Mapping[str, object]
        Parsed inventory JSON object.

    Raises
    ------
    subprocess.CalledProcessError
        If the inventory command fails.
    json.JSONDecodeError
        If command output is not valid JSON.
    ValueError
        If valid JSON does not contain an object.
    """
    completed = subprocess.run(
        ["cargo", "xtask", "log-inventory"],
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    value = json.loads(completed.stdout)
    if not isinstance(value, dict):
        raise ValueError("l'output dell'inventario non è un oggetto JSON")
    return value


def main(argv: Sequence[str] | None = None) -> int:
    """Generate, preview, or verify the report from the current inventory.

    Parameters
    ----------
    argv
        Optional command-line arguments; ``None`` reads process arguments.

    Returns
    -------
    int
        Process status: zero on success, one for a stale check, or two when
        inventory generation fails.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--stdout",
        action="store_true",
        help="stampa il report senza modificare il ledger",
    )
    mode.add_argument(
        "--check",
        action="store_true",
        help="verifica che il blocco nel ledger corrisponda senza modificarlo",
    )
    arguments = parser.parse_args(argv)
    try:
        report = _load_inventory()
    except (subprocess.CalledProcessError, json.JSONDecodeError, ValueError) as error:
        print(f"inventario Trace non disponibile; ledger invariato: {error}", file=sys.stderr)
        return 2

    report_block = render_report(report, ROOT, dt.date.today())
    if arguments.stdout:
        print(report_block)
        return 0

    original = LEDGER.read_text(encoding="utf-8")
    updated = replace_report_block(original, report_block)
    if arguments.check:
        if updated != original:
            print("report Trace non aggiornato; usare --stdout per revisionarlo", file=sys.stderr)
            return 1
        print("report Trace aggiornato")
        return 0

    LEDGER.write_text(updated, encoding="utf-8")
    print(f"blocco Trace aggiornato; record nel perimetro: {len(_partitions(report, ROOT)['entries'])}")
    return 0


class ReportPartitionTests(unittest.TestCase):
    """Check exception, syntax-hint, and scope reporting.

    Parameters
    ----------
    None

    Returns
    -------
    None
    """

    def test_only_evidence_backed_individual_exception_is_accepted(self) -> None:
        """Require evidence files for individually reviewed exceptions.

        Parameters
        ----------
        None

        Returns
        -------
        None
        """
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            evidence = root / "evidence.md"
            evidence.write_text("synthetic evidence", encoding="utf-8")
            exception = {
                "id": "T000001",
                "file": "src/module.rs",
                "scope": "",
                "kind": "function",
                "name": "blocked",
                "instrumented": False,
                "coverage": {
                    "status": "exception",
                    "evidence": "runtime cycle reviewed",
                    "rationale": "self-recursive sink",
                    "evidence_file": "evidence.md",
                },
            }
            unapproved = {
                **exception,
                "id": "T000002",
                "name": "proposal",
                "coverage": {"status": "unreviewed"},
                "instrumentation_exception": "not an approved exception",
            }
            missing_evidence = {
                **exception,
                "id": "T000003",
                "name": "unverifiable",
                "instrumented": False,
                "coverage": {
                    "status": "exception",
                    "evidence": "evidence path does not exist",
                    "rationale": "no evidence should fail closed",
                    "evidence_file": "missing.md",
                },
            }
            report = {"entries": [exception, unapproved, missing_evidence]}

            parts = _partitions(report, root)

            self.assertEqual([row["id"] for row in parts["exceptions"]], ["T000001"])
            self.assertEqual([row["id"] for row in parts["gaps"]], ["T000002", "T000003"])
            self.assertEqual(
                [row["id"] for row in parts["invalid_exceptions"]], ["T000003"]
            )

    def test_static_hint_is_not_covered_and_non_function_kinds_are_visible(self) -> None:
        """Keep syntax indications and non-function records visible.

        Parameters
        ----------
        None

        Returns
        -------
        None
        """
        report = {
            "entries": [
                {
                    "id": "T000003",
                    "file": "src/module.rs",
                    "scope": "",
                    "kind": "function",
                    "name": "work",
                    "coverage": {"status": "unreviewed"},
                },
                {
                    "id": "T000004",
                    "file": "src/module.rs",
                    "scope": "",
                    "kind": "const_fn",
                    "name": "constant",
                },
            ],
            "trace_current_call_sites": [
                {"file": "src/module.rs", "scope": "work"}
            ],
        }

        rendered = render_report(report, Path("."), dt.date(2026, 12, 7))
        parts = _partitions(report, Path("."))

        self.assertEqual([row["id"] for row in parts["hint_only"]], ["T000003"])
        self.assertEqual(parts["gaps"], [])
        self.assertIn("`const_fn`: 1", rendered)
        self.assertIn("non sono copertura runtime", rendered)

    def test_real_coverage_schema_counts_exception_and_covered_records(self) -> None:
        """Read the generated inventory's coverage field and evidence shape.

        Parameters
        ----------
        None

        Returns
        -------
        None
        """
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            evidence = root / "source.rs"
            evidence.write_text("synthetic source evidence", encoding="utf-8")
            exception = {
                "id": "T001903",
                "file": "crates/sanikey-core/src/logging/context.rs",
                "scope": "impl:Session",
                "kind": "method",
                "name": "current",
                "instrumented": False,
                "coverage": {
                    "evidence": "Synthetic bootstrap-boundary evidence.",
                    "evidence_file": "source.rs",
                    "rationale": "Synthetic exception for a bootstrap boundary.",
                    "status": "exception",
                },
            }
            covered = {
                "id": "T000008",
                "file": "crates/sanikey-cli/src/commands.rs",
                "scope": "",
                "kind": "function",
                "name": "automatic_aifa_candidate_choice",
                "instrumented": True,
                "coverage": {
                    "evidence": "Synthetic runtime test evidence.",
                    "evidence_file": "source.rs",
                    "status": "covered",
                },
            }

            parts = _partitions({"entries": [exception, covered]}, root)
            rendered = render_report(
                {"entries": [exception, covered]}, root, dt.date(2026, 12, 7)
            )

            self.assertEqual([row["id"] for row in parts["exceptions"]], ["T001903"])
            self.assertEqual(
                [row["id"] for row in parts["reviewed_covered"]], ["T000008"]
            )
            self.assertEqual(parts["status_counts"], Counter({"exception": 1, "covered": 1}))
            self.assertIn("Record per stato `coverage`: `covered` 1, `exception` 1", rendered)
            self.assertIn("prova registrata: `source.rs`", rendered)

    def test_report_block_replacement_preserves_unrelated_ledger_text(self) -> None:
        """Preserve all text outside the marked report block.

        Parameters
        ----------
        None

        Returns
        -------
        None
        """
        original = f"prima\n{START}\nvecchio\n{END}\ndopo\n"
        replacement = f"{START}\nnuovo\n{END}"

        updated = replace_report_block(original, replacement)

        self.assertEqual(updated, f"prima\n{replacement}\ndopo\n")


if __name__ == "__main__":
    raise SystemExit(main())
