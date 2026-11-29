# Verifica Trace: snapshot di integrità delle sorgenti

Data: 2026-11-29. Fixture interamente sintetiche; nessun dato reale.

## Gap e correzione

Prima della modifica, `integrity.rs` non apriva span per
`source_snapshot_paths`, `write_source_snapshot`, `check_source_snapshots` o
`collect_files`. Un errore di creazione della directory d'output avveniva
inoltre prima dell'inizio della funzione tracciata.

Ora il modulo registra ingresso e risultato delle quattro funzioni. Le span
annidate di `collect_files` espongono i percorsi raccolti e la gerarchia delle
directory; la scrittura registra esito, percorsi e contenuti testuali generati
per i file SHA-256 e mtime. Il confronto registra `ok`, `changed` o l'errore
con codice I/O e messaggio. La creazione della directory di output è inclusa
nella span della scrittura, quindi anche il suo errore chiude la span.

## Prove sintetiche

`cargo test --offline -p sanikey-core integrity::tests` ha eseguito 3 test:
successo. Il flusso Trace verifica gli argomenti e i percorsi rappresentabili,
span di ingresso/uscita, correlazione della raccolta ricorsiva, output `written`,
errore di creazione dell'output bloccata da un file, `NotFound` per snapshot
successivo mancante e stati `ok` e `changed`.
Verifica inoltre che il testo sorgente originale non finisca nel log e che i
contenuti dei due snapshot generati siano rappresentati. Un test a livello
Events conferma che le span e i percorsi privati non compaiono nel log.

## Omissioni osservate e limiti

- La lettura dei file sorgente consuma byte potenzialmente grandi o binari:
  non sono copiati nel log. La span di scrittura registra esplicitamente
  `source_bytes` con motivo `source_file_bytes_not_captured`; i digest e gli
  orari testuali generati restano registrati a Trace.
- Il confronto legge i file snapshot come byte, ma il payload confrontato non
  è copiato nel log. Il risultato registra l'omissione
  `snapshot_file_bytes` con motivo `compared_bytes_not_captured`; esito e
  percorsi restano disponibili.
- Le chiamate interne a `std::fs` e `Read` non hanno span separate. Il loro
  risultato o errore è aggregato nella funzione proprietaria; un errore I/O
  non identifica nel trace quale singola syscall lo ha originato. Non sono
  stati simulati errori di `read_dir`, `file_type`, `File::open`, lettura,
  metadati o scrittura.
- Il log Trace contiene percorsi, ID sintetici e contenuti di hash/mtime:
  può quindi contenere informazioni private. Le prove non riguardano dati
  reali, volumi grandi, permessi o prestazioni.

Non sono state modificate la baseline o la semantica degli snapshot. Questa
prova qualifica soltanto il modulo e i rami elencati; non aggiorna l'inventario
generale né dimostra la copertura Trace completa del core.
