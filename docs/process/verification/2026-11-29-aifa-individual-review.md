# Revisione individuale del modulo AIFA — 2026-11-29

## Perimetro e riferimento

Revisione circoscritta alle funzioni per cui i test nominati verificano la
chiamata Trace individuale: argomenti, risultato, correlazione `call_id` e
`duration_ms`. Non attribuisco copertura alle altre funzioni solo perché
eseguite nello stesso flusso o perché contengono `trace_aifa_call!`.

Riferimento Git: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Il working tree
era già modificato. SHA-256 corrente di
`crates/sanikey-core/src/aifa.rs`:
`a038188acdf27ce270905b3d43e16db820bc0bc4032fc4baea60b8a82e7d658e`.
Gli ID qui sotto sono quelli emessi da `target/debug/xtask log-inventory`
durante questa revisione e condividono questo SHA. Il comando è terminato
con successo. L’inventario è sintattico; la ricevuta non modifica né promuove
stati nel manifest.

## Prove individuali

| ID | Funzione | Test e caso verificato |
| --- | --- | --- |
| `...:85` | `AifaClient::default` | `aifa_client_constructors_have_nested_trace_spans_and_representable_results`: ingresso e uscita correlata, durata numerica, parent `new` annidato e risultato che rappresenta endpoint/configurazione e omissione del trasporto. |
| `...:87` | `AifaClient::new` | Stesso test: costruzione diretta e annidata; ID distinti, argomenti rappresentati e risultato controllato per endpoint e componente omesso. |
| `...:93` | `AifaClient::get_json` | `aifa_get_json_wrapper_and_request_seam_have_distinct_correlated_spans_without_network`: URL sintetico esatto, esito `unavailable` e payload nullo; `assert_trace_span` richiede uscita correlata e durata. URL con schema non supportato, nessuna connessione. |
| `...:95` | `AifaClient::get_json_with_request` | Stesso test: URL e callback seam distinti, span figlia e risultato di errore sintetico controllato; callback non rappresentabile omessa. `aifa_json_request_errors_trace_http_status_and_transport_without_network` controlla inoltre risposte HTTP 503 e errore transport sintetico. |
| `...:45` | `confirm_aifa_candidate` | `safe_synthetic_confirmation_and_persistence_trace_complete_calls`: argomenti medication/candidate e riferimento prodotto confrontati con i valori attesi; span radice, ID, risultato e durata. |
| `...:47` | `confirm_aifa_candidate_impl` | Stesso test: span figlia correlata, gli stessi argomenti esatti e risultato reference atteso. |
| `...:49` | `medication_fingerprint` | Stesso test: input medication esatto e fingerprint atteso nel risultato correlato. |
| `...:51` | `medication_fingerprint_impl` | Stesso test: input e fingerprint verificati nella span figlia della conferma. |
| `...:53` | `write_confirmed_references` | Stesso test: directory, lista reference ed esclusioni esatte; path di output atteso, ID correlato e durata. Fixture filesystem temporanea sintetica. |
| `...:55` | `write_confirmed_references_impl` | Stesso test: argomenti e path risultante confrontati; relazione figlia verificata. |
| `...:66` | `write_confirmed_references_unlocked` | Stesso test: directory, references ed exclusions esatti e path risultante confrontato. |
| `...:68` | `write_confirmed_references_unlocked_impl` | Stesso test: gli stessi argomenti e path, con parent e uscita correlati. |
| `...:75` | `write_file_atomically` | Stesso test: directory, target e contenuto TOML esatti; risultato `()` e correlazione col writer. |
| `...:77` | `write_file_atomically_impl` | Stesso test: stessi input, risultato e relazione parent/figlio verificati. |
| `...:79` | `create_private_temp_file` | Stesso test: directory in input, risultato temporaneo confrontato col contratto del path e handle esplicitamente omesso come componente esterno. |
| `...:81` | `create_private_temp_file_impl` | Stesso test: input esatto, path temporaneo e omissione dell’handle verificati; uscita correlata. |
| `...:58` | `update_confirmed_reference` | `safe_synthetic_confirmation_and_persistence_trace_complete_calls`: sei argomenti (directory, medication ID, fingerprint atteso, reference/esclusione attese, decisione) confrontati; risultato aggiornato, ID e durata verificati. |
| `...:116` | `download_confirmed_leaflets_with` | `synthetic_confirmed_download_trace_covers_success_and_preserved_fetch_failure`: argomenti root/reference/options, risultato dei due documenti scaricati e caso di errore fetch preservato; una uscita per ID e durata. Rete sostituita da callback sintetica. |
| `...:118` | `download_confirmed_leaflets_with_impl` | Stesso test: span figlia, root e references esatti e risultato proiettato per successo e fallimento. |
| `...:120` | `fetch_leaflet_documents_with` | Stesso test: URL FI/RCP e input reference confrontati, esiti sintetici controllati e correlazione/durata della chiamata. |
| `...:122` | `fetch_leaflet_documents_with_impl` | Stesso test: argomenti uguali al wrapper, risultato e ID correlato verificati. |
| `...:124` | `leaflet_document_url` | Stesso test: reference e tipo FI/RCP verificati; URL sintetico atteso nel risultato e span figlia correlata. |
| `...:136` | `write_temporary` | Stesso test: path e byte PDF sintetici in ingresso, file scritto e risultato di successo verificati nella span. |
| `...:138` | `write_temporary_impl` | Stesso test: input del wrapper replicato e risultato correlato verificato. |
| `...:140` | `write_download_dates` | Stesso test: manifest path e date di download attese in ingresso, risultato di scrittura e ID verificati. |
| `...:142` | `write_download_dates_impl` | Stesso test: input identico al wrapper e risultato/uscita correlati. |
| `...:107` | `leaflet_download_dates` | `leaflet_dates_and_cached_documents_trace_inputs_results_and_children`: build root e manifest path esatti, date valide restituite e durata/ID verificati. |
| `...:109` | `leaflet_download_dates_impl` | Stesso test: manifest path e contenuto sintetico esatti, date risultanti e parent/ID correlati. |
| `...:112` | `local_leaflet_documents` | Stesso test: root e medication ID esatti, entrambi i path PDF in cache nel risultato. |
| `...:114` | `local_leaflet_documents_impl` | Stesso test: input identico al wrapper e gli stessi path risultanti, con ID figlio correlato. |
| `...:152` | `lookup_candidate_search_with_classification` | `safe_synthetic_lookup_pipeline_traces_inputs_results_and_parent_calls`: medication e query esatte; closure fetch omessa e trasporto esterno indicato; risultato exact/review e correlazione root verificati. Nessun servizio AIFA. |
| `...:154` | `lookup_candidate_search_with_impl` | Stesso test: argomenti confrontati, query codificata verificata nella chiamata figlia `encode_query`, risultato ricerca e relazione col parent verificati. |
| `...:156` | `candidates_from_payload` | Stesso test: payload JSON sintetico esatto e candidati proiettati attesi nel risultato. |
| `...:158` | `candidates_from_payload_impl` | Stesso test: input payload e risultato identici a quelli attesi, correlati al wrapper. |
| `...:184` | `encode_query` | Stesso test: query con spazi, simboli e percento esatta, encoding URL atteso e span figlia con ID/durata. |
| `...:160` | `json_string` | `safe_aifa_string_parser_helpers_trace_exact_inputs_and_results`: input JSON e stringa normalizzata attesi, risultato Trace e ID univoco; helper richiede durata. |
| `...:162` | `optional_string` | Stesso test: stringa con spazi iniziali/finali e risultato trim esatto. |
| `...:164` | `string_array` | Stesso test: array misto con valori vuoti/non-stringa e risultato `['FI', 'RCP']` esatto. |
| `...:166` | `ordered_candidates` | `synthetic_candidate_scoring_traces_exact_and_review_candidates_individually`: elenco in input e ordine exact/review in uscita confrontati; input, ID e durata verificati. |
| `...:168` | `candidate_mismatches` | Stesso test: candidato exact e review e medication in input; rispettivamente mismatch vuoti e tre mismatch attesi, span correlate. |
| `...:170` | `active_ingredients_match` | Stesso test: candidato e medication confrontati; risultati `true` per esatto e `false` per non corrispondente, con span figlie correlate. |
| `...:172` | `active_ingredient_components` | Stesso test: stringa esatta, componenti attivi risultanti e parent span verificati per entrambi i candidati. |
| `...:174` | `candidate_is_plausible` | Stesso test: candidato review con mismatch e medication esatti, risultato `true` e correlazione parent/figlie. |
| `...:176` | `commercial_names_match` | Stesso test: entrambi i nomi in input e risultato `true`; normalization figlia verificata separatamente. |
| `...:178` | `normalized_text` | Stesso test: due invocazioni con stesso input, due ID distinti, un’unica uscita ciascuna, durata e testo normalizzato atteso. |
| `...:180` | `form_stems` | Stesso test: `compresse` in input e stem `compress` in uscita, span correlata e durata. |
| `...:182` | `dose_signatures` | Stesso test: `20 mg` in input e firma `[['20', 'mg']]` in uscita, span correlata e durata. |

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
