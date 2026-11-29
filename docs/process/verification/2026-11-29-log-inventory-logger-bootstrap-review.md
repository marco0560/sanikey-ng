# Revisione delle eccezioni Trace per il bootstrap del logger — 2026-11-29

## Esito

La revisione conferma i dodici candidati della proposta come eccezioni
architetturali necessarie per il tracer corrente. La conclusione deriva dai
percorsi di chiamata e dagli invarianti del logger ispezionati nel checkout,
non da una prova che strumenta deliberatamente questi metodi: una simile prova
non è stata eseguita. I test esistenti corroborano gli invarianti citati, ma
non dimostrano da soli l'assenza di ricorsione per un'ipotetica strumentazione.

La proposta riportava hash non più tutti correnti. Il generatore
`cargo xtask log-inventory`, eseguito il 2026-11-29, conferma gli hash di
`logging.rs` e `logging/context.rs`; `logging/trace.rs` ora ha hash
`7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb` (la
proposta riportava `768affee...`). Tutti gli ID qui sotto sono stati letti
dall'output del generatore corrente. Il commit HEAD è `7aae6e2`; il worktree
era già modificato e `logging/trace.rs` non era pulito, quindi questi ID
descrivono quello stato di lavoro e non una revisione committata.

## Candidati confermati

| ID corrente | Ragione verificata nel sorgente | Evidenza pertinente e limite |
| --- | --- | --- |
| `crates/sanikey-core/src/logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:50` — `Session::write_active_record` | Registra ingresso e uscita Trace chiamando il sink. La strumentazione ordinaria richiama `trace_call`, che scrive a sua volta tramite questo metodo: il bootstrap ricorsivo non raggiunge il corpo. | Il percorso `trace_current` → `Session::trace_call` → `write_active_record` è visibile nel sorgente. `nested_calls_are_correlated_within_same_session` e `trace_records_classified_values_and_unfinished_calls_only_at_trace_level` verificano il tracer funzionante, non una variante ricorsiva. |
| `crates/sanikey-core/src/logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:75` — `EventFile::write_json_inner` | È il sink usato anche dagli eventi Trace; il wrapper deve scrivere l'entry nello stesso sink prima di eseguire il corpo e quindi rientra nel wrapper senza uscire. | `write_event` e `finish_event` passano entrambi da questo metodo; la chiamata è visibile nel sorgente. `write_failure_is_remembered_for_the_session` copre il fallimento di scrittura, ma non la ricorsione ipotetica né un deadlock. |
| `crates/sanikey-core/src/logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:54` — `Session::finish` | Un wrapper crea una span attiva prima del corpo; `finish_event` applica `ActiveTransition::Close`, che rifiuta sessioni con attività attive. | `ActiveTransition::Close` controlla `state.active`; `active_trace_prevents_session_finish_and_unfinished_drop_is_visible` verifica il rifiuto con span attiva. Il test non prova un'implementazione alternativa con uscita emessa prima del close. |
| `crates/sanikey-core/src/logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:74` — `EventFile::finish_event` | Applica la transizione terminale `Close`; se strumentato, la propria span risulta attiva quando il sink tenta la chiusura. | Stesso controllo `Close` e test della riga precedente. È un helper privato, ma la transizione è distinta nel punto in cui il sink la valida. |
| `crates/sanikey-core/src/logging/context.rs#f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd:6` — `Session::current` | `trace_current` deve consultarlo per trovare la sessione. Strumentarlo con lo stesso entrypoint richiama `trace_current` prima di poter ottenere la sessione necessaria al record. | Chiamata diretta in `trace_current`; `scopes_restore_after_nesting_and_unwinding_and_are_not_inherited` verifica gli scope del contesto, non il rientro del tracer. |
| `crates/sanikey-core/src/logging/context.rs#f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd:10` — `current_operation_id` | `Session::trace_call` interroga questo helper mentre prepara l'entry. Strumentarlo attraverso `trace_current` richiama `trace_call`, che interroga di nuovo l'helper. | Chiamata diretta nella costruzione del record in `Session::trace_call`; i test di correlazione e worker dimostrano l'uso del contesto, non una prova diretta di ricorsione. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:85` — `trace_current` | È l'entrypoint che risolve sessione, livello e poi chiama `Session::trace_call`; nessun wrapper dello stesso entrypoint può emettere la propria span prima di queste operazioni. | Il corpo corrente mostra la catena completa. `disabled_trace_never_constructs_private_arguments` e `trace_records_classified_values_and_unfinished_calls_only_at_trace_level` verificano i percorsi normali, non la variante auto-invocante. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:93` — `Session::trace_enabled` | È consultato da `trace_current` prima che questo possa decidere se produrre una span. Il wrapper rientrerebbe nella decisione del livello. | Chiamata diretta in `trace_current` e di nuovo in `trace_call`; il test sul livello disabilitato verifica la semantica laziness, non la ricorsione. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:94` — `Session::trace_call` | È il primitivo invocato da `trace_current` per scrivere una span. Avvolgerlo con l'entrypoint ordinario riavvia la stessa sequenza. | Chiamata diretta in `trace_current`; `nested_calls_are_correlated_within_same_session` e `explicit_link_preserves_parent_across_worker_threads` verificano correlazione e link nel percorso non ricorsivo. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:70` — `TraceValue::to_json` | `Session::trace_call` serializza gli argomenti tramite questo metodo; una span per il metodo deve serializzare i propri argomenti usando lo stesso metodo prima di poter terminare. `TraceSpan::finish` lo usa anche per il risultato. | Le chiamate sono dirette nel sorgente. I test di redazione e classificazione verificano i valori serializzati, non il rientro ipotetico. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:84` — `TraceField::new` | È dichiarato `const fn`, quindi non può invocare il tracer runtime mantenendo la firma e la proprietà `const` correnti. | La dichiarazione `pub const fn` lo dimostra direttamente. I test che costruiscono campi ne verificano l'uso, ma non documentano consumatori esterni in contesti `const`; non è stato valutato un cambiamento API. |
| `crates/sanikey-core/src/logging/trace.rs#7dff60133cdaac2f376ab6f0bfe593e3642afa1ff9d79b88acdc153b78a930eb:106` — `TraceSpan::drop` | L'entry di una span usa un'altra `TraceSpan`; durante il drop di quella span, strumentare lo stesso distruttore ne crea un'altra, reiterando il drop. | Il `Drop` corrente chiama `write_exit` per l'esito `unfinished`; `active_trace_prevents_session_finish_and_unfinished_drop_is_visible` verifica una registrazione unfinished singola nel percorso corrente. Non è stato eseguito un test della ricorsione ipotetica. |

## Fuori eccezione

La revisione non trova prova per estendere l'eccezione a un intero modulo o
agli altri helper. In particolare, la proposta correttamente non promuove
`Session::scoped`, `Operation::scoped`, `TraceLink::scoped`, i converter
classificati diversi da `TraceValue::to_json`, i redattori o le normali
operazioni evento. Il fatto che siano vicini al bootstrap non mostra da solo
un ciclo inevitabile. Eventuali omissioni di valori sensibili restano
classificazione dei campi, non eccezioni Trace.

## Ambito delle prove

- Stato osservato: HEAD `7aae6e2`, worktree preesistente con modifiche; nessuna
  modifica a sorgenti o manifest durante questa revisione.
- Eseguito in sola lettura: `cargo xtask log-inventory`, salvandone l'output
  temporaneo fuori dal repository; gli ID qui riportati corrispondono
  all'inventario generato in questo stato.
- Non sono stati modificati né eseguiti test, né eseguiti gate. La ricevuta è
  un esame statico con riferimenti ai test già presenti, non una nuova
  qualifica dinamica.
- L'inventario non è stato aggiornato. Questa ricevuta non promuove alcun ID
  nel manifest: l'integrazione richiede una modifica separata del manifest e
  la sua verifica contro gli stessi hash di sorgente.
