# Verifica Trace: confini SQLite bundled

Data: 2026-11-29. Prova Linux con database e record sintetici; nessun dato
clinico reale o servizio esterno.

## Gap e modifica

La build registrava gli input complessivi e il risultato applicativo, ma non
aveva span per le singole chiamate Rust verso rusqlite/SQLite. Ora il Trace
copre apertura, pragma `foreign_keys`, inizio transazione, esecuzione dello
schema, inserimenti di documenti/testo/FTS, righe metadata e DICOM, lettura
dell'ultimo row ID e commit. Gli ingressi contengono path, statement e valori
di binding effettivi nell'ordine passato a rusqlite; le uscite contengono esito,
righe interessate/row ID e l'omissione esplicita dello stato interno SQLite.
La costruzione delle proiezioni per il Trace avviene solo quando il livello
Trace è attivo.

Per le righe metadata sono proiettati i 3–32 parametri effettivi, comprese
liste unite, booleani convertiti in interi e valori opzionali nulli. Documenti,
testo estratto, FTS e studi DICOM registrano anch'essi gli array di binding in
ordine. Le stringhe passano per il redattore delle assegnazioni segrete.

## Prova

Il test aggregato
`database_trace_records_sqlite_inputs_and_marks_runtime_boundary` esegue una
build completa ai livelli Events e Trace. Con fixture sintetiche verifica una
span enter/exit correlata e l'omissione `external_component` per apertura,
pragma, transazione, schema, documento, lettura row ID, testo, FTS, ogni tabella
metadata usata dalla fixture, studio DICOM e commit. Controlla inoltre i dodici
input del documento, le conversioni di terapia/serie, i 32 input del punto
osservazione, lo statement, `rows_affected = 1` e che Events non esponga span
né valori sintetici privati. Un secondo inserimento della stessa chiave
primaria sulla helper di prodotto, con una tabella sintetica SQLite in memoria,
esercita il vero errore `UNIQUE constraint failed` e verifica l'uscita Trace
fallita con omissione del runtime ancora presente.

`cargo test --offline -p sanikey-core --lib
database::tests::database_trace_records_sqlite_inputs_and_marks_runtime_boundary`
— 1 test passato.

## Omissioni effettive

- SQLite è bundled e richiamato tramite rusqlite/FFI. La traccia vede i confini
  API coperti, non il motore SQL, le chiamate C interne, il runtime o la
  serializzazione effettiva sul file.
- I dati degli handle/connessione/transazione restano non serializzabili e sono
  marcati come `external_component`.
- La fixture esercita un successo end-to-end e un errore di vincolo sulla
  helper dell'inserimento problemi. Non forza errori di apertura, pragma,
  transazione, schema o commit; non legge tutte le tabelle dopo il commit e non
  confronta ogni riga persistita campo per campo.
- Non sono misurati costo o dimensione del log e non sono qualificati database
  grandi o altre piattaforme.

La prova dimostra la copertura dei confini e dei rami sintetici elencati, non
l'osservazione completa del codice interno SQLite né la correttezza per ogni
input o runtime.
