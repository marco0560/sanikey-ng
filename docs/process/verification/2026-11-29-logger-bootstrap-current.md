# Verifica corrente delle eccezioni bootstrap logger — 2026-11-29

## Esito e identificazione

La verifica statica conferma le dodici eccezioni circoscritte sotto: ognuna
usa il tracer ordinario in un punto necessario al bootstrap o alla chiusura,
oppure non può eseguire effetti runtime conservando il contratto `const`.
I test citati corroborano il comportamento normale; non simulano la
strumentazione ricorsiva ipotetica.

`cargo xtask log-inventory` non produce l'inventario: si arresta con
`ID obsoleto o sconosciuto nel registro revisioni` per
`crates/sanikey-core/src/usb_image.rs#818a10675d03a178b4e5bef47fd5f165fef64d3b3b24c6a9b6376bb2ba7f112c:58`.
Perciò gli ordinali/ID correnti dei candidati logger non sono verificabili e
non sono ricostruiti a mano. Gli hash correnti dei file sorgente esaminati:

| File | SHA-256 corrente |
| --- | --- |
| `crates/sanikey-core/src/logging.rs` | `01faab103745f5069ae86ea6e67031f12d1ac6f3afedeee1f55fe7cd0de0ed4f` |
| `crates/sanikey-core/src/logging/context.rs` | `f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd` |
| `crates/sanikey-core/src/logging/trace.rs` | `5b2567882eb598bd0bcce5e03a81eac92365c9d6910c9d3c006a197282c69737` |

## Eccezioni confermate

Le posizioni qui indicate sono righe sorgente correnti, non ordinali
dell'inventario.

| Simbolo e posizione | Motivo verificato | Test esistenti e criterio di riapertura |
| --- | --- | --- |
| `Session::write_active_record` — `logging.rs:796` | Ingresso e uscita Trace passano da questo metodo; strumentarlo con `trace_current` rientra dal `trace_call` che deve scrivere la span. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `nested_calls_are_correlated_within_the_same_session`. Riaprire con un sink/guardia di bootstrap indipendente e prova di una sola coppia enter/exit con correlazione annidata. |
| `EventFile::write_json_inner` — `logging.rs:1176` | È il writer comune invocato anche per la span del metodo: il bootstrap rientrerebbe nel medesimo writer prima di completarne il corpo. | Il test di trace sopra e `write_failure_is_remembered_for_the_session` coprono il percorso normale e il fallimento, non la strumentazione ricorsiva. Riaprire con emissione enter/exit fuori da questo writer e prova di assenza di ricorsione, deadlock e riordinamento. |
| `Session::finish` — `logging.rs:858` | La span creata prima del corpo resta attiva durante `finish_event`; la transizione `Close` rifiuta attività attive. | `active_trace_prevents_session_finish_and_unfinished_drop_is_visible`; `closed_session_rejects_late_events_and_second_finish`. Riaprire se il close può avvenire dopo l'exit Trace o usa un sink indipendente; provare chiusura riuscita e rifiuto degli eventi successivi. |
| `EventFile::finish_event` — `logging.rs:1172` | Il wrapper crea un'attività attiva prima della transizione `Close`, che il writer rifiuta. | `active_trace_prevents_session_finish_and_unfinished_drop_is_visible`. Riaprire insieme a una soluzione per `Session::finish` e alla prova della chiusura terminale. |
| `Session::current` — `logging/context.rs:56` | `trace_current` lo consulta per risolvere la sessione; strumentarlo con lo stesso entrypoint richiama la risoluzione prima di avere la sessione necessaria al record. | `disabled_trace_never_constructs_private_arguments`; `scopes_restore_after_nesting_and_unwinding_and_are_not_inherited`. Riaprire se la risoluzione usa un primitivo non strumentato o una soppressione esplicita; provare nesting, unwind e livello Events. |
| `current_operation_id` — `logging/context.rs:74` | `Session::trace_call` lo interroga mentre costruisce l'entry; il wrapper richiama il percorso di entry che lo interroga di nuovo. | `nested_calls_are_correlated_within_the_same_session`; `operations_from_worker_threads_have_correlated_start_and_finish`. Riaprire con lettura dell'ID fuori dal percorso strumentato e prova di correlazione tra scope annidati e worker. |
| `trace_current` — `logging/trace.rs:735` | È l'entrypoint del tracer e chiama `Session::current`, `trace_enabled` e `trace_call`; un wrapper basato sul medesimo entrypoint non può emettere la propria span senza richiamarsi. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `disabled_trace_never_constructs_private_arguments`. Riaprire solo con entrypoint di bootstrap indipendente e prove di livello disabilitato, errori di scrittura e nesting senza auto-rientro. |
| `Session::trace_enabled` — `logging/trace.rs:781` | È consultato da `trace_current` prima di decidere se creare la span; tracciarlo tramite lo stesso entrypoint riavvia la decisione. | `disabled_trace_never_constructs_private_arguments`; `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`. Riaprire se la lettura del livello passa da un primitivo non strumentato; provare entrambi i livelli e la mancata costruzione degli argomenti in Events. |
| `Session::trace_call` — `logging/trace.rs:794` | È la primitiva invocata da `trace_current` per registrare una span; strumentarla con `trace_current` rientra nel medesimo percorso. | `nested_calls_are_correlated_within_the_same_session`; `explicit_link_preserves_parent_across_worker_threads`. Riaprire con writer di bootstrap distinto e prove di parent ID, link worker, durata ed errori senza duplicati. |
| `TraceValue::to_json` — `logging/trace.rs:634` | `trace_call` serializza ogni argomento con questo metodo; il wrapper deve serializzare i propri argomenti nello stesso modo prima di terminare. Anche `TraceSpan::finish` serializza il risultato tramite esso. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level` e test di classificazione/redazione in `trace.rs`. Riaprire se il wire encoder non passa più da questo metodo; provare classificazione, redazione, path non Unicode e corrispondenza enter/exit. |
| `TraceField::new` — `logging/trace.rs:724` | È `pub const fn`: l'entrypoint runtime non può essere invocato mantenendo questa proprietà e la stessa firma. | I test di tracing costruiscono campi, ma non dimostrano usi esterni in contesti const. Riaprire dopo aver deciso una modifica compatibile dell'API o un costruttore runtime separato, e aver verificato i consumatori const rilevanti. |
| `TraceSpan::drop` — `logging/trace.rs:885` | Tracciare il distruttore crea una span temporanea; il drop di quella span invoca lo stesso distruttore e ricrea la ricorsione. | `active_trace_prevents_session_finish_and_unfinished_drop_is_visible` verifica una singola uscita unfinished nel percorso corrente, non la ricorsione ipotetica. Riaprire con cleanup che non crea/distrugge altre span e prova di unwind, singola uscita unfinished e assenza di panic. |

## Limiti e ambito

Non estendo l'eccezione a interi moduli, `Session::scoped`, `Operation::scoped`,
`TraceLink::scoped`, converter classificati diversi da `TraceValue::to_json`,
redattori o normali operazioni evento: la vicinanza al bootstrap non dimostra
un ciclo inevitabile. Il test di annidamento corrente si chiama
`nested_calls_are_correlated_within_the_same_session` (con `the`), diversamente
dal nome riportato in alcune note precedenti.

Stato osservato: HEAD/worktree con modifiche preesistenti; `logging.rs` e
`logging/trace.rs` hanno contenuto modificato, mentre `logging/context.rs`
mantiene l'hash citato sopra. Nessun sorgente, manifest, ledger o archivio è
stato modificato da questa verifica. Non sono stati eseguiti test o gate. La
ricevuta non promuove candidati nel manifest; serve prima correggere il blocco
dell'inventario e rigenerare gli ID sullo stesso stato dei sorgenti.
