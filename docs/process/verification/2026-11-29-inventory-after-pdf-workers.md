# Riconciliazione inventario dopo correzioni PDF e Office — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Riferimento e metodo

Snapshot del working tree basato sul commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Sono state incluse le modifiche correnti a build, inventory, USB, PDF e Office. Il report completo generato dal comando è stato conservato solo nell'area temporanea; questa ricevuta non registra percorsi host.

`cargo xtask log-inventory`: exit 0 con il manifest attivo. Il controllo ha accettato 141 attestazioni correnti: 126 `covered` e 15 `exception`. Gli ID revisionati hanno copertura nel report soltanto quando corrispondono alle attestazioni attive; non è stata trasferita copertura a nuovi ID o hash. Nessuna attestazione attiva ha richiesto archiviazione in questa riconciliazione: non sono stati trovati ID/hash o file di prova direttamente usati non validi.

## Snapshot e partizione

| Partizione | Voci |
| --- | ---: |
| `covered` | 126 |
| `exception` | 15 |
| `unreviewed` | 4.100 |
| Totale | 4.241 |

La vista compatta contiene 1.347 gruppi e 4.241 membri univoci; 1.339 gruppi contengono almeno una voce `unreviewed`. I conteggi sono sintattici: includono closure e macro e non misurano copertura runtime o parità funzionale.

## Verifica fail-closed e prove build/database

Il manifest attivo `docs/process/log-inventory-review.json` ha SHA-256 `[impronta rimossa]` e 141 revisioni. L'archivio `docs/process/log-inventory-review-history-2026-11-29.json` ha SHA-256 `[impronta rimossa]` e conserva 630 record in cinque batch; è rimasto invariato. Non sono stati rimossi né riscritti record storici o motivazioni e non è stato aggiunto un batch vuoto.

Il report JSON prodotto ha SHA-256 `[impronta rimossa]`.

La ricevuta di revisione build/database `docs/process/verification/2026-11-29-build-individual-review.md` ha SHA-256 `[impronta rimossa]`, uguale a quello referenziato dalle attestazioni attive. La prova indiretta per i simboli build cita `crates/sanikey-core/src/build/tests.rs`, il cui hash corrente `[impronta rimossa]` coincide con quello registrato nella ricevuta. La prova database è distinta: riguarda `crates/sanikey-core/tests/trace_database_build.rs`, hash corrente `[impronta rimossa]`, anch'esso uguale a quello registrato. Le modifiche/test di build non attestano il test database; l'evidenza database non è stata dedotta dal solo aggiornamento build.

Hash sorgenti rilevanti nello snapshot:

| Sorgente | SHA-256 |
| --- | --- |
| `crates/sanikey-core/src/build.rs` | `[impronta rimossa]` |
| `crates/sanikey-core/src/database.rs` | `[impronta rimossa]` |
| `crates/sanikey-core/src/inventory.rs` | `[impronta rimossa]` |
| `crates/sanikey-core/src/usb_copy.rs` | `[impronta rimossa]` |
| `crates/sanikey-core/src/pdf.rs` | `[impronta rimossa]` |
| `crates/sanikey-core/src/office.rs` | `[impronta rimossa]` |

## Limiti e ambito

- Le voci nuove o con hash diversi restano `unreviewed`; nessuna copertura è stata inferita dai moduli, dai batch di test o dalla vicinanza funzionale.
- Il generatore verifica coerenza di identità e prove registrate, non la completezza semantica delle attestazioni né tutte le condizioni, macro o piattaforme.
- Non sono stati modificati sorgenti Rust o ledger; non sono stati eseguiti gate completi o commit.
