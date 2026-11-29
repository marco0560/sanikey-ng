# Riconciliazione conclusiva inventario Trace — snapshot 2026-11-29

Questa ricevuta sostituisce una precedente versione non committata dello stesso
file, che descriveva uno snapshot precedente; il testo precedente non è stato
conservato separatamente. I record storici e i metadati dei batch precedenti
rimangono nell'archivio JSON. La ricevuta
[post CLI](2026-11-29-log-inventory-reconciliation-post-cli.md) conserva
separatamente i conteggi di un altro snapshot precedente.

## Identità e metodo

Snapshot del working tree basato sul commit `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Gli hash di tutti i file Rust sotto i crate prodotto sono stati acquisiti prima e dopo la generazione e non sono cambiati durante la riconciliazione.

Il manifest di partenza aveva SHA-256 `5391a96cdd8daafe7dc14c29638c6422e0fb45cb26109d94c48d6ca363912713` e 458 review. L'archivio di partenza aveva SHA-256 `5a430d5ef4d884ef713befc2e4d38592c836e6d3f07554228bd98fa75ab03842` e 188 record storici; questi record, inclusa la riconciliazione parziale precedente, sono stati conservati senza modifiche. Il batch attuale archivia 8 review stale per: `evidence_changed` 8, `source_hash_changed` 8.

Il manifest finale ha SHA-256 `b95619fd1e7c4ade5a5852e3763a34afc52499e993c508f591d2b120213b7f52` e 450 review attive (431 `covered`, 19 `exception`). L'archivio finale ha SHA-256 `cf64f201d30f7c3ebd92fc864f203b0797fc38ff4632bf6e23c7364f979ce357` e 196 record. Gli storici non attestano gli hash correnti.

La validità di ogni review attiva è stata verificata con l'ID/hash sorgente generato e l'hash corrente del file di evidenza. I record stale sono conservati con stato, ID, hash originali e motivo. Non è stata trasferita copertura ai nuovi ID/hash, che restano `unreviewed`.

## Inventario annotato

`cargo xtask log-inventory` ha generato l'inventario corrente con review vuote per confrontare gli ID, poi ha validato il manifest riconciliato e generato l'output annotato finale. Il JSON completo è temporaneo in `.Temp`; questo è il solo report conclusivo.

Voci sintattiche: 4068; `covered`: 431; `exception`: 19; `unreviewed`: 3618. Vista compatta: 1285 gruppi e 4068 membri distinti, con 1160 gruppi contenenti voci `unreviewed`.

### File sorgente di produzione modificati

| File | SHA-256 sorgente | Voci | Covered | Exception | Unreviewed |
| --- | --- | ---: | ---: | ---: | ---: |
| `crates/sanikey-cli/src/commands.rs` | `e354fb400bbee215ee8e8974d1c4f5c029ae5d71d97de97c02be56bad9295150` | 349 | 0 | 0 | 349 |
| `crates/sanikey-cli/src/main.rs` | `a6c4130e0132b7a28d7068e8a47bbf65148eb670e72651dffb1786af47adde77` | 181 | 0 | 0 | 181 |
| `crates/sanikey-core/src/build.rs` | `5f2e5aff94a5764874f22148db6a0568eab498f0786fe166aec2a33e6634a9d9` | 128 | 0 | 0 | 128 |
| `crates/sanikey-core/src/containers.rs` | `dd11a59460d2d36268955709f6b4fcbff7d04b507d2c64c3d34f5e765dccc7a9` | 152 | 0 | 0 | 152 |
| `crates/sanikey-core/src/database.rs` | `e7f4c5f7b371a45722d73683e38a121feba1217b8cad1fa5aeb859cc65e5a24c` | 67 | 0 | 0 | 67 |
| `crates/sanikey-core/src/integrity.rs` | `467526cc791728a66f89d364b5e0f7621aec7dcf3c0dd8b6357b9a9c9893ab63` | 17 | 0 | 0 | 17 |
| `crates/sanikey-core/src/inventory.rs` | `e527053df70efca674e4040d2643132c17b0b6dc16ffeaa6661feb6b1d026144` | 77 | 0 | 0 | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `57f73dedcf5058e89be139ff0eea4ff682aacadcc39ba3c3783fc5f9fcf43362` | 35 | 0 | 0 | 35 |
| `crates/sanikey-core/src/logging/trace.rs` | `5793d6d7c547ca18480c71a76673c9073db5831e310c01c3007abfd7de7589d9` | 104 | 0 | 0 | 104 |
| `crates/sanikey-core/src/metadata/load.rs` | `09d1c987d464727288f8f234bf4e445a943d7ab67025d2defc2ff1d1e860e29f` | 48 | 0 | 0 | 48 |
| `crates/sanikey-core/src/observation_imports.rs` | `c2f506fc583fc8f44e5597255cecdd8fa6b378ca6c7805140f0e83e96bc814ff` | 451 | 0 | 0 | 451 |
| `crates/sanikey-core/src/text_extraction.rs` | `0b4663a09625d54fc5c3f6584db8404dcfbbdf87aa9622b043313390ec368327` | 58 | 0 | 0 | 58 |
| `crates/sanikey-desktop/src/main.rs` | `ac44693fb7bd2660764eb58583d951fac978d5bd1521106fae4dc9c827548f72` | 190 | 0 | 0 | 190 |

I file di test non sono voci di produzione nell'inventario; i loro hash restano vincolanti per le review che li citano come evidenza.

## Controlli sulla ricevuta

- Il generatore `cargo xtask log-inventory` termina con exit 0 sul manifest finale: ID stale, hash sorgente divergenti ed evidenze cambiate non sono accettati.
- Controllo aggregato: ID univoci e membri compatti uno-a-uno con tutte le voci.
- Verifica di fine riga su manifest, archivio e ricevuta: nessuno spazio o tab finale.
- `python3 scripts/check_publishable.py`: exit 0, 362 file esaminati.
- Nessun sorgente o ledger è stato modificato da questa riconciliazione; nessun gate completo o commit è stato eseguito.
- Limite: inventario sintattico, non prova copertura runtime, espansione macro, condizioni `cfg` o qualifica multipiattaforma.
