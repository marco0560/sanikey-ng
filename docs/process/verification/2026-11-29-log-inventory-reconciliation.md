# Riconciliazione dell'inventario Trace — 2026-11-29

> Nota: ricevuta storica convertita a ID opachi; i vecchi controlli sulle impronte non sono più applicati.

## Metodo

L'inventario precedente conteneva 620 revisioni legate a ID con percorso,
SHA-256 sorgente e ordinale, nel manifest che a `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`
aveva SHA-256 `[impronta rimossa]`.
Il primo `cargo xtask log-inventory` ha rifiutato il primo ID obsoleto, senza
produrre una vista annotata. Non sono stati aggiornati gli hash delle prove
storiche né trasferiti gli stati alle nuove voci.

Per ottenere un inventario corrente senza attribuzioni, ho eseguito il
generatore con il campo `reviews` temporaneamente vuoto, conservando e
ripristinando il manifest originario. Ho confrontato ogni record precedente
con l'ID e l'hash sorgente generati e verificato l'hash SHA-256 del file di
evidenza corrente. Ho mantenuto nel manifest attivo soltanto i record per cui
entrambi gli hash coincidono; gli altri sono nell'archivio storico e non sono
consumati dal generatore. Le nuove voci restano `unreviewed` per default.

L'archivio [log-inventory-review-history-2026-11-29.json](../log-inventory-review-history-2026-11-29.json)
conserva 158 record invalidati, con ID, hash ed esito originali, la ragione
dell'archiviazione, il commit della revisione sorgente e l'hash del manifest
originario. Il manifest attivo contiene 462 record ancora validi per gli hash
correnti. I sorgenti modificati di GUI, CLI, integrity e text extraction
rimangono interamente senza attribuzioni: la vista generata mostra tutte le
relative voci come `unreviewed`.

## Conteggi alla riconciliazione iniziale

Questa è la fotografia immediatamente successiva alla riconciliazione; prove e
revisioni successive possono modificare stati e hash. Il generatore è la fonte
dello stato corrente.

- Inventario sintattico corrente: 3.864 voci — 1.038 funzioni, 165 metodi,
  1.169 closure, 1.442 invocazioni macro, 27 definizioni macro, 19 metodi
  `const`, 3 dichiarazioni di trait e 1 funzione `const`.
- Manifest attivo: 443 `covered`, 19 `exception`.
- Record storici archiviati: 158 — 156 con ID sorgente non più presente e 2
  con evidenza modificata; tra questi, 157 erano `covered` e 1 `exception`.
- Voci correnti: 443 `covered`, 19 `exception`, 3.402 `unreviewed`.
- Vista compatta: 1.248 gruppi; 1.123 hanno almeno una voce `unreviewed`.
  I gruppi contengono 3.864 membri distinti, esattamente una volta ciascuno.

File di produzione modificati e lasciati senza copertura in quello snapshot:

| File | Voci correnti, tutte `unreviewed` | SHA-256 sorgente |
| --- | ---: | --- |
| `crates/sanikey-cli/src/commands.rs` | 296 | `[impronta rimossa]` |
| `crates/sanikey-cli/src/main.rs` | 168 | `[impronta rimossa]` |
| `crates/sanikey-core/src/integrity.rs` | 17 | `[impronta rimossa]` |
| `crates/sanikey-core/src/text_extraction.rs` | 59 | `[impronta rimossa]` |
| `crates/sanikey-desktop/src/main.rs` | 146 | `[impronta rimossa]` |

## Verifiche e limiti

- `cargo xtask log-inventory`: exit 0 con il manifest riconciliato; gli ID
  inesistenti e le divergenze di hash restano rifiutati.
- `cargo test -p xtask rejects_duplicate_stale_hash_mismatched_invalid_status_and_missing_evidence`:
  1 test passato.
- `cargo xtask log-inventory | jq '.compact_view | {group_count:(.groups|length), member_count:(.groups|map(.members|length)|add), groups_with_unreviewed:([.groups[]|select(.states.unreviewed>0)]|length), states:(reduce .groups[].states as $state ({unreviewed:0,covered:0,exception:0}; .unreviewed += $state.unreviewed | .covered += $state.covered | .exception += $state.exception))}'`:
  1.248 gruppi, 3.864 membri, 1.123 gruppi con voci pendenti e conteggi
  `unreviewed=3402`, `covered=443`, `exception=19`.

Le modifiche successive a una sorgente cambiano l'ID/hash e fanno fallire il
generatore se un record attivo conserva l'identità precedente; richiedono una
nuova riconciliazione. L'archivio conserva le prove storiche, ma non attesta la
copertura dei sorgenti correnti. L'inventario è sintattico e la vista non
qualifica runtime, piattaforme, macro espanse o condizioni `cfg`.
