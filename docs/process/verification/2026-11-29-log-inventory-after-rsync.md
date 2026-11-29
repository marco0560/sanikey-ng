# Riconciliazione Trace dopo il batch CLI — 2026-11-29

## Riferimento

Snapshot del working tree basato su `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
L'inventario è stato generato dopo il batch sintetico CLI; gli hash dei sorgenti
sono quelli letti dal generatore, non sono dedotti dallo stato Git.

Il manifest `docs/process/log-inventory-review.json` ha SHA-256
`b95619fd1e7c4ade5a5852e3763a34afc52499e993c508f591d2b120213b7f52` e contiene
450 revisioni attive: 431 `covered` e 19 `exception`. Tutte le revisioni
concordano con ID e hash sorgente correnti e con gli hash attuali dei file di
evidenza. Non sono stati trovati ID obsoleti, hash sorgente divergenti o prove
modificate; non è stato necessario rimuovere o trasferire copertura.

L'archivio storico `docs/process/log-inventory-review-history-2026-11-29.json`
conserva 196 record e ha SHA-256
`cf64f201d30f7c3ebd92fc864f203b0797fc38ff4632bf6e23c7364f979ce357`. È rimasto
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
| `crates/sanikey-cli/src/commands.rs` | `e354fb400bbee215ee8e8974d1c4f5c029ae5d71d97de97c02be56bad9295150` | 349 | 0 | 0 | 349 |
| `crates/sanikey-cli/src/main.rs` | `878ae6c5da38d68cedbd947f087b7145126ea0e66ac1eedc2c42231038093266` | 181 | 0 | 0 | 181 |
| `crates/sanikey-core/src/build.rs` | `5f2e5aff94a5764874f22148db6a0568eab498f0786fe166aec2a33e6634a9d9` | 128 | 0 | 0 | 128 |
| `crates/sanikey-core/src/containers.rs` | `dd11a59460d2d36268955709f6b4fcbff7d04b507d2c64c3d34f5e765dccc7a9` | 152 | 0 | 0 | 152 |
| `crates/sanikey-core/src/database.rs` | `e7f4c5f7b371a45722d73683e38a121feba1217b8cad1fa5aeb859cc65e5a24c` | 67 | 0 | 0 | 67 |
| `crates/sanikey-core/src/integrity.rs` | `467526cc791728a66f89d364b5e0f7621aec7dcf3c0dd8b6357b9a9c9893ab63` | 17 | 0 | 0 | 17 |
| `crates/sanikey-core/src/inventory.rs` | `e527053df70efca674e4040d2643132c17b0b6dc16ffeaa6661feb6b1d026144` | 77 | 0 | 0 | 77 |
| `crates/sanikey-core/src/inventory/filters.rs` | `57f73dedcf5058e89be139ff0eea4ff682aacadcc39ba3c3783fc5f9fcf43362` | 35 | 0 | 0 | 35 |
| `crates/sanikey-core/src/logging/trace.rs` | `45a6a818ee645ed04bf8d1d0c5faed45968be74d291d7799f9d5f646f293c0fc` | 111 | 0 | 0 | 111 |
| `crates/sanikey-core/src/metadata/load.rs` | `09d1c987d464727288f8f234bf4e445a943d7ab67025d2defc2ff1d1e860e29f` | 48 | 0 | 0 | 48 |
| `crates/sanikey-core/src/observation_imports.rs` | `c2f506fc583fc8f44e5597255cecdd8fa6b378ca6c7805140f0e83e96bc814ff` | 451 | 0 | 0 | 451 |
| `crates/sanikey-core/src/text_extraction.rs` | `0b4663a09625d54fc5c3f6584db8404dcfbbdf87aa9622b043313390ec368327` | 58 | 0 | 0 | 58 |
| `crates/sanikey-core/src/usb_copy.rs` | `5fb4b3a22835fec1390152298c0f8ed60112f2a4f7ea87f199bce1e91eafe98f` | 98 | 0 | 0 | 98 |
| `crates/sanikey-desktop/src/main.rs` | `ac44693fb7bd2660764eb58583d951fac978d5bd1521106fae4dc9c827548f72` | 190 | 0 | 0 | 190 |

I file di test modificati restano fuori dalle voci di produzione; gli hash di
test citati dalle revisioni restano comunque vincolati dal manifest.

## Limiti e controlli

- I conteggi sono sintattici e includono macro e closure; il generatore non
  espande le macro né valuta `cfg`, feature e piattaforme.
- Le 3.623 voci `unreviewed` restano pendenti. Il superamento del generatore e
  la corrispondenza 1:1 della vista non dimostrano copertura completa.
- `python3 scripts/check_publishable.py`: exit 0, 364 file esaminati.
- La riconciliazione non ha modificato sorgenti, ledger, gate o commit.
