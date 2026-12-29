use super::{
    BuildCounts, BuildMode, BuildOptions, PatientBuildResult, build_all, build_error,
    build_patient, build_patient_with_excluded_sources, collect_files,
    ensure_leaflet_downloads_succeeded, ensure_therapy_leaflets_complete, filesystem_error,
    merge_parameter_observations, structured_build_error, trace_patient_result_paths,
    trace_person_paths,
};
use crate::aifa::{
    LeafletDownloadFailure, LeafletDownloadResult, LocalizedLeafletDownloadFailure,
    LocalizedLeafletDownloadResult,
};
use crate::config::{
    AccountsConfig, IngestionConfig, PersonConfig, SearchConfig, UiConfig, UsbConfig,
};
use crate::logging::{Component, Level, Session, TraceField, TraceValue};
use crate::metadata::{
    CuratedMetadata, DocumentRecord, MedicationLeaflet, ObservationSeries, TherapyEpisode,
};
use crate::observation_imports::import_observations;
use crate::operation::{LocalizedMessage, OperationLocale, OperationMessageId};
use crate::pdf::{ExtractedText, TextPageSpan};
use serde_json::Value;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[test]
fn structured_build_errors_render_in_all_desktop_locales() {
    let error = structured_build_error(
        "metadati preflight mancanti: patient-a",
        "build.preflight_metadata_missing",
        "metadati preflight mancanti: {person_id}",
        "métadonnées de préflight manquantes : {person_id}",
        &[("person_id", "patient-a".to_owned())],
    );
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let rendered = error
            .localized_message(locale)
            .expect("translated build error");
        assert!(rendered.contains("patient-a"));
        assert!(!rendered.contains("{person_id}"));
        assert!(!rendered.contains("metadati"));
    }
}

#[test]
fn build_projections_redact_recognizable_secrets_in_person_identifiers() {
    let temp = TestDirectory::new();
    let patient = person(&temp.0, "api_key=SYNTHETIC-BUILD-PERSON-SECRET");
    let config = accounts_config(&temp.0, vec![patient]);
    let patient_result = PatientBuildResult {
        patient_id: "password=SYNTHETIC-BUILD-RESULT-SECRET".to_owned(),
        build_root: temp.0.join("build"),
        counts: BuildCounts::default(),
        duplicates: 0,
        warnings: 0,
        warning_messages: vec![],
        database: temp.0.join("db"),
        manifest: temp.0.join("manifest"),
        checksums: temp.0.join("checksums"),
        report: temp.0.join("report"),
    };
    let encoded_config = super::trace_accounts_paths(&config).to_json().to_string();
    let encoded_result = super::trace_patient_results_paths(&Ok(vec![patient_result]))
        .to_json()
        .to_string();
    let document = trace_document_record(
        temp.0.join("document"),
        "api_key=SYNTHETIC-DOCUMENT-ID-SECRET",
    );
    let encoded_document = super::trace_document_paths(&[document])
        .to_json()
        .to_string();
    assert!(!encoded_config.contains("SYNTHETIC-BUILD-PERSON-SECRET"));
    assert!(!encoded_result.contains("SYNTHETIC-BUILD-RESULT-SECRET"));
    assert!(!encoded_document.contains("SYNTHETIC-DOCUMENT-ID-SECRET"));
    assert!(encoded_config.contains("secret_omitted"));
    assert!(encoded_result.contains("secret_omitted"));
}

#[test]
fn build_projection_helpers_trace_classified_values_and_preserve_lazy_debug() {
    let temp = TestDirectory::new();
    let marker = "synthetic-build-projection-api-key-3841";
    let patient = person(&temp.0, &format!("api_key={marker}"));
    let config = accounts_config(&temp.0, vec![patient]);
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("projection-trace"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace per helper build");
    let debug_calls = Arc::new(AtomicUsize::new(0));
    let projected = session.scoped(|| {
        let config_projection = super::trace_accounts_paths(&config);
        let debug_projection = super::trace_debug(&CountingDebug(debug_calls.clone()));
        (config_projection, debug_projection)
    });
    assert_eq!(debug_calls.load(Ordering::Relaxed), 1);
    assert!(projected.0.to_json().to_string().contains("secret_omitted"));
    assert!(projected.1.to_json().to_string().contains("secret_omitted"));
    assert!(
        !projected
            .1
            .to_json()
            .to_string()
            .contains("synthetic-build-projection-debug-secret")
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log helper build");
    assert!(!log.contains(marker));
    assert!(log.contains("secret_omitted"));
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record helper build"))
        .collect::<Vec<_>>();
    for function in [
        "build::trace_accounts_paths",
        "build::trace_person_paths",
        "build::trace_debug",
    ] {
        let entry = records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .unwrap_or_else(|| panic!("ingresso helper mancante: {function}"));
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == entry["call_id"]
        }));
    }
    let accounts_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "build::trace_accounts_paths"
        })
        .expect("ingresso accounts paths");
    let person_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "build::trace_person_paths"
        })
        .expect("ingresso person paths");
    assert_eq!(person_entry["parent_call_id"], accounts_entry["call_id"]);

    let (disabled_session, disabled_log_path) = Session::create_in_directory_with_level(
        &temp.0.join("projection-diagnostic"),
        Component::Core,
        Level::Diagnostic,
    )
    .expect("sessione Diagnostic per helper build");
    let disabled_projection =
        disabled_session.scoped(|| super::trace_person_paths(&config.people[0]));
    assert!(
        disabled_projection
            .to_json()
            .to_string()
            .contains("source_documents")
    );
    drop(disabled_session);
    let disabled_log = fs::read_to_string(disabled_log_path).expect("log Diagnostic helper build");
    assert!(!disabled_log.contains("build::trace_person_paths"));
}

struct CountingDebug(Arc<AtomicUsize>);

impl std::fmt::Debug for CountingDebug {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fetch_add(1, Ordering::Relaxed);
        formatter.write_str("api_key=synthetic-build-projection-debug-secret")
    }
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sanikey-build-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path, id: &str) -> PersonConfig {
    let base = root.join("patients").join(id);
    PersonConfig {
        id: id.to_owned(),
        display_name: format!("Persona {id}"),
        source_documents: base.join("documents"),
        metadata_directory: base.join("metadata"),
        local_build: root.join("generated").join(id),
        usb_uuid: "SYNTHETIC-UUID".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn build_options(mode: BuildMode) -> BuildOptions {
    BuildOptions {
        mode,
        force_pdf_ocr: false,
        parameter_debug: false,
    }
}

fn trace_document_record(path: PathBuf, document_id: &str) -> DocumentRecord {
    DocumentRecord {
        document_id: document_id.to_owned(),
        patient_id: "patient-synthetic".into(),
        path,
        title: format!("Titolo {document_id}"),
        category: "laboratorio".into(),
        kind: "text".into(),
        sha256: format!("sha256-{document_id}"),
        date: Some("2026-10-12".into()),
        series: Some("serie sintetica".into()),
        tags: vec!["sintetico".into(), "build".into()],
        origin: "source".into(),
        container_id: None,
        internal_path: None,
    }
}

fn trace_debug_argument<T: std::fmt::Debug>(value: &T) -> Value {
    serde_json::json!({
        "kind": "data",
        "value": {
            "format": "rust_debug",
            "value": format!("{value:#?}"),
        }
    })
}

fn trace_debug_result<T: std::fmt::Debug>(value: &T, native_paths: Value) -> Value {
    serde_json::json!({
        "kind": "data",
        "value": {
            "format": "rust_debug",
            "value": format!("{value:#?}"),
            "native_paths": native_paths,
        }
    })
}

fn trace_document_paths_expected(documents: &[DocumentRecord]) -> Value {
    serde_json::json!({
        "kind": "data",
        "value": documents.iter().enumerate().map(|(index, document)| {
            serde_json::json!({
                "index": index,
                "document_id": document.document_id,
                "path": TraceValue::path(&document.path).to_json(),
            })
        }).collect::<Vec<_>>(),
    })
}

fn assert_complete_trace_call(records: &[Value], function: &str, arguments: Value, result: Value) {
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["arguments"] == arguments
        })
        .unwrap_or_else(|| panic!("ingresso completo assente: {function}"));
    assert!(
        entry["call_id"].is_u64(),
        "call_id non numerico: {function}"
    );
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == entry["call_id"]
        })
        .unwrap_or_else(|| panic!("uscita non correlata: {function}"));
    assert_eq!(exit["outcome"], "returned", "esito inatteso: {function}");
    assert!(exit["duration_ms"].is_u64(), "durata assente: {function}");
    assert_eq!(exit["result"], result, "risultato diverso: {function}");
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in entries {
        archive
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("membro ZIP sintetico");
        archive
            .write_all(contents)
            .expect("contenuto ZIP sintetico");
    }
    fs::write(
        path,
        archive
            .finish()
            .expect("ZIP sintetico completo")
            .into_inner(),
    )
    .expect("archivio sintetico scritto");
}

#[test]
fn incremental_build_reuses_extraction_and_invalidates_changed_sources() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-a");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let source = person.source_documents.join("2026-01-02 report.txt");
    fs::write(&source, "Peso 70 kg\nDocumento sintetico").expect("documento sintetico");

    let first = build_patient(&person, build_options(BuildMode::Incremental))
        .expect("prima build incrementale");
    let first_checksums = fs::read_to_string(&first.checksums).expect("checksum iniziali");
    assert_eq!(first.counts.extracted_documents, 1);
    assert_eq!(first.counts.cached_documents, 0);
    assert_eq!(
        fs::read(&source).expect("originale preservato"),
        b"Peso 70 kg\nDocumento sintetico"
    );

    let second = build_patient(&person, build_options(BuildMode::Incremental))
        .expect("build incrementale ripetuta");
    assert_eq!(second.counts.extracted_documents, 0);
    assert_eq!(second.counts.cached_documents, 1);
    assert_eq!(
        fs::read_to_string(&second.checksums).expect("checksum ripetuti"),
        first_checksums
    );

    fs::write(&source, "Peso 71 kg\nDocumento sintetico aggiornato")
        .expect("modifica sintetica del documento");
    let changed = build_patient(&person, build_options(BuildMode::Incremental))
        .expect("build dopo modifica sorgente");
    assert_eq!(changed.counts.extracted_documents, 1);
    assert_eq!(changed.counts.cached_documents, 0);

    let full = build_patient(&person, build_options(BuildMode::Full)).expect("build completa");
    assert_eq!(full.counts.extracted_documents, 1);
    assert_eq!(full.counts.cached_documents, 0);
    assert_eq!(
        read_json(&full.manifest)["build_mode"],
        Value::String("full".to_owned())
    );
    let full_database = fs::read(&full.database).expect("database full");
    let incremental = build_patient(&person, build_options(BuildMode::Incremental))
        .expect("build incrementale equivalente");
    assert_eq!(incremental.counts.cached_documents, 1);
    assert_eq!(
        fs::read(&incremental.database).expect("database incrementale"),
        full_database
    );
    let validation = build_patient(&person, build_options(BuildMode::Validation))
        .expect("build validation senza cache");
    assert_eq!(validation.counts.extracted_documents, 1);
    assert_eq!(validation.counts.cached_documents, 0);
}

#[test]
fn build_all_runs_enabled_people_in_configuration_order() {
    let temp = TestDirectory::new();
    let mut first = person(&temp.0, "synthetic-a");
    first.source_documents = temp.0.join("patients/synthetic-a/documents");
    fs::create_dir_all(&first.source_documents).expect("directory prima persona");
    fs::write(
        first.source_documents.join("a.txt"),
        "Prima persona sintetica",
    )
    .expect("documento prima persona");
    let mut disabled = person(&temp.0, "disabled");
    disabled.enabled = false;
    let last = person(&temp.0, "synthetic-b");
    fs::create_dir_all(&last.source_documents).expect("directory seconda persona");
    fs::write(
        last.source_documents.join("b.txt"),
        "Seconda persona sintetica",
    )
    .expect("documento seconda persona");
    let config = AccountsConfig {
        config_version: 1,
        people: vec![first, disabled, last],
        path: temp.0.join("config/accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    };

    let results =
        build_all(&config, build_options(BuildMode::Full)).expect("build tutte le persone");

    assert_eq!(
        results
            .iter()
            .map(|result| result.patient_id.as_str())
            .collect::<Vec<_>>(),
        vec!["synthetic-a", "synthetic-b"]
    );
    assert!(results.iter().all(|result| result.database.is_file()));
}

#[test]
fn build_all_keeps_completed_output_and_resumes_after_a_later_failure() {
    let temp = TestDirectory::new();
    let first = person(&temp.0, "synthetic-a");
    fs::create_dir_all(&first.source_documents).expect("directory prima persona");
    fs::write(
        first.source_documents.join("a.txt"),
        "Prima persona sintetica",
    )
    .expect("documento prima persona");

    let second = person(&temp.0, "synthetic-b");
    fs::create_dir_all(&second.source_documents).expect("directory seconda persona");
    fs::write(
        second.source_documents.join("b.txt"),
        "Seconda persona sintetica",
    )
    .expect("documento seconda persona");
    fs::create_dir_all(
        second
            .local_build
            .parent()
            .expect("parent build seconda persona"),
    )
    .expect("directory generated");
    fs::write(&second.local_build, "blocco sintetico").expect("blocco build sintetico");

    let config = accounts_config(&temp.0, vec![first.clone(), second.clone()]);
    assert!(build_all(&config, build_options(BuildMode::Incremental)).is_err());
    assert!(
        first
            .local_build
            .join("database/medical_archive.db")
            .is_file()
    );

    fs::remove_file(&second.local_build).expect("rimozione blocco sintetico");
    let resumed = build_all(&config, build_options(BuildMode::Incremental))
        .expect("ripresa build multi-persona");
    assert_eq!(resumed.len(), 2);
    assert_eq!(resumed[0].counts.cached_documents, 1);
    assert_eq!(resumed[0].counts.extracted_documents, 0);
    assert_eq!(resumed[1].counts.extracted_documents, 1);
}

#[test]
fn invalid_cache_and_forced_ocr_mode_reextract_instead_of_reusing_entries() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-cache");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("report.txt"),
        "Testo sintetico",
    )
    .expect("documento sintetico");

    build_patient(&person, build_options(BuildMode::Incremental)).expect("prima build");
    fs::write(
        person.local_build.join("cache/extracted_text.json"),
        "{cache non valido",
    )
    .expect("cache corrotta sintetica");
    let invalidated =
        build_patient(&person, build_options(BuildMode::Incremental)).expect("cache invalida");
    assert_eq!(invalidated.counts.extracted_documents, 1);
    assert_eq!(invalidated.counts.cached_documents, 0);

    let forced = build_patient(
        &person,
        BuildOptions {
            force_pdf_ocr: true,
            ..build_options(BuildMode::Incremental)
        },
    )
    .expect("build con OCR forzato");
    assert_eq!(forced.counts.extracted_documents, 1);
    assert_eq!(forced.counts.cached_documents, 0);
}

#[test]
fn duplicate_source_content_is_built_once_and_reported() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-duplicates");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("first.txt"),
        "Contenuto sintetico",
    )
    .expect("primo documento");
    fs::write(
        person.source_documents.join("second.txt"),
        "Contenuto sintetico",
    )
    .expect("secondo documento duplicato");

    let result = build_patient(&person, build_options(BuildMode::Full)).expect("build duplicati");

    assert_eq!(result.counts.documents, 1);
    assert_eq!(result.counts.total_records, 1);
    assert_eq!(result.duplicates, 1);
    assert!(
        result
            .warning_messages
            .iter()
            .any(|warning| warning.contains("duplicato"))
    );
}

#[test]
fn excluded_source_paths_apply_only_to_one_build_and_keep_cache_consistent() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-excluded-source");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let excluded = person.source_documents.join("a-duplicate.txt");
    let retained_duplicate = person.source_documents.join("b-duplicate.txt");
    let unique = person.source_documents.join("c-unique.txt");
    fs::write(&excluded, "Contenuto duplicato sintetico").expect("duplicato escluso");
    fs::write(&retained_duplicate, "Contenuto duplicato sintetico").expect("duplicato mantenuto");
    fs::write(&unique, "Contenuto distinto sintetico").expect("documento distinto");

    let filtered = build_patient_with_excluded_sources(
        &person,
        build_options(BuildMode::Full),
        std::slice::from_ref(&excluded),
    )
    .expect("build con esclusione puntuale");
    assert_eq!(filtered.counts.documents, 2);
    assert_eq!(filtered.counts.total_records, 2);
    assert_eq!(filtered.duplicates, 0);
    assert_eq!(filtered.counts.extracted_documents, 2);
    assert_eq!(
        fs::read(&excluded).expect("originale escluso preservato"),
        b"Contenuto duplicato sintetico"
    );
    assert_eq!(
        fs::read(&retained_duplicate).expect("originale incluso preservato"),
        b"Contenuto duplicato sintetico"
    );

    let database = rusqlite::Connection::open(&filtered.database).expect("database filtrato");
    let included_paths: Vec<String> = database
        .prepare("SELECT path FROM documents ORDER BY path")
        .expect("query documenti")
        .query_map([], |row| row.get(0))
        .expect("righe documenti")
        .collect::<Result<_, _>>()
        .expect("percorsi documenti");
    assert_eq!(included_paths.len(), 2);
    assert!(
        included_paths
            .iter()
            .all(|path| !path.contains("a-duplicate.txt"))
    );
    assert!(
        included_paths
            .iter()
            .any(|path| path.contains("b-duplicate.txt"))
    );

    let repeated = build_patient_with_excluded_sources(
        &person,
        build_options(BuildMode::Incremental),
        std::slice::from_ref(&excluded),
    )
    .expect("ripetizione incrementale con esclusione");
    assert_eq!(repeated.counts.cached_documents, 2);
    assert_eq!(repeated.counts.extracted_documents, 0);

    let restored = build_patient(&person, build_options(BuildMode::Incremental))
        .expect("build ordinaria successiva");
    assert_eq!(restored.counts.documents, 2);
    assert_eq!(restored.duplicates, 1);
    assert_eq!(restored.counts.cached_documents, 1);
    assert_eq!(restored.counts.extracted_documents, 1);
    assert!(
        fs::read(&excluded)
            .expect("originale ancora presente")
            .starts_with(b"Contenuto")
    );
}

#[test]
fn unsupported_csv_extraction_warning_is_persisted_in_the_cache() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-csv-warning");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(person.source_documents.join("table.csv"), "a,b\n1,2\n")
        .expect("CSV sintetico non supportato");
    let built =
        build_patient(&person, build_options(BuildMode::Full)).expect("build CSV sintetico");
    assert_eq!(
        built
            .warning_messages
            .iter()
            .filter(|warning| warning.contains("estrazione testo non supportata per .csv"))
            .count(),
        1,
        "il warning statico non deve duplicare quello dell'estrazione"
    );
    let documents =
        crate::inventory::scan_document_inventory(&person).expect("inventario CSV sintetico");
    let cache: Value = serde_json::from_slice(
        &fs::read(person.local_build.join("cache/extracted_text.json"))
            .expect("cache estrazione CSV leggibile"),
    )
    .expect("cache estrazione CSV JSON");
    assert_eq!(
        cache["documents"][&documents[0].document_id]["warnings"],
        serde_json::json!(["estrazione testo non supportata per .csv"])
    );

    let cache_path = person.local_build.join("cache/extracted_text.json");
    let mut stale_cache: Value = serde_json::from_slice(
        &fs::read(&cache_path).expect("cache leggibile per simulare versione precedente"),
    )
    .expect("cache precedente JSON");
    stale_cache["documents"][&documents[0].document_id]["warnings"] = serde_json::json!([]);
    fs::write(
        &cache_path,
        serde_json::to_vec(&stale_cache).expect("cache precedente serializzata"),
    )
    .expect("cache precedente scritta");
    let reused =
        super::extract_documents(&person, &documents, build_options(BuildMode::Incremental))
            .expect("riuso cache CSV");
    assert_eq!(reused.cached, 1);
    assert_eq!(reused.extracted, 0);
    assert_eq!(
        reused.items[0].warnings,
        ["estrazione testo non supportata per .csv"]
    );
}

#[test]
fn legacy_text_cache_reextracts_changed_formats_then_reuses_current_entries() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-cache-extraction-version");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");

    let archive_path = person.source_documents.join("records.zip");
    write_zip(
        &archive_path,
        &[("report.txt", b"synthetic archive payload")],
    );
    let pdf_path = person.source_documents.join("report.pdf");
    fs::write(&pdf_path, b"synthetic PDF bytes").expect("PDF sintetico");
    let text_path = person.source_documents.join("notes.txt");
    fs::write(&text_path, b"synthetic text bytes").expect("testo sintetico");

    let mut archive = trace_document_record(archive_path, "archive-id");
    archive.kind = "archive".into();
    let mut pdf = trace_document_record(pdf_path, "pdf-id");
    pdf.kind = "pdf".into();
    let text = trace_document_record(text_path, "text-id");
    let archived = ExtractedText {
        document_id: archive.document_id.clone(),
        text: "legacy archive inventory".into(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
    };
    let cached_pdf = ExtractedText {
        document_id: pdf.document_id.clone(),
        text: "cached OCR text from baseline".into(),
        warnings: vec!["cached OCR warning".into()],
        page_spans: vec![TextPageSpan {
            page_number: 1,
            character_start: 0,
            character_end: 30,
        }],
    };
    let cached_text = ExtractedText {
        document_id: text.document_id.clone(),
        text: "cached plain text".into(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
    };
    let legacy_entry = |document: &DocumentRecord, extracted: &ExtractedText| {
        let mut entry = super::extraction_cache_entry(document, extracted);
        entry
            .as_object_mut()
            .expect("entry cache oggetto")
            .remove("text_extraction_version");
        entry
    };
    let entries = serde_json::json!({
        archive.document_id.clone(): legacy_entry(&archive, &archived),
        pdf.document_id.clone(): legacy_entry(&pdf, &cached_pdf),
        text.document_id.clone(): legacy_entry(&text, &cached_text),
    });
    let cache_path = person.local_build.join("cache/extracted_text.json");
    fs::create_dir_all(cache_path.parent().unwrap()).expect("directory cache");
    fs::write(
        &cache_path,
        serde_json::to_vec(&serde_json::json!({
            "schema_version": super::CACHE_SCHEMA_VERSION,
            "documents": entries,
        }))
        .unwrap(),
    )
    .expect("cache legacy scritta");

    let documents = [archive, pdf, text];
    let migrated =
        super::extract_documents(&person, &documents, build_options(BuildMode::Incremental))
            .expect("migrazione selettiva della cache");

    assert_eq!(migrated.extracted, 1);
    assert_eq!(migrated.cached, 2);
    assert_eq!(
        migrated.items[0].text,
        "contenuto archivio zip:\nreport.txt"
    );
    assert_eq!(migrated.items[1], cached_pdf);
    assert_eq!(migrated.items[2], cached_text);
    let migrated_cache: Value = serde_json::from_slice(&fs::read(&cache_path).unwrap()).unwrap();
    assert_eq!(
        migrated_cache["documents"]["archive-id"]["text_extraction_version"],
        super::DIRECT_TEXT_EXTRACTION_VERSION
    );
    assert!(
        migrated_cache["documents"]["pdf-id"]
            .get("text_extraction_version")
            .is_none()
    );
    assert!(
        migrated_cache["documents"]["text-id"]
            .get("text_extraction_version")
            .is_none()
    );

    let reused =
        super::extract_documents(&person, &documents, build_options(BuildMode::Incremental))
            .expect("riuso cache migrata");

    assert_eq!(reused.extracted, 0);
    assert_eq!(reused.cached, 3);
    assert_eq!(reused.items, migrated.items);
}

#[test]
fn build_patient_persists_current_rust_imported_observations() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-observations");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("peso.csv"),
        "Data,Peso\n2026-01-02,70.5\n",
    )
    .expect("CSV osservazioni sintetico");
    fs::create_dir_all(&person.metadata_directory).expect("directory metadati");
    fs::write(
        person.metadata_directory.join("observation_imports.toml"),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='peso.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
    )
    .expect("manifest import sintetico");

    let imported = import_observations(&person.metadata_directory, &person.source_documents)
        .expect("importazione Rust sintetica");
    assert_eq!(imported.series.len(), 1);
    assert_eq!(imported.points.len(), 1);

    let mut progress = Vec::new();
    let built = super::build_patient_with_progress(
        &person,
        build_options(BuildMode::Full),
        &[],
        &[],
        &mut |value| progress.push(value),
    )
    .expect("build singola con osservazioni importate");
    assert_eq!(progress.first(), Some(&0));
    assert_eq!(progress.last(), Some(&100));
    assert!(progress.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(progress.contains(&20));
    assert!(progress.contains(&70));
    let database = rusqlite::Connection::open(&built.database).expect("database creato");
    let observation_count: i64 = database
        .query_row("SELECT COUNT(*) FROM observation_points", [], |row| {
            row.get(0)
        })
        .expect("conteggio punti osservazione");
    let imported_value: f64 = database
        .query_row(
            "SELECT numeric_value FROM observation_points WHERE series_id = 'peso'",
            [],
            |row| row.get(0),
        )
        .expect("valore osservazione importato");
    let series_count: i64 = database
        .query_row(
            "SELECT COUNT(*) FROM observation_series WHERE id = 'peso'",
            [],
            |row| row.get(0),
        )
        .expect("serie importata");

    assert_eq!(observation_count, 1);
    assert_eq!(imported_value, 70.5);
    assert_eq!(series_count, 1);

    let database_before = fs::read(&built.database).expect("database prima del preflight");
    fs::remove_file(person.metadata_directory.join("observation_imports.toml"))
        .expect("manifest rimosso per simulare metadati incoerenti");
    let mut failed_progress = Vec::new();
    let error = super::build_patient_with_progress(
        &person,
        build_options(BuildMode::Full),
        &[],
        &[],
        &mut |value| failed_progress.push(value),
    )
    .expect_err("build deve rifiutare output importati privi del manifest");
    assert!(!failed_progress.contains(&100));
    assert!(error.message().contains("manifest assente"));
    assert_eq!(
        fs::read(&built.database).expect("database conservato dopo il rifiuto"),
        database_before
    );
}

#[test]
fn build_omits_explicit_conflict_from_database_and_report_records_choice() {
    use crate::metadata::{
        observation_conflicts_for_build, prepare_people_metadata,
        prepare_people_metadata_with_observation_exclusions,
    };
    let temp = TestDirectory::new();
    let patient = person(&temp.0, "synthetic-conflict");
    fs::create_dir_all(&patient.source_documents).unwrap();
    fs::create_dir_all(&patient.metadata_directory).unwrap();
    let source = patient.source_documents.join("input.csv");
    fs::write(&source, "Data,Peso\n2026-01-02,70.5\n").unwrap();
    fs::write(
        patient.source_documents.join("20260102 referto.txt"),
        "Peso 75 kg\n",
    )
    .unwrap();
    let manifest = patient.metadata_directory.join("observation_imports.toml");
    fs::write(&manifest, "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n").unwrap();
    import_observations(&patient.metadata_directory, &patient.source_documents).unwrap();
    let imported_path = patient
        .metadata_directory
        .join("observations/imported/points.toml");
    let curated_path = patient.metadata_directory.join("observations/peso.toml");
    let imported = fs::read(&imported_path).unwrap();
    let curated = String::from_utf8(imported.clone())
        .unwrap()
        .replace("numeric_value = 70.5", "numeric_value = 70.6");
    fs::write(&curated_path, &curated).unwrap();
    let conflicts =
        observation_conflicts_for_build(&patient.metadata_directory, &patient.source_documents)
            .unwrap();
    assert_eq!(conflicts.len(), 1);
    let config = accounts_config(&temp.0, vec![patient.clone()]);
    assert!(prepare_people_metadata(&config, &temp.0).is_err());
    let selections = std::collections::HashMap::from([(patient.id.clone(), conflicts.clone())]);
    let reviewed =
        prepare_people_metadata_with_observation_exclusions(&config, &temp.0, &selections).unwrap();
    assert!(reviewed[0].metadata.observation_points.is_empty());
    let inventory = crate::inventory::scan_document_inventory(&patient).unwrap();
    let extracted =
        super::extract_documents(&patient, &inventory, build_options(BuildMode::Incremental))
            .unwrap();
    let vital_signs = crate::vital_signs::extract_vital_signs(&inventory, &extracted.items, None);
    let derived_id = vital_signs
        .points
        .iter()
        .find(|point| point.series_id == "peso" && point.observation_date == "2026-01-02")
        .expect("punto derivato corrispondente al conflitto")
        .id
        .clone();
    let wrong_person =
        std::collections::HashMap::from([("different-person".to_owned(), conflicts.clone())]);
    assert!(
        prepare_people_metadata_with_observation_exclusions(&config, &temp.0, &wrong_person)
            .is_err()
    );
    assert!(build_patient(&patient, build_options(BuildMode::Incremental)).is_err());
    for _ in 0..2 {
        let built = super::build_patient_with_observation_exclusions(
            &patient,
            build_options(BuildMode::Incremental),
            &[],
            &conflicts,
        )
        .expect("build con esclusione esplicita");
        let database = rusqlite::Connection::open(&built.database).unwrap();
        let count: i64 = database
            .query_row(
                "SELECT COUNT(*) FROM observation_points WHERE id = ?1",
                [conflicts[0].point_id()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        let derived: i64 = database.query_row("SELECT COUNT(*) FROM observation_points WHERE series_id = 'peso' AND observation_date = '2026-01-02' AND source_kind = 'document-extraction'", [], |row| row.get(0)).unwrap();
        assert_eq!(derived, 1);
        let frontend_data = fs::read_to_string(built.build_root.join("web/data.js")).unwrap();
        assert!(!frontend_data.contains(conflicts[0].point_id()));
        assert!(frontend_data.contains(&derived_id));
        let report = read_json(&built.report);
        let expected_warning = format!(
            "Punto {} escluso dalle serie di osservazioni della build su scelta dell'utente; punti derivati, documenti originali e report di estrazione possono ancora contenere la misura.",
            conflicts[0].point_id()
        );
        assert!(
            report["warning_messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|message| message.as_str() == Some(expected_warning.as_str()))
        );
    }
    assert_eq!(fs::read(&imported_path).unwrap(), imported);
    assert_eq!(fs::read_to_string(&curated_path).unwrap(), curated);
    fs::write(
        &curated_path,
        curated.replace("numeric_value = 70.6", "numeric_value = 72.5"),
    )
    .unwrap();
    assert!(
        prepare_people_metadata_with_observation_exclusions(&config, &temp.0, &selections).is_err()
    );
    assert!(
        super::build_patient_with_observation_exclusions(
            &patient,
            build_options(BuildMode::Incremental),
            &[],
            &conflicts
        )
        .is_err()
    );
}

#[test]
fn archive_duplicates_are_deduplicated_but_excluded_readmes_are_ignored() {
    let temp = TestDirectory::new();
    let mut person = person(&temp.0, "synthetic-archive-duplicates");
    person.ingestion.exclude_patterns = vec!["README.md".to_owned()];
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let report = b"Peso 70 kg\nDocumento clinico sintetico";
    fs::write(person.source_documents.join("report.txt"), report).expect("documento sintetico");
    write_zip(
        &person.source_documents.join("bundle.zip"),
        &[("report.txt", report), ("README.md", report)],
    );

    let result = build_patient(&person, build_options(BuildMode::Full))
        .expect("build deduplicata con README escluso");

    assert_eq!(result.counts.documents, 2);
    assert_eq!(result.counts.derived_documents, 1);
    assert_eq!(result.counts.total_records, 2);
    assert_eq!(result.duplicates, 1);
    let duplicate_warning = result
        .warning_messages
        .iter()
        .find(|warning| warning.contains("duplicato"))
        .expect("duplicato del documento incluso segnalato");
    assert!(duplicate_warning.contains("report.txt"));
    assert!(!duplicate_warning.contains("README.md"));

    let database = rusqlite::Connection::open(&result.database).expect("database creato");
    let document_count: i64 = database
        .query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))
        .expect("conteggio documenti");
    let readme_count: i64 = database
        .query_row(
            "SELECT COUNT(*) FROM documents WHERE path LIKE '%README.md%' OR internal_path = 'README.md'",
            [],
            |row| row.get(0),
        )
        .expect("conteggio README");
    assert_eq!(document_count, 2);
    assert_eq!(readme_count, 0);
}

#[test]
fn invalid_parameter_rules_fail_before_creating_build_output() {
    let temp = TestDirectory::new();
    let person = person(&temp.0, "synthetic-invalid-rules");
    fs::create_dir_all(&person.metadata_directory).expect("directory metadati");
    fs::write(
        person.metadata_directory.join("parameters.toml"),
        "[rules\n",
    )
    .expect("regole TOML invalide sintetiche");

    assert!(build_patient(&person, BuildOptions::default()).is_err());
    assert!(!person.local_build.exists());
}

#[test]
fn traced_build_document_helpers_capture_complete_inputs_and_results() {
    let temp = TestDirectory::new();
    let first = trace_document_record(temp.0.join("documents/first.txt"), "document-a");
    let duplicate = trace_document_record(temp.0.join("documents/repeated.txt"), "document-a");
    let second = trace_document_record(temp.0.join("documents/second.txt"), "document-b");
    let documents = vec![first.clone(), duplicate, second];
    let deduplicated = vec![first.clone(), documents[2].clone()];
    let warnings = vec!["avviso sintetico".to_owned()];
    let empty = ExtractedText {
        document_id: first.document_id.clone(),
        text: String::new(),
        warnings: warnings.clone(),
        page_spans: Vec::new(),
    };
    let extracted = ExtractedText {
        document_id: first.document_id.clone(),
        text: "testo sintetico pagina uno\nseconda pagina".into(),
        warnings: vec!["estrazione sintetica parziale".into()],
        page_spans: vec![
            TextPageSpan {
                page_number: 1,
                character_start: 0,
                character_end: 27,
            },
            TextPageSpan {
                page_number: 2,
                character_start: 28,
                character_end: 42,
            },
        ],
    };
    let expected_cache_entry = serde_json::json!({
        "document_id": "document-a",
        "path": first.path.to_string_lossy(),
        "kind": "text",
        "sha256": "sha256-document-a",
        "origin": "source",
        "container_id": null,
        "internal_path": null,
        "text": extracted.text,
        "warnings": extracted.warnings,
        "page_spans": [
            {"page_number": 1, "character_start": 0, "character_end": 27},
            {"page_number": 2, "character_start": 28, "character_end": 42}
        ]
    });
    let cache_path = temp.0.join("cache/extracted_text.json");
    fs::create_dir_all(cache_path.parent().expect("directory cache"))
        .expect("creazione cache sintetica");
    fs::write(
        &cache_path,
        serde_json::to_vec(&serde_json::json!({
            "schema_version": super::CACHE_SCHEMA_VERSION,
            "documents": {"document-a": expected_cache_entry},
        }))
        .expect("serializzazione cache sintetica"),
    )
    .expect("scrittura cache sintetica");

    let (
        actual_deduplicated,
        actual_empty,
        actual_identity,
        actual_cache_entry,
        actual_cached,
        actual_cache,
    ) = {
        let (session, log_path) = Session::create_in_directory_with_level(
            &temp.0.join("logs"),
            Component::Core,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        let results = session.scoped(|| {
            (
                super::deduplicate_documents(&documents),
                super::empty_extraction(&first, warnings.clone()),
                super::cache_identity(&first),
                super::extraction_cache_entry(&first, &extracted),
                super::cached_extracted_text(&expected_cache_entry, &first),
                super::read_extraction_cache(&cache_path),
            )
        });
        drop(session);

        let records = fs::read_to_string(log_path)
            .expect("lettura log sintetico")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
            .collect::<Vec<_>>();

        let deduplicate_arguments = serde_json::json!([
            {"name": "documents", "content": trace_debug_argument(&documents)},
            {"name": "document_native_paths", "content": trace_document_paths_expected(&documents)},
        ]);
        let deduplicate_native_paths = serde_json::json!([
            {
                "name": "document_native_paths",
                "value": trace_document_paths_expected(&deduplicated)
            }
        ]);
        assert_complete_trace_call(
            &records,
            "build::deduplicate_documents",
            deduplicate_arguments,
            trace_debug_result(&deduplicated, deduplicate_native_paths),
        );

        let empty_arguments = serde_json::json!([
            {"name": "document", "content": trace_debug_argument(&first)},
            {"name": "warnings", "content": trace_debug_argument(&warnings)},
            {"name": "document_native_path", "content": TraceValue::path(&first.path).to_json()},
        ]);
        assert_complete_trace_call(
            &records,
            "build::empty_extraction",
            empty_arguments,
            trace_debug_result(&empty, serde_json::json!([])),
        );

        let expected_identity = vec![
            (
                "document_id".to_owned(),
                serde_json::json!(first.document_id),
            ),
            (
                "path".to_owned(),
                serde_json::json!(first.path.to_string_lossy()),
            ),
            ("kind".to_owned(), serde_json::json!(first.kind)),
            ("sha256".to_owned(), serde_json::json!(first.sha256)),
            ("origin".to_owned(), serde_json::json!(first.origin)),
            (
                "container_id".to_owned(),
                serde_json::json!(first.container_id),
            ),
            (
                "internal_path".to_owned(),
                serde_json::json!(first.internal_path),
            ),
        ];
        let identity_arguments = serde_json::json!([
            {"name": "document", "content": trace_debug_argument(&first)},
            {"name": "document_native_path", "content": TraceValue::path(&first.path).to_json()},
        ]);
        assert_complete_trace_call(
            &records,
            "build::cache_identity",
            identity_arguments,
            trace_debug_result(&expected_identity, serde_json::json!([])),
        );

        let cache_entry_arguments = serde_json::json!([
            {"name": "document", "content": trace_debug_argument(&first)},
            {"name": "extracted", "content": trace_debug_argument(&extracted)},
            {"name": "document_native_path", "content": TraceValue::path(&first.path).to_json()},
        ]);
        assert_complete_trace_call(
            &records,
            "build::extraction_cache_entry",
            cache_entry_arguments,
            trace_debug_result(&expected_cache_entry, serde_json::json!([])),
        );

        let cached_arguments = serde_json::json!([
            {"name": "entry", "content": trace_debug_argument(&expected_cache_entry)},
            {"name": "document", "content": trace_debug_argument(&first)},
            {"name": "document_native_path", "content": TraceValue::path(&first.path).to_json()},
        ]);
        let cached_result = Some(extracted.clone());
        assert_complete_trace_call(
            &records,
            "build::cached_extracted_text",
            cached_arguments,
            trace_debug_result(&cached_result, serde_json::json!([])),
        );

        let cache_arguments = serde_json::json!([
            {"name": "path", "content": TraceValue::path(&cache_path).to_json()},
        ]);
        let expected_cache = std::collections::BTreeMap::from([(
            "document-a".to_owned(),
            expected_cache_entry.clone(),
        )]);
        assert_complete_trace_call(
            &records,
            "build::read_extraction_cache",
            cache_arguments,
            trace_debug_result(&expected_cache, serde_json::json!([])),
        );

        (
            results.0, results.1, results.2, results.3, results.4, results.5,
        )
    };

    assert_eq!(actual_deduplicated, deduplicated);
    assert_eq!(actual_empty, empty);
    assert_eq!(actual_identity[0].0, "document_id");
    assert_eq!(actual_cache_entry, expected_cache_entry);
    assert_eq!(actual_cached, Some(extracted));
    assert_eq!(actual_cache.get("document-a"), Some(&expected_cache_entry));
}

#[test]
fn public_build_traces_record_synthetic_inputs_and_results_only_at_trace_level() {
    for (level, expect_trace) in [(Level::Events, false), (Level::Trace, true)] {
        let temp = TestDirectory::new();
        let patient = person(&temp.0, "private-synthetic-patient");
        fs::create_dir_all(&patient.metadata_directory).expect("metadata sintetici");
        fs::write(
            patient.metadata_directory.join("parameters.toml"),
            "[rules\n",
        )
        .expect("regole sintetiche invalide");
        let config = accounts_config(&temp.0, vec![patient.clone()]);
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0.join("logs"), Component::Core, level)
                .expect("sessione sintetica");

        let (patient_result, all_result) = session.scoped(|| {
            (
                build_patient(&patient, BuildOptions::default()),
                build_all(&config, BuildOptions::default()),
            )
        });
        assert!(patient_result.is_err());
        assert!(all_result.is_err());

        let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
        if expect_trace {
            assert!(log.contains("build::build_patient"));
            assert!(log.contains("build::build_all"));
            assert!(log.contains("build::load_person_parameter_rules"));
            assert!(log.contains("private-synthetic-patient"));
            assert!(log.contains("configuration"));
            assert!(log.contains("rust_debug"));
        } else {
            assert!(!log.contains("build::build_patient"));
            assert!(!log.contains("build::build_all"));
            assert!(!log.contains("private-synthetic-patient"));
        }
    }
}

#[test]
fn collect_files_trace_distinguishes_before_and_after_output_state() {
    let temp = TestDirectory::new();
    let scan_root = temp.0.join("scan-root");
    fs::create_dir_all(scan_root.join("nested")).expect("directory sintetica annidata");
    fs::write(scan_root.join("first-after.txt"), b"synthetic one").expect("primo file sintetico");
    fs::write(scan_root.join("nested/second-after.txt"), b"synthetic two")
        .expect("secondo file sintetico");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let mut files = vec![PathBuf::from("before-marker.txt")];

    let result = session.scoped(|| collect_files(&scan_root, &mut files, 0));

    assert!(result.is_ok());
    assert_eq!(files.len(), 3);
    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "build::collect_files"
        })
        .expect("record di ingresso collect_files");
    let before = entry["arguments"]
        .as_array()
        .expect("argomenti JSON")
        .iter()
        .find(|argument| argument["name"] == "files_before")
        .expect("snapshot iniziale")
        .pointer("/content/value/rust_debug")
        .and_then(Value::as_str)
        .expect("vettore iniziale rappresentato");
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["call_id"] == entry["call_id"]
                && record["function"] == "build::collect_files"
        })
        .expect("record di uscita collect_files");
    let after = &exit["result"]["value"]["value"]["files_after"]["value"];

    assert!(before.contains("before-marker.txt"));
    assert!(!before.contains("first-after.txt"));
    assert_eq!(after["paths"].as_array().expect("path finali").len(), 3);
    assert_eq!(
        after["rust_debug"]
            .as_str()
            .unwrap()
            .matches("after.txt")
            .count(),
        2
    );
    let delta_records: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "build::collect_files"
                && record["result"]["value"]["value"]["paths_added"].is_array()
        })
        .collect();
    let added: Vec<_> = delta_records
        .iter()
        .flat_map(|record| {
            record["result"]["value"]["value"]["paths_added"]
                .as_array()
                .unwrap()
                .iter()
        })
        .collect();
    assert_eq!(added.len(), 2);
    let mut added_indices = added
        .iter()
        .map(|item| item["index"].as_u64().unwrap())
        .collect::<Vec<_>>();
    added_indices.sort_unstable();
    assert_eq!(added_indices, vec![1, 2]);
    let mut reconstructed = entry["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|argument| argument["name"] == "files_before")
        .unwrap()["content"]["value"]["paths"]
        .as_array()
        .unwrap()
        .clone();
    let mut additions = added.into_iter().cloned().collect::<Vec<_>>();
    additions.sort_by_key(|item| item["index"].as_u64().unwrap());
    for addition in additions {
        assert_eq!(
            addition["index"].as_u64().unwrap() as usize,
            reconstructed.len()
        );
        reconstructed.push(serde_json::json!({
            "index": addition["index"],
            "path": addition["path"],
        }));
    }
    assert_eq!(&reconstructed, after["paths"].as_array().unwrap());
    let root_call_id = entry["call_id"].clone();
    let call_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "build::collect_files"
        })
        .collect::<Vec<_>>();
    let call_ids = call_entries
        .iter()
        .map(|record| record["call_id"].clone())
        .collect::<Vec<_>>();
    assert!(call_ids.contains(&root_call_id));
    assert!(
        call_entries.len() >= 2,
        "fixture annidata tracciata per frame"
    );

    for call in call_entries {
        let arguments = call["arguments"].as_array().unwrap();
        let depth = arguments
            .iter()
            .find(|argument| argument["name"] == "depth")
            .unwrap()["content"]["value"]["value"]
            .as_str()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let length_at_entry = if depth == 0 {
            arguments
                .iter()
                .find(|argument| argument["name"] == "files_before")
                .unwrap()["content"]["value"]["paths"]
                .as_array()
                .unwrap()
                .len()
        } else {
            arguments
                .iter()
                .find(|argument| argument["name"] == "files_state_reference")
                .unwrap()["content"]["value"]["length_at_entry"]
                .as_u64()
                .unwrap() as usize
        };
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "build::collect_files"
                    && record["call_id"] == call["call_id"]
            })
            .expect("uscita del frame correlata con call_id");
        let length_after = exit["result"]["value"]["value"]["files_length_after"]
            .as_u64()
            .unwrap() as usize;
        assert!(length_at_entry <= length_after);
        assert!(length_after <= after["paths"].as_array().unwrap().len());
        assert_eq!(
            &after["paths"].as_array().unwrap()[..length_at_entry],
            &reconstructed[..length_at_entry],
            "input ricostruito per call_id {}",
            call["call_id"]
        );
        assert_eq!(
            &after["paths"].as_array().unwrap()[..length_after],
            &reconstructed[..length_after],
            "output ricostruito per call_id {}",
            call["call_id"]
        );
    }
}

#[cfg(unix)]
#[test]
fn trace_path_projections_preserve_non_unicode_nested_and_result_paths() {
    use std::os::unix::ffi::OsStringExt;

    let root = PathBuf::from(std::ffi::OsString::from_vec(
        b"synthetic-\xff-root".to_vec(),
    ));
    let mut person = person(&root, "synthetic-person");
    person.ui.background_image = Some(PathBuf::from(std::ffi::OsString::from_vec(
        b"synthetic-\xfe-background.png".to_vec(),
    )));
    person.search.dictionary = Some(PathBuf::from(std::ffi::OsString::from_vec(
        b"synthetic-\xfd-dictionary.toml".to_vec(),
    )));
    let person_paths = trace_person_paths(&person).to_json();
    let paths = person_paths["value"]
        .as_array()
        .expect("proiezione dei path");
    assert_eq!(paths[0]["path"]["value"]["encoding"], "unix_bytes");
    assert_eq!(paths[0]["path"]["value"]["value"][0], b's');
    assert_eq!(paths[3]["path"]["value"]["value"][10], 0xfe);
    assert_eq!(paths[4]["path"]["value"]["value"][10], 0xfd);

    let result = Ok(PatientBuildResult {
        patient_id: person.id,
        build_root: root.join("build"),
        counts: BuildCounts::default(),
        duplicates: 0,
        warnings: 0,
        warning_messages: Vec::new(),
        database: root.join("db.sqlite"),
        manifest: root.join("manifest.json"),
        checksums: root.join("checksums.sha256"),
        report: root.join("report.json"),
    });
    let result_paths = trace_patient_result_paths(&result).to_json();
    assert_eq!(result_paths["value"]["state"], "complete");
    assert_eq!(
        result_paths["value"]["paths"][0]["path"]["value"]["encoding"],
        "unix_bytes"
    );

    let temp = TestDirectory::new();
    let directory = temp.0.join("scan");
    fs::create_dir_all(&directory).expect("directory scan sintetica");
    let non_unicode_name = std::ffi::OsString::from_vec(b"scan-\xfc.txt".to_vec());
    fs::write(directory.join(non_unicode_name), b"synthetic").expect("file sintetico");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let mut files = Vec::new();
    assert!(
        session
            .scoped(|| collect_files(&directory, &mut files, 0))
            .is_ok()
    );
    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let root_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "build::collect_files"
                && record["result"]["value"]["value"]["depth"] == 0
        })
        .expect("risultato root collect_files");
    let path_bytes =
        root_exit["result"]["value"]["value"]["files_after"]["value"]["paths"][0]["path"]["value"]
            ["value"]
            .as_array()
            .expect("byte UTF-8 nativi");
    assert!(path_bytes.iter().any(|byte| byte == 0xfc));
}

#[test]
fn collect_files_trace_keeps_prepopulated_state_on_root_error() {
    let temp = TestDirectory::new();
    let missing = temp.0.join("missing-directory");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let marker = temp.0.join("prepopulated-marker");
    let mut files = vec![marker.clone()];

    let result = session.scoped(|| collect_files(&missing, &mut files, 0));

    assert!(result.is_err());
    assert_eq!(files, vec![marker]);
    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit" && record["function"] == "build::collect_files"
        })
        .expect("risultato errore collect_files");
    assert_eq!(
        exit["result"]["value"]["value"]["return"]["format"],
        "operation_error"
    );
    assert_eq!(
        exit["result"]["value"]["value"]["return"]["code"],
        "configuration"
    );
    assert_eq!(exit["result"]["value"]["value"]["files_length_after"], 1);
    assert_eq!(
        exit["result"]["value"]["value"]["files_after"]["value"]["paths"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn collect_files_delta_replay_uses_absolute_index_not_exit_sequence() {
    let initial = vec![serde_json::json!({"index":0,"path":"prepopulated"})];
    // Simula un figlio che termina prima del padre: il padre aveva aggiunto
    // il proprio file (indice 1) prima della discesa, ma registra l'uscita dopo.
    let deltas = [
        serde_json::json!({"sequence":12,"index":1,"path":"parent-file"}),
        serde_json::json!({"sequence":11,"index":2,"path":"child-file"}),
    ];
    assert!(deltas[0]["sequence"].as_u64().unwrap() > deltas[1]["sequence"].as_u64().unwrap());
    let mut replay = initial;
    let mut ordered = deltas.to_vec();
    ordered.sort_by_key(|delta| delta["index"].as_u64().unwrap());
    for delta in ordered {
        assert_eq!(delta["index"].as_u64().unwrap() as usize, replay.len());
        replay.push(serde_json::json!({
            "index": delta["index"],
            "path": delta["path"],
        }));
    }
    assert_eq!(
        replay
            .iter()
            .map(|entry| entry["path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["prepopulated", "parent-file", "child-file"]
    );
}

#[test]
fn collect_files_does_not_write_trace_records_at_events_level() {
    let temp = TestDirectory::new();
    let directory = temp.0.join("scan");
    fs::create_dir_all(&directory).expect("directory scan sintetica");
    fs::write(directory.join("file.txt"), b"synthetic").expect("file sintetico");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione events sintetica");
    let mut files = Vec::new();
    assert!(
        session
            .scoped(|| collect_files(&directory, &mut files, 0))
            .is_ok()
    );
    let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
    assert!(!log.contains("build::collect_files"));
    assert!(!log.contains("paths_added"));
}

#[test]
fn build_error_trace_redacts_secret_like_debug_text_without_changing_error() {
    let temp = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let message = "password = synthetic-build-secret";
    let error = session.scoped(|| build_error(message));
    assert_eq!(error.message(), message);
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("synthetic-build-secret"));
}

#[test]
fn build_wrappers_keep_classified_observation_errors_out_of_debug_output() {
    let temp = TestDirectory::new();
    let patient = person(&temp.0, "synthetic-build-import-error");
    fs::create_dir_all(&patient.source_documents).expect("documenti sintetici");
    fs::create_dir_all(&patient.metadata_directory).expect("metadati sintetici");
    let marker = "synthetic-build-api-marker-8814";
    let ordinary = "nota sintetica ordinaria build";
    fs::write(
        patient.source_documents.join("input.csv"),
        format!("Data,api_key,Nota\n2026-01-02,{marker},{ordinary}\n"),
    )
    .expect("CSV sintetico");
    fs::write(
        patient.metadata_directory.join("observation_imports.toml"),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='api_key'\nnote='Nota'\n",
    )
    .expect("manifest sintetico");
    let config = accounts_config(&temp.0, vec![patient.clone()]);
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let (patient_result, all_result) = session.scoped(|| {
        (
            build_patient(&patient, BuildOptions::default()),
            build_all(&config, BuildOptions::default()),
        )
    });
    let patient_error = patient_result.expect_err("errore import durante build-patient");
    let all_error = all_result.expect_err("errore import durante build-all");
    assert!(
        patient_error
            .message()
            .contains("osservazioni importate non aggiornate")
    );
    assert!(
        all_error
            .message()
            .contains("osservazioni importate non aggiornate")
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains(marker));
    for function in ["build::build_patient", "build::build_all"] {
        let exit = log
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|record| record["type"] == "function_exit" && record["function"] == function)
            .unwrap_or_else(|| panic!("uscita Trace mancante per {function}"));
        assert!(exit["result"].to_string().contains("operation_error"));
        assert!(!exit["result"].to_string().contains(marker));
    }

    let (synthetic_session, synthetic_log_path) = Session::create_in_directory_with_level(
        &temp.0.join("synthetic-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica classified");
    let classified_marker = "synthetic-build-classified-marker-4927";
    let classified_error = crate::operation::OperationError::new_with_trace_projection(
        crate::operation::ErrorCode::Configuration,
        format!("valore build privato: {classified_marker}"),
        TraceValue::record(&[
            TraceField::new(
                "context",
                TraceValue::data(format!("valore build privato: {ordinary}: ")),
            ),
            TraceField::new("source_value", TraceValue::Secret),
        ]),
    );
    let classified_result: Result<(), crate::operation::OperationError> = Err(classified_error);
    synthetic_session.scoped(|| {
        use super::{trace_build_operation_call, trace_build_operation_result, trace_current};
        use crate::operation::OperationError;
        let result = trace_build_operation_call!("build::synthetic_classified_error", [], || {
            classified_result
        });
        assert!(result.is_err());
        let tagged = Err::<(), _>(OperationError::new_secret(
            crate::operation::ErrorCode::Configuration,
            classified_marker,
        ));
        let projection = super::trace_build_result(&tagged).to_string();
        assert!(projection.contains("secret_omitted"));
        assert!(!projection.contains(classified_marker));
    });
    drop(synthetic_session);
    let synthetic_log =
        fs::read_to_string(synthetic_log_path).expect("log Trace classified sintetico");
    assert!(!synthetic_log.contains(classified_marker));
    assert!(synthetic_log.contains("valore build privato"));
    assert!(synthetic_log.contains("secret_omitted"));
    assert!(synthetic_log.contains("build::synthetic_classified_error"));
    assert!(synthetic_log.contains(ordinary));
}

#[test]
fn cli_build_adapters_trace_batch_results_cache_and_temporary_cleanup() {
    let temp = TestDirectory::new();
    let patient = person(&temp.0, "synthetic-trace-person");
    fs::create_dir_all(&patient.source_documents).expect("documenti sintetici");
    fs::write(
        patient.source_documents.join("sample.txt"),
        "Contenuto sintetico\n",
    )
    .expect("documento sintetico");
    let document = trace_document_record(
        patient.source_documents.join("sample.txt"),
        "synthetic-document",
    );
    let extracted_cache = ExtractedText {
        document_id: document.document_id.clone(),
        text: "Testo in cache sintetico".to_owned(),
        warnings: vec!["Avviso sintetico".to_owned()],
        page_spans: Vec::new(),
    };
    let cache_entry = super::extraction_cache_entry(&document, &extracted_cache);
    let cache_path = patient.local_build.join("cache/extracted_text.json");
    fs::create_dir_all(cache_path.parent().expect("parent cache"))
        .expect("directory cache sintetica");
    fs::write(
        &cache_path,
        serde_json::to_vec(&serde_json::json!({
            "schema_version": super::CACHE_SCHEMA_VERSION,
            "documents": {document.document_id.clone(): cache_entry},
        }))
        .expect("cache JSON serializzata"),
    )
    .expect("cache sintetica scritta");

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let (
        extracted,
        warnings,
        cached,
        stale,
        empty_cache,
        temporary_success,
        temporary_operation_error,
        temporary_cleanup_error,
    ) = session.scoped(|| {
        let extracted =
            super::extract_document_text_for_cli(&patient, &document, false).expect("estrazione");
        let warnings =
            super::preflight_document_for_cli(&patient, &document).expect("preflight testo");
        let cached = super::load_cached_extracted_text(&patient, std::slice::from_ref(&document));
        let mut stale_document = document.clone();
        stale_document.sha256 = "sha256-diverso".to_owned();
        let stale =
            super::load_cached_extracted_text(&patient, std::slice::from_ref(&stale_document));
        let mut empty_cache_person = person(&temp.0, "synthetic-empty-cache");
        empty_cache_person.local_build = temp.0.join("missing-cache");
        let empty_cache =
            super::load_cached_extracted_text(&empty_cache_person, std::slice::from_ref(&document));
        let temporary_success =
            super::with_temporary_cli_person(&patient, |isolated| Ok(isolated.local_build.clone()));
        let temporary_operation_error = super::with_temporary_cli_person(&patient, |_| {
            Err::<(), _>(super::build_error("errore operazione sintetico"))
        });
        let temporary_cleanup_error = super::with_temporary_cli_person(&patient, |isolated| {
            fs::remove_dir_all(&isolated.local_build)
                .expect("rimozione anticipata directory sintetica");
            Ok("operazione sintetica riuscita".to_owned())
        });
        (
            extracted,
            warnings,
            cached,
            stale,
            empty_cache,
            temporary_success,
            temporary_operation_error,
            temporary_cleanup_error,
        )
    });
    session.finish(Component::Core).expect("chiusura Trace");

    assert_eq!(extracted.text, "Contenuto sintetico\n");
    assert!(warnings.is_empty());
    assert_eq!(cached.expect("testo cache valido"), vec![extracted_cache]);
    let stale = stale.expect_err("cache con digest stantio");
    assert_eq!(
        stale.localized_message_id().map(|message| message.as_str()),
        Some("build.extracted_text_stale")
    );
    assert!(
        stale
            .localized_message(crate::operation::OperationLocale::FRENCH)
            .expect("traduzione cache stale")
            .contains("périmé")
    );
    let empty_cache = empty_cache.expect_err("cache assente");
    assert_eq!(
        empty_cache
            .localized_message_id()
            .map(|message| message.as_str()),
        Some("build.extracted_text_unavailable")
    );
    assert!(
        empty_cache
            .localized_message(crate::operation::OperationLocale::FRENCH)
            .expect("traduzione cache assente")
            .contains("n’est pas disponible")
    );
    let temporary_root = temporary_success.expect("helper temporaneo valido");
    assert!(!temporary_root.exists(), "directory temporanea ripulita");
    assert!(temporary_operation_error.is_err());
    assert!(temporary_cleanup_error.is_err());
    assert!(patient.local_build.starts_with(&temp.0));

    let records = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let call = |function: &str| {
        let entry = records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .unwrap_or_else(|| panic!("span ingresso assente: {function}"));
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == entry["call_id"]
            })
            .unwrap_or_else(|| panic!("span uscita assente: {function}"));
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].is_u64());
        (entry, exit)
    };
    let (_extract_entry, extract_exit) = call("build::extract_document_text_for_cli");
    assert!(
        extract_exit["result"]
            .to_string()
            .contains("Contenuto sintetico")
    );
    let (_preflight_entry, preflight_exit) = call("build::preflight_document_for_cli");
    assert!(preflight_exit["result"].to_string().contains("Ok("));
    assert!(preflight_exit["result"].to_string().contains("[]"));
    let (_cache_entry, cache_exit) = call("build::load_cached_extracted_text");
    assert!(
        cache_exit["result"]
            .to_string()
            .contains("Testo in cache sintetico")
    );
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "build::load_cached_extracted_text"
            && record["result"].to_string().contains("stale")
    }));
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "build::load_cached_extracted_text"
            && record["result"].to_string().contains("non disponibile")
    }));

    let temporary_exits = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "build::with_temporary_cli_person"
        })
        .collect::<Vec<_>>();
    assert_eq!(temporary_exits.len(), 5);
    let field_value = |exit: &Value, name: &str| {
        exit["result"]["value"]
            .as_array()
            .expect("campi helper temporaneo")
            .iter()
            .find(|field| field["name"] == name)
            .unwrap_or_else(|| panic!("campo helper assente: {name}"))["content"]["value"]
            .clone()
    };
    let successful_temporary = temporary_exits
        .iter()
        .find(|exit| {
            field_value(exit, "returned_result")
                .to_string()
                .contains("sanikey-cli-extraction-")
        })
        .expect("helper temporaneo riuscito");
    assert!(
        field_value(successful_temporary, "root_created")
            .as_bool()
            .unwrap()
    );
    assert_eq!(
        field_value(successful_temporary, "operation_result")["state"],
        "ok"
    );
    assert_eq!(
        field_value(successful_temporary, "cleanup_result")["state"],
        "ok"
    );
    let operation_failed = temporary_exits
        .iter()
        .find(|exit| {
            field_value(exit, "operation_result")
                .to_string()
                .contains("errore operazione sintetico")
        })
        .expect("helper con operazione fallita");
    assert_eq!(
        field_value(operation_failed, "cleanup_result")["state"],
        "ok"
    );
    let cleanup_failed = temporary_exits
        .iter()
        .find(|exit| {
            field_value(exit, "cleanup_result")["state"] == "error"
                && field_value(exit, "operation_result")["state"] == "ok"
        })
        .expect("helper con cleanup fallito");
    assert_eq!(
        field_value(cleanup_failed, "returned_result")["state"],
        "error"
    );

    let (events, events_log_path) = Session::create_in_directory_with_level(
        &temp.0.join("events"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Eventi sintetica");
    let events_result = events.scoped(|| {
        super::extract_document_text_for_cli(&patient, &document, false)
            .expect("estrazione invariata senza Trace")
    });
    events.finish(Component::Core).expect("chiusura Eventi");
    assert_eq!(events_result.text, "Contenuto sintetico\n");
    let events_log = fs::read_to_string(events_log_path).expect("log Eventi leggibile");
    assert!(!events_log.contains("build::extract_document_text_for_cli"));
    assert!(!events_log.contains("build::with_temporary_cli_person"));
}

fn accounts_config(root: &Path, people: Vec<PersonConfig>) -> AccountsConfig {
    AccountsConfig {
        config_version: 1,
        people,
        path: root.join("config/accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("JSON generato leggibile"))
        .expect("JSON generato valido")
}

#[test]
fn build_preflight_aifa_errors_have_structured_translations_and_preserve_values() {
    let temp = TestDirectory::new();
    let mut patient = person(&temp.0, "patient-a");
    patient.metadata_directory = temp.0.join("patient-a/metadata");
    patient.local_build = temp.0.join("patient-a/build");

    let therapy = TherapyEpisode {
        id: "therapy-a".to_owned(),
        medication_id: "drug-a".to_owned(),
        start_date: None,
        end_date: None,
        dosage: None,
        role: None,
        schedule: Vec::new(),
        instructions: None,
    };
    let missing_reference = CuratedMetadata {
        therapies: vec![therapy.clone()],
        ..CuratedMetadata::default()
    };
    let error = ensure_therapy_leaflets_complete(&patient, &missing_reference)
        .expect_err("terapia senza riferimento AIFA");
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("build.therapy_aifa_reference_missing")
    );
    let french = error
        .localized_message(crate::operation::OperationLocale::FRENCH)
        .expect("traduzione riferimento terapia");
    assert!(french.contains("medication_leaflets.toml"));
    assert!(french.contains("drug-a"));
    assert!(
        error
            .message()
            .contains("farmaci in terapia senza riferimento AIFA")
    );

    let missing_files = CuratedMetadata {
        therapies: vec![therapy],
        medication_leaflets: vec![MedicationLeaflet {
            medication_id: "drug-a".to_owned(),
            codice_sis: "synthetic-sis".to_owned(),
            aic6: "123456".to_owned(),
            downloaded_at: None,
            source_fingerprint: None,
        }],
        ..CuratedMetadata::default()
    };
    let error = ensure_therapy_leaflets_complete(&patient, &missing_files)
        .expect_err("file AIFA locali assenti");
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("build.aifa_documents_missing_after_download")
    );
    let french = error
        .localized_message(crate::operation::OperationLocale::FRENCH)
        .expect("traduzione documenti AIFA assenti");
    assert!(french.contains("drug-a"));
    assert!(french.contains("foglio-illustrativo.pdf"));
    assert!(french.contains("rcp.pdf"));

    let localized_failure = |medication_id: &str, kind: &str, detail: &str, url: &str| {
        let failure = LeafletDownloadFailure {
            medication_id: medication_id.to_owned(),
            kind: kind.to_owned(),
            url: url.to_owned(),
            reason: format!("errore di rete: {detail}"),
        };
        LocalizedLeafletDownloadFailure {
            failure,
            reason: LocalizedMessage::new(OperationMessageId::new("aifa.network.transport_failed"))
                .with_template(OperationLocale::ITALIAN, "errore di rete: {detail}")
                .with_template(OperationLocale::FRENCH, "erreur de réseau : {detail}")
                .with_argument("detail", detail.to_owned()),
        }
    };
    let first_failure = localized_failure(
        "drug-a",
        "FI",
        "synthetic timeout 1",
        "https://example.invalid/leaflet-a.pdf",
    );
    let second_failure = localized_failure(
        "drug-b",
        "RCP",
        "synthetic timeout 2",
        "https://example.invalid/leaflet-b.pdf",
    );
    let downloads = LocalizedLeafletDownloadResult {
        result: LeafletDownloadResult {
            failures: vec![
                first_failure.failure.clone(),
                second_failure.failure.clone(),
            ],
            ..LeafletDownloadResult::default()
        },
        failures: vec![first_failure, second_failure],
    };
    let error = ensure_leaflet_downloads_succeeded(&downloads)
        .expect_err("download AIFA sintetico non riuscito");
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("build.aifa_leaflet_download_failed")
    );
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("traduzione download AIFA");
    assert!(french.contains("médicament=drug-a"));
    assert!(french.contains("erreur de réseau : synthetic timeout 1"));
    assert!(french.contains("médicament=drug-b"));
    assert!(french.contains("erreur de réseau : synthetic timeout 2"));
    assert!(french.contains("https://example.invalid/leaflet-a.pdf"));
    assert!(french.contains("https://example.invalid/leaflet-b.pdf"));
    assert!(!french.contains("errore di rete"));
    assert!(french.find("drug-a").unwrap() < french.find("drug-b").unwrap());
    assert!(
        error
            .message()
            .contains("errore di rete: synthetic timeout 1")
    );
    assert!(
        error
            .message()
            .contains("errore di rete: synthetic timeout 2")
    );
}

#[test]
fn parameter_observation_merge_errors_have_structured_translations() {
    let series = |id: &str, name: &str, value_type: &str| ObservationSeries {
        id: id.to_owned(),
        name: name.to_owned(),
        value_type: value_type.to_owned(),
        unit: Some("kg".to_owned()),
        description: None,
        warn_duplicate_same_day: true,
        synonyms: Vec::new(),
        parameter_rule_id: None,
        parameter_rule_version: None,
        parameter_rule_digest: None,
        unit_variant: None,
    };

    let incompatible = merge_parameter_observations(
        &CuratedMetadata {
            observation_series: vec![series("weight", "Peso", "numeric")],
            ..CuratedMetadata::default()
        },
        &crate::parameter_rules::ParameterBuildResult {
            series: vec![series("weight", "Peso", "text")],
            ..crate::parameter_rules::ParameterBuildResult::default()
        },
    )
    .expect_err("serie incompatibile");
    assert_eq!(
        incompatible
            .localized_message_id()
            .map(|message| message.as_str()),
        Some("build.parameter_series_incompatible")
    );
    assert!(
        incompatible
            .localized_message(crate::operation::OperationLocale::FRENCH)
            .expect("traduzione serie incompatibile")
            .contains("weight")
    );

    let ambiguous = merge_parameter_observations(
        &CuratedMetadata {
            observation_series: vec![
                series("weight-a", "Peso", "numeric"),
                series("weight-b", "Peso", "numeric"),
            ],
            ..CuratedMetadata::default()
        },
        &crate::parameter_rules::ParameterBuildResult {
            series: vec![series("derived-weight", "Peso", "numeric")],
            ..crate::parameter_rules::ParameterBuildResult::default()
        },
    )
    .expect_err("serie ambigue");
    assert_eq!(
        ambiguous
            .localized_message_id()
            .map(|message| message.as_str()),
        Some("build.parameter_series_ambiguous")
    );
    assert!(
        ambiguous
            .localized_message(crate::operation::OperationLocale::FRENCH)
            .expect("traduzione serie ambigua")
            .contains("Peso")
    );
}

#[test]
fn build_filesystem_contexts_have_all_supported_locale_templates() {
    let path = Path::new("synthetic/build/path");
    let cause = "synthetic filesystem cause";
    let contexts = [
        (
            "impossibile creare la directory di build",
            "impossible de créer le dossier de build",
        ),
        (
            "impossibile creare la directory temporanea di estrazione",
            "impossible de créer le dossier temporaire d’extraction",
        ),
        (
            "impossibile rimuovere la directory temporanea di estrazione",
            "impossible de supprimer le dossier temporaire d’extraction",
        ),
        (
            "impossibile leggere il documento testuale",
            "impossible de lire le document texte",
        ),
        (
            "impossibile creare la cache",
            "impossible de créer le cache",
        ),
        (
            "impossibile aggiornare i derivati",
            "impossible de mettre à jour les documents dérivés",
        ),
        (
            "impossibile creare i derivati consultabili",
            "impossible de créer les documents dérivés consultables",
        ),
        (
            "impossibile creare la directory del documento derivato",
            "impossible de créer le dossier du document dérivé",
        ),
        (
            "impossibile copiare il documento derivato",
            "impossible de copier le document dérivé",
        ),
        (
            "impossibile leggere la directory build",
            "impossible de lire le dossier de build",
        ),
        (
            "impossibile leggere un artefatto build",
            "impossible de lire un artefact de build",
        ),
        (
            "impossibile determinare l'artefatto build",
            "impossible de déterminer l’artefact de build",
        ),
        (
            "impossibile calcolare il checksum",
            "impossible de calculer la somme de contrôle",
        ),
        (
            "impossibile creare la directory build",
            "impossible de créer le dossier de build",
        ),
        (
            "impossibile scrivere la cache di estrazione",
            "impossible d’écrire le cache d’extraction",
        ),
        (
            "impossibile scrivere il manifest build",
            "impossible d’écrire le manifeste de build",
        ),
        (
            "impossibile scrivere il report build",
            "impossible d’écrire le rapport de build",
        ),
        (
            "impossibile scrivere i checksum",
            "impossible d’écrire les sommes de contrôle",
        ),
    ];

    for (context, french_context) in contexts {
        let error = filesystem_error(context, path, std::io::Error::other(cause));
        assert_eq!(
            error.localized_message_id().map(|message| message.as_str()),
            Some("build.filesystem_operation_failed")
        );
        assert_eq!(
            error.message(),
            format!("{context} {}: {cause}", path.display())
        );
        assert_eq!(
            error.localized_message(crate::operation::OperationLocale::ITALIAN),
            Some(format!("{context} {}: {cause}", path.display()))
        );
        assert_eq!(
            error.localized_message(crate::operation::OperationLocale::FRENCH),
            Some(format!("{french_context} {} : {cause}", path.display()))
        );
        for locale in [
            crate::operation::OperationLocale::ENGLISH,
            crate::operation::OperationLocale::GERMAN,
            crate::operation::OperationLocale::SPANISH,
            crate::operation::OperationLocale::CHINESE,
            crate::operation::OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated build filesystem error");
            assert!(
                rendered.contains("synthetic/build/path"),
                "{context} {locale:?}: {rendered}"
            );
            assert!(rendered.ends_with(cause), "{rendered}");
            assert!(!rendered.contains(context), "{rendered}");
            assert!(!rendered.contains("{path}"), "{rendered}");
        }
        assert_eq!(
            error.trace_message_projection().to_json(),
            crate::logging::trace_sensitive_text(error.message()).to_json()
        );
    }
}
