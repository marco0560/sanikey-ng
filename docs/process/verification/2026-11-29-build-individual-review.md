# Revisione individuale delle funzioni Trace build — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Riferimenti e metodo

Commit di base: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Il working tree era
già modificato. Non ho cambiato sorgenti Rust, manifest, archivio o ledger;
questa ricevuta è l'unico file creato.

`cargo xtask log-inventory` è terminato con exit 0. Gli ID qui riportati sono
stati estratti dall'inventario generato, non stimati dai diff. Il generatore
esclude `build/tests.rs` e le integrazioni: questi file sono prove, non voci
di produzione. Le tabelle distinguono le voci di `build.rs` e `database.rs`;
le rispettive prove sono in `build/tests.rs` e `trace_database_build.rs`.

Gli ID non implicano copertura. In particolare, l'esecuzione di una build
funzionale in un test non dimostra da sola che la sua span Trace abbia input,
risultato, correlazione e durata verificati.

## Span con input, risultato, call ID e durata verificati

Il test `traced_build_document_helpers_capture_complete_inputs_and_results`
usa `assert_complete_trace_call`: per ciascuna chiamata cerca gli argomenti
esatti, richiede `call_id` numerico, un'uscita correlata con esito
`returned` e durata numerica, quindi confronta il risultato rappresentato.
Fixture e contenuti sono sintetici.

| ID inventory (`build.rs`), ordinale | Funzione | Caso e limiti della prova |
| ---: | --- | --- |
| `T000770` | `deduplicate_documents` | Tre documenti con ID ripetuto: confronta lista e proiezione dei percorsi prima e dopo, conservando il primo duplicato. Non copre ogni criterio o combinazione di duplicati. |
| `T000799` | `empty_extraction` | Documento sintetico e avvisi specificati; risultato `ExtractedText` confrontato esattamente. Non copre altri tipi di warning o pagine. |
| `T000815` | `cache_identity` | Identità confrontata campo per campo per un solo documento sintetico. Non copre varianti di origine, contenitore o percorso. |
| `T000811` | `extraction_cache_entry` | Campi della voce cache e testo/pagine sintetici confrontati esattamente. È un solo schema e un singolo documento valido. |
| `T000809` | `cached_extracted_text` | Voce valida e documento corrispondente; il risultato estratto è confrontato esattamente. I rifiuti per identità non corrispondente non sono asseriti in questo test Trace. |
| `T000807` | `read_extraction_cache` | Percorso sintetico e mappa JSON valida attesi esattamente. Non verifica qui cache mancante, illeggibile o malformata. |

La fixture copre questi sei simboli individualmente, non tutte le funzioni
eseguite dalla pipeline di build né tutti i rami delle funzioni elencate.

## Span asserite solo in parte

Queste funzioni hanno test Trace pertinenti, ma le asserzioni non soddisfano
tutti i controlli input/risultato/correlazione/durata. Non le considero
dimostrate integralmente.

| ID inventory (`build.rs`), ordinale | Funzione | Evidenza effettiva e lacune |
| ---: | --- | --- |
| `T000843` | `collect_files` | `collect_files_trace_distinguishes_before_and_after_output_state` verifica stato iniziale, aggiunte, ricostruzione dell'output e call ID delle chiamate ricorsive. I test per errore root, percorso non UTF-8 e livello Events verificano rami specifici. Nessuno confronta durata numerica; l'argomento root e il risultato completo non sono confrontati con un valore esatto in tutti i frame. |
| `T000772` | `extract_document_text_for_cli` | In `cli_build_adapters_trace_batch_results_cache_and_temporary_cleanup`, il primo ingresso e la sua uscita sono correlati; outcome e durata sono controllati e il risultato contiene il testo sintetico atteso. Gli argomenti in ingresso non sono confrontati. |
| `T000774` | `preflight_document_for_cli` | La stessa fixture correla il primo ingresso con l'uscita e controlla outcome, durata e sottostringhe `Ok(` / `[]`. Non confronta argomenti e risultato completo. |
| `T000793` | `load_cached_extracted_text` | La fixture verifica il testo di una cache valida e la presenza di risultati per documento stale e cache indisponibile. Solo la prima chiamata scelta dal helper è correlata a un ingresso e controllata per durata; i due errori non sono associati individualmente a input, call ID e durata. |
| `T000776` | `with_temporary_cli_person` | Cinque uscite sono contate; si verificano esito dell'operazione/cleanup, percorso restituito e rimozione. Non si correlano le uscite agli ingressi tramite `call_id` e non si controlla la durata. La callback è dichiarata omessa come tipo non supportato; non sono forzati fallimento della creazione, errore dell'orologio o panic della callback. |
| `T000762` | `build_patient` | I test di wrapper verificano la redazione di un errore sintetico e la presenza della span a livello Trace, con assenza a livello Events. Non confrontano input/result esatti né correlano call ID/durata. I test funzionali di cache e osservazioni non asseriscono questi campi Trace. |
| `T000764` | `build_all` | Come `build_patient`: è verificato un errore sintetico con segreto omesso e la presenza per livello, ma non input/result esatti, call ID correlato o durata. L'ordine, il recupero e il preflight sono prove funzionali separate, non prove individuali della span. |
| `T000768` | `load_person_parameter_rules` | `public_build_traces_record_synthetic_inputs_and_results_only_at_trace_level` verifica che il nome compaia nel log in un flusso con regole TOML invalide. Non estrae ingresso/uscita né controlla risultato, call ID o durata. |
| `T000862` | `build_error` | `build_error_trace_redacts_secret_like_debug_text_without_changing_error` controlla il messaggio restituito e l'omissione del segreto nel log. Non richiede esplicitamente il nome della span e non asserisce input/result completi, call ID o durata. |

Altri test in `build/tests.rs` verificano risultati funzionali (modalità
incrementale, deduplicazione, warning, regole invalide e osservazioni), ma non
asseriscono campi delle span Trace; non sono stati usati per promuovere altre
funzioni. Le proiezioni di percorsi non UTF-8 e la redazione dei wrapper
verificano proprietà specifiche dei valori, non la completezza delle span dei
relativi helper.

## Integrazione della build SQLite

`database_build_wrapper_and_implementation_trace_full_inputs_outputs_and_parentage`
confronta gli argomenti e il risultato rappresentato esatti. `assert_span`
richiede ingresso unico, `call_id`, uscita unica correlata, esito `returned` e
durata numerica. Verifica inoltre che `build_database_impl` abbia come padre
`build_database` e che i loro ID siano distinti.

| ID inventory (`database.rs`), ordinale | Funzione | Limite |
| ---: | --- | --- |
| `T001240` | `build_database` | Verificata con metadati, documenti, studi DICOM e testo estratto vuoti; il risultato contiene zero conteggi e il database sintetico esiste. Non prova il popolamento con record né errori SQLite. |
| `T001242` | `build_database_impl` | Stessi input/output e parentage verificati attraverso il wrapper. Il runtime SQLite interno è esplicitamente omesso come componente esterno. |

Questa integrazione riguarda `database.rs`, non aggiunge evidenza alle funzioni
di `build.rs` per semplice appartenenza al flusso.

## Esecuzione e limiti complessivi

- `cargo xtask log-inventory`: exit 0; gli ID riportati corrispondono agli hash
  correnti sopra indicati. Il report temporaneo è stato scritto in `.Temp`.
- `cargo test -p sanikey-core --lib build::tests -- --nocapture`: 21 passed,
  0 failed, 483 filtered out; il runner ha riportato 0,33 s per i test. La
  durata complessiva osservata del comando è stata circa 0,5 s.
- `cargo test -p sanikey-core --test trace_database_build -- --nocapture`:
  1 passed; il runner ha riportato 0,01 s e il comando circa 0,15 s.
- I tempi di censimento, revisione manuale e preparazione della ricevuta non
  sono stati misurati separatamente. Nessun tempo è stimato.
- Fixture sintetiche e test Linux non qualificano build con dati reali,
  programmi esterni, GUI nativa, Windows, macOS o dispositivi USB.
- La revisione documenta le asserzioni presenti e non modifica gli stati nel
  manifest. Gli elementi non dimostrati integralmente restano da valutare; non
  si trasferisce copertura a closure, macro, funzioni vicine o flussi chiamati.
