# Revisione individuale del ciclo operazioni core — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Riferimento

- Commit di base: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
- `crates/sanikey-core/src/operation.rs`, SHA-256 corrente: `[impronta rimossa]`.
- `crates/sanikey-core/tests/trace_operation_lifecycle.rs`, SHA-256 corrente: `[impronta rimossa]`.
- Entrambi i file sorgente/test hanno modifiche locali rispetto al commit di base; gli hash identificano i contenuti presenti durante questa revisione, non il commit.
- Evidenza esaminata: prova d'integrazione `operation_lifecycle_traces_complete_calls_progress_and_omission_contract` e test unitari in `operation.rs`. Sono fixture e valori sintetici. Questa ricevuta non registra una nuova esecuzione dei test né di un gate.

La prova aggregata esercita due esiti di successo: `run_operation` con risultato intenzionalmente omesso e `run_operation_with_trace_result` con proiezione esplicita. Confronta le span complete di `operation::run_operation` e `operation::logging_phase`, inclusi argomenti/risultati, durata, correlazione e ID distinti. Verifica inoltre gli eventi ordinati restituiti dall'API. L'esecuzione di altre funzioni nel medesimo flusso non equivale alla verifica delle loro span.

## Funzioni revisionate

| Funzione o metodo | Prova e osservazione individuale | Limite residuo; stato dell'inventario |
| --- | --- | --- |
| `run_operation` | La prova aggregata verifica due span e i risultati Trace, inclusa l'omissione esplicita del valore legacy. `operation_context_and_run_spans_record_arguments_results_and_omissions`, `scoped_trace_records_operation_arguments_and_explicit_omissions`, `trace_operation_wrappers_keep_explicit_error_projection`, `trace_progress_uses_event_counts_and_preserves_each_progress_record`, `minimal_events_capture_phase_progress_and_error_category_without_message`, `success_reports_ordered_progress_and_one_terminal_event`, `failure_keeps_machine_code_separate_from_italian_message` e `trace_records_cancelled_operation_event_history` coprono ulteriori rami. | La prova aggregata non prova fallimento o cancellazione. I test unitari non coprono ogni categoria di errore, interleaving concorrente o fallimento delle API di logging, le cui `Result` sono ignorate nel wrapper. Nessuna promozione di stato. |
| `run_operation_with_trace_result` | La prova aggregata esercita la proiezione su successo (`17_u64`) e controlla il valore nel risultato della span; `trace_records_projected_success_result_and_redacts_known_secret` verifica proiezione sensibile e ordine degli eventi. | Il batch non verifica errore/cancellazione attraverso questo wrapper né una proiezione che fallisce (il tipo del proiettore non restituisce `Result`). Il proiettore è percorso solo con sessione Trace attiva e successo. Nessuna promozione di stato. |
| `trace_operation_events` | Invocata dalla costruzione del risultato della span; la prova aggregata confronta esattamente eventi `started`, `progress` e `succeeded`. `trace_records_cancelled_operation_event_history` verifica anche la serializzazione degli eventi di annullamento; i test d'errore verificano la proiezione redatta della categoria e del messaggio. | Non ogni variante di evento e fase è confrontata in ogni ramo; il batch aggregato non include errore né annullamento. Nessuna promozione di stato. |
| `logging_phase` | Due span sono verificate esplicitamente dal batch, entrambe per `Processing`, con argomento e risultato attesi. | `Preparing` e `Finalizing` non sono verificati da questo batch; l'evento sintetico di fase non qualifica da solo tutte le traduzioni. Nessuna promozione di stato. |
| `OperationContext::set_phase` | Nel batch imposta `Processing`; il successivo evento pubblico porta tale fase. `operation_context_and_run_spans_record_arguments_results_and_omissions` controlla anche argomenti e risultato della span. | Il batch non esercita tutte le fasi né transizioni multiple. Nessuna promozione di stato. |
| `OperationContext::report_progress` | Il batch produce `2/3` e verifica l'evento nell'ordine; il test unitario del context controlla gli argomenti/result span. `trace_progress_uses_event_counts_and_preserves_each_progress_record` controlla tre record distinti. | Il batch non esplora `total: None`, più fasi o progressi concorrenti. Nessuna promozione di stato. |
| `OperationContext::is_cancelled` | Chiamato al termine del percorso di successo nel batch. I test del context e `trace_records_cancelled_operation_event_history` verificano il risultato di controllo; quest'ultimo lo esercita dopo una richiesta di annullamento. | Il batch aggregato non asserisce la span di questo metodo; le fixture non verificano annullamento durante lavoro bloccante o concorrenza. Nessuna promozione di stato. |
| `CancellationToken::is_cancelled` | Chiamato per gli argomenti iniziali e al controllo terminale del flusso aggregato. `cancellation_token_spans_record_transitions_and_results` confronta direttamente span false/true. | Il batch aggregato non asserisce la span del token; l'ordine relaxed non è una prova di sincronizzazione concorrente oltre il contratto dei test. Nessuna promozione di stato. |
| `CancellationToken::cancel` | Non chiamato dal batch aggregato. `cancellation_token_spans_record_transitions_and_results`, `cancellation_stops_at_a_safe_point_without_success_event` e `trace_records_cancelled_operation_event_history` verificano richiesta, osservazione e terminale cancellato con token sintetico. | Non dimostra la risposta di una callback bloccata né l'interruzione forzata. Nessuna promozione di stato. |
| `OperationError::{new, new_with_trace_projection, new_secret, code, message, trace_message_projection}` e `Display::fmt` | Non attraversati dal batch aggregato, che ha solo successi. Test unitari verificano identità/display, classificazione Trace, omissione del segreto e proiezione errore preservata; `minimal_events_capture_phase_progress_and_error_category_without_message` controlla la separazione del messaggio nel livello Eventi. | Non tutte le categorie e provenienze d'errore sono prodotte dal ciclo aggregato; il test del proiettore tipizzato non dimostra che ogni chiamante assegni correttamente la classificazione. Nessuna promozione di stato. |

`OperationRun`, `OperationOutcome`, `OperationEvent` e `OperationPhase` sono tipi di dati, non funzioni autonome: i controlli sopra verificano i casi elencati senza attribuire copertura a varianti non osservate. Le closure `action` e `project_result` sono input del chiamante; il batch verifica l'esito della closure sintetica ma non crea span per il suo corpo. `Activity` e le operazioni di `Session` appartengono al confine di logging e non sono revisionate qui.

## Esito e limiti

La revisione è circoscritta alle funzioni elencate e alle prove nominate. Non attesta la copertura dell'intero modulo, delle chiamate di produzione, delle combinazioni concorrenti, dell'integrazione GUI o del ciclo su piattaforme diverse da Linux. Gli stati individuali di `docs/process/log-inventory-review.json` non sono stati modificati: l'associazione di prove a una funzione resta manuale e nessuno stato è stato promosso automaticamente a `covered`.

Successivamente, con gli stessi hash sopra, `cargo test -p sanikey-core --test
trace_operation_lifecycle -- --quiet` è passato con una prova sintetica. Gli
altri test unitari nominati non sono stati rieseguiti in questa verifica.
