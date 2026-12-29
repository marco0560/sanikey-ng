//! Fixture sintetiche per la generazione degli export.

#[test]
fn export_error_projection_keeps_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-EXPORT-SECRET";
    let result: Result<(), OperationError> =
        Err(OperationError::new_secret(ErrorCode::Configuration, secret));
    let encoded = super::trace_result(&result).to_json().to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

#[test]
fn export_projection_helpers_trace_safely_and_runner_executes_once() {
    let directory = TestDirectory::new();
    let secret = "SYNTHETIC-CLASSIFIED-EXPORT-PROJECTION-SECRET";
    let patient = person(directory.path(), "patient-projection");
    let document = document(&patient, "synthetic.txt");
    let classified_error = OperationError::new_secret(ErrorCode::Configuration, secret);
    let binary = b"\xffapi_key=synthetic-export-projection-secret";
    let executions = AtomicUsize::new(0);
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let (
        error_projection,
        json_error_projection,
        binary_projection,
        person_projection,
        document_projection,
        documents_projection,
        studies_projection,
        runner_result,
    ) = session.scoped(|| {
        let error_projection = super::trace_result::<()>(&Err(classified_error));
        let json_error_projection = super::trace_json_result(&Err(OperationError::new_secret(
            ErrorCode::Configuration,
            secret,
        )));
        let binary_projection = super::trace_export_bytes(binary);
        let person_projection = super::trace_person(&patient);
        let document_projection = super::trace_document(&document);
        let documents_projection = super::trace_documents(std::slice::from_ref(&document));
        let studies_projection = super::trace_studies(&[]);
        let runner_result = super::run_exports_body(|| {
            executions.fetch_add(1, Ordering::Relaxed);
            29_u8
        });
        (
            error_projection,
            json_error_projection,
            binary_projection,
            person_projection,
            document_projection,
            documents_projection,
            studies_projection,
            runner_result,
        )
    });
    assert_eq!(executions.load(Ordering::Relaxed), 1);
    assert_eq!(runner_result, 29);
    assert_eq!(
        error_projection.to_json()["value"]["message"]["kind"],
        "secret_omitted"
    );
    assert_eq!(
        json_error_projection.to_json()["value"]["message"]["kind"],
        "secret_omitted"
    );
    assert_eq!(
        binary_projection.to_json(),
        json!({"kind":"secret_omitted"})
    );
    assert!(person_projection.to_json().is_object());
    assert!(document_projection.to_json().is_object());
    assert!(documents_projection.to_json()["value"].is_array());
    assert!(studies_projection.to_json()["value"].is_array());
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log proiezioni sintetiche")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    for function in ["exports::trace_result", "exports::trace_json_result"] {
        let entries = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .count();
        let exits = records
            .iter()
            .filter(|record| record["type"] == "function_exit" && record["function"] == function)
            .count();
        assert_eq!(entries, 1, "una sola entry per {function}");
        assert_eq!(exits, 1, "una sola exit per {function}");
    }
    for (function, count) in [
        ("exports::trace_person", 1),
        ("exports::trace_document", 2),
        ("exports::trace_documents", 1),
        ("exports::trace_studies", 1),
        ("exports::trace_debug", 3),
    ] {
        assert_eq!(
            records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter" && record["function"] == function
                })
                .count(),
            count,
            "conteggio entry per {function}"
        );
    }
    assert_export_span(
        &records,
        "exports::run_exports_body",
        json!([{"name":"body", "content":{"kind":"omitted", "reason":"unsupported_type"}}]),
        expected_data(json!({
            "output": {"kind":"omitted", "reason":"unsupported_type"}
        })),
        None,
    );
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "exports::trace_export_bytes"
            && record["result"]["value"]["output"]["kind"] == "secret_omitted"
    }));
    let log = serde_json::to_string(&records).expect("log serializzabile");
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains(secret));
    assert!(!log.contains("synthetic-export-projection-secret"));
}

use super::{generate_exports, render_markdown, write_bytes, write_json, write_script};
use crate::config::{IngestionConfig, PersonConfig, SearchConfig, SearchDictionary, UiConfig};
use crate::dicom::DicomStudy;
use crate::logging::{Component, Level, Session};
use crate::metadata::{
    ClinicalProblem, CuratedMetadata, DocumentRecord, Medication, MedicationLeaflet,
    MedicationLeafletExclusion, Observation, ObservationPoint, ObservationSeries, Procedure,
    TherapyEpisode,
};
use crate::operation::{ErrorCode, OperationError, OperationLocale};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn export_filesystem_error_localizes_template_and_preserves_dynamic_values() {
    let directory = TestDirectory::new();
    let blocker = directory.path().join("synthetic-blocker");
    fs::write(&blocker, b"not a directory").expect("ostacolo sintetico");
    let private_path = blocker.join("synthetic-private-export.json");
    let error = write_bytes(&private_path, b"fixture").expect_err("scrittura impossibile");

    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("exports.filesystem.create_parent")
    );
    assert!(error.message().starts_with("creazione directory export "));
    assert!(error.message().contains(&blocker.display().to_string()));
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("message français");
    assert!(french.starts_with("création du répertoire d'exportation "));
    assert!(french.contains(&blocker.display().to_string()));
    let cause = error
        .message()
        .rsplit_once(": ")
        .expect("cause OS legacy")
        .1;
    assert!(french.ends_with(cause), "la cause doit rester identique");
}

struct TestDirectory(PathBuf);

/// Gestisce le directory temporanee create dai test export.
impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sanikey-ng-exports-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Rimuove i file generati dalle fixture.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path, id: &str) -> PersonConfig {
    PersonConfig {
        id: id.to_owned(),
        display_name: format!("Paziente sintetico {id}"),
        source_documents: root.join("source"),
        metadata_directory: root.join("metadata"),
        local_build: root.join("build"),
        usb_uuid: "fixture-volume".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn document(person: &PersonConfig, name: &str) -> DocumentRecord {
    let path = person.source_documents.join(name);
    fs::create_dir_all(path.parent().expect("parent documento")).expect("directory documento");
    fs::write(&path, "fixture sintetica").expect("documento sintetico");
    DocumentRecord {
        document_id: format!("sha256-{name}"),
        patient_id: person.id.clone(),
        path,
        title: "Referto sintetico".to_owned(),
        category: "visite".to_owned(),
        kind: "txt".to_owned(),
        sha256: "sintetico".to_owned(),
        date: Some("2026-01-02".to_owned()),
        series: None,
        tags: vec!["clinica".to_owned()],
        origin: "source".to_owned(),
        container_id: None,
        internal_path: None,
    }
}

fn expected_data(value: Value) -> Value {
    json!({"kind": "data", "value": value})
}

fn expected_path(path: &Path) -> Value {
    expected_data(json!({
        "encoding": "utf8",
        "value": path.to_str().expect("percorso UTF-8 sintetico"),
    }))
}

fn expected_text(value: &str) -> Value {
    let value = value.replace(
        "password = synthetic-export-trace-secret",
        "password = [secret_omitted]",
    );
    let value = value.replace(
        "api_key = synthetic-export-trace-secret",
        "api_key = [secret_omitted]",
    );
    expected_data(json!({
        "format": "text_redacted_known_secret_assignments",
        "value": value,
    }))
}

fn assert_export_span(
    records: &[Value],
    function: &str,
    arguments: Value,
    result: Value,
    parent_call_id: Option<u64>,
) -> u64 {
    let entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["parent_call_id"].as_u64() == parent_call_id
        })
        .collect();
    assert_eq!(entries.len(), 1, "una sola entrata per {function}");
    assert_eq!(
        entries[0]["arguments"], arguments,
        "argomenti di {function}"
    );
    let call_id = entries[0]["call_id"].as_u64().expect("call_id numerico");
    assert_eq!(entries[0]["parent_call_id"].as_u64(), parent_call_id);
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == call_id
        })
        .collect();
    assert_eq!(exits.len(), 1, "una sola uscita correlata per {function}");
    assert_eq!(exits[0]["outcome"], "returned");
    assert_eq!(exits[0]["result"], result, "risultato di {function}");
    assert!(exits[0]["duration_ms"].as_u64().is_some());
    call_id
}

#[test]
fn exports_clinical_search_timeline_and_file_url_javascript() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let document = document(&person, "20260102 Referto.txt");
    let mut metadata = CuratedMetadata::default();
    metadata.problems.push(ClinicalProblem {
        id: "problem-a".to_owned(),
        title: "Ipertensione".to_owned(),
        status: "active".to_owned(),
        provenance: Vec::new(),
    });
    metadata.medications.push(Medication {
        id: "drug-a".to_owned(),
        name: "Farmaco sintetico".to_owned(),
        active_ingredient: Some("Principio attivo".to_owned()),
        form: Some("compresse".to_owned()),
        strength_per_unit: Some("10 mg".to_owned()),
    });
    metadata.medication_leaflets.push(MedicationLeaflet {
        medication_id: "drug-a".to_owned(),
        codice_sis: "123".to_owned(),
        aic6: "456".to_owned(),
        downloaded_at: Some("2026-07-18".to_owned()),
        source_fingerprint: None,
    });
    metadata
        .medication_leaflet_exclusions
        .push(MedicationLeafletExclusion {
            medication_id: "drug-a".to_owned(),
            reason: "non_aifa".to_owned(),
        });
    metadata.therapies.push(TherapyEpisode {
        id: "therapy-a".to_owned(),
        medication_id: "drug-a".to_owned(),
        start_date: Some("2026-01-03".to_owned()),
        end_date: Some("2026-01-31".to_owned()),
        dosage: Some("1 compressa".to_owned()),
        role: None,
        schedule: vec!["mattina".to_owned(), "sera".to_owned()],
        instructions: None,
    });
    let leaflet_directory = person.local_build.join("medication-leaflets/drug-a");
    fs::create_dir_all(&leaflet_directory).expect("directory fogli AIFA");
    fs::write(
        leaflet_directory.join("foglio-illustrativo.pdf"),
        b"%PDF-fi",
    )
    .expect("foglio illustrativo sintetico");
    fs::write(leaflet_directory.join("rcp.pdf"), b"%PDF-rcp").expect("RCP sintetico");

    let result =
        generate_exports(&person, &[document], &metadata, &[], &[]).expect("export sintetici");
    let search: Value = serde_json::from_slice(&fs::read(&result.search).expect("search JSON"))
        .expect("JSON valido");
    let timeline: Value =
        serde_json::from_slice(&fs::read(&result.timeline).expect("timeline JSON"))
            .expect("JSON valido");
    let summary: Value = serde_json::from_slice(&fs::read(&result.summary).expect("summary JSON"))
        .expect("JSON valido");
    let script = fs::read_to_string(&result.data_script).expect("script dati");
    let payload: Value = serde_json::from_str(
        script
            .strip_prefix("window.SANIKEY_DATA = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("assegnazione JavaScript attesa"),
    )
    .expect("JSON incorporato valido");

    let therapy = &payload["clinical"]["therapies"][0];
    assert_eq!(therapy["title"], "Terapia: Farmaco sintetico");
    assert_eq!(therapy["schedule"], serde_json::json!(["mattina", "sera"]));
    assert_eq!(
        therapy["leaflet_href"],
        "../medication-leaflets/drug-a/foglio-illustrativo.pdf"
    );
    assert_eq!(therapy["rcp_href"], "../medication-leaflets/drug-a/rcp.pdf");
    assert_eq!(
        therapy["aifa_fi_url"],
        "https://api.aifa.gov.it/aifa-bdf-eif-be/1.0.0/organizzazione/123/farmaci/456/stampati?ts=FI"
    );
    assert_eq!(therapy["non_aifa"], true);
    assert!(
        search
            .as_array()
            .expect("array ricerca")
            .iter()
            .any(|item| { item["type"] == "problem" && item["text"] == "Ipertensione active" })
    );
    assert!(
        timeline
            .as_array()
            .expect("array cronologia")
            .iter()
            .any(|item| { item["id"] == "therapy-therapy-a" && item["end_date"] == "2026-01-31" })
    );
    assert_eq!(summary["patient_id"], "patient-a");
    assert!(!script.contains(directory.path().to_string_lossy().as_ref()));
    assert!(result.content_search_script.is_file());
}

#[test]
fn exports_trace_captures_private_payloads_and_native_paths_only_at_trace_level() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-trace");
    let mut document = document(&person, "initial.md");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        document.path = person
            .source_documents
            .join(std::ffi::OsString::from_vec(b"report-\xff.md".to_vec()));
    }
    fs::write(
        &document.path,
        "password = synthetic-markdown-source-secret; private Markdown detail",
    )
    .expect("sorgente Markdown sintetica");
    let mut metadata = CuratedMetadata {
        clinical_summary: Some("Synthetic private clinical summary".into()),
        ..CuratedMetadata::default()
    };
    metadata.medications.push(Medication {
        id: "synthetic-drug".into(),
        name: "Private medication detail".into(),
        active_ingredient: Some("Synthetic ingredient".into()),
        form: None,
        strength_per_unit: None,
    });
    metadata.medication_leaflets.push(MedicationLeaflet {
        medication_id: "synthetic-drug".into(),
        codice_sis: "fixture-sis".into(),
        aic6: "fixture-aic".into(),
        downloaded_at: Some("2026-02-03".into()),
        source_fingerprint: None,
    });

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let mut config = person.clone();
        config.local_build = directory.path().join(format!("build-{suffix}"));
        let logs = directory.path().join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        let extracted = crate::pdf::ExtractedText {
            document_id: document.document_id.clone(),
            text: "Synthetic private extracted source text".into(),
            warnings: vec![],
            page_spans: vec![],
        };
        let result = session.scoped(|| {
            let unsafe_url =
                super::unsafe_markdown_url("javascript:api_key = synthetic-url-secret", false);
            assert!(unsafe_url);
            let non_directory = directory.path().join(format!("not-directory-{suffix}"));
            fs::write(&non_directory, b"synthetic").expect("fixture non-directory");
            assert!(super::write_bytes(&non_directory.join("export.json"), b"{}").is_err());
            generate_exports(
                &config,
                std::slice::from_ref(&document),
                &metadata,
                &[],
                std::slice::from_ref(&extracted),
            )
        });
        assert!(result.is_ok());
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(log.contains("exports::generate_exports"));
            assert!(log.contains("exports::write_bytes"));
            assert!(log.contains("exports::generate_exports_impl"));
            assert!(log.contains("exports::document_payload_impl"));
            assert!(log.contains("exports::clinical_payload_impl"));
            assert!(log.contains("exports::render_markdown_impl"));
            assert!(log.contains("exports::write_json_impl"));
            assert!(log.contains("exports::write_script_impl"));
            assert!(log.contains("exports::write_bytes_impl"));
            assert!(log.contains("exports::document_search_payload"));
            assert!(log.contains("exports::document_search_payload_impl"));
            assert!(log.contains("exports::metadata_search_payloads"));
            assert!(log.contains("exports::metadata_search_payloads_impl"));
            assert!(log.contains("exports::timeline_payload"));
            assert!(log.contains("exports::timeline_payload_impl"));
            assert!(log.contains("exports::write_technical_documents"));
            assert!(log.contains("exports::write_technical_documents_impl"));
            assert!(log.contains("exports::write_dicom_viewer_manifest"));
            assert!(log.contains("exports::write_dicom_viewer_manifest_impl"));
            assert!(log.contains("exports::resolved_tags"));
            assert!(log.contains("exports::consultation_href"));
            assert!(log.contains("exports::source_href"));
            assert!(log.contains("exports::source_href_from_path"));
            assert!(log.contains("exports::display_path"));
            assert!(log.contains("exports::join_present"));
            assert!(log.contains("exports::visible_fields"));
            assert!(log.contains("exports::entity_subtitle"));
            assert!(log.contains("exports::download_date"));
            assert!(log.contains("exports::download_date_impl"));
            assert!(log.contains("exports::aifa_url"));
            assert!(log.contains("exports::markdown_summary"));
            assert!(log.contains("exports::unsafe_markdown_url"));
            assert!(log.contains("exports::escape_html"));
            assert!(log.contains("exports::serialize_script_json"));
            assert!(log.contains("exports::export_error"));
            assert!(log.contains("Synthetic private clinical summary"));
            assert!(log.contains("Synthetic private extracted source text"));
            assert!(log.contains("private Markdown detail"));
            assert!(log.contains("secret_omitted"));
            assert!(!log.contains("synthetic-markdown-source-secret"));
            assert!(!log.contains("synthetic-url-secret"));
            #[cfg(unix)]
            assert!(log.contains("unix_bytes"));
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("Synthetic private clinical summary"));
            assert!(!log.contains("Synthetic private extracted source text"));
            assert!(!log.contains("private Markdown detail"));
            assert!(!log.contains("synthetic-markdown-source-secret"));
            assert!(!log.contains("synthetic-url-secret"));
            assert!(!log.contains("unix_bytes"));
        }
    }

    let error = OperationError::new(
        ErrorCode::Configuration,
        "password = synthetic-export-secret",
    );
    let projected = super::trace_result::<()>(&Err(error)).to_json().to_string();
    assert!(projected.contains("secret_omitted"));
    assert!(!projected.contains("synthetic-export-secret"));
}

#[test]
fn export_trace_redacts_secret_keys_and_assignments_without_changing_files() {
    let directory = TestDirectory::new();
    let value = serde_json::json!({
        "ordinary_private_data": "private export detail",
        "nested": {"API_Key": "synthetic-json-secret"},
        "note": "password = synthetic-inline-secret; clinical detail retained",
    });

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let logs = directory.path().join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        let json_path = directory.path().join(format!("export-{suffix}.json"));
        let script_path = directory.path().join(format!("export-{suffix}.js"));
        session.scoped(|| {
            write_json(&json_path, &value).expect("scrittura JSON sintetica");
            write_script(&script_path, "SyntheticExport", &value)
                .expect("scrittura script sintetico");
            assert!(
                render_markdown("password = synthetic-markdown-secret; dettaglio privato")
                    .contains("synthetic-markdown-secret")
            );
        });
        assert!(
            fs::read_to_string(&json_path)
                .expect("export JSON")
                .contains("synthetic-json-secret")
        );
        assert!(
            fs::read_to_string(&script_path)
                .expect("export JS")
                .contains("synthetic-inline-secret")
        );
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(log.contains("secret_omitted"));
            assert!(log.contains("private export detail"));
            assert!(log.contains("clinical detail retained"));
            assert!(log.contains("exports::serialize_script_json::serialize"));
            assert!(!log.contains("synthetic-json-secret"));
            assert!(!log.contains("synthetic-inline-secret"));
            assert!(!log.contains("synthetic-markdown-secret"));
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("private export detail"));
            assert!(!log.contains("synthetic-json-secret"));
            assert!(!log.contains("synthetic-inline-secret"));
            assert!(!log.contains("synthetic-markdown-secret"));
        }
    }
}

#[test]
fn exports_for_two_people_use_disjoint_build_roots() {
    let directory = TestDirectory::new();
    let first = person(&directory.path().join("first"), "patient-a");
    let second = person(&directory.path().join("second"), "patient-b");
    let first_document = document(&first, "a.txt");
    let second_document = document(&second, "b.txt");
    let first_study = DicomStudy {
        study_id: "patient-a-study".to_owned(),
        patient_id: first.id.clone(),
        support_path: first_document.path.clone(),
        support_kind: "dicom_study".to_owned(),
        extracted_path: None,
        viewer_paths: Vec::new(),
        html_viewer_path: None,
        warnings: Vec::new(),
        study_instance_uid: Some("1.2.3".to_owned()),
        study_date: None,
        study_description: None,
        instance_count: 1,
        support_paths: vec![first_document.path.clone()],
    };
    let second_study = DicomStudy {
        study_id: "patient-b-study".to_owned(),
        patient_id: second.id.clone(),
        support_path: second_document.path.clone(),
        support_kind: "dicom_study".to_owned(),
        extracted_path: None,
        viewer_paths: Vec::new(),
        html_viewer_path: None,
        warnings: Vec::new(),
        study_instance_uid: Some("4.5.6".to_owned()),
        study_date: None,
        study_description: None,
        instance_count: 1,
        support_paths: vec![second_document.path.clone()],
    };

    let both_documents = [first_document, second_document];
    let both_studies = [first_study, second_study];
    let first_result = generate_exports(
        &first,
        &both_documents,
        &CuratedMetadata::default(),
        &both_studies,
        &[],
    )
    .expect("export prima persona");
    let second_result = generate_exports(
        &second,
        &both_documents,
        &CuratedMetadata::default(),
        &both_studies,
        &[],
    )
    .expect("export seconda persona");

    let first_payload: Value =
        serde_json::from_slice(&fs::read(first_result.documents).expect("primo JSON"))
            .expect("primo JSON valido");
    let second_payload: Value =
        serde_json::from_slice(&fs::read(second_result.documents).expect("secondo JSON"))
            .expect("secondo JSON valido");
    let first_script = fs::read_to_string(first_result.data_script).expect("primo script");
    let second_script = fs::read_to_string(second_result.data_script).expect("secondo script");
    let first_clinical: Value = serde_json::from_str(
        first_script
            .strip_prefix("window.SANIKEY_DATA = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("prima assegnazione JavaScript"),
    )
    .expect("primo payload JSON");
    let second_clinical: Value = serde_json::from_str(
        second_script
            .strip_prefix("window.SANIKEY_DATA = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("seconda assegnazione JavaScript"),
    )
    .expect("secondo payload JSON");
    assert_eq!(first_payload[0]["id"], "sha256-a.txt");
    assert_eq!(second_payload[0]["id"], "sha256-b.txt");
    assert_eq!(
        first_clinical["clinical"]["dicom_studies"][0]["id"],
        "patient-a-study"
    );
    assert_eq!(
        second_clinical["clinical"]["dicom_studies"][0]["id"],
        "patient-b-study"
    );
    assert_ne!(first_result.data_dir, second_result.data_dir);
}

#[test]
fn exports_advanced_search_dictionary_and_size_warning() {
    let directory = TestDirectory::new();
    let mut person = person(directory.path(), "patient-a");
    person.search.dictionary_data = SearchDictionary {
        terms: [("rx".to_owned(), vec!["radiografia".to_owned()])]
            .into_iter()
            .collect(),
        months: [("marzo".to_owned(), vec!["03".to_owned(), "3".to_owned()])]
            .into_iter()
            .collect(),
    };
    person.search.advanced_index_warning_mb = 0;
    let document = document(&person, "20260102 Report.txt");
    let extracted = crate::pdf::ExtractedText {
        document_id: document.document_id.clone(),
        text: "Creatinina e radiografia torace".to_owned(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
    };

    let result = generate_exports(
        &person,
        &[document],
        &CuratedMetadata::default(),
        &[],
        &[extracted],
    )
    .expect("export ricerca avanzata");
    let script = fs::read_to_string(&result.content_search_script).expect("script ricerca");

    assert!(script.contains("\"rx\": [\"radiografia\"]"));
    assert!(script.contains("\"marzo\": [\"03\", \"3\"]"));
    assert!(script.contains("Creatinina e radiografia torace"));
    assert_eq!(result.warning_messages.len(), 1);
}

#[test]
fn exports_dicom_viewer_links_and_manifest_for_a_synthetic_study() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let support = document(&person, "20260102 TAC.zip");
    let extracted = person.local_build.join("staging/containers/container-a");
    let viewer = extracted.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    fs::create_dir_all(viewer.parent().expect("directory viewer")).expect("directory viewer");
    fs::write(&viewer, "<html>fixture</html>").expect("viewer sintetico");
    let study = DicomStudy {
        study_id: "study-a".to_owned(),
        patient_id: person.id.clone(),
        support_path: support.path.clone(),
        support_kind: "dicom_zip".to_owned(),
        extracted_path: Some(extracted.clone()),
        viewer_paths: vec![viewer.clone()],
        html_viewer_path: Some(viewer),
        warnings: Vec::new(),
        study_instance_uid: Some("1.2.3".to_owned()),
        study_date: Some("2026-01-02".to_owned()),
        study_description: Some("TAC sintetica".to_owned()),
        instance_count: 4,
        support_paths: vec![support.path.clone()],
    };

    let logs = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione trace DICOM");
    let result = session
        .scoped(|| {
            assert!(
                super::dicom_studies_for_document(&support, std::slice::from_ref(&study)).is_some()
            );
            generate_exports(
                &person,
                &[support],
                &CuratedMetadata::default(),
                &[study],
                &[],
            )
        })
        .expect("export DICOM");
    drop(session);
    let log = fs::read_to_string(log_path).expect("log DICOM");
    let search: Value = serde_json::from_slice(&fs::read(result.search).expect("search JSON"))
        .expect("search valido");
    let manifest: Value = serde_json::from_slice(
        &fs::read(person.local_build.join("manifests/dicom_html_viewers.json"))
            .expect("manifest viewer"),
    )
    .expect("manifest valido");
    let expected_href = "../dicom-viewers/study-a/IHE_PDI/PAGES/STUDIES/STUDY1.HTM";

    assert_eq!(search[0]["viewer_href"], expected_href);
    assert!(log.contains("exports::consultation_href_impl"));
    assert!(log.contains("exports::dicom_studies_for_document"));
    assert!(log.contains("exports::dicom_viewer_href"));
    assert!(log.contains("exports::dicom_preview_href_impl"));
    assert!(log.contains("exports::dicom_media_href"));
    assert!(log.contains("exports::dicom_media_href_impl"));
    assert_eq!(manifest["viewers"][0]["relative_root"], "IHE_PDI");
    assert_eq!(
        manifest["viewers"][0]["entrypoint"],
        "IHE_PDI/PAGES/STUDIES/STUDY1.HTM"
    );
}

#[test]
fn exports_technical_documents_with_quoted_csv_and_escaped_html() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let mut record = document(&person, "non <consultabile>.zip");
    record.kind = "archive".to_owned();
    record.title = "Archivio <sintetico>".to_owned();

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace archivio");
    let result = session
        .scoped(|| generate_exports(&person, &[record], &CuratedMetadata::default(), &[], &[]))
        .expect("export tecnico");
    let csv = fs::read_to_string(
        person
            .local_build
            .join("technical/documenti-non-apribili.csv"),
    )
    .expect("CSV tecnico");
    let html = fs::read_to_string(
        person
            .local_build
            .join("technical/documenti-non-apribili.html"),
    )
    .expect("HTML tecnico");
    let search: Value = serde_json::from_slice(&fs::read(result.search).expect("search JSON"))
        .expect("search valido");
    drop(session);
    let log = fs::read_to_string(log_path).expect("log archivio sintetico");

    assert!(csv.contains("\"estensione\";\"nome\";\"origine\""));
    assert!(csv.contains("\".zip\";\"non <consultabile>.zip\""));
    assert!(html.contains("non &lt;consultabile&gt;.zip"));
    assert_eq!(search, serde_json::json!([]));
    assert!(log.contains("exports::write_technical_documents_impl"));
    assert!(log.contains("exports::write_bytes_impl"));
    assert!(log.contains("non <consultabile>.zip"));
    assert!(log.contains("non &lt;consultabile&gt;.zip"));
}

#[test]
fn exports_longitudinal_observation_series_and_missing_values_without_zeroes() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let mut metadata = CuratedMetadata::default();
    metadata.observation_series.push(ObservationSeries {
        id: "pressure".to_owned(),
        name: "Pressione arteriosa".to_owned(),
        value_type: "blood_pressure".to_owned(),
        unit: Some("mmHg".to_owned()),
        description: None,
        warn_duplicate_same_day: true,
        synonyms: vec!["pressione".to_owned()],
        parameter_rule_id: None,
        parameter_rule_version: None,
        parameter_rule_digest: None,
        unit_variant: None,
    });
    metadata.observation_points.push(ObservationPoint {
        id: "pressure-2026-01-02".to_owned(),
        series_id: "pressure".to_owned(),
        observation_date: "2026-01-02".to_owned(),
        local_time: Some("08:15:00".to_owned()),
        time_of_day: Some("morning".to_owned()),
        source_type: "csv".to_owned(),
        source_reference: "pressure.csv:2".to_owned(),
        numeric_value: None,
        text_value: None,
        systolic: Some(120.0),
        diastolic: Some(80.0),
        pulse: Some(60.0),
        note: None,
        source_kind: "csv".to_owned(),
        document_id: None,
        document_href: None,
        document_title: None,
        document_category: None,
        source_text_digest: None,
        original_line: None,
        line_number: None,
        page_number: None,
        character_start: None,
        character_end: None,
        matched_label: None,
        raw_value: None,
        parsed_value: None,
        raw_unit: None,
        normalized_unit: None,
        qualifier: None,
        rule_id: None,
        rule_version: None,
        rule_digest: None,
        reason_code: None,
    });

    let logs = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let result = session
        .scoped(|| generate_exports(&person, &[], &metadata, &[], &[]))
        .expect("export parametri sintetici");
    drop(session);
    let script = fs::read_to_string(result.data_script).expect("script dati");
    let payload: Value = serde_json::from_str(
        script
            .strip_prefix("window.SANIKEY_DATA = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("assegnazione JavaScript attesa"),
    )
    .expect("JSON incorporato valido");

    let point = &payload["clinical"]["observation_points"][0];
    assert_eq!(point["title"], "Pressione arteriosa");
    assert_eq!(point["local_time"], "08:15:00");
    assert_eq!(point["time_of_day"], "morning");
    assert_eq!(point["value"], "120/80 FC 60");
    assert!(point["numeric_value"].is_null());
    assert!(
        point["text"]
            .as_str()
            .unwrap_or_default()
            .contains("120/80 FC 60")
    );
    let log = fs::read_to_string(log_path).expect("log osservazioni");
    assert!(log.contains("exports::point_value"));
    assert!(log.contains("exports::format_number"));
}

#[test]
fn exports_timeline_oldest_first_when_requested() {
    let directory = TestDirectory::new();
    let mut person = person(directory.path(), "patient-a");
    person.ui.timeline_order = "asc".to_owned();
    let older = document(&person, "20260102 Older.txt");
    let mut newer = document(&person, "20260103 Newer.txt");
    newer.date = Some("2026-01-03".to_owned());

    let result = generate_exports(
        &person,
        &[newer, older],
        &CuratedMetadata::default(),
        &[],
        &[],
    )
    .expect("export cronologia ascendente");
    let timeline: Value =
        serde_json::from_slice(&fs::read(result.timeline).expect("timeline JSON"))
            .expect("timeline valido");

    assert_eq!(
        timeline
            .as_array()
            .expect("eventi timeline")
            .iter()
            .map(|event| event["start_date"].as_str().expect("data").to_owned())
            .collect::<Vec<_>>(),
        ["2026-01-02", "2026-01-03"]
    );
}

#[test]
fn exports_clinical_procedures_observations_and_hides_technical_dicom_documents() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let mut support = document(&person, "20260102 TAC.zip");
    support.kind = "archive".to_owned();
    let mut dicom_file = document(&person, "20260102 image.dcm");
    dicom_file.kind = "dicom_file".to_owned();
    let report = document(&person, "20260103 Report.txt");

    let mut metadata = CuratedMetadata::default();
    metadata.procedures.push(Procedure {
        id: "procedure-a".to_owned(),
        title: "Procedura sintetica".to_owned(),
        date: Some("2026-01-04".to_owned()),
        status: "completed".to_owned(),
    });
    metadata.observations.push(Observation {
        id: "observation-a".to_owned(),
        kind: "peso".to_owned(),
        value: "70 kg".to_owned(),
        date: Some("2026-01-05".to_owned()),
    });
    let study = DicomStudy {
        study_id: "study-no-viewer".to_owned(),
        patient_id: person.id.clone(),
        support_path: support.path.clone(),
        support_kind: "dicom_zip".to_owned(),
        extracted_path: None,
        viewer_paths: Vec::new(),
        html_viewer_path: None,
        warnings: Vec::new(),
        study_instance_uid: Some("1.2.3".to_owned()),
        study_date: Some("2026-01-02".to_owned()),
        study_description: Some("TAC torace".to_owned()),
        instance_count: 42,
        support_paths: vec![support.path.clone()],
    };

    let result = generate_exports(
        &person,
        &[support, dicom_file, report],
        &metadata,
        &[study],
        &[],
    )
    .expect("export clinico e DICOM sintetico");
    let documents: Value =
        serde_json::from_slice(&fs::read(result.documents).expect("documenti JSON"))
            .expect("documenti validi");
    let search: Value = serde_json::from_slice(&fs::read(result.search).expect("search JSON"))
        .expect("search valido");
    let script = fs::read_to_string(result.data_script).expect("script dati");
    let payload: Value = serde_json::from_str(
        script
            .strip_prefix("window.SANIKEY_DATA = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("assegnazione JavaScript attesa"),
    )
    .expect("payload JSON valido");

    assert_eq!(documents.as_array().expect("array documenti").len(), 1);
    assert_eq!(documents[0]["title"], "Referto sintetico");
    assert!(
        search
            .as_array()
            .expect("array ricerca")
            .iter()
            .any(|item| {
                item["type"] == "procedure"
                    && item["text"] == "Procedura sintetica 2026-01-04 completed"
            })
    );
    assert!(
        search
            .as_array()
            .expect("array ricerca")
            .iter()
            .any(|item| {
                item["type"] == "observation" && item["text"] == "peso 70 kg 2026-01-05"
            })
    );
    assert!(
        search
            .as_array()
            .expect("array ricerca")
            .iter()
            .any(|item| {
                item["type"] == "dicom_study"
                    && item["title"] == "TAC torace"
                    && item["text"]
                        .as_str()
                        .unwrap_or_default()
                        .contains("viewer html non rilevato")
            })
    );

    let study = &payload["clinical"]["dicom_studies"][0];
    assert_eq!(study["instance_count"], 42);
    assert!(study["viewer_href"].is_null());
    assert_eq!(study["href"], "../documents/20260102 TAC.zip");
    assert!(
        study["fields"]
            .as_array()
            .expect("campi studio")
            .iter()
            .any(|field| {
                field["label"] == "Anomalia" && field["value"] == "anteprima non disponibile"
            })
    );
}

#[test]
fn markdown_exports_render_commonmark_and_escape_raw_html() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-a");
    let document = document(&person, "20260103 Summary.md");
    fs::write(
        &document.path,
        "# Referto\n\n- Voce\n\n<script>alert(1)</script>",
    )
    .expect("Markdown sintetico");
    let metadata = CuratedMetadata {
        clinical_summary: Some(
            "# Sintesi clinica\n\n- Ipertensione.\n\n<script>alert(1)</script>\n".to_owned(),
        ),
        ..CuratedMetadata::default()
    };

    let result = generate_exports(&person, &[document], &metadata, &[], &[])
        .expect("export Markdown sintetico");
    let documents: Value =
        serde_json::from_slice(&fs::read(result.documents).expect("documenti JSON"))
            .expect("documenti validi");
    let summary: Value = serde_json::from_slice(&fs::read(result.summary).expect("sommario JSON"))
        .expect("sommario valido");

    assert_eq!(
        documents[0]["markdown_html"],
        "<h1>Referto</h1>\n<ul>\n<li>Voce</li>\n</ul>\n<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n"
    );
    assert_eq!(
        summary["clinical_summary_html"],
        "<h1>Sintesi clinica</h1>\n<ul>\n<li>Ipertensione.</li>\n</ul>\n<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n"
    );
}

#[test]
fn markdown_exports_remove_unsafe_link_and_image_destinations() {
    assert_eq!(
        render_markdown("[unsafe](javascript:alert(1))"),
        "<p>[unsafe](javascript:alert(1))</p>\n"
    );
    assert_eq!(
        render_markdown("![unsafe](data:image/png;base64,AAAA)"),
        "<p><img src=\"data:image/png;base64,AAAA\" alt=\"unsafe\" /></p>\n"
    );
    assert_eq!(
        render_markdown("![unsafe](data:text/html;base64,AAAA)"),
        "<p>![unsafe](data:text/html;base64,AAAA)</p>\n"
    );
    assert_eq!(
        render_markdown("[safe](https://example.test)"),
        "<p><a href=\"https://example.test\">safe</a></p>\n"
    );
}

#[test]
fn synthetic_export_spans_match_complete_arguments_results_and_binary_contents() {
    let directory = TestDirectory::new();
    let binary_path = directory.path().join("nested/output.bin");
    let source_text = "Synthetic password = synthetic-export-trace-secret; retained";
    let api_text = "api_key = synthetic-export-trace-secret; retained";
    let fields = vec![
        ("Visible", json!("ordinary text")),
        ("Secret", json!(api_text)),
        ("Empty", json!("")),
        ("Null", Value::Null),
        ("Count", json!(3)),
    ];
    let leaflet = MedicationLeaflet {
        medication_id: "med-synthetic".to_owned(),
        codice_sis: "SIS-7".to_owned(),
        aic6: "AIC-8".to_owned(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let bytes = [0x00, 0xff, 0x80];
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let returned = session.scoped(|| {
        let joined = super::join_present(["Synthetic", source_text, "", "detail"]);
        let visible = super::visible_fields(fields.clone());
        let number = super::format_number(42.5);
        let url = super::aifa_url(&leaflet, "FI");
        let unsafe_url = super::unsafe_markdown_url("  JAVASCRIPT:alert(1) ", false);
        let escaped = super::escape_html(
            "Private <detail> & api_key = synthetic-export-trace-secret; retained",
        );
        write_bytes(&binary_path, &bytes).expect("scrittura binaria sintetica");
        (joined, visible, number, url, unsafe_url, escaped, ())
    });
    assert_eq!(returned.0, format!("Synthetic {source_text} detail"));
    assert_eq!(returned.1.len(), 3);
    assert_eq!(returned.2, "42.5");
    assert_eq!(
        returned.3,
        "https://api.aifa.gov.it/aifa-bdf-eif-be/1.0.0/organizzazione/SIS-7/farmaci/AIC-8/stampati?ts=FI"
    );
    assert!(returned.4);
    assert_eq!(
        returned.5,
        "Private &lt;detail&gt; &amp; api_key = synthetic-export-trace-secret; retained"
    );
    assert_eq!(returned.6, ());
    assert_eq!(fs::read(&binary_path).expect("byte scritti"), bytes);
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log export sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON valido"))
        .collect();
    let secret_text = "Synthetic password = [secret_omitted]; retained";
    let api_text_redacted = "api_key = [secret_omitted]; retained";
    let join_id = assert_export_span(
        &records,
        "exports::join_present",
        json!([{"name": "parts", "content": expected_data(json!([
            "Synthetic",
            "Synthetic password = [secret_omitted]; retained",
            "",
            "detail",
        ]))}]),
        expected_text(&format!("Synthetic {secret_text} detail")),
        None,
    );
    let visible_id = assert_export_span(
        &records,
        "exports::visible_fields",
        json!([{"name": "fields", "content": expected_data(json!([
            ["Visible", "ordinary text"],
            ["Secret", "api_key = [secret_omitted]; retained"],
            ["Empty", ""],
            ["Null", null],
            ["Count", 3],
        ]))}]),
        expected_data(json!([
            {"label": "Visible", "value": "ordinary text"},
            {"label": "Secret", "value": api_text_redacted},
            {"label": "Count", "value": 3},
        ])),
        None,
    );
    let number_id = assert_export_span(
        &records,
        "exports::format_number",
        json!([{"name": "value", "content": expected_data(json!(42.5))}]),
        expected_text("42.5"),
        None,
    );
    let aifa_id = assert_export_span(
        &records,
        "exports::aifa_url",
        json!([
            {"name": "codice_sis", "content": expected_text("SIS-7")},
            {"name": "aic6", "content": expected_text("AIC-8")},
            {"name": "stamp_type", "content": expected_text("FI")},
        ]),
        expected_text(&returned.3),
        None,
    );
    let unsafe_id = assert_export_span(
        &records,
        "exports::unsafe_markdown_url",
        json!([
            {"name": "destination", "content": expected_text("  JAVASCRIPT:alert(1) ")},
            {"name": "image", "content": expected_data(json!(false))},
        ]),
        expected_data(json!(true)),
        None,
    );
    let escape_id = assert_export_span(
        &records,
        "exports::escape_html",
        json!([{"name": "value", "content": expected_text("Private <detail> & api_key = synthetic-export-trace-secret; retained")}]),
        expected_text(
            "Private &lt;detail&gt; &amp; api_key = synthetic-export-trace-secret; retained",
        ),
        None,
    );
    let write_id = assert_export_span(
        &records,
        "exports::write_bytes",
        json!([
            {"name": "path", "content": expected_path(&binary_path)},
            {"name": "byte_count", "content": expected_data(json!(3))},
            {"name": "contents", "content": expected_data(json!({"encoding":"bytes", "value":[0, 255, 128]}))},
        ]),
        expected_text("()"),
        None,
    );
    let runner_id = assert_export_span(
        &records,
        "exports::run_exports_body",
        json!([{"name":"body", "content":{"kind":"omitted", "reason":"unsupported_type"}}]),
        expected_data(json!({
            "output": {"kind":"omitted", "reason":"unsupported_type"}
        })),
        Some(write_id),
    );
    let impl_id = assert_export_span(
        &records,
        "exports::write_bytes_impl",
        json!([
            {"name": "path", "content": expected_path(&binary_path)},
            {"name": "byte_count", "content": expected_data(json!(3))},
            {"name": "contents", "content": expected_data(json!({"encoding":"bytes", "value":[0, 255, 128]}))},
        ]),
        expected_text("()"),
        Some(runner_id),
    );
    let call_ids = [
        join_id, visible_id, number_id, aifa_id, unsafe_id, escape_id, write_id, runner_id, impl_id,
    ];
    let mut unique_call_ids = call_ids.to_vec();
    unique_call_ids.sort_unstable();
    unique_call_ids.dedup();
    assert_eq!(unique_call_ids.len(), call_ids.len());
    let log = serde_json::to_string(&records).expect("records serializzabili");
    assert!(log.contains("secret_omitted"));
    assert!(log.contains("\"encoding\":\"bytes\""));
    assert!(!log.contains("synthetic-export-trace-secret"));
}

#[test]
fn rendered_document_discovery_trace_captures_candidates_and_read_failures() {
    let directory = TestDirectory::new();
    let person = person(directory.path(), "patient-rendered-trace");
    let first = document(&person, "first.txt");
    let missing = document(&person, "missing.txt");
    let rendered = person
        .local_build
        .join("rendered-documents")
        .join(&first.document_id);
    fs::create_dir_all(rendered.join("subdirectory")).expect("directory rendered sintetica");
    fs::write(rendered.join("z-rendered.html"), "rendered z").expect("file rendered z");
    fs::write(rendered.join("a-rendered.html"), "rendered a").expect("file rendered a");
    fs::write(
        rendered.join("password = synthetic-rendered-secret.html"),
        "rendered secret name",
    )
    .expect("file rendered con nome sintetico segreto");

    let logs = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione trace export");
    let (first_href, fallback_href) = session.scoped(|| {
        (
            super::consultation_href(&person, &first),
            super::consultation_href(&person, &missing),
        )
    });
    let expected_href = format!(
        "../rendered-documents/{}/a-rendered.html",
        first.document_id
    );
    assert_eq!(first_href.as_deref(), Some(expected_href.as_str()));
    assert_eq!(fallback_href, super::source_href(&person, &missing));
    drop(session);

    let log = fs::read_to_string(log_path).expect("log export sintetico");
    assert!(!log.contains("synthetic-rendered-secret"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    let spans: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "exports::rendered_document_candidates"
        })
        .collect();
    assert_eq!(spans.len(), 2);
    let discovered = &spans[0]["result"]["value"];
    assert_eq!(discovered["state"], "read");
    assert_eq!(discovered["candidate_paths"].as_array().unwrap().len(), 3);
    assert_eq!(
        discovered["candidate_paths"][0],
        expected_path(&rendered.join("a-rendered.html"))
    );
    assert_eq!(
        discovered["candidate_paths"][1],
        json!({"kind":"secret_omitted"})
    );
    assert_eq!(discovered["entry_errors"], json!([]));
    assert_eq!(spans[1]["result"]["value"]["state"], "read_error");
    assert!(spans[1]["result"]["value"]["error"].is_object());
}

#[test]
fn binary_export_trace_omits_identifiable_secret_sequences() {
    let directory = TestDirectory::new();
    let path = directory.path().join("binary-secret.bin");
    let bytes = b"\xffapi_key=synthetic-binary-export-secret";
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace export");
    session
        .scoped(|| write_bytes(&path, bytes))
        .expect("scrittura binaria sintetica");
    drop(session);

    let log = fs::read_to_string(log_path).expect("log binario export");
    assert!(!log.contains("synthetic-binary-export-secret"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    let contents: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && matches!(
                    record["function"].as_str(),
                    Some("exports::write_bytes" | "exports::write_bytes_impl")
                )
        })
        .flat_map(|record| record["arguments"].as_array().into_iter().flatten())
        .filter(|argument| argument["name"] == "contents")
        .collect();
    assert_eq!(contents.len(), 2);
    assert!(
        contents
            .iter()
            .all(|argument| { argument["content"] == json!({"kind":"secret_omitted"}) })
    );
}

#[test]
fn translated_storage_messages_preserve_diagnostic_placeholders() {
    use crate::operation::{LocalizedMessage, OperationLocale, OperationMessageId};
    fn placeholders(text: &str) -> Vec<&str> {
        let mut names: Vec<_> = text
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .collect();
        names.sort_unstable();
        names
    }
    let templates = [
        (
            "exports.search_index.read_size",
            "lettura dimensione indice ricerca {path}: {cause}",
        ),
        (
            "exports.markdown.read_source",
            "lettura Markdown {path}: {cause}",
        ),
        ("exports.json.serialize", "serializzazione JSON: {cause}"),
        (
            "exports.javascript.serialize",
            "serializzazione JavaScript: {cause}",
        ),
        (
            "exports.javascript.serialize_key",
            "serializzazione chiave JavaScript: {cause}",
        ),
        (
            "exports.filesystem.create_parent",
            "creazione directory export {path}: {cause}",
        ),
        (
            "exports.filesystem.write",
            "scrittura export {path}: {cause}",
        ),
    ];
    for (id, italian) in templates {
        let message = super::translated_storage_message(
            id,
            LocalizedMessage::new(OperationMessageId::new(id)),
        );
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let translated = message
                .render_for(locale)
                .expect("translated storage error");
            assert_eq!(
                placeholders(&translated),
                placeholders(italian),
                "{id} {locale:?}"
            );
        }
    }
}
