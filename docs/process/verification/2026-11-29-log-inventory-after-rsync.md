# Riconciliazione Trace dopo il batch CLI — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Riferimento

Snapshot del working tree basato su `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
L'inventario è stato generato dopo il batch sintetico CLI; gli hash dei sorgenti
sono quelli letti dal generatore, non sono dedotti dallo stato Git.

Il manifest `docs/process/log-inventory-review.json` ha SHA-256
`[impronta rimossa]` e contiene
450 revisioni attive: 431 `covered` e 19 `exception`. Tutte le revisioni
concordano con ID e hash sorgente correnti e con gli hash attuali dei file di
evidenza. Non sono stati trovati ID obsoleti, hash sorgente divergenti o prove
modificate; non è stato necessario rimuovere o trasferire copertura.

L'archivio storico `docs/process/log-inventory-review-history-2026-11-29.json`
conserva 196 record e ha SHA-256
`[impronta rimossa]`. È rimasto
invariato: tutti i record storici sono conservati e nessuna revisione è stata
promossa sulla base della sola appartenenza a un batch.

## Inventario e vista compatta

`cargo xtask log-inventory` è terminato con exit 0 usando il manifest attivo.
Lo snapshot contiene 4.073 voci sintattiche: 431 `covered`, 19 `exception` e
3.623 `unreviewed`. La vista compatta contiene 1.289 gruppi e 4.073 membri;
1.164 gruppi includono almeno una voce `unreviewed` e 23 gruppi non hanno un
proprietario funzione.

Verifica automatica della vista: gli ID delle voci sono univoci, i membri
compatti sono univoci e l'insieme dei membri coincide esattamente con quello
delle voci (`4.073` contro `4.073`). La validazione riguarda identità e
riconciliazione, non la correttezza semantica delle revisioni o la copertura a
runtime.

### Sorgenti di produzione modificati nel working tree

| File | SHA-256 | Voci | Covered | Exception | Unreviewed |
| --- | --- | ---: | ---: | ---: | ---: |
| `crates/sanikey-cli/src/commands.rs` | `[impronta rimossa]` | 349 | 0 | 0 | 349 |
| `crates/sanikey-cli/src/main.rs` | `[impronta rimossa]` | 181 | 0 | 0 | 181 |
| `crates/sanikey-core/src/build.rs` | `[impronta rimossa]` | 128 | 0 | 0 | 128 |
| `crates/sanikey-core/src/containers.rs` | `[impronta rimossa]` | 152 | 0 | 0 | 152 |
| `crates/sanikey-core/src/database.rs` | `[impronta rimossa]` | 67 | 0 | 0 | 67 |
| `crates/sanikey-core/src/integrity.rs` | `[impronta rimossa]` | 17 | 0 | 0 | 17 |
| `crates/sanikey-core/src/inventory.rs` | `[impronta rimossa]` | 77 | 0 | 0 | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `[impronta rimossa]` | 35 | 0 | 0 | 35 |
| `crates/sanikey-core/src/logging/trace.rs` | `[impronta rimossa]` | 111 | 0 | 0 | 111 |
| `crates/sanikey-core/src/metadata/load.rs` | `[impronta rimossa]` | 48 | 0 | 0 | 48 |
| `crates/sanikey-core/src/observation_imports.rs` | `[impronta rimossa]` | 451 | 0 | 0 | 451 |
| `crates/sanikey-core/src/text_extraction.rs` | `[impronta rimossa]` | 58 | 0 | 0 | 58 |
| `crates/sanikey-core/src/usb_copy.rs` | `[impronta rimossa]` | 98 | 0 | 0 | 98 |
| `crates/sanikey-desktop/src/main.rs` | `[impronta rimossa]` | 190 | 0 | 0 | 190 |

I file di test modificati restano fuori dalle voci di produzione; gli hash di
test citati dalle revisioni restano comunque vincolati dal manifest.

## Limiti e controlli

- I conteggi sono sintattici e includono macro e closure; il generatore non
  espande le macro né valuta `cfg`, feature e piattaforme.
- Le 3.623 voci `unreviewed` restano pendenti. Il superamento del generatore e
  la corrispondenza 1:1 della vista non dimostrano copertura completa.
- `python3 scripts/check_publishable.py`: exit 0, 364 file esaminati.
- La riconciliazione non ha modificato sorgenti, ledger, gate o commit.
