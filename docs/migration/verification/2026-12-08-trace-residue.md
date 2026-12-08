# Residui Trace — 2026-12-08

## Perimetro

La ricognizione precedente alla decisione del 2026-12-08 riportava **87
lacune statiche** su 1.498 funzioni e metodi, oltre a 12 eccezioni individuali
già approvate. Il manutentore ha scelto l'opzione A approvando individualmente
i 65 ID interni elencati qui sotto come eccezioni Trace. Tali funzioni restano
visibili come non strumentate e vanno riesaminate se diventa possibile
tracciarle senza alterare comportamento o redazione. Gli altri 22 ID usano
callback observer; gli indizi statici e i test sintetici non costituiscono
qualifica runtime nativa.

## Partizione degli ID

<!-- residue-ids:start -->
### Interni approvati come eccezioni — 65

| ID | Funzione | Motivo della proposta |
| --- | --- | --- |
| `T002095` | `crates/sanikey-core/src/logging.rs::impl:Operation::write_terminal` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002096` | `crates/sanikey-core/src/logging.rs::impl:Operation::trait:Drop::drop` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002053` | `crates/sanikey-core/src/logging.rs::impl:Session::create_in_directory` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002054` | `crates/sanikey-core/src/logging.rs::impl:Session::create_in_directory_with_level` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002051` | `crates/sanikey-core/src/logging.rs::impl:Session::from_file` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002077` | `crates/sanikey-core/src/logging.rs::impl:Session::has_failed` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002074` | `crates/sanikey-core/src/logging.rs::impl:Session::record` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002060` | `crates/sanikey-core/src/logging.rs::impl:Session::record_display_snapshot` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002079` | `crates/sanikey-core/src/logging.rs::impl:Session::shutdown_incomplete` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002078` | `crates/sanikey-core/src/logging.rs::impl:Session::shutdown_pending` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002082` | `crates/sanikey-core/src/logging.rs::impl:Session::start_control_action` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002081` | `crates/sanikey-core/src/logging.rs::impl:Session::start_operation` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002083` | `crates/sanikey-core/src/logging.rs::impl:Session::start_operation_with_target` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T002075` | `crates/sanikey-core/src/logging.rs::impl:Session::write_record` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T001906` | `crates/sanikey-core/src/logging/context.rs::impl:Operation::scoped` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T001898` | `crates/sanikey-core/src/logging/context.rs::impl:ScopeGuard::trait:Drop::drop` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T001900` | `crates/sanikey-core/src/logging/context.rs::impl:Session::scoped` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T001901` | `crates/sanikey-core/src/logging/context.rs::impl:Session::scoped_with_operation` | Gestisce ciclo di vita, scrittura o contesto del logger; la strumentazione richiede proteggere chiusura e correlazione. |
| `T001938` | `crates/sanikey-core/src/logging/trace.rs::decode_url_query_key` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001939` | `crates/sanikey-core/src/logging/trace.rs::hex_digit` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001952` | `crates/sanikey-core/src/logging/trace.rs::is_key_byte` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001971` | `crates/sanikey-core/src/logging/trace.rs::is_secret_key` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001941` | `crates/sanikey-core/src/logging/trace.rs::is_uri_scheme_byte` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001916` | `crates/sanikey-core/src/logging/trace.rs::json_value_redacted` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001920` | `crates/sanikey-core/src/logging/trace.rs::redact_secret_assignments` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001933` | `crates/sanikey-core/src/logging/trace.rs::redact_url_query_secrets` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001928` | `crates/sanikey-core/src/logging/trace.rs::redact_url_userinfo` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001943` | `crates/sanikey-core/src/logging/trace.rs::redact_xml_secret_values` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001954` | `crates/sanikey-core/src/logging/trace.rs::secret_assignment_end` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001969` | `crates/sanikey-core/src/logging/trace.rs::toml_table_json` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001962` | `crates/sanikey-core/src/logging/trace.rs::toml_value_json` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001915` | `crates/sanikey-core/src/logging/trace.rs::trace_json_value` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001914` | `crates/sanikey-core/src/logging/trace.rs::trace_optional_toml_value` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001918` | `crates/sanikey-core/src/logging/trace.rs::trace_sensitive_text` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001913` | `crates/sanikey-core/src/logging/trace.rs::trace_toml_table` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001912` | `crates/sanikey-core/src/logging/trace.rs::trace_toml_value` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001940` | `crates/sanikey-core/src/logging/trace.rs::uri_authority_start_after_slashes` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001944` | `crates/sanikey-core/src/logging/trace.rs::xml_value_element_end` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001986` | `crates/sanikey-core/src/logging/trace.rs::impl:LinkLease::trait:Drop::drop` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001988` | `crates/sanikey-core/src/logging/trace.rs::impl:ParentGuard::trait:Drop::drop` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001997` | `crates/sanikey-core/src/logging/trace.rs::impl:Session::trace_link` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001991` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceLink::scoped` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T002014` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceSpan::finish` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T002015` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceSpan::write_exit` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001973` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::data` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001977` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::path` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T001974` | `crates/sanikey-core/src/logging/trace.rs::impl:TraceValue::record` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T003587` | `crates/sanikey-core/src/txt_pipeline.rs::redact_trace_json` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T003589` | `crates/sanikey-core/src/txt_pipeline.rs::sanitize_trace_field` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T003588` | `crates/sanikey-core/src/txt_pipeline.rs::sanitize_trace_value` | Partecipa alla proiezione o redazione Trace; span interne possono esporre valori o rientrare nel logger. |
| `T005762` | `crates/sanikey-core/src/macos_volume.rs::exit_adapter_span` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005754` | `crates/sanikey-core/src/macos_volume.rs::observer_span_scope` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005756` | `crates/sanikey-core/src/macos_volume.rs::impl:ObserverSpanScope::trait:Drop::drop` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005784` | `crates/sanikey-core/src/windows_volume.rs::exit_adapter_span` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005776` | `crates/sanikey-core/src/windows_volume.rs::observer_span_scope` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005778` | `crates/sanikey-core/src/windows_volume.rs::impl:ObserverSpanScope::trait:Drop::drop` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005808` | `crates/sanikey-macos-volume/src/lib.rs::active_observer` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005800` | `crates/sanikey-macos-volume/src/lib.rs::has_active_observer` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005796` | `crates/sanikey-macos-volume/src/lib.rs::observer_scope` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005803` | `crates/sanikey-macos-volume/src/lib.rs::impl:ObserverScope::trait:Drop::drop` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005824` | `crates/sanikey-windows-volume/src/lib.rs::active_observer` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005816` | `crates/sanikey-windows-volume/src/lib.rs::has_active_observer` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005812` | `crates/sanikey-windows-volume/src/lib.rs::observer_scope` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005819` | `crates/sanikey-windows-volume/src/lib.rs::impl:ObserverScope::trait:Drop::drop` | Installa, usa o ripristina lo stack observer che produce le span degli adattatori. |
| `T005077` | `crates/sanikey-windows-volume/src/lib.rs::observe_function` | Invia eventi con il nome del chiamante; tracciare il dispatcher stesso richiede evitare ricorsione observer. |

### Funzioni adapter con callback observer — 22

Gli eventi sono disponibili soltanto con observer esplicito o scope attivo; le prove native restano da eseguire.

| ID | Funzione |
| --- | --- |
| `T004206` | `crates/sanikey-macos-volume/src/ffi.rs::c_string_bytes` |
| `T004200` | `crates/sanikey-macos-volume/src/ffi.rs::inspect_statfs` |
| `T005058` | `crates/sanikey-macos-volume/src/lib.rs::measure_call_with_observer` |
| `T004212` | `crates/sanikey-macos-volume/src/lib.rs::inspect_with_observer` |
| `T004216` | `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist_with_observer` |
| `T005060` | `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist_xml_with_observer` |
| `T005056` | `crates/sanikey-macos-volume/src/lib.rs::impl:MacVolumeUuid::as_str_with_observer` |
| `T004229` | `crates/sanikey-windows-volume/src/ffi.rs::encode_wide` |
| `T004221` | `crates/sanikey-windows-volume/src/ffi.rs::inspect` |
| `T005065` | `crates/sanikey-windows-volume/src/ffi.rs::inspect_inner` |
| `T004235` | `crates/sanikey-windows-volume/src/lib.rs::inspect_with_observer` |
| `T004231` | `crates/sanikey-windows-volume/src/lib.rs::measure_call` |
| `T004236` | `crates/sanikey-windows-volume/src/lib.rs::terminated_wide` |
| `T004239` | `crates/sanikey-windows-volume/src/lib.rs::wide_to_string` |
| `T005075` | `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeGuidPath::as_str_with_observer` |
| `T004232` | `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeInfo::from_api_parts` |
| `T004210` | `crates/sanikey-macos-volume/src/lib.rs::inspect` |
| `T004209` | `crates/sanikey-macos-volume/src/lib.rs::measure_call` |
| `T004214` | `crates/sanikey-macos-volume/src/lib.rs::parse_volume_uuid_plist` |
| `T004208` | `crates/sanikey-macos-volume/src/lib.rs::impl:MacVolumeUuid::as_str` |
| `T004233` | `crates/sanikey-windows-volume/src/lib.rs::inspect` |
| `T004230` | `crates/sanikey-windows-volume/src/lib.rs::impl:WindowsVolumeGuidPath::as_str` |

### Funzioni applicative ordinarie realmente prive di strumentazione — 0

Nessuna in questa partizione statica. I callback degli adapter non costituiscono qualifica nativa.
<!-- residue-ids:end -->

## Motivi e prove nel sorgente

**Interni logger, redazione, bootstrap e observer.** In
`crates/sanikey-core/src/logging.rs:631-710,784-820,957-1097,1347-1379`,
le funzioni residue creano sessioni, registrano dati di display, gestiscono
stato/errori e concludono o abbandonano operazioni. Le span aggiungerebbero
scritture al logger che stanno costruendo o interrogando, possono esporre
record arbitrari (`write_record`) e attraversano transizioni di close,
operazione o Drop. Il test esistente
`logging::context::tests::trace_scope_restores_context_and_allows_finish_inside_scope`
verifica l’interrogazione dello stato dopo `finish`; una span su
`has_failed` tenterebbe di scrivere nel log già chiuso.

In `crates/sanikey-core/src/logging/context.rs:13-63,78-92`, gli scope
modificano la pila TLS, ripristinano sessione/operation context durante
ritorno e unwind e determinano l’ID di correlazione. In
`crates/sanikey-core/src/logging/trace.rs:47-115,212-579,519-640,669-715,804-900`,
le funzioni classificano e redigono valori, serializzano i record Trace,
gestiscono link worker e terminano span. Sono chiamate mentre vengono
costruiti argomenti o risultati Trace; osservarle con nuove span può
ri-entrare nel classificatore, duplicare l’output o alterare stack/chiusura.
I tre helper di `crates/sanikey-core/src/txt_pipeline.rs:25-85` sanificano
campi e risultati tramite `trace_json_value`; sono parte della proiezione,
non confini applicativi indipendenti.

Il bridge in `crates/sanikey-core/src/macos_volume.rs:20-55` e
`crates/sanikey-core/src/windows_volume.rs:21-55` conserva gli ingressi aperti
in `OBSERVER_SPANS` e li chiude al callback di uscita; le guardie troncano lo
stack al termine dello scope. Gli scope analoghi degli adattatori
(`crates/sanikey-macos-volume/src/lib.rs:22-87`,
`crates/sanikey-windows-volume/src/lib.rs:20-86`) installano, mascherano e
ripristinano observer thread-local. Tracciarli cambierebbe il meccanismo che
produce e correla le span native. Queste 65 voci sono eccezioni approvate,
non funzioni dichiarate strumentate.

**Funzioni adapter con callback.** Gli adattatori emettono
`FunctionEnter`/`FunctionExit` e osservazioni sintetiche intorno ai confini
nativi: macOS in `crates/sanikey-macos-volume/src/lib.rs:191-335` e
`crates/sanikey-macos-volume/src/ffi.rs:9-127`; Windows in
`crates/sanikey-windows-volume/src/lib.rs:170-260` e
`crates/sanikey-windows-volume/src/ffi.rs:17-45,220-235`. Il core passa
`trace_macos_observation` o `trace_windows_observation` e converte quegli
eventi in span tramite `enter_adapter_span`/`exit_adapter_span`:
`crates/sanikey-core/src/macos_volume.rs:89-129` e
`crates/sanikey-core/src/windows_volume.rs:89-127`. Perciò il conteggio
statico segnala l’assenza di macro Trace dirette negli adapter, mentre il
percorso integrato ha il confine callback che genera le span.
Una revisione indipendente del sorgente ha verificato la corrispondenza dei
nomi per tutte le 22 voci. I test sintetici citati qui non asseriscono tutte
le 22 etichette: la corrispondenza statica non sostituisce le prove runtime.

Le sei varianti dirette usano `active_observer` e inoltrano gli eventi se uno
scope ambientale è installato (macOS:
`crates/sanikey-macos-volume/src/lib.rs:97-109,180-225,305-311`; Windows:
`crates/sanikey-windows-volume/src/lib.rs:90-101,214-231`). In assenza dello
scope delegano a callback vuoto. I test
`direct_getter_uses_scoped_observer_and_restores_nested_mask` e
`explicit_getter_observer_does_not_duplicate_to_ambient_observer` nei due
adattatori verificano i callback e il ripristino degli scope
(`crates/sanikey-macos-volume/src/lib.rs:464-510`,
`crates/sanikey-windows-volume/src/lib.rs:340-386`).

Le prove automatiche esistenti sono sintetiche. I test core
`synthetic_logging_separates_trace_details_from_events` e
`synthetic_linux_trace_records_volume_checks_without_qualifying_win32`
verificano mapping e redazione su fixture
(`crates/sanikey-core/src/macos_volume.rs:482-520`,
`crates/sanikey-core/src/windows_volume.rs:467-510`). Non esercitano
`statfs`, `diskutil` o le API Win32 reali; la compilazione ed esecuzione
native macOS/Windows restano limiti espliciti. Non si dichiara qui copertura
runtime completa per gli 87 ID.

## Controllo deterministico della partizione

Il comando legge lacune ed eccezioni del ledger e il blocco ID marcato in
questa ricevuta. Verifica che i 65 ID interni siano nelle eccezioni, che i 22
ID callback restino nelle lacune statiche e che non vi siano duplicati.

```bash
python3 -B - <<'PY'
from collections import Counter
from pathlib import Path
import re

ledger = Path("docs/migration/ledger.md").read_text(encoding="utf-8")
receipt = Path("docs/migration/verification/2026-12-08-trace-residue.md").read_text(encoding="utf-8")
gap_block = ledger.split("### Lacune da correggere o qualificare", 1)[1].split("### Eccezioni approvate per singolo record", 1)[0]
exception_block = ledger.split("### Eccezioni approvate per singolo record", 1)[1].split("### Eccezioni registrate senza prova completa", 1)[0]
id_block = receipt.split("<!-- residue-ids:start -->", 1)[1].split("<!-- residue-ids:end -->", 1)[0]
internal_block, callback_block = id_block.split("### Funzioni adapter con callback observer", 1)
approved = re.findall(r"`(T[0-9]{6})`", internal_block)
callbacks = re.findall(r"`(T[0-9]{6})`", callback_block)
assigned = re.findall(r"`(T[0-9]{6})`", id_block)
counts = Counter(assigned)
exceptions = set(re.findall(r"`(T[0-9]{6})`", exception_block))
gaps = set(re.findall(r"`(T[0-9]{6})`", gap_block))
valid = len(approved) == 65 and len(callbacks) == 22 and len(counts) == 87 and all(count == 1 for count in counts.values()) and set(approved) <= exceptions and set(callbacks) <= gaps
print(f"approved={len(approved)} callbacks={len(callbacks)} unique={len(counts)} valid={valid}")
assert valid
PY
```

Risultato atteso: `approved=65 callbacks=22 unique=87 valid=True`. Le categorie
contengono rispettivamente 65, 22 e 0 ID. Il report è statico e non misura
copertura runtime.
