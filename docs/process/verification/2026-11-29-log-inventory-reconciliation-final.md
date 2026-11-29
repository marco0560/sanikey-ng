# Riconciliazione conclusiva inventario Trace — snapshot 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

Questa ricevuta sostituisce una precedente versione non committata dello stesso
file, che descriveva uno snapshot precedente; il testo precedente non è stato
conservato separatamente. I record storici e i metadati dei batch precedenti
rimangono nell'archivio JSON. La ricevuta
[post CLI](2026-11-29-log-inventory-reconciliation-post-cli.md) conserva
separatamente i conteggi di un altro snapshot precedente.

## Identità e metodo

Snapshot del working tree basato sul commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Gli hash di tutti i file Rust sotto i crate prodotto sono stati acquisiti prima e dopo la generazione e non sono cambiati durante la riconciliazione.

Il manifest di partenza aveva SHA-256 `[impronta rimossa]` e 458 review. L'archivio di partenza aveva SHA-256 `[impronta rimossa]` e 188 record storici; questi record, inclusa la riconciliazione parziale precedente, sono stati conservati senza modifiche. Il batch attuale archivia 8 review stale per: `evidence_changed` 8, `source_hash_changed` 8.

Il manifest finale ha SHA-256 `[impronta rimossa]` e 450 review attive (431 `covered`, 19 `exception`). L'archivio finale ha SHA-256 `[impronta rimossa]` e 196 record. Gli storici non attestano gli hash correnti.

La validità di ogni review attiva è stata verificata con l'ID/hash sorgente generato e l'hash corrente del file di evidenza. I record stale sono conservati con stato, ID, hash originali e motivo. Non è stata trasferita copertura ai nuovi ID/hash, che restano `unreviewed`.

## Inventario annotato

`cargo xtask log-inventory` ha generato l'inventario corrente con review vuote per confrontare gli ID, poi ha validato il manifest riconciliato e generato l'output annotato finale. Il JSON completo è temporaneo in `.Temp`; questo è il solo report conclusivo.

Voci sintattiche: 4068; `covered`: 431; `exception`: 19; `unreviewed`: 3618. Vista compatta: 1285 gruppi e 4068 membri distinti, con 1160 gruppi contenenti voci `unreviewed`.

### File sorgente di produzione modificati

| File | SHA-256 sorgente | Voci | Covered | Exception | Unreviewed |
| --- | --- | ---: | ---: | ---: | ---: |
| `crates/sanikey-cli/src/commands.rs` | `[impronta rimossa]` | 349 | 0 | 0 | 349 |
| `crates/sanikey-cli/src/main.rs` | `[impronta rimossa]` | 181 | 0 | 0 | 181 |
| `crates/sanikey-core/src/build.rs` | `[impronta rimossa]` | 128 | 0 | 0 | 128 |
| `crates/sanikey-core/src/containers.rs` | `[impronta rimossa]` | 152 | 0 | 0 | 152 |
| `crates/sanikey-core/src/database.rs` | `[impronta rimossa]` | 67 | 0 | 0 | 67 |
| `crates/sanikey-core/src/integrity.rs` | `[impronta rimossa]` | 17 | 0 | 0 | 17 |
| `crates/sanikey-core/src/inventory.rs` | `[impronta rimossa]` | 77 | 0 | 0 | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `[impronta rimossa]` | 35 | 0 | 0 | 35 |
| `crates/sanikey-core/src/logging/trace.rs` | `[impronta rimossa]` | 104 | 0 | 0 | 104 |
| `crates/sanikey-core/src/metadata/load.rs` | `[impronta rimossa]` | 48 | 0 | 0 | 48 |
| `crates/sanikey-core/src/observation_imports.rs` | `[impronta rimossa]` | 451 | 0 | 0 | 451 |
| `crates/sanikey-core/src/text_extraction.rs` | `[impronta rimossa]` | 58 | 0 | 0 | 58 |
| `crates/sanikey-desktop/src/main.rs` | `[impronta rimossa]` | 190 | 0 | 0 | 190 |

I file di test non sono voci di produzione nell'inventario; i loro hash restano vincolanti per le review che li citano come evidenza.

## Controlli sulla ricevuta

- Il generatore `cargo xtask log-inventory` termina con exit 0 sul manifest finale: ID stale, hash sorgente divergenti ed evidenze cambiate non sono accettati.
- Controllo aggregato: ID univoci e membri compatti uno-a-uno con tutte le voci.
- Verifica di fine riga su manifest, archivio e ricevuta: nessuno spazio o tab finale.
- `python3 scripts/check_publishable.py`: exit 0, 362 file esaminati.
- Nessun sorgente o ledger è stato modificato da questa riconciliazione; nessun gate completo o commit è stato eseguito.
- Limite: inventario sintattico, non prova copertura runtime, espansione macro, condizioni `cfg` o qualifica multipiattaforma.
