# Ricevuta batch Trace: parameter discovery — 2026-11-29

## Riferimento e ambito

Il batch aggiunto a `crates/sanikey-core/tests/trace_parameter_discovery.rs`
usa fixture esclusivamente sintetiche. SHA-256 del sorgente di produzione
`crates/sanikey-core/src/parameter_slices.rs`:
`4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130`.
SHA-256 del file test usato come evidenza:
`ab5e067abbf0eea8326c7ce7a20a08afc784accb6a589543d84f70eb60958e53`.

Sono associate nel manifest soltanto le cinque funzioni parser che il test
individua per nome e chiama con una fixture che produce il label atteso:

| ID corrente (ordinale) | Ramo sintetico | Evidenza controllata |
| --- | --- | --- |
| `...parameter_slices.rs#4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130:36` | `candidate_from_line` | span figlia della discovery diretta, ritorno con label `hb` |
| `...parameter_slices.rs#4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130:38` | `candidate_from_stacked_cells` | span figlia e label `plt (piastrine)`; helper finale correlato |
| `...parameter_slices.rs#4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130:40` | `candidate_from_reference_table_cells` | span figlia e label `glicemia basale`; helper finale correlato |
| `...parameter_slices.rs#4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130:42` | `candidate_from_annotated_result` | span figlia e label `creatinina`; helper finale correlato |
| `...parameter_slices.rs#4e0d01d54a6cd2f856789ac0d3106e15d1aaac0d693bea1a79d4d12e66907130:44` | `candidate_from_annotated_value_description` | span figlia e label `hb glicata (hba1c)`; helper finale correlato |

Per ogni funzione il test richiede un'unica uscita per `call_id`, componente
`core`, outcome `returned`, durata e argomenti non vuoti; la correlazione
`parent_call_id` identifica la discovery della fixture. Controlla nel risultato
Trace il label normalizzato atteso. Nei quattro rami tabellari verifica inoltre
una span `finish_table_candidate` figlia del parser e il suo label. Un caso
separato verifica la propagazione dell'errore sintetico di `validate_settings`
e un assegnamento segreto non compare nel log dopo la redazione.

## Esecuzione

`cargo test -p sanikey-core --test trace_parameter_discovery` — 2 test passati,
0 falliti. `cargo fmt --all -- --check` e
`git diff --check -- crates/sanikey-core/tests/trace_parameter_discovery.rs`
passati.

## Limiti

Le asserzioni controllano che il payload argomenti sia presente, non confrontano
campo per campo tutti gli argomenti serializzati. Il risultato del parser è
confrontato per label normalizzato, non come struttura completa del candidato.
I record associati attestano quindi soltanto questi rami sintetici osservati,
non tutti gli esiti o i casi limite dei parser. `finish_table_candidate`,
`validate_settings`, le closure e le invocazioni macro restano senza nuova
associazione nel manifest. Il risultato è Linux e sintetico; non qualifica
documenti clinici reali, piattaforme diverse o parità funzionale.
