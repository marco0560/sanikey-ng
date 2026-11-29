# Riconciliazione Trace dopo le correzioni dei segreti — 2026-11-29

## Metodo e conservazione

Snapshot del working tree sul commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
La prima esecuzione di `cargo xtask log-inventory` è terminata con exit 1
perché il manifest conteneva un ID sorgente obsoleto. Per censire gli ID
correnti, ho sostituito temporaneamente il manifest con review vuote,
ripristinando i byte originali in un blocco `finally`; l'inventario così
generato è stato salvato temporaneamente fuori dal repository. Poi ho
confrontato ogni review con l'ID/hash sorgente e con l'hash corrente del file
di evidenza. Ho mantenuto solo le corrispondenze esatte.

Il manifest iniziale aveva SHA-256
`dda1904eb80ac8e1ebdd474f0e87c774b777a2a328a4279f506609b00592b854` e 282
review. Ne restano 16 `covered`; 266 record completi sono stati archiviati con
stato, evidenza, riferimenti e hash originali, aggiungendo i motivi applicabili:
`source_id_changed` 235, `source_hash_changed` 235, `evidence_changed` 263.
Le categorie possono sovrapporsi. Nessuno stato è stato trasferito ai nuovi
ID/hash.

L'archivio append-only aveva 364 record prima del batch e ne conserva ora 630.
Le ricevute e i record precedenti sono stati mantenuti. Il manifest attivo ha
SHA-256
`b254e61fd822e8865bd0ea745a4b8973e431ca843468897565658a3b81d6c38c`;
l'archivio ha SHA-256
`6f32ac105b3761ece18dc54345b171a8e5d292dcdea9335ef185a2d05d92adfc`.

## Inventario e vista compatta

La generazione temporanea con manifest vuoto ha censito 4.215 voci sintattiche.
La successiva esecuzione annotata di `cargo xtask log-inventory` è terminata
con exit 0 sul manifest riconciliato: 16 `covered`, 0 `exception`, 4.199
`unreviewed`.

La vista compatta contiene 1.345 gruppi e 4.215 membri. Gli ID delle voci sono
univoci (4.215); anche i membri compatti sono univoci (4.215) e coincidono
esattamente con l'insieme degli ID inventariati. Tutti i 1.345 gruppi includono
almeno una voce `unreviewed`.

## File toccati e limiti

- `docs/process/log-inventory-review.json`: rimosse le review invalidate.
- `docs/process/log-inventory-review-history-2026-11-29.json`: aggiunti i 266
  record integrali e i metadati del batch; i record preesistenti sono
  conservati.
- Questa ricevuta.

Non ho modificato sorgenti Rust o ledger, aggiunto review, eseguito gate o
creato commit. I conteggi sono un inventario sintattico: non valutano macro
espansioni, condizioni `cfg`, comportamento runtime o copertura multipiattaforma.
