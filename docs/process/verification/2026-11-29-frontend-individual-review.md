# Revisione individuale delle funzioni Trace frontend — 2026-11-29

## Riferimento e prove eseguite

- Commit di base: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
- `crates/sanikey-core/src/frontend.rs`, SHA-256: `022eaf202afa517e1a4b56c075080ce86cd182f2665906f21d808cfbaba8a49c`.
- `crates/sanikey-core/src/frontend/tests.rs`, SHA-256: `a9c29d67838ed278e0f142a5fbcf3d7cdaa8d69c4c4d052ac96e0df94ab36f2d`.
- `crates/sanikey-core/tests/trace_frontend_build.rs`, SHA-256: `9b275a7866dfd8cadcdcd87e97af94aba4fa58425e32a44af88f5ef05c29751f`.
- I sorgenti e i test hanno modifiche locali rispetto al commit di base; gli hash identificano i contenuti revisionati.
- `cargo xtask log-inventory`: exit 0. Gli ID sotto sono quelli generati per l'hash sorgente indicato; sono identificatori sintattici, non valutazioni automatiche di copertura.
- `cargo test -p sanikey-core --lib frontend::tests -- --nocapture`: 14 passed, 0 failed, 1 ignored (richiede Chromium).
- `cargo test -p sanikey-core --test trace_frontend_build -- --nocapture`: 1 passed.

Le prove usano fixture sintetiche. I test unitari richiamano `function_span`, che richiede un singolo ingresso, un'uscita correlata dallo stesso `call_id`, `outcome = returned` e una `duration_ms` numerica; poi confrontano gli argomenti e il risultato rappresentabili. Il test aggregato definisce le stesse verifiche in `assert_span` per le due span osservate nel flusso di build. L'esito di queste suite non qualifica browser, filesystem concorrente o piattaforme diverse da Linux.

## Funzioni individualmente dimostrate

| ID inventory (tutti con source SHA `022eaf202afa517e1a4b56c075080ce86cd182f2665906f21d808cfbaba8a49c`) | Funzione | Evidenza esplicita e limiti |
| --- | --- | --- |
| `:13` | `person_trace` | `synthetic_trace_records_person_projection_arguments_result_and_duration` confronta proiezione completa in ingresso e uscita; include campi persona/UI/ricerca/ingestione e percorso. Non prova ogni combinazione possibile dei campi. |
| `:17` | `frontend_result_trace` | `synthetic_trace_records_frontend_result_success_and_redacted_error` confronta i percorsi del successo e la proiezione dell'errore, inclusa la redazione; il helper verifica call ID, durata ed esito di ritorno per entrambi. Non copre tutte le categorie o provenienze d'errore. |
| `:22` | `trace_operation_result` | `synthetic_trace_records_operation_result_and_marks_generic_success_value_omitted` confronta gli esiti successo/errore, il valore generico omesso nel successo e il messaggio classificato nell'errore; verifica call ID correlato e durata. Non copre tutte le categorie di errore. |
| `:27` | `build_frontend` | `trace_frontend_build::frontend_build_traces_complete_person_paths_and_observed_image_bytes` confronta input persona e risultato con tutti i percorsi attesi, nonché call ID e durata; controlla il file indice e i byte sintetici dello sfondo copiato. `failed_frontend_build_trace_preserves_error_code_and_redacted_message` verifica anche il ramo di fallimento e la redazione. La prova integrata non esercita tutti i rami di scrittura né qualifica browser o chiamate reali. |
| `:29` | `render_template` | `synthetic_trace_records_complete_render_and_escape_calls` confronta template e sostituzioni (con valore classificato) con l'output; verifica call ID/durata e che il segreto sintetico non compaia nel log. Il caso non esaurisce combinazioni di template e sostituzioni. |
| `:31` | `escape_html` | Lo stesso test confronta input e output di escape per caratteri HTML sintetici e verifica call ID/durata e redazione del valore classificato. Non è una prova esaustiva di tutte le stringhe Unicode. |
| `:33` | `create_directory` | `synthetic_trace_records_complete_frontend_file_operation_calls` confronta percorso, esito riuscito, call ID e durata, e controlla la directory creata. `failed_frontend_build_trace_preserves_error_code_and_redacted_message` controlla l'esito fallito annidato quando il percorso è bloccato da un file. |
| `:35` | `write_text` | Il test delle operazioni file confronta percorso e testo classificato con l'esito riuscito, verifica i contenuti scritti e call ID/durata. Non forza un errore di scrittura. |
| `:37` | `write_bytes` | Il test delle operazioni file confronta percorso e byte sintetici con l'esito riuscito, verifica il file e call ID/durata. Non forza un errore di scrittura. |
| `:39` | `trace_frontend_bytes` | `synthetic_trace_records_frontend_text_and_binary_bytes` confronta proiezioni UTF-8, binarie non valide e contenuto classificato, inclusa l'omissione del segreto; il helper verifica call ID e durata per ogni invocazione verificata. |
| `:43` | `copy_file` | Il test delle operazioni file confronta sorgente/destinazione, dimensione e contenuto osservato dopo la copia, call ID/durata; verifica inoltre errore di copia e omissione del contenuto destinazione quando la copia fallisce. Il contenuto è letto dopo `fs::copy`: un writer concorrente potrebbe modificarlo prima della lettura. La prova integrata verifica anche la copia dello sfondo. |
| `:49` | `filesystem_error` | Il test delle operazioni file confronta contesto, percorso redatto, tipo e messaggio sintetici dell'errore I/O, risultato proiettato, call ID e durata. Copre `NotFound`, non tutte le varianti `std::io::Error`. |

Nel flusso aggregato sono anche controllati alcuni legami `parent_call_id` per `person_trace`, `frontend_result_trace`, `trace_frontend_bytes` e `write_bytes`. La prova di build verifica che gli ID di `build_frontend` e `copy_file` siano distinti, ma non asserisce il loro rapporto parent/child. L'esecuzione di altre funzioni interne durante il build non viene conteggiata come prova delle loro span senza confronti espliciti di ingresso, uscita e correlazione.

La macro `trace_frontend_call` (ID `:12`) non è una funzione Rust con span individuale e non è inclusa come funzione dimostrata. I macro-invocation, le closure e gli altri elementi sintattici del file non ereditano copertura dalla verifica delle funzioni elencate.

## Esito e limiti

Questa revisione associa evidenza solo ai dodici simboli sopra elencati e agli ID derivati dall'hash corrente di `frontend.rs`. Non modifica `docs/process/log-inventory-review.json`, non promuove stati, e non attesta la copertura del modulo, dei macro, delle combinazioni di errore non esercitate, delle operazioni concorrenti, dell'integrazione GUI o di sistemi non Linux. Il test Chromium resta ignorato in questo batch.
