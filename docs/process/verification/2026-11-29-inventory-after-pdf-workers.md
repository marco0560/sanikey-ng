# Riconciliazione inventario dopo correzioni PDF e Office — 2026-11-29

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

Il manifest attivo `docs/process/log-inventory-review.json` ha SHA-256 `b49249dbd70fb7c02a2b8746848ad292c7aae07b7ab322e49a79e3fb09bf7466` e 141 revisioni. L'archivio `docs/process/log-inventory-review-history-2026-11-29.json` ha SHA-256 `6f32ac105b3761ece18dc54345b171a8e5d292dcdea933e49a79e3fb09bf7466` e conserva 630 record in cinque batch; è rimasto invariato. Non sono stati rimossi né riscritti record storici o motivazioni e non è stato aggiunto un batch vuoto.

Il report JSON prodotto ha SHA-256 `6a040d4ed4cf25c38a679f34ac0a35f19c4212a529ba811c86f7a05f297e02a2`.

La ricevuta di revisione build/database `docs/process/verification/2026-11-29-build-individual-review.md` ha SHA-256 `f0db1db284ae7b28640864049f1c01c8fc2aa580b48ec31506176d48d922257b`, uguale a quello referenziato dalle attestazioni attive. La prova indiretta per i simboli build cita `crates/sanikey-core/src/build/tests.rs`, il cui hash corrente `a4860d718c8936b91f634fa6d0090e7e5c80cdfea79c290cd0dcfdeceb7954c4` coincide con quello registrato nella ricevuta. La prova database è distinta: riguarda `crates/sanikey-core/tests/trace_database_build.rs`, hash corrente `2d82ccbf3b229f250d7c5a55978bcdf9fd0b17e071225e8ed8df1aaa2543b278`, anch'esso uguale a quello registrato. Le modifiche/test di build non attestano il test database; l'evidenza database non è stata dedotta dal solo aggiornamento build.

Hash sorgenti rilevanti nello snapshot:

| Sorgente | SHA-256 |
| --- | --- |
| `crates/sanikey-core/src/build.rs` | `65b3efe100c1200a5a9d4bc3938b978a2f9452b560c0038cf589fa8cd444101d` |
| `crates/sanikey-core/src/database.rs` | `732949e6326dc6a85690a0fcc0de664b775a60b214a8220b7d017efd63811f92` |
| `crates/sanikey-core/src/inventory.rs` | `b5eef2bc7a099ea9fd6aabeb0638f612c0aeffdfe8603fa1e5c22faf4bbd5dd5` |
| `crates/sanikey-core/src/usb_copy.rs` | `e304427de5200fd8a5680c4eb2463175982ca1b9a3ec007c73a0a14113bfe520` |
| `crates/sanikey-core/src/pdf.rs` | `6b5cb73486233d59cb4451ba8bd8f90a49fc6456bdb13b70ff874196784d65bb` |
| `crates/sanikey-core/src/office.rs` | `293e7d3cda9bf5a2b00f1c365f49611111228ad977b60dc4161e06d7f3b0dc8c` |

## Limiti e ambito

- Le voci nuove o con hash diversi restano `unreviewed`; nessuna copertura è stata inferita dai moduli, dai batch di test o dalla vicinanza funzionale.
- Il generatore verifica coerenza di identità e prove registrate, non la completezza semantica delle attestazioni né tutte le condizioni, macro o piattaforme.
- Non sono stati modificati sorgenti Rust o ledger; non sono stati eseguiti gate completi o commit.
