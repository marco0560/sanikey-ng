# Riconciliazione inventario Trace dopo il lotto CLI — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Provenienza e metodo

La riconciliazione finale usa il checkout al commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`
con le modifiche locali dei lotti CLI, GUI, integrity, inventory, metadata e
text extraction. I sorgenti inventariati restano vincolati ai rispettivi hash
del working tree; il commit non comprende tali modifiche.

Prima della riconciliazione, il manifest aveva SHA-256
`[impronta rimossa]` e 487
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
`[impronta rimossa]` e 467
revisioni mantenute: 448 `covered`, 19 `exception`.
L'archivio aggiornato ha SHA-256
`[impronta rimossa]`.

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
| `crates/sanikey-cli/src/commands.rs` | `[impronta rimossa]` | 349 |
| `crates/sanikey-cli/src/main.rs` | `[impronta rimossa]` | 181 |
| `crates/sanikey-core/src/integrity.rs` | `[impronta rimossa]` | 17 |
| `crates/sanikey-core/src/inventory.rs` | `[impronta rimossa]` | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `[impronta rimossa]` | 35 |
| `crates/sanikey-core/src/metadata/load.rs` | `[impronta rimossa]` | 48 |
| `crates/sanikey-core/src/text_extraction.rs` | `[impronta rimossa]` | 58 |
| `crates/sanikey-desktop/src/main.rs` | `[impronta rimossa]` | 190 |

Questo stato descrive la revisione delle voci, non prova che la strumentazione
manca o sia presente.

L'inventario è sintattico e include codice di più piattaforme: non valuta le
condizioni `cfg`, non espande le macro e non dimostra copertura runtime Linux o
complessiva. Il lotto non ha eseguito test né `cargo xtask check`.
