# ID correnti delle eccezioni bootstrap logger — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Esito

`cargo xtask log-inventory` è stato eseguito con successo sul worktree
osservato; l'output completo è stato conservato temporaneamente in
`~/Personalia/Progetti/.Temp/sanikey-logger-inventory-current.json`.
I dodici candidati della proposta risultano presenti con simbolo, scope, tipo
e hash corrispondenti alla ricevuta statica
`2026-11-29-logger-bootstrap-current.md`. Gli ordinali sono quelli generati
ora, non quelli della proposta precedente.

Il confronto dell'intero inventario dei tre file logger ha inoltre trovato
tre funzioni essenziali al percorso Trace non incluse nella proposta:
`timestamp_unix_ms`, `Component::as_str` e `TraceOmission::as_str`. Le prime
due sono chiamate direttamente durante l'emissione delle span; la terza è
chiamata dal convertitore dei valori Trace. Le includo qui come eccezioni
circoscritte. Non ho trovato altri helper fuori dai candidati con un ciclo di
bootstrap altrettanto diretto.

Hash sorgente correnti usati negli ID:

- `logging.rs`: `[impronta rimossa]`
- `logging/context.rs`: `[impronta rimossa]`
- `logging/trace.rs`: `[impronta rimossa]`

## Eccezioni con ID generati

`kind` è il tipo riportato dall'inventario; lo `scope` è indicato dopo il
nome. Le riaperture richiedono un cambiamento architetturale verificabile,
non solo un test del percorso attuale.

| ID esatto | Nome / scope / tipo | Ragione | Criterio di riapertura |
| --- | --- | --- | --- |
| `T002076` | `write_active_record` / `Session` / `method` | Scrive le entry e le exit Trace; il wrapper `trace_current` deve passare da `trace_call`, che torna a questo writer. | Sink/guardia di bootstrap indipendente e prova di una sola coppia enter/exit con correlazione annidata. |
| `T002101` | `write_json_inner` / `EventFile` / `method` | È il sink serializzato chiamato da `write_active_record`; la sua strumentazione rientrerebbe nello stesso writer. | Entry/exit che non usano questo writer e prova di assenza di ricorsione, deadlock e riordinamento. |
| `T002080` | `finish` / `Session` / `method` | La span del wrapper rimane attiva quando il corpo applica `Close`, che rifiuta attività attive. | Exit Trace completata prima del close irreversibile, oppure sink indipendente; provare close riuscito e rifiuto degli eventi successivi. |
| `T002100` | `finish_event` / `EventFile` / `method` | Il wrapper avvia un'attività che la transizione `Close` dello stesso metodo rifiuta. | Riaprire insieme a `Session::finish`, con soluzione per l'attività attiva e prova di chiusura terminale. |
| `T001903` | `current` / `Session` / `method` | `trace_current` lo chiama per ottenere la sessione prima di poter registrare la propria span. | Risoluzione tramite primitivo non strumentato o soppressione esplicita; provare nesting, unwind e livello Events. |
| `T001907` | `current_operation_id` / scope modulo / `function` | `trace_call` lo interroga durante la costruzione dell'entry; avvolgerlo riavvia quel percorso. | Lettura dell'ID fuori dal percorso strumentato; provare correlazione in scope annidati e worker. |
| `T001996` | `trace_current` / scope modulo / `function` | È l'entrypoint stesso e usa risoluzione contesto, controllo livello e `trace_call`. | Entry point di bootstrap indipendente; provare livello disabilitato, errori di scrittura e nesting senza auto-rientro. |
| `T002004` | `trace_enabled` / `Session` / `method` | `trace_current` lo consulta prima di decidere se creare la span. | Lettura livello da primitivo non strumentato; provare entrambi i livelli e mancata costruzione degli argomenti in Events. |
| `T002005` | `trace_call` / `Session` / `method` | È la primitiva che `trace_current` usa per scrivere la span. | Writer di bootstrap distinto; provare parent ID, link worker, durata ed errori senza duplicati. |
| `T001981` | `to_json` / `TraceValue` / `method` | `trace_call` serializza ogni campo con questo metodo e `TraceSpan::finish` serializza il risultato. | Encoder Trace indipendente; provare classificazione, redazione, path non Unicode e corrispondenza enter/exit. |
| `T001995` | `new` / `TraceField` / `const_method` | È `pub const fn`; non può chiamare tracing runtime conservando firma e proprietà `const`, ed è il costruttore dei campi passati al tracer. | Verificare i consumatori const e introdurre un'API runtime separata o una modifica compatibile prima di rimuovere l'eccezione. |
| `T002017` | `drop` / `TraceSpan::trait:Drop` / `method` | Strumentare il drop crea una span temporanea il cui drop richiama lo stesso distruttore. | Cleanup che non crea/distrugge un'altra span; provare unwind, una sola uscita unfinished e assenza di panic. |
| `T002022` | `timestamp_unix_ms` / scope modulo / `function` | `trace_call` e `TraceSpan::write_exit` chiamano questo helper per comporre i record; un wrapper che usa lo stesso tracer lo richiamerebbe mentre costruisce il proprio record. | Timestamp da sorgente indipendente dal tracer, oppure nessun uso nel wire Trace; provare timestamp enter/exit e assenza di ricorsione. |
| `T002044` | `as_str` / `Component` / `const_method` | `trace_call` e `TraceSpan::write_exit` serializzano `component` tramite questo metodo. È `const`, e il wrapper richiamerebbe la stessa conversione per produrre i record Trace. | Wire Trace con identificatore fornito da percorso non strumentato e decisione API esplicita sulla proprietà `const`; provare entrata/uscita e valori stabili. |
| `T001985` | `as_str` / `TraceOmission` / `const_method` | `TraceValue::to_json` usa il metodo per codificare gli argomenti `Omitted`; è parte della serializzazione del payload usata dall'entry Trace. È `const` e non può ricevere tracing runtime mantenendo il contratto. | Encoder dell'omissione indipendente e decisione API sulla proprietà `const`; provare reason code stabile e serializzazione di entry/exit senza rientro. |

## Inventario adiacente e limiti

Ho controllato anche le altre funzioni/metodi individuati nei tre file. In
particolare `LinkLease::drop` e `ParentGuard::drop` non rientrano nel tracer
stesso: il primo registra il rilascio del link tramite il writer attivo, il
secondo aggiorna soltanto lo stack thread-local. `Operation::drop` e i metodi
che scrivono eventi ordinari passano da `record`/`write_json`, non dal percorso
Trace usato per emettere una span. `TraceLink::scoped`, gli altri converter e
i redattori non mostrano un ciclo inevitabile nei percorsi correnti.

L'inventario contiene anche altri `const_method` nei tipi evento/UI. Sono
esclusi da questa lista mirata perché non sono chiamati dal percorso che
emette le span Trace. Se la policy richiede eccezioni per ogni funzione
const non strumentabile, indipendentemente dal bootstrap, serve una revisione
separata di policy e ambito.

Le prove citate nella ricevuta statica precedente restano test del percorso
normale, non test della strumentazione ipotetica. Non ho modificato la
ricevuta precedente, sorgenti, manifest, ledger o archivio. Non ho eseguito
test, gate o commit. Questa ricevuta non registra alcuna eccezione nel
manifest.
