# Inventario per l'editor desktop — 2026-12-07

Ricognizione statica del codice Rust, senza leggere configurazioni o dati
privati. Questo elenco descrive gli ingressi attualmente riconosciuti, non
dimostra che l'editor o la relativa validazione siano già implementati. La
scoperta deve essere ripetuta sul profilo e sulla persona selezionati: alcuni
percorsi sono configurabili o dipendono dai file presenti.

| Ingresso | Individuazione e validazione esistente |
| --- | --- |
| Profilo account TOML | Il default è `config/accounts.toml`; il profilo può essere scelto altrove. `config/parse/load.rs` carica sezioni globali e persone, con controlli sulle chiavi e sui valori; `config/parse/paths.rs` definisce la base dei percorsi relativi. `repository_version` è un alias storico di `config_version`. |
| Dizionario di ricerca e alias | Percorso `search.dictionary`, globale o persona; `config/sections/search.rs` legge le sezioni `terms` e `months` con liste non vuote. Il dizionario fornisce i sinonimi usati dalle regole dei parametri. |
| Regole parametri | `metadata/parameters.toml` per la persona; il file comune è `parameters.toml` accanto al dizionario, oppure `metadata/parameters.common.toml` senza dizionario. `build.rs::load_person_parameter_rules` e `parameter_rules.rs` definiscono precedenze, valori e collegamenti al dizionario. |
| Metadati curati | Nella directory metadati della persona: `problems.toml`, `medications.toml`, `medication_leaflets.toml`, `therapies.toml`, `procedures.toml`, `observations.toml`, `timeline_events.toml`, `document_tags.toml`, `clinical_summary.toml` e `observations/series.toml`. `metadata/load.rs` li carica; `metadata/validation.rs` controlla anche ID e riferimenti tra file. |
| Punti delle osservazioni | Ogni file TOML direttamente in `observations/`, esclusi `series.toml` e `import_state.toml`, viene scoperto dinamicamente da `metadata/load.rs::load_observation_points`; i riferimenti alle serie sono validati insieme ai metadati. |
| Importazione osservazioni | Il manifest facoltativo `observation_imports.toml` è letto rispetto alla directory metadati e ai documenti sorgente. Gli stati `observations/import_state.toml` e `observations/imported/import_state.toml` e gli output isolati `observations/imported/series.toml` e `points.toml` sono letti e verificati dal codice di importazione e dai loader. Manifest, dati curati e artefatti generati hanno ruoli diversi e vanno presentati chiaramente. |

I file opzionali assenti possono rappresentare collezioni vuote; una modifica
proposta non è validata semanticamente dalla sola analisi TOML. Occorrono il
contesto della persona, i file collegati e, per l'importazione, le fonti e lo
stato pertinenti. L'inventario non include documenti clinici sorgente, PDF
scaricati, cache e report di build come file di configurazione. Il supporto a
file generati letti dal prodotto non va confuso con la promessa che modifiche
manuali sopravvivano alla successiva importazione.
