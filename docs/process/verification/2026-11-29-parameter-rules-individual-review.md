# Revisione individuale Trace delle regole parametri — 2026-11-29

## Riferimenti

- Commit di base: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`.
- `crates/sanikey-core/src/parameter_rules.rs`, SHA-256: `247ffbfd9aeff0afe51027947ee82b9f2963f7d9068d347cdaf512db4e704bbb`.
- `crates/sanikey-core/tests/trace_parameter_rules_pipeline.rs`, SHA-256: `2ce0ca041c98f324498db29c72f0403d535e503251b287e1e00d7119f6e9d0a6`.
- `cargo xtask log-inventory` è terminato con exit 0. Gli ID seguenti sono quelli dell'output corrente; tutte e tre le voci risultavano `unreviewed`.

Il test d'integrazione `trace_covers_discovery_rule_loading_decisions_and_materialized_output` usa una directory, un file TOML, un documento e un risultato di laboratorio sintetici. Il testo contiene un marker segreto sintetico per verificare la redazione. La fixture viene eseguita dentro una sessione Trace core.

## Funzioni esaminate

Per tutte e tre le funzioni la prova cerca una sola entrata radice (`parent_call_id` nullo), controlla il componente `core`, confronta l'array `arguments` con i valori attesi, richiede un `call_id` numerico e un'unica uscita con lo stesso nome funzione e `call_id`. L'uscita deve avere `outcome = returned`, una durata rappresentabile come `u64` e il risultato `rust_debug` confrontato esattamente con la rappresentazione dell'oggetto restituito. Un controllo aggregato verifica inoltre che ogni entrata registrata abbia una sola uscita con il proprio `call_id`.

| ID inventory corrente | Funzione | Evidenza e limiti |
| --- | --- | --- |
| `crates/sanikey-core/src/parameter_rules.rs#247ffbfd9aeff0afe51027947ee82b9f2963f7d9068d347cdaf512db4e704bbb:9` | `build_parameter_slices` | Confronta gli argomenti candidati e regole e il risultato serializzato. La fixture verifica inoltre decisioni uguali a quelle valutate, un punto con valore `13.7` e una serie. Non prova conversioni, ambiguità, rifiuti o più regole/candidati. |
| `crates/sanikey-core/src/parameter_rules.rs#247ffbfd9aeff0afe51027947ee82b9f2963f7d9068d347cdaf512db4e704bbb:11` | `evaluate_parameter_candidates` | Confronta gli argomenti candidati e regole e il risultato serializzato; la fixture verifica una decisione accettata. Non esercita decisioni negative o combinazioni multiple. |
| `crates/sanikey-core/src/parameter_rules.rs#247ffbfd9aeff0afe51027947ee82b9f2963f7d9068d347cdaf512db4e704bbb:31` | `load_parameter_rules` | Confronta path e dizionario in ingresso e il risultato serializzato; le regole caricate sono usate nei passaggi successivi della fixture. Non verifica singolarmente tutti i campi della regola né file assenti, malformati o non validi. |

La prova controlla anche che il candidato funzionale contenga il marker segreto, che il Trace ne contenga la sostituzione redatta e che il marker originale sia assente dal log. La discovery appartiene a `parameter_slices`; la sua presenza nel medesimo flusso non aggiunge evidenza alle funzioni di questo modulo. Non si estende copertura a helper interni, macro, closure o funzioni chiamate solo indirettamente.

## Esecuzione e limiti

È stato eseguito una volta il comando mirato aggiornato:

```text
cargo test -p sanikey-core --test trace_parameter_rules_pipeline -- --exact trace_covers_discovery_rule_loading_decisions_and_materialized_output
```

Esito: 1 passato, 0 falliti, 1 filtrato. L'inventario non è un gate di prodotto. Non è stato eseguito un gate completo né sono stati modificati manifest, ledger o sorgenti di produzione; questa ricevuta non cambia gli stati nel manifest.

La prova è limitata a una fixture sintetica su Linux e al percorso di successo descritto. Il risultato `load_parameter_rules` è confrontato con la rappresentazione del valore restituito; i controlli funzionali successivi dimostrano solo il caso della regola selezionata. Non sono qualificati dati clinici reali, servizio esterno, GUI, dispositivi, altre piattaforme o parità funzionale complessiva.
