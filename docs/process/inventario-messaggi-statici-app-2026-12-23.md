# Inventario progressivo degli errori applicativi statici — 2026-12-23

**Nota di aggiornamento:** questo documento conserva la fotografia iniziale della tranche descritta sotto. Audit successivi hanno ampliato il censimento statico e aggiornato il supplemento operativo `crates/sanikey-desktop/src/guide_error_reference_it.md`. I test disponibili confrontano ID letterali noti tra sorgente e guida; non dimostrano completezza formale né validano ogni rimedio. Cause e dettagli esterni variabili (percorsi, sistema operativo, servizi e convertitori) non sono enumerati esaustivamente. I limiti e le lacune riportati nelle sezioni storiche restano validi per l'ambito e la data di ciascuna verifica.

## Scopo e criterio

Questo inventario registra messaggi applicativi con ID stabile e testo/template definiti nel sorgente. Un rimedio è riportato soltanto quando il controllo o l'operazione sorgente indicano una correzione concreta. I dettagli variabili di filesystem, sistema operativo, servizi esterni e convertitori restano cause dinamiche e non sono enumerati qui.

La revisione è progressiva, non esaustiva. `OperationMessageId::new` accetta qualunque stringa e `LocalizedMessage::new` consente zero template: non esiste ancora un registro centralizzato dal quale dedurre tutti gli ID. Le righe sotto sono state verificate nei call site citati; gli helper da soli non provano quali ID vengano passati dai chiamanti.

Questa tranche registra gli ID statici e i rimedi verificati nelle sezioni seguenti, più i percorsi senza ID che vanno trattati separatamente. Restano da classificare messaggi liberi senza ID e chiudere la verifica delle traduzioni.

## Voci verificate

### Metadati TOML

Helper verificati: `metadata/io.rs::io_error`, `metadata/validation.rs::validation_error` e `metadata/load.rs::load_error`. Nei call site qui censiti gli ID e i rimedi sono:

| ID | Condizione mostrata dal codice | Rimedio operativo | Fonte |
| --- | --- | --- | --- |
| `metadata.io.read_failed` | Il file di metadati non si legge | Controllare percorso e accesso al file; preservare il sorgente e riprovare dopo aver corretto l'accesso | `crates/sanikey-core/src/metadata/io.rs` |
| `metadata.io.invalid_toml` | TOML non analizzabile | Correggere sintassi e posizione indicata dal parser nel file curato; validare di nuovo | `crates/sanikey-core/src/metadata/io.rs` |
| `metadata.io.root_table_required` | Il valore TOML radice non è una tabella | Rendere il documento una tabella TOML valida | `crates/sanikey-core/src/metadata/io.rs` |
| `metadata.io.record_list_required` | La chiave di record non contiene un array di tabelle | Correggere la forma della chiave in un array di tabelle, secondo il modello previsto | `crates/sanikey-core/src/metadata/io.rs` |
| `metadata.load.path_not_directory` | Il percorso metadati esiste ma non è una directory | Selezionare o ripristinare la directory metadata prevista; non cancellare la sorgente | `crates/sanikey-core/src/metadata/load.rs` |
| `metadata.load.directory_unavailable` | La directory metadati non è disponibile per la validazione della bozza | Ripristinare la directory configurata e verificare accesso e permessi prima di validare di nuovo | `crates/sanikey-core/src/metadata/load.rs` |
| `metadata.parse.document_tags_table_required` | `tags` nel file dei tag non è una tabella | Correggere la forma TOML di `tags` in tabella | `crates/sanikey-core/src/metadata/parse/timeline.rs` |
| `metadata.parse.summary_string_required` | `summary` non è una stringa | Correggere il tipo del valore `summary` nel file curato | `crates/sanikey-core/src/metadata/parse/timeline.rs` |
| `metadata.parse.exclusion_reason_unsupported` | `reason` dell'esclusione farmaco non è il valore supportato `non_aifa` | Usare il valore supportato oppure rimuovere/correggere la riga di esclusione | `crates/sanikey-core/src/metadata/parse/clinical.rs` |
| `metadata.value.expected_table` | Un elemento di record non è una tabella | Correggere la forma dell'elemento TOML nel file e nell'indice indicati | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.required_string` | Un campo obbligatorio manca, è vuoto o non è stringa | Inserire una stringa non vuota nel campo indicato | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.optional_string` | Un campo stringa facoltativo ha un tipo TOML diverso | Correggere il tipo del campo indicato a stringa o ometterlo | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.optional_boolean` | Un campo booleano facoltativo ha tipo non booleano | Correggere il tipo del campo indicato a booleano o ometterlo | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.optional_number` | Un campo numerico facoltativo ha tipo non numerico | Correggere il tipo del campo indicato a numero o ometterlo | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.string_array_required` | Un campo lista facoltativo non è un array di stringhe | Correggere il campo indicato a array oppure ometterlo | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.value.string_array_element_required` | Un elemento del campo lista non è una stringa | Correggere o rimuovere l'elemento non stringa | `crates/sanikey-core/src/metadata/value.rs` |
| `metadata.validation.observation_point_unknown_series` | Un punto osservazione riferisce una serie inesistente | Correggere `series_id` o aggiungere la serie prevista, poi ricaricare e validare | `crates/sanikey-core/src/metadata/validation.rs` |
| `metadata.validation.therapy_unknown_medication` | Una terapia riferisce un farmaco inesistente | Correggere `medication_id` o definire il farmaco curato, poi validare | `crates/sanikey-core/src/metadata/validation.rs` |
| `metadata.validation.aifa_reference_exclusion_overlap` | Lo stesso farmaco ha riferimento AIFA e stato `non_aifa` | Rimuovere la contraddizione mantenendo il solo stato documentato corretto | `crates/sanikey-core/src/metadata/validation.rs` |
| `metadata.validation.aifa_reference_unknown_medication` | Un riferimento AIFA usa un ID farmaco sconosciuto | Correggere l'ID del farmaco o aggiungere la relativa definizione | `crates/sanikey-core/src/metadata/validation.rs` |
| `metadata.validation.aifa_exclusion_unknown_medication` | Un'esclusione AIFA usa un ID farmaco sconosciuto | Correggere l'ID dell'esclusione o aggiungere la relativa definizione | `crates/sanikey-core/src/metadata/validation.rs` |
| `metadata.validation.duplicate_id` | Un ID di record è duplicato nel file indicato | Rendere gli ID univoci e aggiornare i riferimenti che dipendono da essi | `crates/sanikey-core/src/metadata/validation.rs` |

Le 22 voci metadata sopra elencate sono state confrontate con i literal ID nei moduli `io`, `load`, `parse`, `validation` e `value`. Non includono gli ulteriori ID `metadata.candidate.*` e `metadata.observations.*` presenti in `load.rs`, né gli errori non localizzati o i dettagli dinamici; quei sottogruppi restano da analizzare.

### Report parametri

Helper verificato: `parameter_reports.rs::localized_report_error`. Gli ID sono costruiti nei call site diretti:

| ID | Condizione mostrata dal codice | Rimedio operativo |
| --- | --- | --- |
| `parameters.report.javascript_encoding` | Encoding JavaScript del report non valido | Verificare input/report e ripetere la generazione; conservare il dettaglio tecnico per assistenza se l'input è valido |
| `parameters.report.directory_create` | Creazione della directory report fallita | Verificare destinazione, permessi e spazio; ripetere dopo aver corretto la causa |
| `parameters.report.write` | Scrittura del report fallita | Verificare destinazione, permessi e spazio; ripetere la scrittura |
| `parameters.report.json_write` | Scrittura JSON fallita | Verificare destinazione, permessi e spazio; rigenerare il JSON |
| `parameters.report.json_encode` | Serializzazione JSON fallita | Verificare il payload prodotto e ripetere; conservare il dettaglio tecnico se il payload dovrebbe essere serializzabile |

Fonte: `crates/sanikey-core/src/parameter_reports.rs` (call site alle righe 300, 646, 654, 664 e 671 nel checkout revisionato).

### Verifica copia USB Linux

Helper verificato: `usb_copy.rs::wrapped_validation_error`. I quattro ID wrappano un errore più specifico; il rimedio deve partire dal messaggio della causa annidata e dal riepilogo dell'operazione:

| ID | Condizione | Rimedio operativo |
| --- | --- | --- |
| `usb.copy.source_image_invalid` | Immagine sorgente non valida | Rigenerare e validare l'immagine sorgente; controllare l'errore annidato |
| `usb.copy.result_invalid` | Copia finale non valida | Consultare il riepilogo, controllare volume e file prodotti, poi ripetere sul volume confermato |
| `usb.copy.linux_preflight_failed` | Preflight Linux fallito | Ricontrollare identità, filesystem, mount e spazio del volume; correggere la causa riportata |
| `usb.copy.linux_final_check_failed` | Verifica finale Linux fallita | Non considerare riuscita la copia; ricontrollare il volume e ripetere la copia/verifica |

Fonte: `crates/sanikey-core/src/usb_copy.rs::wrapped_validation_error`. Questi wrapper non costituiscono l'inventario degli errori di copia: `filesystem_error` e gli errori annidati possono contenere cause dinamiche.

### USB Linux, copia e immagine

#### Validazione volume Linux

| ID | Condizione e rimedio verificati |
| --- | --- |
| `usb.linux.target_directory_required` | Il target deve essere una directory esistente; selezionare la directory reale del mount |
| `usb.linux.space_read_failed` | Lettura statvfs fallita; verificare mount e accesso al volume |
| `usb.linux.available_space_out_of_range`, `usb.linux.required_space_out_of_range` | Conteggio spazio non rappresentabile/overflow; correggere filesystem, dimensioni payload o margine |
| `usb.linux.reserve_invalid` | `min_free_space_mb` non rappresentabile; correggere la configurazione |
| `usb.linux.insufficient_free_space` | Spazio sotto immagine più margine; liberare spazio o usare volume più capiente |
| `usb.linux.filesystem_metadata_required` | Metadati richiesti non disponibili; verificare mount e strumenti di sistema |
| `usb.linux.filesystem_uuid_mismatch` | UUID diverso da quello configurato; selezionare il volume configurato |
| `usb.linux.exfat_required` | Filesystem diverso da exFAT; usare filesystem richiesto |

Fonte: `crates/sanikey-core/src/linux_volume.rs`; nove ID production unici. Il duplicato di `space_read_failed` sotto test non aggiunge una voce.

#### Copia USB

Gli altri 22 ID diretti (oltre ai quattro wrapper elencati sopra) descrivono precondizioni, collisioni e verifica integrità:

| ID | Condizione e rimedio verificati |
| --- | --- |
| `usb.copy.linux_volume_identity_changed` | Mount/filesystem/UUID cambiato; interrompere e ricontrollare destinazione/volume |
| `usb.copy.source_destination_overlap`, `usb.copy.destination_overlaps_protected_path`, `usb.copy.destination_overlaps_source_image` | Percorsi sovrapposti; separare immagine, destinazione e path protetti |
| `usb.copy.root_manifest_unverified`, `usb.copy.root_entry_collision` | Manifest/journal non verificabile oppure collisione con file/directory/symlink estraneo; preservare i file e risolvere la collisione senza sovrascrivere |
| `usb.copy.root_post_copy_verification_failed`, `usb.copy.post_copy_checksum_failed`, `usb.copy.checksum_differs_after_copy`, `usb.copy.rsync_tree_mismatch` | Verifica/hash/albero differente; non dichiarare riuscita la copia, ricontrollare il media e ripetere l'integrità |
| `usb.copy.source_root_must_be_real_directory`, `usb.copy.source_image_not_directory`, `usb.copy.image_size_out_of_range`, `usb.copy.image_symlink_rejected`, `usb.copy.image_file_type_unsupported` | Immagine sorgente non directory reale, dimensione fuori intervallo o tipo non supportato; validare/rigenerare immagine ordinaria di dimensione supportata |
| `usb.copy.destination_is_symlink`, `usb.copy.destination_not_safe_directory`, `usb.copy.destination_symlink_rejected`, `usb.copy.destination_file_type_unsupported` | Destinazione non sicura, link simbolico o tipo non supportato; scegliere directory reale del volume e risolvere il tipo via filesystem |
| `usb.copy.rsync_failed` | Copia rsync fallita; verificare causa, mount e permessi, quindi ripetere |
| `usb.copy.file_directory_collision`, `usb.copy.directory_file_collision` | File/directory collide nel mirror; risolvere la collisione senza sovrascrivere contenuti estranei |

I 24 ID `usb.copy.fs.*` sono dispatch di errore filesystem:

`usb.copy.fs.checksum_file_unreadable`, `usb.copy.fs.checksum_read_failed`, `usb.copy.fs.copied_file_finalize_failed`, `usb.copy.fs.current_directory_unreadable`, `usb.copy.fs.destination_create_failed`, `usb.copy.fs.destination_directory_create_failed`, `usb.copy.fs.destination_entry_type_unreadable`, `usb.copy.fs.destination_entry_unreadable`, `usb.copy.fs.destination_file_replace_failed`, `usb.copy.fs.destination_resolve_failed`, `usb.copy.fs.destination_unreadable`, `usb.copy.fs.file_copy_failed`, `usb.copy.fs.image_directory_create_failed`, `usb.copy.fs.image_file_unreadable`, `usb.copy.fs.rsync_start_failed`, `usb.copy.fs.rsync_wait_failed`, `usb.copy.fs.source_entry_type_unreadable`, `usb.copy.fs.source_entry_unreadable`, `usb.copy.fs.source_file_unreadable`, `usb.copy.fs.source_image_unreadable`, `usb.copy.fs.stale_directory_remove_failed`, `usb.copy.fs.stale_file_remove_failed`, `usb.copy.fs.temporary_copy_file_create_failed`, `usb.copy.fs.temporary_file_write_failed`.

Rimedio condiviso: verificare mount, percorso, accesso/spazio e causa OS nel messaggio completo, poi ripetere. I 22 ID diretti sopra, i quattro wrapper precedenti e questi 24 dispatch completano i 50 ID errore statici letterali nel modulo. `usb.copy.validate`, `usb.copy.validate_image`, `usb.copy.validate_image_linux_volume` e `usb.copy.validate_linux_volume` sono operation label, non ID errore. Alcuni callsite filesystem hanno fallback raw senza ID e vanno interpretati dal contesto; non rientrano nel catalogo statico.

#### Immagine USB

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `usb.image.destination_must_be_absolute`, `usb.image.destination_already_exists`, `usb.image.no_enabled_people`, `usb.image.duplicate_person_build`, `usb.image.person_build_missing`, `usb.image.destination_overlaps_input`, `usb.image.destination_parent_missing`, `usb.image.destination_name_missing`, `usb.image.staging_already_exists` | Precondizioni destinazione/persona/build non soddisfatte; correggere path assoluto/parent/nome, build attive, duplicati o staging esistente |
| `usb.image.root_must_be_real_directory`, `usb.image.manifest_json_invalid`, `usb.image.manifest_or_index_invalid`, `usb.image.manifest_people_missing`, `usb.image.manifest_person_id_missing`, `usb.image.manifest_person_id_invalid`, `usb.image.manifest_checksums_missing`, `usb.image.file_outside_root`, `usb.image.manifest_file_list_mismatch`, `usb.image.checksum_missing_or_different`, `usb.image.manifest_serialization_failed` | Root, manifest, indice o checksum incoerenti/non serializzabili; rigenerare e validare l'immagine usando output interni alla root e manifest/checksum corrispondenti |
| `usb.image.document_outside_configured_source`, `usb.image.document_path_unsafe` | Documento non sotto la sorgente configurata o percorso non sicuro; correggere sorgente/percorso e ripetere assemblaggio |
| `usb.image.dicom_viewer_manifest_invalid`, `usb.image.usb_info_serialization_failed`, `usb.image.usb_info_directory_missing` | Manifest viewer/USB info non valido o directory assente; ripristinare/rigenerare gli artefatti della build |
| `usb.image.required_artifact_missing`, `usb.image.frontend_index_invalid`, `usb.image.frontend_data_format_invalid`, `usb.image.frontend_json_invalid`, `usb.image.frontend_therapies_invalid`, `usb.image.frontend_local_link_missing` | Artefatto frontend assente/illeggibile; rigenerare frontend e dati prima di assemblare immagine |
| `usb.image.link_absolute_or_external`, `usb.image.link_not_relative`, `usb.image.link_missing_or_outside_root`, `usb.image.percent_encoding_incomplete`, `usb.image.percent_encoding_invalid`, `usb.image.link_path_invalid_utf8`, `usb.image.export_symlink_rejected`, `usb.image.export_file_parent_missing`, `usb.image.image_symlink_rejected`, `usb.image.path_not_relative`, `usb.image.path_unsafe` | Link/percorso non relativo, esterno, non UTF-8/percent-encoded valido, fuori root o symlink; correggere link locali/relativi e ripristinare path/parent sicuri |

I 28 ID `usb.image.fs.*` coprono i contesti filesystem statici del modulo:

`usb.image.fs.artifact_copy_failed`, `usb.image.fs.asset_directory_create_failed`, `usb.image.fs.build_directory_unreadable`, `usb.image.fs.build_entry_type_unreadable`, `usb.image.fs.build_entry_unreadable`, `usb.image.fs.dicom_viewer_manifest_unreadable`, `usb.image.fs.export_directory_create_failed`, `usb.image.fs.export_directory_unreadable`, `usb.image.fs.export_entry_unreadable`, `usb.image.fs.export_file_type_unreadable`, `usb.image.fs.file_metadata_unreadable`, `usb.image.fs.frontend_data_unreadable`, `usb.image.fs.frontend_directory_create_failed`, `usb.image.fs.frontend_unreadable`, `usb.image.fs.image_directory_unreadable`, `usb.image.fs.image_finalize_failed`, `usb.image.fs.index_unreadable`, `usb.image.fs.index_write_failed`, `usb.image.fs.logo_write_failed`, `usb.image.fs.manifest_unreadable`, `usb.image.fs.manifest_write_failed`, `usb.image.fs.parent_create_failed`, `usb.image.fs.person_archive_create_failed`, `usb.image.fs.person_directory_unresolved`, `usb.image.fs.staging_create_failed`, `usb.image.fs.usb_file_read_failed`, `usb.image.fs.usb_file_unreadable`, `usb.image.fs.usb_info_write_failed`.

Rimedio condiviso: consultare percorso e causa OS, correggere accesso/spazio o l'elemento filesystem in conflitto e rigenerare. Il dispatch verificato non ha contesti statici non mappati. In totale il modulo contiene 70 ID statici letterali (`usb.image.*`).

### Build e frontend statico

| ID | Condizione mostrata dal codice | Rimedio operativo | Fonte |
| --- | --- | --- | --- |
| `frontend.filesystem_error` | Creazione/scrittura/copia di artefatti frontend fallita; messaggio include contesto, percorso e causa OS | Controllare accessibilità del percorso di destinazione, permessi e spazio; risolvere la causa OS e ripetere | `crates/sanikey-core/src/frontend.rs` |
| `desktop.build.patient_failed` | Wrapper che aggiunge persona e dettaglio a un errore interno di build, conservandone codice e causa annidata | Seguire il rimedio dell'errore interno (`detail`); consultare report tecnico, controllare input/convertitore e ripetere dopo la correzione | `crates/sanikey-desktop/src/main.rs` |
| `build.preflight_metadata_missing` | Manca metadata già preparato per una persona abilitata; invariante interna di build | Verificare il preflight e ripetere la build; se persiste, conservare il report tecnico per assistenza | `crates/sanikey-core/src/build.rs` |
| `build.system_clock_invalid` | Orologio di sistema non rappresentabile rispetto all'epoch | Correggere data/ora di sistema e ripetere la build | `crates/sanikey-core/src/build.rs` |
| `build.extracted_text_unavailable` | Testo estratto non disponibile | Eseguire prima `build-patient` e poi ripetere il flusso dipendente | `crates/sanikey-core/src/build.rs` |
| `build.extracted_text_stale` | Testo estratto non aggiornato rispetto agli input | Ripetere `build-patient` e riavviare il flusso dipendente | `crates/sanikey-core/src/build.rs` |
| `build.extraction_cache_serialization_failed` | Cache di estrazione non serializzabile | Correggere la causa di serializzazione; preservare input e report, poi ripetere | `crates/sanikey-core/src/build.rs` |
| `build.parameter_series_incompatible` | Serie osservazioni esistente incompatibile con la serie derivata | Risolvere la collisione di nome o correggere la configurazione della serie osservazioni | `crates/sanikey-core/src/build.rs` |
| `build.parameter_series_ambiguous` | Più serie corrispondenti rendono ambiguo l'abbinamento | Rendere univoco l'abbinamento tra serie sorgente e derivata | `crates/sanikey-core/src/build.rs` |
| `build.therapy_aifa_reference_missing` | Manca il riferimento AIFA richiesto o lo stato esplicito `non_aifa` | Correggere `medication_leaflets.toml` con il riferimento corretto o lo stato previsto | `crates/sanikey-core/src/build.rs` |
| `build.aifa_documents_missing_after_download` | FI/RCP non risultano disponibili localmente dopo il download | Verificare esito e file scaricati per il farmaco confermato; ripetere download/conferma senza associare documenti ad altri farmaci | `crates/sanikey-core/src/build.rs` |
| `build.aifa_leaflet_failure_detail`, `build.aifa_leaflet_failure_detail_with_next` | Dettaglio annidato di un fallimento FI/RCP, incluso il collegamento al fallimento successivo | Leggere farmaco, tipo documento, motivo e URL mostrati; correggere/ritentare solo sul farmaco confermato |
| `build.aifa_leaflet_download_failed` | Uno o più download AIFA sono falliti; l'errore annida i dettagli per documento | Leggere le cause annidate per FI/RCP e ripetere il download solo dopo aver verificato farmaco e risposta AIFA | `crates/sanikey-core/src/build.rs` |
| `build.json_serialization_failed` | Un artefatto JSON di manifest/report/checksum non è serializzabile | Verificare la causa tecnica nel report e ripetere la build; se persiste, conservare il report | `crates/sanikey-core/src/build.rs` |
| `build.filesystem_operation_failed` | Operazione filesystem di build fallita; include contesto, percorso e causa OS | Controllare percorso, accesso e spazio; risolvere la causa OS e ripetere | `crates/sanikey-core/src/build.rs` |

`desktop.build.patient_failed` non identifica una causa tecnica distinta: è un contesto aggiunto attorno all'errore interno.

### Candidati metadata dell'editor

| ID | Condizione mostrata dal codice | Rimedio operativo |
| --- | --- | --- |
| `metadata.candidate.invalid_medications_path` | La validazione farmaci riceve un target diverso da `medications.toml` | Selezionare il file farmaci curato corretto |
| `metadata.candidate.imported_requires_isolated_layout` | Si tenta di modificare dati importati senza layout Rust isolato attivo | Attivare e verificare il layout isolato previsto, poi validare il candidato |
| `metadata.candidate.must_be_file` | Il target non ha un nome file | Selezionare un file metadata concreto |
| `metadata.candidate.parent_unavailable` | La directory padre del candidato non è disponibile o non si risolve | Verificare che la directory padre esista e sia accessibile |
| `metadata.candidate.outside_person_directory` | Il target esce dalla directory della persona | Scegliere un file dentro la directory metadata della persona |
| `metadata.candidate.symlink_forbidden` | Il candidato è un collegamento simbolico | Usare il file reale nella directory metadata autorizzata |
| `metadata.candidate.file_type_not_editable` | Il tipo/percorso file non è gestito dall'editor curato | Selezionare uno dei file metadata supportati dall'editor |

Fonte: `crates/sanikey-core/src/metadata/load.rs::validate_metadata_candidate_path` e `validate_metadata_draft_with_layout`.

### AIFA — voci statiche verificate per rimedio condiviso

I 30 ID unici in `crates/sanikey-core/src/aifa.rs` sono stati letti nei call site di produzione. Poiché diversi ID indicano una stessa classe di errore filesystem/rete, i rimedi sono raggruppati qui; il messaggio completo conserva contesto, percorso o causa specifica.

| ID statici | Rimedio operativo |
| --- | --- |
| `aifa.curated_medication_not_found`, `aifa.curated_medication_changed`, `aifa.reference_changed_concurrently`, `aifa.confirmation_medication_mismatch`, `aifa.exclusion_medication_mismatch` | Ricaricare i metadati e verificare che la conferma o l'esclusione riguardi lo stesso farmaco e la stessa versione curata; correggere il riferimento prima di riprovare |
| `aifa.network.http_status`, `aifa.network.http_status_with_detail`, `aifa.network.transport_failed`, `aifa.network.response_read_failed`, `aifa.search.invalid_response` | Verificare connessione e disponibilità del servizio AIFA; ripetere la ricerca dopo aver controllato la risposta. Non associare un risultato ambiguo a un farmaco |
| `aifa.download.response_not_pdf` | Verificare il documento restituito e ripetere il download/conferma dal farmaco corretto; non salvare contenuto non PDF come foglietto |
| `aifa.metadata_directory_create_failed`, `aifa.lock_open_failed`, `aifa.references_lock_failed`, `aifa.target_permissions_read_failed`, `aifa.temporary_file_create_failed`, `aifa.temporary_file_write_failed`, `aifa.temporary_file_sync_failed`, `aifa.temporary_permissions_read_failed`, `aifa.metadata_permissions_restore_failed`, `aifa.metadata_permissions_sync_failed`, `aifa.atomic_replacement_failed`, `aifa.unique_temporary_file_unavailable`, `aifa.references_serialization_failed`, `aifa.leaflet_directory_create_failed`, `aifa.leaflet_replacement_failed`, `aifa.rcp_replacement_failed`, `aifa.download_manifest_directory_create_failed`, `aifa.download_manifest_serialization_failed`, `aifa.download_manifest_write_failed` | Verificare directory metadata, accesso e spazio; non sostituire o eliminare file a mano mentre l'operazione è fallita. Dopo aver corretto la causa, ripetere la scrittura atomica dal flusso AIFA e verificare i file risultanti |

I rimedi del terzo gruppo sono prudenti perché il codice tenta scritture atomiche e conserva dettagli OS variabili; non indicano che ogni errore si risolva con spazio o permessi. La causa testuale completa va mantenuta per la diagnosi.

### Importazioni osservazioni — 78 ID statici

Il set di 73 ID unici `observations.*` in `observation_imports.rs`, due ID aggiuntivi di conflitto/esclusione in `metadata/load.rs` e tre ID `metadata.observations.*` di lettura directory è stato confrontato con i literal sorgente. I template includono campi/percorsi specifici; il rimedio va applicato al campo indicato e il dettaglio dinamico resta utile per la diagnosi.

| Sottoinsieme di ID | Significato e rimedio verificato |
| --- | --- |
| `observations.manifest.not_table`, `observations.manifest.document_not_table`, `observations.manifest.toml_invalid`, `observations.manifest.unknown_series_reference`, `observations.field.table_array`, `observations.item.must_be_table`, `observations.field.string_required`, `observations.field.string`, `observations.field.boolean`, `observations.field.numeric`, `observations.field.positive_integer`, `observations.field.string_array`, `observations.field.string_array_items`, `observations.state.not_table`, `observations.state.sources_not_table`, `observations.state.source_hash_not_string` | Manifest o stato TOML con forma/campo/tipo/riferimento non valido; correggere la chiave e il tipo indicati in `observation_imports.toml` o `import_state.toml`, usando serie definite |
| `observations.output.active_manifest_required`, `observations.output.path_unrecognized`, `observations.output.must_be_isolated`, `observations.output.path_invalid`, `observations.output.stale`, `observations.state.path_invalid`, `observations.state.validation_required`, `observations.import.manifest_missing`, `observations.import.stale` | Output o stato incoerente, non validato, assente o obsoleto; correggere i percorsi e l'output isolato, rifare validazione e import, rigenerare gli output |
| `observations.series.duplicate_id`, `observations.point.duplicate_id`, `observations.series.incompatible`, `observations.reference.unknown_series`, `observations.manifest.unknown_series_reference`, `observations.curated_series_import_conflict`, `observations.curated_point_import_conflict`, `observations.exclusion.stale`, `observations.duplicate_measurements_same_day` | ID duplicati, serie incompatibili, riferimenti ignoti o conflitti con punti curati; correggere ID/riferimenti o schema/import, riesaminare i conflitti e ripetere il preflight; per esclusione obsoleta ripetere l'import |
| `observations.source.not_found`, `observations.source.read_file_failed`, `observations.source.format_unsupported`, `observations.source.layout_unsupported`, `observations.source.columns_required`, `observations.source.column_mapping_not_string`, `observations.source.extract_not_array`, `observations.source.matrix_not_table`, `observations.source.invalid_header_rows`, `observations.source.compound_value_not_table`, `observations.source.invalid_compound_regex`, `observations.source.workbook_open_failed`, `observations.source.workbook_empty`, `observations.source.worksheet_read_failed`, `observations.directory.read_failed`, `observations.file.read_failed` | Sorgente/foglio illeggibile o formato, layout, colonne, header o estrazione non validi; correggere percorso relativo ai documenti sorgente, file/formato, sheet, header, matrix e mappatura, poi reimportare |
| `observations.matrix.value_rows_required`, `observations.matrix.invalid_value`, `observations.matrix.invalid_date`, `observations.compound.value_invalid`, `observations.date.invalid`, `observations.date.year_invalid`, `observations.date.policy_unsupported`, `observations.number.invalid`, `observations.number.not_finite`, `observations.workbook.coordinates_inconsistent`, `observations.workbook.height_unrepresentable`, `observations.workbook.width_unrepresentable`, `observations.workbook.row_index_unrepresentable`, `observations.workbook.column_index_unrepresentable`, `observations.workbook.size_unrepresentable`, `observations.workbook.dimensions_inconsistent`, `observations.workbook.allocation_rows_failed`, `observations.workbook.allocation_columns_failed` | Valore, data, unità, coordinate o dimensioni non valide/non rappresentabili; correggere cella, `date_policy`, pattern compound, coordinate/layout o sorgente. Non attribuire significato clinico a una data inattesa |
| `observations.storage.symlink_observations`, `observations.storage.symlink_output`, `observations.storage.output_not_directory`, `observations.storage.create_failed`, `observations.storage.serialize_series_failed`, `observations.storage.serialize_points_failed`, `observations.storage.write_failed`, `observations.storage.update_failed` | Link simbolico, destinazione non directory o scrittura/serializzazione fallita; scegliere una directory output locale reale e isolata, verificare permessi/spazio e ripetere l'import |
| `metadata.observations.directory_not_directory`, `metadata.observations.directory_read_failed`, `metadata.observations.directory_entry_failed` | Directory osservazioni non valida o non leggibile; verificare percorso e accesso, poi ripetere il caricamento |

I sottogruppi possono ripetere un ID quando una condizione riguarda sia schema sia riferimenti. Riferimenti operativi già presenti nella guida desktop: `guide.rs` capitoli osservazioni/importazioni e messaggi (attuale zona sorgente 91, 95, 235, 241, 259-260).

### Regole e fette dei parametri

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `parameter_rules.file.read_failed`, `parameter_rules.file.invalid`, `parameter_rules.toml.invalid`, `parameter_rules.common.missing` | File regole non leggibile/non valido, TOML invalido o file comune atteso assente; correggere percorso e permessi oppure TOML indicato, configurare la regola comune. Un file assente può essere trattato come nessuna regola, quindi `file.read_failed` riguarda il file presente ma illeggibile |
| `parameter_rules.discovery.table`, `parameter_rules.discovery.max_length_below_minimum` | Discovery non è tabella o lunghezza massima sotto il minimo; correggere forma e impostare massimo almeno pari al minimo |
| `parameter_rules.parameters.table`, `parameter_rules.rule.table`, `parameter_rules.field.required`, `parameter_rules.fields.unknown`, `parameter_rules.string.required`, `parameter_rules.string_array.required`, `parameter_rules.enabled.boolean` | Tabella/campo mancante, sconosciuto o di tipo errato; correggere i campi documentati in `parameters.toml` |
| `parameter_rules.term.unknown`, `parameter_rules.number_formats.invalid`, `parameter_rules.unit_policy.unsupported`, `parameter_rules.value_type.unsupported`, `parameter_rules.assumed_unit.required`, `parameter_rules.range.reversed`, `parameter_rules.conversions.array`, `parameter_rules.conversion.invalid`, `parameter_rules.integer.positive`, `parameter_rules.integer.limit_exceeded`, `parameter_rules.decimal.precision_exceeded`, `parameter_rules.number.finite` | Termine, enum, unità/conversione, intervallo, lista o numero non valido; correggere il valore mostrato, verificando unità canonica, soglie, precedenza e limiti di precisione |
| `parameter_slices.discovery.min_label_length_positive`, `parameter_slices.discovery.max_label_length_at_least_minimum`, `parameter_slices.discovery.max_label_words_positive`, `parameter_slices.discovery.proposal_thresholds_positive` | Minimo, soglia o numero parole non positivo, oppure massimo sotto il minimo; impostare numeri positivi e massimo almeno pari al minimo |

Fonte: `parameter_rules.rs` (25 ID unici), `parameter_slices.rs` (4 ID unici); la guida desktop descrive campi e unità nei capitoli parametri.

### Database ed export

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `database.sqlite.create_parent`, `database.sqlite.open_temporary`, `database.sqlite.enable_foreign_keys`, `database.sqlite.begin_transaction`, `database.sqlite.create_schema`, `database.sqlite.commit_transaction`, `database.sqlite.finalize` | Fase SQLite/filesystem indicata fallita; correggere la causa SQLite o OS riportata (percorso, permessi, spazio o schema) e rigenerare il database |
| `database.sqlite.duplicate_document_id` | ID documento duplicato; correggere/deduplicare gli ID input |
| `database.sqlite.insert_document`, `database.sqlite.insert_extracted_text`, `database.sqlite.index_document_fts`, `database.sqlite.insert_problem`, `database.sqlite.insert_medication`, `database.sqlite.insert_therapy`, `database.sqlite.insert_procedure`, `database.sqlite.insert_observation`, `database.sqlite.insert_observation_series`, `database.sqlite.insert_observation_point`, `database.sqlite.insert_timeline_event`, `database.sqlite.insert_dicom_study` | Inserimento in tabella indicata fallito; consultare la causa SQLite e i dati del record, correggere input/schema/runtime e rigenerare |
| `database.dicom.viewer_count_out_of_range`, `database.dicom.warning_count_out_of_range`, `database.dicom.instance_count_out_of_range` | Conteggio DICOM non rappresentabile nel tipo DB; correggere conteggio, manifest o input anomalo |
| `exports.search_index.read_size`, `exports.markdown.read_source` | Indice o sorgente Markdown non leggibile; verificare percorso e permessi e ripetere export |
| `exports.json.serialize`, `exports.javascript.serialize`, `exports.javascript.serialize_key` | Serializzazione JSON/JavaScript o chiave non riuscita; verificare il tipo/valore input indicato e correggere il modello se il dato è valido ma non serializzabile |
| `exports.filesystem.create_parent`, `exports.filesystem.write` | Creazione/scrittura export fallita; verificare percorso, permessi e spazio, poi ripetere |

Fonti: `database.rs` (23 ID unici) e `exports.rs` (7 ID unici). Gli errori SQLite/filesystem includono dettaglio di fase e causa variabile.

### Inventario e messaggi senza ID statico

| ID o sorgente | Condizione e rimedio verificati |
| --- | --- |
| `inventory.source_path_outside_root` | Percorso sorgente esce dalla root configurata; correggere root/percorso account e mantenere il file sotto la root |
| `inventory.staged_member_outside_root` | Membro archivio esce dalla root staging; rifiutare/correggere l'archivio e rifare staging |
| `inventory.filesystem_operation_failed` | Apertura/lettura/scansione/stat fallita con azione, percorso e causa OS; verificare percorso, dispositivo e permessi, quindi ripetere la scansione |
| `txt_pipeline.rs` | Non usa ID statici `OperationMessageId` per gli errori localizzati: testo libero di lettura TXT, cleanup Office, SQLite, target DB non regolare, JSON e percorsi/copie | Correggere path/input/permessi/spazio o causa SQLite; verificare parent e filesystem, poi ripetere la build. Questi testi non vanno presentati come ID localizzati |
| `privacy.rs` | Errore `ErrorCode::Privacy` con testo composto dinamicamente per root/percorso non sicuro | Correggere la root repository e collocare i dati nelle directory locali/private documentate. Non esiste un ID statico da elencare |
| `cli.info` | Etichetta di operazione/telemetria, non ID errore | Non presentare come errore applicativo |

Fonti: `inventory.rs:840-1165`, `txt_pipeline.rs:917-1645`, `privacy.rs:199-210`, `lib.rs`/`operation.rs` per `cli.info`.

### DICOM e container

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `dicom.filesystem.create_media`, `dicom.filesystem.create_previews`, `dicom.filesystem.write_preview_page`, `dicom.filesystem.remove_previous_output`, `dicom.filesystem.replace_previous_output`, `dicom.filesystem.inspect_output_path`, `dicom.filesystem.create_output_directory`, `dicom.filesystem.create_manifest_directory`, `dicom.filesystem.write_manifest` | Creazione, scrittura o sostituzione di output DICOM derivato fallita; consultare percorso e causa OS, correggere accesso/spazio/conflitto e rigenerare. Non modificare gli originali sorgente |
| `dicom.manifest.serialize` | Serializzazione manifest DICOM fallita; correggere input/stato non serializzabile e rigenerare |
| `dicom.output.unsupported_kind` | Destinazione contiene un tipo filesystem non supportato e non viene reimpostata; scegliere una directory ordinaria supportata o risolvere la voce speciale a livello OS |
| `containers.filesystem.create_build_directory`, `containers.filesystem.open_lock`, `containers.filesystem.acquire_lock`, `containers.filesystem.replace_staging`, `containers.filesystem.create_staging`, `containers.filesystem.create_container_staging`, `containers.filesystem.read_container_staging`, `containers.filesystem.read_member_metadata`, `containers.filesystem.create_manifests`, `containers.filesystem.write_manifest` | Staging/lettura/scrittura container fallita; risolvere la causa filesystem sul percorso build/staging (accesso, spazio, percorso). Per lock, verificare se un'altra build lo detiene e riprovare al termine |
| `containers.manifest.serialize` | Serializzazione manifest container fallita; correggere input/stato non serializzabile e ripetere staging/build |

Fonti: `dicom.rs` e `containers.rs`; i file DICOM originali e i contenuti sorgente dei container restano separati dagli output derivati.

### Conversione Office

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `office.filesystem.create_conversion_directory`, `office.filesystem.create_temporary_workspace`, `office.filesystem.create_derived_directory`, `office.filesystem.save_derived_pdf` | Creazione/salvataggio di directory o PDF derivato fallita; controllare percorso e causa OS, accesso/spazio, correggere e ripetere la conversione |
| `office.filesystem.exhausted_temporary_workspace_names` | Esauriti 100 nomi temporanei tentati per il workspace Office | Verificare/risolvere collisioni con directory temporanee esistenti o scegliere un parent temporaneo disponibile; non rimuovere directory non riconosciute |

Fonte: `crates/sanikey-core/src/office.rs`; questi ID descrivono conversioni/derivati e non errori di lettura clinica.

### Configurazione, profili ed editor

I 57 ID unici `config.*` in `crates/sanikey-core/src/config/` sono verificati nei moduli di parsing, validazione, sezioni e profili (i test ripetono alcuni ID). I rimedi per sottofamiglia sono:

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `config.cwd.unavailable`, `config.accounts.not_found`, `config.accounts.read_failed`, `config.toml.invalid`, `config.path.not_found`, `config.path.unresolvable` | CWD/percorso non valido oppure `accounts.toml` assente, illeggibile o TOML invalido; correggere percorso/base, accesso e sintassi indicata |
| `config.global.version.required`, `config.global.version.integer`, `config.person.required`, `config.person.table`, `config.person.fields_missing`, `config.person.fields.unknown`, `config.person.field.string_required`, `config.person.field.string_or_null_required`, `config.person.field.boolean`, `config.person.id.invalid`, `config.person.id.duplicate`, `config.person.selected.missing`, `config.person.usb_uuid.required`, `config.usb.enabled_uuid_conflict`, `config.usb.enabled_uuid_mismatch`, `config.field.string_required`, `config.field.string_or_null_required`, `config.fields.unknown`, `config.rules.selected_person_not_consumer` | Campo/schema/ID/persona/UUID mancante, sconosciuto o incoerente; correggere `accounts.toml`, usare chiavi e tipi documentati, ID validi e univoci e UUID USB coerente |
| `config.value.boolean`, `config.value.choice`, `config.value.color`, `config.value.max_length`, `config.value.nonempty_string_list`, `config.value.number`, `config.value.number_range`, `config.value.positive_integer`, `config.value.string`, `config.value.string_list`, `config.value.table` | Tipo, scelta, formato colore, lunghezza, intervallo o lista non valida; correggere il valore o la forma indicati |
| `config.dictionary.read_failed`, `config.dictionary.table`, `config.dictionary.sections_unknown`, `config.dictionary.keys.nonempty_strings`, `config.dictionary.values.nonempty_string_list`, `config.dictionary.values.nonempty_strings`, `config.dictionary.unreferenced`, `config.dictionary.candidate_not_parsed`, `config.parameter_rules.common.missing` | Dizionario non leggibile/non valido/non referenziato, termini/alias non validi o regole comuni mancanti; correggere TOML, riferimenti account e regole nel file previsto |
| `config.profile.import.path_must_be_absolute`, `config.profile.import.resolve_failed`, `config.profile.import.not_a_file`, `config.profile.import.read_failed` | Import profilo: fornire percorso assoluto risolvibile di un file account esistente, verificare accesso e correggere TOML |
| `config.profile.export.path_must_be_absolute`, `config.profile.export.path_must_differ`, `config.profile.export.base_mismatch`, `config.profile.export.create_failed`, `config.profile.export.write_failed`, `config.profile.export.verify_read_failed`, `config.profile.export.contents_differ`, `config.profile.export.accounts_differ` | Export profilo: usare destinazione assoluta distinta dall'originale e con la stessa base prevista, accessibile in lettura/scrittura; se la verifica differisce, non usare la copia e ripetere su un percorso accessibile |

Fonte: `crates/sanikey-core/src/config/` (57 literal ID unici in produzione, inclusi profili).

L'editor core ha 37 ID `editor.*` verificati in `editor.rs`:

| ID statici | Condizione e rimedio verificati |
| --- | --- |
| `editor.path.parent_missing`, `editor.draft_path.parent_missing`, `editor.path.invalid_name`, `editor.path.parent_unavailable` | Scegliere un nome file valido e un percorso padre esistente e risolvibile |
| `editor.file.invalid_utf8`, `editor.draft.invalid_toml`, `editor.file.read_failed`, `editor.file.target_not_regular`, `editor.file.inspect_read_failed` | Correggere UTF-8/TOML, verificare accesso al target e usare un file regolare |
| `editor.file.changed_since_open`, `editor.file.changed_during_edit`, `editor.file.appeared_during_create` | Ricaricare e confrontare il file dopo modifiche concorrenti; risolvere il conflitto prima di applicare |
| `editor.file.permissions_check_failed`, `editor.file.permissions_preserve_failed`, `editor.file.permissions_restore_failed`, `editor.file.permissions_sync_failed`, `editor.file.atomic_replace_failed`, `editor.temp_file.create_failed`, `editor.temp_file.write_failed`, `editor.temp_file.sync_failed`, `editor.temp_file.permissions_read_failed` | Scrittura atomica/temp fallita o permessi non preservati; verificare causa OS, accesso e spazio, poi riprovare dall'editor e controllare il file risultante |
| `editor.lock.not_regular`, `editor.lock.inspect_failed`, `editor.lock.protect_failed`, `editor.lock.acquire_failed` | Lock non valido/non acquisibile; controllare il target e attendere che finisca l'eventuale operazione concorrente prima di riprovare |
| `editor.private_draft.create_failed`, `editor.private_draft.write_failed`, `editor.private_draft.sync_failed`, `editor.private_draft.save_failed`, `editor.saved_draft.not_regular`, `editor.saved_draft.inspect_failed`, `editor.saved_draft.invalid`, `editor.saved_draft.invalid_utf8`, `editor.saved_draft.remove_failed`, `editor.saved_draft.open_failed`, `editor.saved_draft.permissions_not_private`, `editor.saved_draft.read_failed` | Bozza privata non leggibile/valida o salvataggio fallito; usare la bozza dell'app, correggere UTF-8/TOML e permessi privati, quindi salvare o rimuovere la bozza invalida tramite l'app |

L'editor desktop aggiunge sette ID `config_editor.*`: `config_editor.external_editor.poll_failed` richiede controllare il processo esterno e importare esplicitamente la bozza; `config_editor.draft.restore_unsaved_changes` richiede salvare/scartare prima del ripristino; `config_editor.draft.no_saved_draft` e `config_editor.draft.no_active_version` indicano che non c'è una bozza/versione da ripristinare/reset; `config_editor.apply.incomplete_form_inputs` richiede completare o scartare i campi guidati; `config_editor.apply.invalid_toml_syntax` richiede correggere TOML; `config_editor.apply.context_not_ready` richiede risolvere modifiche esterne, altre bozze non salvate o contesto obsoleto prima di applicare. Fonte: `crates/sanikey-desktop/src/config_editor.rs`.

Le preferenze desktop hanno quattro ID: `desktop.settings.font_unreadable` richiede selezionare un font disponibile o ripristinare il default; `desktop.settings.load_failed`, `desktop.settings.reload_failed` e `desktop.settings.save_failed` richiedono verificare configurazione `settings.toml`, percorso/accesso e causa OS, quindi riprovare caricamento/ricarica/salvataggio. Fonti: `crates/sanikey-desktop/src/main.rs` e `settings.rs`.

## Helper analizzati, inventario non ancora chiuso

| Helper/sorgente | Evidenza verificata | Stato |
| --- | --- | --- |
| `aifa.rs::aifa_persistence_error_localized` | Riceve `id`, template IT/FR e argomenti dal chiamante | ID e rimedi di tutti i chiamanti non ancora raccolti |
| `aifa.rs::aifa_persistence_error_localized` e messaggi AIFA | 30 ID unici censiti nei call site di produzione; scritture atomiche e cause rete/OS possono includere dettagli dinamici | Rimedi raggruppati per classe; verificare traduzioni e casi di retry per ciascun ID |
| `build.rs::structured_build_error`, download AIFA e `filesystem_error` | Tutti i 14 ID build elencati verificati nei call site; filesystem include cause OS variabili | Copertura dei call site localizzati verificata; messaggi di helper non localizzati e dettagli OS da classificare |
| `frontend.rs::filesystem_error` | `frontend.filesystem_error` usato nei quattro contesti di creazione/copia/scrittura; template statico e causa OS dinamica | Copertura dei quattro call site verificata; dettaglio OS variabile |
| `desktop/main.rs` wrapper build persona | `desktop.build.patient_failed` applicato a errori di build per persona e annida il dettaglio | Wrapper verificato; l'inventario delle cause sottostanti resta distribuito tra helper build |
| `inventory.rs::inventory_error` | Tre ID statici verificati: source fuori root, membro staging fuori root, errore filesystem con azione/percorso/causa | Correggere il source root, rifiutare/riparare l'archivio non sicuro, correggere causa OS e ripetere scansione |
| `metadata/io.rs::io_error` | Quattro condizioni statiche sopra elencate; dettaglio parser/I/O variabile | Voci verificate; mantenere causa parser/I/O per diagnosi |
| `metadata/load.rs::load_error` e controlli candidati/import | Due ID `metadata.load.*`, sette `metadata.candidate.*` e tre `metadata.observations.*` censiti; due ID `observations.*` aggiuntivi nel modulo | Voci applicative verificate; la causa filesystem può restare dinamica |
| `metadata/parse/mod.rs::parse_error` | Tre ID statici censiti nei parser timeline/clinical | Verificare che il censimento includa ogni modulo parser e dettagliare i rimedi |
| `metadata/validation.rs::validation_error` | Sei ID verificati sopra | Verifica dei literal ID di questo modulo, esclusi i test che ripetono gli ID |
| `metadata/value.rs::value_message` | Sette ID verificati sopra; l'helper prende template dal chiamante | Verifica dei literal ID di questo modulo |
| `parameter_reports.rs::localized_report_error` | Cinque call site diretti elencati sopra | Verifica iniziale; non prova completezza degli errori del sottosistema report |
| `usb_copy.rs::localized_usb_error` | Helper parametrico; quattro wrapper statici verificati separatamente | Mappare gli altri ID; conservare la natura dinamica delle cause I/O |
| `usb_image.rs::configuration_error_localized` | Passata lessicale ha 67 candidati ID nella sorgente; helper filesystem ha contesti statici con fallback non catalogato | Classificare ogni call site in produzione, rimedio di validazione/copia e dettagli filesystem dinamici |
| `usb_copy.rs` | Passata lessicale ha 47 candidati ID nella sorgente; quattro wrapper `wrapped_validation_error` censiti sopra | Separare gli altri ID effettivi dai test/operation label e collegare rimedi a check/cause |
| `linux_volume.rs::localized_usb_error` | Nove literal ID candidati nel modulo | Mappare ID e controlli volume, distinguere spazio/identità/filesystem da cause OS variabili |
| `observation_imports.rs::observation_message` | 73 ID unici `observations.*` censiti; con tre ID directory e due ID di conflitto/esclusione da `metadata/load.rs` il gruppo è 78 | Rimedio per ogni gruppo nella tabella; verificare traduzioni e cause dinamiche |
| `settings.rs::localized_error` | Riceve ID e template dal chiamante; i dettagli di `io::Error` possono essere esterni | Mappare chiamanti e cause dinamiche |

Il candidato `operation.rs::new` non è un catalogo: riceve testo libero. Altri `OperationError::new` e messaggi provenienti da librerie restano fuori dal registro statico finché non vengono classificati nei rispettivi call site.

## Prossimi passi verificabili

1. Per ogni helper parametrico, raccogliere call site di produzione e ignorare esplicitamente `cfg(test)`, fixture e documentazione.
2. Registrare ID, template italiano e condizione direttamente dal call site; non inferire l'ID dal prefisso della famiglia.
3. Associare un rimedio soltanto dopo aver letto il controllo che emette l'errore. Se il messaggio ha una causa annidata, indicare di leggere anche quella.
4. Separare i dettagli esterni variabili dal contesto applicativo statico e mantenerli nel percorso diagnostico locale.
5. Verificare traduzioni e copertura dei template per ogni ID prima di trasferire una voce nella guida utente come indicazione stabile.
