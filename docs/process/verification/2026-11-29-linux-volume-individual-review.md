# Revisione individuale del modulo Linux volume — 2026-11-29

## Riferimento e perimetro

Riferimento Git: `7aae6e285a73a2c4a5718e382459fe3c2a7acf72`. Il working tree
era già modificato; non ho cambiato sorgenti Rust, manifest, archivio o ledger.
Il file esaminato, `crates/sanikey-core/src/linux_volume.rs`, ha SHA-256
`066c37dd077e3a7d577fd2267985ab2966480c075046c2156d97bd31e399033c`.
Contiene sia codice di produzione sia i test inline; l’inventario esclude
correttamente gli item sotto `cfg(test)`.

Il perimetro comprende 13 funzioni di produzione, tutte Linux. Gli ID seguenti
usano il formato del generatore `percorso#SHA256:ordinale`. Una prima stima
degli ordinali dal diff, effettuata con il manifest obsoleto, conteneva tre
errori: la tabella è stata corretta dopo la riconciliazione usando gli ID
effettivamente generati. Le closure e le invocazioni macro restano
contesto dei proprietari, non ricevono copertura per associazione.

## Associazione tra funzioni e prove

Ogni ID di questa tabella usa il prefisso hash
`066c37dd077e3a7d577fd2267985ab2966480c075046c2156d97bd31e399033c`.
Le prove sono fixture sintetiche nel medesimo file (hash evidenza uguale allo
SHA-256 del sorgente sopra). Le descrizioni indicano solo i casi asseriti dai
test nominati.

| ID | Funzione | Prove e casi effettivamente verificati |
| --- | --- | --- |
| `...:0` | `findmnt_command` | `findmnt_command_builds_exact_argv_and_traces_quoted_target_without_execution` (riga 2574): programma e argomenti esatti, target con spazi e apici, argomenti in ingresso/uscita correlati; nessun processo lanciato. `synthetic_statvfs_fields_and_available_space_calculation_are_traced` (1590) controlla inoltre la chiamata al builder dal flusso d’ispezione. |
| `...:7` | `inspect_linux_volume` | `synthetic_statvfs_fields_and_available_space_calculation_are_traced` (1590): percorso di successo su directory temporanea Linux e campi risultanti; `validates_missing_target_and_traces_nested_directory_error` (1328): errore per target assente attraverso il validatore pubblico; `inspects_repository_filesystem_without_modifying_it` (856): lettura del filesystem host del checkout. |
| `...:16` | `inspect_linux_volume_with` | `inspect_seam_traces_complete_and_missing_findmnt_metadata` (968): callbacks sintetiche, spazio e metadati completi/mancanti; `inspect_seam_traces_statvfs_permission_error_without_running_findmnt` (863): errore `PERM`, propagazione e findmnt non invocato. Verifica inoltre omissione dei callback come componenti esterni nella traccia. |
| `...:30` | `trace_statvfs_result` | `statvfs_projection_traces_success_and_permission_error` (1127): risultato riuscito e `PERM`, argomento/risultato e correlazione; `statvfs_permission_error_projection_is_explicit` (1111): forma dell’errore proiettato. |
| `...:36` | `calculate_available_bytes` | `synthetic_statvfs_fields_and_available_space_calculation_are_traced` (1590): `f_frsize` preferito e fallback a `f_bsize`; `linux_volume_error_and_non_utf8_trace_branches_are_correlated` (1809): overflow moltiplicativo rifiutato e span correlata. |
| `...:42` | `validate_linux_volume` | `validates_missing_target_and_traces_nested_directory_error` (1328): errore annidato e relativo codice; `validates_local_temporary_filesystem_without_usb_requirements` (1472): esecuzione della funzione pubblica su filesystem temporaneo locale senza requisiti USB. La policy UUID/filesystem/spazio è provata separatamente nel metodo interno sotto. |
| `...:48` | `validate_volume_info` | `validates_synthetic_volume_uuid_filesystem_and_space_constraints` (1923): UUID globale corrispondente/errato, exFAT, margine sufficiente/insufficiente; `missing_mount_metadata_is_allowed_only_without_global_mount_requirements` (1968): metadati mancanti consentiti o rifiutati; `synthetic_volume_policy_spans_cover_uuid_paths_and_validation_results` (1979): UUID globale/persona, prefissi media e risultati; `volume_validation_boundaries_and_missing_findmnt_keys_are_traced` (2237): overflow di somma, UUID mancante e chiavi findmnt mancanti. |
| `...:58` | `expected_uuid` | `expected_uuid_prefers_global_and_requires_shared_enabled_person_uuid_on_media` (818): precedenza UUID globale, UUID persona condiviso tra abilitati, comportamento senza enforcement e conflitto con persona disabilitata; `synthetic_volume_policy_spans_cover_uuid_paths_and_validation_results` (1979) verifica ingressi/uscite tracciati. |
| `...:66` | `is_likely_physical_target` | `detects_only_linux_removable_media_prefixes` (831): `/media`, `/run/media` e percorso temporaneo; i test di policy esercitano anche le conseguenze per UUID persona. Non è provato il comportamento di fallback su errore di canonicalizzazione o il caso di symlink. |
| `...:71` | `find_mount_info` | `findmnt_trace_records_exit_streams_and_spawn_errors` (2648): uscita 0, uscita non-zero e spawn `NotFound`, stdout/stderr e classificazione; `inspect_seam_traces_complete_and_missing_findmnt_metadata` (968): metadati completi/vuoti; `findmnt_trace_redacts_secrets_in_returned_mount_metadata` (569): valori segnaposto in target, filesystem, UUID e configurazione non compaiono nel Trace o negli Eventi. Il callback sintetico prova il confine, non l’interno del programma esterno. |
| `...:77` | `parse_findmnt_output` | `parses_findmnt_json_fields_and_missing_values` (729): campi previsti e valori assenti; `findmnt_payload_projection_traces_json_text_and_non_utf8` (1185): JSON valido, chiave segreta omessa, testo non JSON e byte non UTF-8; `volume_validation_boundaries_and_missing_findmnt_keys_are_traced` (2237): chiavi incomplete. Non sono coperti tutti i possibili tipi JSON malformati con test nominativi distinti. |
| `...:84` | `trace_findmnt_payload` | `findmnt_payload_projection_traces_json_text_and_non_utf8` (1185): JSON redatto, testo con assegnazione segreta redatta e bytes non UTF-8 omessi; `linux_volume_error_and_non_utf8_trace_branches_are_correlated` (1809): omissione anche nel flusso errore di findmnt. |
| `...:90` | `usb_error` | `linux_volume_error_and_non_utf8_trace_branches_are_correlated` (1809): codice USB, messaggio sintetico e correlazione; `inspect_seam_traces_statvfs_permission_error_without_running_findmnt` (863) verifica l’errore USB generato dal fallimento statvfs. Le stringhe di errore sintetiche sono controllate, ma non ogni possibile testo dinamico. |

Gli ID `...:n` espandono il prefisso hash indicato e il percorso
`crates/sanikey-core/src/linux_volume.rs`. La prova non attribuisce copertura a
ogni closure o macro nel corpo: le callback sono synthetic seam e sono marcate
omesse come esterne; `findmnt`, `statvfs`, il kernel e la libreria `rustix` non
sono osservati internamente. I test sotto `mod tests` non sono item di
produzione e non fanno parte dei 13 ID.

## Esecuzione, segreti e limiti

- `cargo test --offline -p sanikey-core linux_volume::tests`: exit 0; 22
  passati, 0 falliti. Tempo totale osservato 8,6 s inclusa compilazione; il
  runner riporta 0,04 s per i test. Nessun gate completo eseguito.
- `cargo xtask log-inventory`: non produce inventario; termina con errore
  `ID obsoleto o sconosciuto` per la voce esistente
  `crates/sanikey-core/src/usb_image.rs#818a...:58`. L’errore riguarda il
  manifest corrente non modificato, non il modulo Linux volume.
- Nessun leak concreto trovato nei casi esaminati. Le fixture di
  `findmnt_trace_redacts_secrets_in_returned_mount_metadata` verificano che
  segnaposto segreti in target, filesystem, UUID e configurazione siano esclusi
  dai file Trace ed Eventi; i metadati restituiti in memoria mantengono i valori
  sintetici, come richiesto dal flusso. Il test non prova ogni schema di segreto
  né ogni formato d’errore esterno.
- Il percorso host del checkout è letto senza scrittura; non è stato usato un
  supporto USB fisico. Nessuna qualifica Windows o macOS deriva da queste prove.
- Il tempo di revisione manuale e censimento non è stato cronometrato
  separatamente. Le fixture erano già presenti: il loro costo di preparazione
  è escluso e non stimato. Il tempo di esecuzione sopra è misurato dal comando.

Questa ricevuta collega le singole funzioni ai casi realmente asseriti; non
modifica lo stato individuale dell’inventario e non dichiara coperti per
appartenenza i membri di un flusso.
