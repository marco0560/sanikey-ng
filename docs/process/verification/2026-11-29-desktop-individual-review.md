# Revisione individuale dei testi GUI in Diagnostica — 2026-11-29

## Ambito e metodo

Verifica statica dei confini tra testo egui e `PresentedText`, confrontata con
le prove sintetiche già presenti. Non sono stati modificati sorgenti, ledger,
manifest o archivio; non sono stati eseguiti test, gate o prove GUI native.
Hash SHA-256 del sorgente esaminato:

- `crates/sanikey-desktop/src/main.rs`:
  `013dd47ceb41e8785bebf8c1bbe616d0cbe72dad5f7d3d3c48e05b489c440a36`
- `crates/sanikey-desktop/src/presentation.rs`:
  `8ac0212fe4f9239352c3cfe157630fabae18ce1f7bbe793262d0ae5ad7942c72`
- Ricevuta del test GUI correlato:
  `docs/migration/verification/2026-11-29-log-gui-status-text.md`, SHA-256
  `48f0e310016e7c5c88239f7328e55deb2054fe6a848b2a518a81bfd89d1a3d59`.

La revisione considera acquisito il testo se il flusso di rendering lo passa a
`PresentedText::capture` prima di consegnarlo al widget, e se una prova
sintetica confronta il testo effettivamente prodotto dal frame con il log
Diagnostic. La verifica corrente non riesegue quelle prove.

## Funzioni revisionate

| Funzione e sorgente | Prova sintetica pertinente | Esito e limite |
|---|---|---|
| `eframe::App::ui` (`main.rs:2819`) | `diagnostic_batch_captures_conditional_review_aifa_errors_and_usb_text` (`:4488`) renderizza `eframe::App::ui` in una sessione Diagnostic e controlla ogni `Shape::Text` dei frame rispetto al log. `diagnostic_capture_covers_accessible_initial_screen_text` (`:6053`) confronta le label e i valori AccessKit iniziali. | Il confine di rendering principale acquisisce i testi dei frame coperti. Il confronto batch verifica presenza del testo nel log, non associa individualmente ogni stringa al relativo control. Le prove sono headless e usano fixture sintetiche. |
| `DesktopApp::show_contents` (`main.rs:2938`) | Le prove iniziale, preflight (`:6282`) e batch chiamano il rendering completo. `trace_session_records_view_and_shutdown_without_repeating_or_leaking_status` (`:5332`) verifica inoltre una sola cattura dello stato e redazione del segreto riconoscibile, ma è una prova Trace. | Profilo, stato, controlli log, review/AIFA condizionali e pannello USB Linux risultano inclusi nei frame verificati. Le azioni click, il dialogo nativo e i flussi di errore di ogni controllo non sono coperti da questa verifica del testo. |
| `DesktopApp::show_logging_controls` (`main.rs:2533`) | È percorso dai frame Diagnostic delle prove iniziale e batch. | La schermata mostra il livello Eventi selezionato nell'app di fixture, quindi la prova batch non esercita il ramo descrittivo “Diagnostica” né il checkbox di conferma sensibile. I testi del ramo sono comunque costruiti con `presented!`; manca una prova esplicita del loro rendering acquisito a Diagnostic. |
| `choose_folder_with_picker` (`main.rs:2362`) | `diagnostic_capture_covers_accessible_preflight_review_text` renderizza la schermata con la review attiva; il batch controlla ogni testo egui del frame. La prova AccessKit iniziale include i campi di profilo/persona quando visibili. | Label e pulsante passano per `PresentedText::capture`; il valore editabile viene catturato dopo il widget. Il test non invoca il picker e non dimostra la cattura del contenuto del dialogo di sistema. |
| `show_captured_path` (`main.rs:2481`) e `render_path` (`:2468`) | Le prove AccessKit iniziale e batch attraversano i percorsi profilo/USB e confrontano i testi del frame col log; la prova preflight copre percorsi della review. | `show_captured_path` cattura label e valore prima del rendering. `render_path` usa `ui.label(label_text)` direttamente, ma riceve la label già catturata dal chiamante. Nessuna omissione osservata nei flussi sintetici. `show_path` è solo `cfg(test)` e non rappresenta il percorso di produzione. |
| `show_aifa_candidate` (`main.rs:1986`) e sezione review/AIFA dentro `show_contents` | Il batch prepara candidata esatta e candidata da rivedere, metadati terapeutici, riferimento registrato e stati di errore; verifica le shape renderizzate a ogni passaggio. | I testi dinamici mostrati passano per `PresentedText` o `presented!`, inclusi dettagli candidato, mismatch, query e stato. Le prove non chiamano AIFA remoto né verificano l'esito di interazioni native/di rete. |
| `PresentedText::new`, `with_trace_projection`, `diagnostic`, `capture` (`presentation.rs:33–180`) | I test del modulo (`presentation.rs:290–559`) controllano le classificazioni, redazione, testo renderizzato e record `displayed_text`; `classified_worker_failures_keep_display_and_trace_projection_at_every_level` (`main.rs:7651`) confronta testo worker reso e record Diagnostic/Trace, e controlla il cambio di stato. | Il percorso comune preserva il testo visibile, redige gli assegnamenti riconosciuti e marca le proiezioni non supportate come omesse. Credenziali non riconoscibili come tali non sono identificabili con certezza; i test non esauriscono tutti i tipi di proiezione. |

La ricevuta `docs/migration/verification/2026-11-29-log-gui-status-text.md`
riporta che la suite mirata `cargo test -p sanikey-desktop -- --quiet` passò
con 78 test alla revisione allora descritta e documenta il difetto precedente
delle proiezioni. È evidenza storica di quella revisione, non un'esecuzione
effettuata per questa ricevuta né attestazione della suite sullo stato corrente.

## Omissioni e conclusione

Per le shape dinamiche egui effettivamente attraversate dalle fixture
sintetiche non emerge un'omissione di acquisizione: il batch Diagnostic verifica
la presenza nel log del testo prodotto dai frame, includendo i rami di review,
AIFA e USB Linux popolati dalla fixture. La copertura dimostrata è limitata a
quegli stati e a Linux. Il test non costituisce una prova esaustiva di ogni
combinazione o di ogni testo accessibile.

Restano omissioni reali dichiarate nel codice: i contenuti dei dialoghi nativi
di profilo, cartella e destinazione USB sono esterni a egui e registrati come
omissioni (`NativeDialog`); non si afferma che il loro testo sia acquisito.
La prova batch non percorre l'intero import osservazioni, tutti i controlli
interattivi, né l'output di GUI nativa, screen reader o altre piattaforme. Il
ramo visuale di progresso indeterminato disegna un indicatore senza testo
dinamico da acquisire.
