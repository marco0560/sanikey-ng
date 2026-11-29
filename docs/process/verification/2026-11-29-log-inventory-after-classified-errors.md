# Riconciliazione inventario Trace dopo gli errori classificati — 2026-11-29

## Riferimento e conservazione

Snapshot del working tree basato sul commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`, dopo la stabilizzazione delle modifiche Rust e le correzioni Clippy comunicate dal manutentore. Questa ricevuta registra un solo ciclo di riconciliazione: una generazione neutra per gli ID correnti e una generazione annotata finale, entrambe sugli stessi hash sorgente.

Il manifest prima del ciclo aveva SHA-256 `b95619fd1e7c4ade5a5852e3763a34afc52499e993c508f591d2b120213b7f52` e 450 review. Ho generato l'inventario corrente con `reviews` temporaneamente vuoto, ripristinando il manifest originale byte per byte prima del confronto. Ho mantenuto le review soltanto se ID e hash sorgente corrispondono alla voce corrente e l'hash SHA-256 del file di evidenza corrisponde al manifest.

Sono state conservate 282 review esatte: 281 `covered` e 1 `exception`. Ho archiviato 168 record non più validi: 150 `covered` e 18 `exception`. Tutti i 168 ID sorgente non sono presenti nell'inventario corrente; in 165 casi è cambiato anche il file di evidenza. Non ho attribuito questi stati ai nuovi ID/hash, che restano `unreviewed`.

L'archivio storico precedente conteneva 196 record. Ho aggiunto i 168 record con ID e hash, stato, evidenza e motivi originali, portandolo a 364. I 196 record e i tre batch storici precedenti sono stati verificati come conservati; il manifest attivo mantiene le 282 review valide. La nuova riconciliazione è registrata nel batch `2026-11-29-after-classified-errors`.

Hash finali:

- Manifest attivo: SHA-256 `dda1904eb80ac8e1ebdd474f0e87c774b777a2a328a4279f506609b00592b854`.
- Archivio storico: SHA-256 `6d85687f1e19b99270c9f7f93e2583242ba6ec7d3270dde9fbdc5e363ac46b5c`.

## Inventario generato

`cargo xtask log-inventory`, con il manifest riconciliato, è terminato con exit 0. L'output JSON completo è temporaneo in `~/Personalia/Progetti/.Temp/sanikey-log-inventory-final-2026-11-29.json`.

- Voci sintattiche: 4.173 — 281 `covered`, 1 `exception`, 3.891 `unreviewed`.
- Vista compatta: 1.326 gruppi e 4.173 membri; 1.232 gruppi contengono almeno una voce `unreviewed`.
- ID delle voci e membri compatti univoci; l'insieme dei membri coincide con quello delle voci.
- Gli hash di tutti i 64 file Rust di produzione inclusi nell'inventario corrispondono ai sorgenti correnti dopo la generazione.

## Comandi e controlli

- `cargo xtask log-inventory`: una generazione con review temporaneamente vuote per censire gli ID correnti; il manifest originale è stato ripristinato byte per byte prima di modificarlo.
- `cargo xtask log-inventory`: generazione finale annotata con il manifest riconciliato.
- Verifica indipendente dei record: gli ID/hash sorgente attivi e gli hash dei relativi file di evidenza coincidono; i record storici e i batch precedenti sono preservati.
- Verifica indipendente della vista compatta: 4.173 ID univoci, 4.173 membri univoci e corrispondenza esatta degli insiemi.

Non sono stati eseguiti test di prodotto né il gate completo `cargo xtask check`; non è stato fatto alcun commit. La riconciliazione ha aggiornato soltanto il manifest dell'inventario e l'archivio storico e ha aggiunto questa ricevuta; sorgenti Rust e ledger non sono stati modificati da questo lavoro.

## Limiti

L'inventario è sintattico: non espande le macro, non valuta condizioni `cfg` o feature e non dimostra strumentazione o copertura runtime. I conteggi descrivono gli stati documentati, non percentuali di copertura. Il risultato non qualifica piattaforme diverse da quella dell'ambiente di generazione né attribuisce validità semantica alle evidenze storiche.
