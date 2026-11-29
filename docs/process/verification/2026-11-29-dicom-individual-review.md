# Revisione individuale delle funzioni DICOM — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Riferimento e prove

- Commit presente durante la revisione: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
- `crates/sanikey-core/src/dicom.rs`, SHA-256: `[impronta rimossa]`.
- `crates/sanikey-core/src/dicom/tests.rs`, SHA-256: `[impronta rimossa]`.
- `crates/sanikey-core/tests/trace_dicom_media.rs`, SHA-256: `[impronta rimossa]`.
- I file sono modificati localmente rispetto al commit indicato; gli hash identificano i contenuti esaminati.
- `cargo xtask log-inventory`: exit 0. Gli ID sotto sono gli ordinali prodotti dall'inventory per `dicom.rs` al suo SHA corrente; un ordinal identifica un elemento sintattico, non prova copertura.
- `cargo test -p sanikey-core --lib dicom::tests -- --quiet`: 34 passed, 0 failed, 0 ignored.
- `cargo test -p sanikey-core --test trace_dicom_media -- --quiet`: 1 passed.

Le fixture sono sintetiche e create nei temporanei dei test. Il helper `function_span` richiede un singolo ingresso, un'uscita `returned` con lo stesso `call_id` e una `duration_ms` numerica. Per ogni riga, la descrizione indica anche le asserzioni esplicite sugli argomenti e sull'output; l'esecuzione incidentale di altre funzioni nel medesimo flusso non è conteggiata.

## Funzioni verificate

Gli ID opachi identificano le voci della tabella nel registro.

| ID | Funzione | Test e asserzioni effettive | Limiti della prova |
| --- | --- | --- | --- |
| `T001284` | `catalog_dicom_studies` | `synthetic_trace_records_catalog_arguments_grouping_fallback_and_span` confronta persona, percorsi e documenti in ingresso e l'intera lista risultante; verifica ID correlato e durata tramite `function_span`. `synthetic_trace_catalogs_offline_viewers_and_traces_recursive_filters` verifica inoltre le relazioni parent/child e il catalogo con viewer sintetici. | Non copre tutte le combinazioni di tag, contenitori o errori di filesystem/parser. |
| `T001286` | `prepare_dicom_media` | `synthetic_trace_records_dicom_boundaries_and_events_omit_private_details` confronta argomenti, media risultanti e correlazione; `synthetic_trace_projects_media_operation_errors_and_correlates_children` verifica gli argomenti e l'errore proiettato/redatto. `trace_dicom_media::dicom_media_copy_traces_paths_result_call_ids_duration_and_binary_omission` controlla inoltre copia, output e byte sintetici preservati. | Non qualifica supporti clinici, USB, decoder o ogni variante di generazione DICOMDIR. |
| `T001317` | `generate_dicom_previews` | Il test dei confini DICOM confronta tutti gli argomenti e le anteprime prodotte; il test d'errore verifica la proiezione fallita; `trace_redacts_secret_in_preview_warning_without_changing_the_warning` controlla che l'avviso applicativo resti invariato mentre Trace redige il percorso. | Immagini e warning sono sintetici; non qualifica decoder DICOM o resa diagnostica. |
| `T001319` | `is_dicom_support` | `synthetic_trace_catalogs_offline_viewers_and_traces_recursive_filters` confronta il `DocumentRecord` in ingresso e il booleano risultante, con call ID correlato e durata controllati dal helper. | Un supporto e i relativi casi sintetici del test; non è un inventario esaustivo dei formati. |
| `T001321` | `fallback_study` | `synthetic_trace_records_catalog_arguments_grouping_fallback_and_span` confronta documento e warning in ingresso e lo studio fallback in uscita; il helper verifica correlazione e durata. | Un caso sintetico di metadati illeggibili. |
| `T001323` | `read_dicom_metadata` | `synthetic_trace_records_complete_dicom_helper_calls` confronta percorso, omissione esplicita del dataset esterno e limite di lettura, oltre ai metadati risultanti; `read_dicom_metadata_trace_redacts_secret_dataset_text` verifica la redazione del testo classificato. | Non forza ogni errore parser, tag assente o encoding di dataset. |
| `T001327` | `element_text` | `dicomdir_trace_distinguishes_open_and_sequence_outcomes_while_events_stay_terse` individua la span per ciascun tag, controlla il tag, l'omissione dell'oggetto esterno, il valore atteso, parent/call ID, esito e durata. | Quattro tag su una fixture DICOMDIR riuscita; l'oggetto non è serializzato né verificato byte per byte. |
| `T001329` | `normalize_date` | `synthetic_trace_records_complete_dicom_helper_calls` confronta input e risultato proiettati e verifica call ID/durata. | Un valore data invalido classificato; non prova la matrice delle date valide e invalide. |
| `T001331` | `study_id` | Lo stesso test confronta patient ID e UID con l'hash SHA-256 atteso e la proiezione risultante; call ID/durata sono controllati dal helper. | Un solo patient ID e UID sintetici. |
| `T001333` | `staging_root` | Lo stesso test confronta percorso e container ID con la directory di staging attesa, compresi call ID/durata. | Un solo percorso sintetico; non copre ogni forma non canonica o path non UTF-8. |
| `T001335` | `discover_viewers` | `synthetic_trace_catalogs_offline_viewers_and_traces_recursive_filters` confronta persona, percorsi e root; verifica viewer HTML scelto, viewer compatibili, ID e parent/child. | La fixture include viewer IHE, fallback, viewer esterno ed escluso; non esaurisce tutte le regole e le gerarchie. |
| `T001337` | `viewer_is_offline_compatible` | Lo stesso test controlla percorso e contenuto sintetico per viewer offline/esterno e i booleani; il caso file assente controlla omissione del contenuto, argomento e risultato. Il helper verifica call ID/durata. | Sonda le stringhe esterne incluse nella fixture; non prova tutte le varianti JavaScript o errori di lettura. |
| `T001343` | `collect_files` | Il test dei viewer confronta `directory`, lista iniziale e percorsi raccolti; `collect_files_trace_records_file_as_directory_read_error` confronta argomenti e output senza aggiunte. | Fixture directory/file sintetiche, senza errori concorrenti durante la traversata. |
| `T001347` | `collect_files_recursive` | Il test directory come file verifica root, directory, lunghezza iniziale, errore e output invariato; il test dei viewer confronta percorsi aggiunti nelle directory attraversate. Il helper verifica call ID/durata. | Non forza fallimenti di `DirEntry::file_type` o errori transitori. |
| `T001355` | `is_dicom_instance_path` | `synthetic_trace_records_complete_dicom_helper_calls` verifica il marker valido; `is_dicom_instance_path_traces_success_missing_and_invalid_markers` verifica path, output e correlazione per marker valido/errato, file assente e buffer corto. | Nessun path non UTF-8 e nessun errore di seek/lettura distinto da file assente o corto. |
| `T001360` | `is_excluded_path` | Il test dei viewer confronta per ciascun percorso path/root ed esito atteso, collegando le span a `discover_viewers`; il helper controlla durata e correlazione. | Cinque path sintetici e una regola glob; non tutte le regole di esclusione. |
| `T001362` | `viewer_priority` | `synthetic_trace_records_complete_dicom_helper_calls` verifica root e path IHE con priorità attesa, call ID e durata. | Un solo ranking. |
| `T001364` | `viewer_root` | Lo stesso test verifica i nomi e la classificazione secret degli argomenti percorso, l'omissione intenzionale del risultato e call ID/durata. | L'omissione è il contratto Trace osservato; non è prova di serializzazione del percorso. |
| `T001366` | `is_executable_or_installer` | Lo stesso test confronta il path sintetico `.EXE` e il risultato `true`, con call ID/durata. | Un'estensione e un esito positivi; non l'intero insieme di estensioni/piattaforme. |
| `T001368` | `validate_dicomdir` | `synthetic_trace_validates_dicomdir_image_references_and_rejections` confronta path, root e omissione della sequenza binaria con gli esiti validi, traversal e target mancante; il helper controlla call ID/durata. | Tre fixture sintetiche; non valida DICOMDIR reali o ogni tipo di record. |
| `T001370` | `copy_file` | Il test d'integrazione media confronta source, target, omissione dei byte e risultato con dimensione copiata. `copy_file_missing_source_traces_warning_and_failure_result` verifica il ramo fallito e l'avviso; entrambi controllano correlazione e durata. | File sintetici, senza race o errori di scrittura del target forzati. |
| `T001372` | `reset_directory` | `synthetic_trace_records_directory_reset_and_manifest_success_and_failure` confronta il percorso e l'esito `ok`; il test degli errori media controlla anche esito fallito e span figlia. | Un reset riuscito di directory e un errore di filesystem sintetico; non tutti i tipi filesystem. |
| `T001374` | `filesystem_error` | I test manifest/media controllano message, path e dettagli I/O rappresentabili con errore proiettato; verificano legame parent/child, call ID e durata. | Errori I/O indotti dal filesystem locale sintetico; non ogni `ErrorKind` o piattaforma. |
| `T001377` | `write_json_manifest` | Il test reset/manifest confronta percorso, valore, byte JSON serializzati e lunghezza proiettata nel successo; nel fallimento confronta input, codice/messaggio e omissione della lunghezza. | Valori JSON sintetici e directory locale; nessun errore di serializzazione del `serde_json::Value`. |
| `T001379` | `short_digest` | `short_digest_and_preview_html_trace_inputs_outputs_and_correlation` confronta proiezione input e digest atteso per UTF-8 e byte non UTF-8, con ID/durata. | Due input fissati; non prova collisioni o ogni dimensione. |
| `T001382` | `preview_html` | Lo stesso test confronta la lista immagini in ingresso e l'HTML proiettato, oltre a contenuti essenziali e call ID/durata. | Un solo data URI sintetico; non è una qualifica del browser. |
| `T001384` | `coalesce_and_link` | `coalesce_trace_captures_merged_values_and_append_unique_calls` confronta lista iniziale e studio risultante, campi aggregati e call ID/durata. | Due studi sintetici con lo stesso ID; non tutte le collisioni o combinazioni di campi. |
| `T001386` | `append_unique` | Lo stesso test verifica input target/source e lunghezze per tre invocazioni, output e conteggi, parent/child, call ID e durata. | Tre liste sintetiche; non prova ogni tipo `T` o dimensione. |

## Elementi esclusi e limiti generali

`studies_from_dicomdir` non è elencata: i test controllano stati e risultati del parser, ma non confrontano gli argomenti Trace della funzione. `generate_dicom_media_index` non è elencata perché nel batch esaminato non ho trovato un confronto diretto della sua span. `pixel_decoder_boundary` è una span locale senza funzione Rust autonoma nell'inventory; il test verifica input/output omessi e il collegamento, ma non le assegno un ID funzione.

I test DICOM verificano i casi nominati e le span elencate, non tutte le funzioni del modulo, tutte le diramazioni, decoder reali, dati clinici, USB o qualifiche Windows/macOS. Il ledger/inventory non è stato modificato e nessuno stato è promosso automaticamente; l'appartenenza di una funzione allo stesso flusso o lotto non è usata come evidenza.
