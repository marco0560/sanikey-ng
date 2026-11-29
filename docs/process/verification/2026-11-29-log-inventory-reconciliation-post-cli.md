# Riconciliazione inventario Trace dopo il lotto CLI — 2026-11-29

## Provenienza e metodo

La riconciliazione finale usa il checkout al commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`
con le modifiche locali dei lotti CLI, GUI, integrity, inventory, metadata e
text extraction. I sorgenti inventariati restano vincolati ai rispettivi hash
del working tree; il commit non comprende tali modifiche.

Prima della riconciliazione, il manifest aveva SHA-256
`ca86091a08507b98896b05010cb42c6523a4efd1ceb8d6928d8d00ec2b3ef111` e 487
revisioni attive. Ogni record è stato confrontato con l'hash sorgente del suo
ID e con l'hash corrente del file di evidenza. Ho conservato solo le
corrispondenze esatte. Le altre 20 attestazioni `covered` sono state archiviate:
20 con sorgente modificata; in 15 casi anche il file di evidenza era cambiato.
Non ho trasferito stati ai nuovi ID/hash.

| Sorgente invalidata | Revisioni archiviate |
| --- | ---: |
| `crates/sanikey-cli/src/commands.rs` | 15 |
| `crates/sanikey-core/src/integrity.rs` | 4 |
| `crates/sanikey-core/src/text_extraction.rs` | 1 |

L'archivio storico conserva i 159 record precedenti e aggiunge questi 20,
portando il totale a 179. Il nuovo batch registra commit, hash del manifest di
origine e motivi per record in
[`log-inventory-review-history-2026-11-29.json`](../log-inventory-review-history-2026-11-29.json).
Il manifest attivo ha SHA-256
`5654d778ea342b1b32c8a021c4032979ddb3d74df68f8e52a41b95dbcfc9bb6a` e 467
revisioni mantenute: 448 `covered`, 19 `exception`.
L'archivio aggiornato ha SHA-256
`ee3fb2c28369e7d3b3d2edc4d0e9fb90d04d89f941b70e377547f44698b5e4ad`.

## Inventario generato

Una prima esecuzione di `cargo xtask log-inventory` era riuscita, ma è stata
superata da due rustdoc aggiunti a `crates/sanikey-cli/src/main.rs` prima della
chiusura. Nessuna revisione attiva usava quel file come sorgente o evidenza; ho
comunque rigenerato l'inventario dopo la stabilizzazione, con exit status 0.
L'output finale è temporaneo nella directory di progetto `.Temp`. Il
report contiene:

| Stato o unità | Conteggio |
| --- | ---: |
| Voci sintattiche | 4.000 |
| `covered` | 448 |
| `exception` | 19 |
| `unreviewed` | 3.533 |
| Gruppi compatti | 1.267 |
| Membri nella vista compatta | 4.000 |
| Gruppi con almeno una voce `unreviewed` | 1.142 |

I file di produzione modificati in questo lotto risultano interamente
`unreviewed` nella vista corrente:

| File | SHA-256 sorgente finale | Voci `unreviewed` |
| --- | --- | ---: |
| `crates/sanikey-cli/src/commands.rs` | `e354fb400bbee215ee8e8974d1c4f5c029ae5d71d97de97c02be56bad9295150` | 349 |
| `crates/sanikey-cli/src/main.rs` | `ce930a0b228fbf6ecc74ec31214e8355f64b0f2153f31c241d518c34171f4481` | 181 |
| `crates/sanikey-core/src/integrity.rs` | `467526cc791728a66f89d364b5e0f7621aec7dcf3c0dd8b6357b9a9c9893ab63` | 17 |
| `crates/sanikey-core/src/inventory.rs` | `e527053df70efca674e4040d2643132c17b0b6dc16ffeaa6661feb6b1d026144` | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `57f73dedcf5058e89be139ff0eea4ff682aacadcc39ba3c3783fc5f9fcf43362` | 35 |
| `crates/sanikey-core/src/metadata/load.rs` | `09d1c987d464727288f8f234bf4e445a943d7ab67025d2defc2ff1d1e860e29f` | 48 |
| `crates/sanikey-core/src/text_extraction.rs` | `0b4663a09625d54fc5c3f6584db8404dcfbbdf87aa9622b043313390ec368327` | 58 |
| `crates/sanikey-desktop/src/main.rs` | `ac44693fb7bd2660764eb58583d951fac978d5bd1521106fae4dc9c827548f72` | 190 |

Questo stato descrive la revisione delle voci, non prova che la strumentazione
manca o sia presente.

L'inventario è sintattico e include codice di più piattaforme: non valuta le
condizioni `cfg`, non espande le macro e non dimostra copertura runtime Linux o
complessiva. Il lotto non ha eseguito test né `cargo xtask check`.
