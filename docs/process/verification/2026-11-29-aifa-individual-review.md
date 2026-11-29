# Revisione individuale del modulo AIFA — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Perimetro e riferimento

Revisione circoscritta alle funzioni per cui i test nominati verificano la
chiamata Trace individuale: argomenti, risultato, correlazione `call_id` e
`duration_ms`. Non attribuisco copertura alle altre funzioni solo perché
eseguite nello stesso flusso o perché contengono `trace_aifa_call!`.

Riferimento Git: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Il working tree
era già modificato. La revisione riguarda `crates/sanikey-core/src/aifa.rs`.
Gli ID qui sotto sono stati convertiti in identificatori opachi. Il comando è terminato
con successo. L’inventario è sintattico; la ricevuta non modifica né promuove
stati nel manifest.

## Prove individuali

| ID | Funzione | Test e caso verificato |
| --- | --- | --- |
| `T000633` | `AifaClient::default` | `aifa_client_constructors_have_nested_trace_spans_and_representable_results`: ingresso e uscita correlata, durata numerica, parent `new` annidato e risultato che rappresenta endpoint/configurazione e omissione del trasporto. |
| `T000635` | `AifaClient::new` | Stesso test: costruzione diretta e annidata; ID distinti, argomenti rappresentati e risultato controllato per endpoint e componente omesso. |
| `T000641` | `AifaClient::get_json` | `aifa_get_json_wrapper_and_request_seam_have_distinct_correlated_spans_without_network`: URL sintetico esatto, esito `unavailable` e payload nullo; `assert_trace_span` richiede uscita correlata e durata. URL con schema non supportato, nessuna connessione. |
| `T000643` | `AifaClient::get_json_with_request` | Stesso test: URL e callback seam distinti, span figlia e risultato di errore sintetico controllato; callback non rappresentabile omessa. `aifa_json_request_errors_trace_http_status_and_transport_without_network` controlla inoltre risposte HTTP 503 e errore transport sintetico. |
| `T000593` | `confirm_aifa_candidate` | `safe_synthetic_confirmation_and_persistence_trace_complete_calls`: argomenti medication/candidate e riferimento prodotto confrontati con i valori attesi; span radice, ID, risultato e durata. |
| `T000595` | `confirm_aifa_candidate_impl` | Stesso test: span figlia correlata, gli stessi argomenti esatti e risultato reference atteso. |
| `T000597` | `medication_fingerprint` | Stesso test: input medication esatto e fingerprint atteso nel risultato correlato. |
| `T000599` | `medication_fingerprint_impl` | Stesso test: input e fingerprint verificati nella span figlia della conferma. |
| `T000601` | `write_confirmed_references` | Stesso test: directory, lista reference ed esclusioni esatte; path di output atteso, ID correlato e durata. Fixture filesystem temporanea sintetica. |
| `T000603` | `write_confirmed_references_impl` | Stesso test: argomenti e path risultante confrontati; relazione figlia verificata. |
| `T000614` | `write_confirmed_references_unlocked` | Stesso test: directory, references ed exclusions esatti e path risultante confrontato. |
| `T000616` | `write_confirmed_references_unlocked_impl` | Stesso test: gli stessi argomenti e path, con parent e uscita correlati. |
| `T000623` | `write_file_atomically` | Stesso test: directory, target e contenuto TOML esatti; risultato `()` e correlazione col writer. |
| `T000625` | `write_file_atomically_impl` | Stesso test: stessi input, risultato e relazione parent/figlio verificati. |
| `T000627` | `create_private_temp_file` | Stesso test: directory in input, risultato temporaneo confrontato col contratto del path e handle esplicitamente omesso come componente esterno. |
| `T000629` | `create_private_temp_file_impl` | Stesso test: input esatto, path temporaneo e omissione dell’handle verificati; uscita correlata. |
| `T000606` | `update_confirmed_reference` | `safe_synthetic_confirmation_and_persistence_trace_complete_calls`: sei argomenti (directory, medication ID, fingerprint atteso, reference/esclusione attese, decisione) confrontati; risultato aggiornato, ID e durata verificati. |
| `T000664` | `download_confirmed_leaflets_with` | `synthetic_confirmed_download_trace_covers_success_and_preserved_fetch_failure`: argomenti root/reference/options, risultato dei due documenti scaricati e caso di errore fetch preservato; una uscita per ID e durata. Rete sostituita da callback sintetica. |
| `T000666` | `download_confirmed_leaflets_with_impl` | Stesso test: span figlia, root e references esatti e risultato proiettato per successo e fallimento. |
| `T000668` | `fetch_leaflet_documents_with` | Stesso test: URL FI/RCP e input reference confrontati, esiti sintetici controllati e correlazione/durata della chiamata. |
| `T000670` | `fetch_leaflet_documents_with_impl` | Stesso test: argomenti uguali al wrapper, risultato e ID correlato verificati. |
| `T000672` | `leaflet_document_url` | Stesso test: reference e tipo FI/RCP verificati; URL sintetico atteso nel risultato e span figlia correlata. |
| `T000684` | `write_temporary` | Stesso test: path e byte PDF sintetici in ingresso, file scritto e risultato di successo verificati nella span. |
| `T000686` | `write_temporary_impl` | Stesso test: input del wrapper replicato e risultato correlato verificato. |
| `T000688` | `write_download_dates` | Stesso test: manifest path e date di download attese in ingresso, risultato di scrittura e ID verificati. |
| `T000690` | `write_download_dates_impl` | Stesso test: input identico al wrapper e risultato/uscita correlati. |
| `T000655` | `leaflet_download_dates` | `leaflet_dates_and_cached_documents_trace_inputs_results_and_children`: build root e manifest path esatti, date valide restituite e durata/ID verificati. |
| `T000657` | `leaflet_download_dates_impl` | Stesso test: manifest path e contenuto sintetico esatti, date risultanti e parent/ID correlati. |
| `T000660` | `local_leaflet_documents` | Stesso test: root e medication ID esatti, entrambi i path PDF in cache nel risultato. |
| `T000662` | `local_leaflet_documents_impl` | Stesso test: input identico al wrapper e gli stessi path risultanti, con ID figlio correlato. |
| `T000700` | `lookup_candidate_search_with_classification` | `safe_synthetic_lookup_pipeline_traces_inputs_results_and_parent_calls`: medication e query esatte; closure fetch omessa e trasporto esterno indicato; risultato exact/review e correlazione root verificati. Nessun servizio AIFA. |
| `T000702` | `lookup_candidate_search_with_impl` | Stesso test: argomenti confrontati, query codificata verificata nella chiamata figlia `encode_query`, risultato ricerca e relazione col parent verificati. |
| `T000704` | `candidates_from_payload` | Stesso test: payload JSON sintetico esatto e candidati proiettati attesi nel risultato. |
| `T000706` | `candidates_from_payload_impl` | Stesso test: input payload e risultato identici a quelli attesi, correlati al wrapper. |
| `T000732` | `encode_query` | Stesso test: query con spazi, simboli e percento esatta, encoding URL atteso e span figlia con ID/durata. |
| `T000708` | `json_string` | `safe_aifa_string_parser_helpers_trace_exact_inputs_and_results`: input JSON e stringa normalizzata attesi, risultato Trace e ID univoco; helper richiede durata. |
| `T000710` | `optional_string` | Stesso test: stringa con spazi iniziali/finali e risultato trim esatto. |
| `T000712` | `string_array` | Stesso test: array misto con valori vuoti/non-stringa e risultato `['FI', 'RCP']` esatto. |
| `T000714` | `ordered_candidates` | `synthetic_candidate_scoring_traces_exact_and_review_candidates_individually`: elenco in input e ordine exact/review in uscita confrontati; input, ID e durata verificati. |
| `T000716` | `candidate_mismatches` | Stesso test: candidato exact e review e medication in input; rispettivamente mismatch vuoti e tre mismatch attesi, span correlate. |
| `T000718` | `active_ingredients_match` | Stesso test: candidato e medication confrontati; risultati `true` per esatto e `false` per non corrispondente, con span figlie correlate. |
| `T000720` | `active_ingredient_components` | Stesso test: stringa esatta, componenti attivi risultanti e parent span verificati per entrambi i candidati. |
| `T000722` | `candidate_is_plausible` | Stesso test: candidato review con mismatch e medication esatti, risultato `true` e correlazione parent/figlie. |
| `T000724` | `commercial_names_match` | Stesso test: entrambi i nomi in input e risultato `true`; normalization figlia verificata separatamente. |
| `T000726` | `normalized_text` | Stesso test: due invocazioni con stesso input, due ID distinti, un’unica uscita ciascuna, durata e testo normalizzato atteso. |
| `T000728` | `form_stems` | Stesso test: `compresse` in input e stem `compress` in uscita, span correlata e durata. |
| `T000730` | `dose_signatures` | Stesso test: `20 mg` in input e firma `[['20', 'mg']]` in uscita, span correlata e durata. |

I test helper `assert_trace_span`, `child_trace_span` e `trace_span_for_argument`
controllano rispettivamente ID, uscita correlata e durata numerica; dove
necessario la tabella richiama anche le asserzioni esplicite su argomenti,
risultati e parent. I test sotto `cfg(test)` e le closure fornite come seam non
sono funzioni di produzione coperte da questa tabella.

## Esecuzione e limiti

- `cargo test --offline -p sanikey-core aifa::tests`: exit 0; 35 passati, 0
  falliti, 0 ignorati. Nessun gate completo eseguito.
- Le chiamate esterne sono simulate: non è stata contattata l’API AIFA; PDF,
  payload e filesystem sono sintetici. Il risultato non qualifica rete, servizio
  reale, filesystem concorrente o comportamento multi-piattaforma.
- La revisione non copre tutte le funzioni di `aifa.rs`, tutte le varianti di
  errore, i byte non rappresentabili o gli interni di `ureq`/filesystem.
  Esecuzione nello stesso flusso, macro presente o sola span osservata non sono
  stati sufficienti per includere una funzione.
- `docs/process/log-inventory-review.json`, archivio delle revisioni e ledger
  non sono stati modificati. La ricevuta documenta evidenza, non promuove voci
  automaticamente a `covered`.
