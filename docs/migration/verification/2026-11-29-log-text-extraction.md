# Verifica Trace: estrazione testuale

Data: 2026-11-29. Prove Linux con fixture sintetiche, senza dati reali né
chiamate di rete.

## Gap e correzione

Prima della modifica `text_extraction.rs` non registrava span Trace. Ora sono
strumentati dispatcher e helper dei percorsi HTML/Pandoc, Office/LibreOffice,
fogli di calcolo e archivi ZIP, TAR.XZ, 7z e RAR. Gli span includono dispatcher,
scelta del suffisso e del programma, invocazione/timeout dei processi, lettura
stdout/stderr, conversione Office con workspace temporaneo, lettura testo,
parsing celle e inventario nomi archivio. I thread che drenano stdout/stderr
ricevono un link alla sessione Trace così che i rispettivi span mantengano la
correlazione con `run_captured`.

I valori di testo passano per il redattore esistente; i flussi di byte sono
registrati come byte numerici quando non contengono assegnazioni segrete
riconosciute. Il test include un nome membro sintetico con `api_key` e verifica
che il valore non appaia nel log. Il livello Events continua a non registrare
nomi, path o span di questo flusso.

## Prove e risultati

La suite mirata verifica i risultati applicativi esistenti e la strumentazione
con ZIP riuscito e corrotto, TAR.XZ, 7z, RAR, XLSX, HTML e conversione `.doc` con
un eseguibile LibreOffice sintetico. Il singolo test aggregato
`office_html_and_spreadsheet_trace_batch_links_inputs_results_and_children`
controlla input e risultato Trace per le rotte HTML/Pandoc, `.doc`/LibreOffice
e XLSX, associa le uscite ai relativi `call_id` e verifica la catena dispatcher,
processo, reader, workspace temporaneo, lettura del testo e celle. Usa un
processo LibreOffice fittizio per produrre il testo Office; per HTML usa Pandoc
installato se disponibile, altrimenti verifica il risultato di dipendenza
mancante. I percorsi RTF/DOCX/ODT restano coperti dai test di estrazione
esistenti, che non asseriscono span Trace specifiche.

`cargo fmt --all` e `cargo test --offline -p sanikey-core
text_extraction::tests`: 14 test passati, 0 falliti. Non è stato eseguito il
gate completo. Una precedente esecuzione della suite mirata aveva un singolo
fallimento nel test preesistente `legacy_word_extraction_uses_private_temp_and_always_cleans_it`
(testo estratto vuoto); il test isolato e successive esecuzioni della suite sono
passati. La causa di quell'esito intermittente non è stata determinata.

## Omissioni effettive

- I decoder archivio e workbook non espongono qui i propri interni: gli span
  dichiarano `archive_parser_internals_not_observed` e
  `workbook_parser_internals_not_observed`. I byte binari degli archivi non
  vengono registrati (`binary_archive_bytes_not_captured`).
- Per Pandoc e LibreOffice sono registrati programma, argomenti, timeout, stato,
  codice di uscita e byte catturati su stdout/stderr. L'esecuzione interna dei
  processi e i byte binari dei documenti letti dai processi restano fuori dal
  trace (`external_process_internal_execution_not_observed` e
  `binary_source_bytes_consumed_by_external_process`).
- Il processo LibreOffice del batch è fittizio e dimostra il confine di
  invocazione/cattura e il percorso di lettura dell'output, non la conversione
  reale di LibreOffice. L'HTML usa la versione Pandoc installata localmente;
  il ramo senza Pandoc verifica solo l'avviso applicativo.
- Il batch verifica la proiezione risultato di celle selezionate e
  `extract_spreadsheet`, ma dichiara gli interni del parser workbook come
  `workbook_parser_internals_not_observed`.
- L'identità tecnica dei pipe non è serializzabile e viene marcata come tipo non
  supportato. Se byte non UTF-8 contengono un'assegnazione segreta riconosciuta,
  il log registra testo redatto e lunghezza, omettendo i byte originali.
- Le fixture verificano flussi sintetici sul sistema Linux corrente, non la
  correttezza semantica su documenti reali, file grandi, tutte le versioni dei
  decoder o altre piattaforme. I test non forzano un errore di lettura pipe né
  l'assenza del programma RAR/Pandoc/LibreOffice; dove una dipendenza esterna
  manca, alcuni test preesistenti verificano il relativo avviso applicativo.

Questa ricevuta descrive la strumentazione e le sole prove eseguite; non
qualifica la copertura Trace complessiva del core.
