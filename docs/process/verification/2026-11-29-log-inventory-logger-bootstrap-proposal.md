# Proposta: eccezioni Trace per il bootstrap del logger — 2026-11-29

## Ambito e criterio

Proposta separata e non applicata al manifest. I tre file contengono 193 voci
sintattiche complessive nel generatore corrente (`logging.rs`: 83,
`logging/context.rs`: 14, `logging/trace.rs`: 96); questi conteggi includono
closure e invocazioni macro e non sono conteggi di funzioni. Tutte le voci
risultano attualmente `unreviewed`. Propongo eccezioni soltanto per i confini
che non possono essere avvolti da `trace_current` senza richiamare il logger
stesso, per le API di costruzione del log usate dal tracer e per la chiusura
irreversibile della sessione.

Gli ID seguenti fissano gli hash esaminati. Le voci sono candidate a revisione
manuale come `exception`, non approvate né registrate automaticamente.

## Candidati circoscritti

| ID corrente | Simbolo | Motivo tecnico | Prova pertinente | Criterio di riapertura |
| --- | --- | --- | --- | --- |
| `logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:50` | `Session::write_active_record` | Scrive gli eventi di ingresso/uscita del tracer. Un wrapper `trace_current` deve chiamare `trace_call`, che scrive a sua volta tramite questo metodo: auto-rientro nel writer. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `nested_calls_are_correlated_within_same_session` | Riaprire solo con un sink o guardia non ricorsiva e una prova che verifichi una sola coppia enter/exit e la correlazione annidata. |
| `logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:75` | `EventFile::write_json_inner` | È il sink serializzato sotto mutex raggiunto anche dalla scrittura degli span. La sua strumentazione passerebbe di nuovo dallo stesso sink prima di poter completare il corpo. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `write_failure_is_remembered_for_the_session` | Riaprire solo se l'entry e l'exit non usano questo writer e una fixture prova assenza di ricorsione, deadlock e perdita d'ordine. |
| `logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:54` | `Session::finish` | La span aggiunta da un wrapper è ancora attiva quando il metodo tenta di chiudere la sessione; la chiusura rifiuta attività attive. | `active_trace_prevents_session_finish_and_unfinished_drop_is_visible`; `closed_session_rejects_late_events_and_second_finish` | Riaprire se la chiusura può emettere la propria uscita prima del close irreversibile o usa un sink separato; provare il successo del finish a livello Trace e il rifiuto degli eventi successivi. |
| `logging.rs#3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f:74` | `EventFile::finish_event` | La transizione `Close` rifiuta l'ID attivo creato dall'entry span. Anche se si strumenta il solo helper privato, il suo wrapper impedisce la chiusura. | `active_trace_prevents_session_finish_and_unfinished_drop_is_visible` | Riaprire solo insieme alla soluzione per `Session::finish` e alla stessa prova di chiusura terminale. |
| `context.rs#f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd:6` | `Session::current` | È chiamato direttamente da `trace_current` per trovare la sessione. Strumentarlo con lo stesso entrypoint genera la ricorsione `trace_current → Session::current → trace_current`. | `disabled_trace_never_constructs_private_arguments`; `scopes_restore_after_nesting_and_unwinding_and_are_not_inherited` | Riaprire se la risoluzione del contesto passa a un accesso primitivo non strumentato o esiste una guardia di soppressione; provare annidamento, unwind e livello Events. |
| `context.rs#f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd:10` | `current_operation_id` | È interrogato da `Session::trace_call` durante la costruzione dell'entry; avvolgerlo causa rientro nell'entry che lo sta già calcolando. | `nested_calls_are_correlated_within_same_session`; `operations_from_worker_threads_have_correlated_start_and_finish` | Riaprire con un accesso all'operation ID fuori dal percorso strumentato; provare correlazione operation/call su scope annidati e worker. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:70` | `trace_current` | È l'entrypoint che invoca `Session::trace_call`; avvolgerlo con sé stesso non ha un livello esterno che possa emettere la span. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `disabled_trace_never_constructs_private_arguments` | Riaprire solo dopo aver introdotto un entrypoint indipendente dal tracer ordinario e aver provato livello disabilitato, errori di scrittura e nesting senza auto-rientro. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:78` | `Session::trace_enabled` | È chiamato da `trace_current` e da `Session::trace_call` prima di decidere se emettere; il wrapper si richiama durante la propria decisione. | `disabled_trace_never_constructs_private_arguments`; `trace_records_classified_values_and_unfinished_calls_only_at_trace_level` | Riaprire se la decisione di livello è letta da un primitivo non strumentato; provare entrambi i livelli e il requisito di non costruire argomenti in Events. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:79` | `Session::trace_call` | È la primitiva chiamata da `trace_current` per registrare una span; strumentarla con `trace_current` rientra nella stessa primitiva. | `nested_calls_are_correlated_within_same_session`; `explicit_link_preserves_parent_across_worker_threads` | Riaprire solo con un writer di bootstrap distinto, poi provare parent ID, worker link, durata ed errori senza duplicati. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:55` | `TraceValue::to_json` | La serializzazione degli argomenti in `Session::trace_call` e dei risultati in `TraceSpan::finish` chiama questo metodo. Tracciarlo richiamerebbe la stessa serializzazione prima di poter completare la span. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; prove di redazione TOML/JSON e path in `trace.rs` | Riaprire se il wire encoder del tracer non passa più da questo metodo; provare valori `data`, `secret`, `omitted`, path non-Unicode e correlazione enter/exit. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:69` | `TraceField::new` | È `const fn`, quindi non può chiamare l'entrypoint runtime senza rimuovere la proprietà `const` dall'API pubblica. È inoltre il costruttore usato dai campi di ingresso del tracer. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `disabled_trace_never_constructs_private_arguments` | Riaprire solo dopo aver verificato gli usi const esterni o deciso compatibilmente una nuova API; provare che costruire campi di tracing non ricorsivi preservi il comportamento const richiesto. |
| `trace.rs#768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c:91` | `TraceSpan::drop` | Il drop della span usata per tracciare il drop crea a sua volta una `TraceSpan`; strumentare questo distruttore ricreerebbe ricorsivamente un'altra span da distruggere. | `trace_records_classified_values_and_unfinished_calls_only_at_trace_level`; `active_trace_prevents_session_finish_and_unfinished_drop_is_visible` | Riaprire solo con un percorso di cleanup che non crei né distrugga un'altra span; provare unwind, uscita `unfinished` singola e assenza di panic durante il drop. |

## Fuori proposta

Non propongo eccezioni per interi moduli o per ogni helper del logger. In
particolare `Session::scoped`, `Operation::scoped`, `TraceLink::scoped`, i
converter di valori classificati diversi da `to_json`, i redattori e i metodi
che emettono normali eventi non mostrano in questi sorgenti un blocco ricorsivo
inevitabile. `TraceLink::scoped` non trova una sessione tramite il comune
`trace_current` prima di installarla sul worker, ma possiede la sessione e una
span dedicata potrebbe essere valutata separatamente; non basta per una
eccezione automatica. Le omissioni di input dovute a contenuti sensibili vanno
classificate come omissioni di campo, non come eccezioni di copertura.

## Evidenza e limiti

Il generatore corrente è stato eseguito in sola lettura con `cargo xtask
log-inventory`. Hash dei file esaminati: `logging.rs`
`3ea899ebf1932f70132dfd543693bb6331103647a1a826fb52fe07137e5e126f`,
`logging/context.rs`
`f0e9a4de8be9b9163175d9dfedef872dd76d93ec1c4425850aeeada2b1b080cd` e
`logging/trace.rs`
`768affee917906443fb253bb58003dae26aa1737596644b3965d050dad02c83c`.
Le prove elencate sono test già presenti: in questo lotto non sono stati
modificati o eseguiti test, il manifest è rimasto invariato e nessun candidato
è stato promosso a `exception`.
