//! Fixture sintetiche per le pipeline di consultazione TXT e PDF.

use super::{
    PipelineTraceOutput, build_consultation_pipeline, build_consultation_pipeline_with_renderer,
    build_pdf_pipeline, build_txt_pipeline, decode_html_text, trace_debug,
};
use crate::config::{IngestionConfig, PersonConfig, SearchConfig, UiConfig};
use crate::office::OfficeRenderOutcome;
use crate::operation::OperationError;
use crate::pdf::test_support::synthetic_pdf;
use rusqlite::Connection;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct TestDirectory(PathBuf);

/// Gestisce le directory temporanee delle fixture della pipeline.
impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "sanikey-ng-txt-pipeline-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Rimuove i file temporanei generati dai test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path, source: &Path, metadata: &Path) -> PersonConfig {
    PersonConfig {
        id: "patient-a".to_owned(),
        display_name: "Paziente sintetico A".to_owned(),
        source_documents: source.to_path_buf(),
        metadata_directory: metadata.to_path_buf(),
        local_build: root.join("generated"),
        usb_uuid: "1A2B-3C4D".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn trace_records(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .expect("log traccia sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect()
}

fn trace_entry<'a>(records: &'a [Value], function: &str) -> &'a Value {
    let mut entries = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function);
    let entry = entries
        .next()
        .unwrap_or_else(|| panic!("span assente: {function}"));
    assert!(entries.next().is_none(), "span duplicata: {function}");
    entry
}

fn trace_exit<'a>(records: &'a [Value], entry: &Value) -> &'a Value {
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    let function = entry["function"].as_str().expect("nome funzione");
    let mut exits = records.iter().filter(|record| {
        record["type"] == "function_exit"
            && record["function"] == function
            && record["call_id"].as_u64() == Some(call_id)
    });
    let exit = exits
        .next()
        .unwrap_or_else(|| panic!("uscita assente: {function}#{call_id}"));
    assert!(
        exits.next().is_none(),
        "uscita duplicata: {function}#{call_id}"
    );
    assert_eq!(exit["outcome"], "returned", "esito di {function}#{call_id}");
    assert!(
        exit["duration_ms"].as_u64().is_some(),
        "durata assente: {function}#{call_id}"
    );
    exit
}

fn trace_argument<'a>(entry: &'a Value, name: &str) -> &'a Value {
    entry["arguments"]
        .as_array()
        .expect("argomenti array")
        .iter()
        .find(|argument| argument["name"] == name)
        .unwrap_or_else(|| panic!("argomento {name} assente in {}", entry["function"]))
}

fn expected_trace_path(path: &Path) -> Value {
    serde_json::json!({
        "kind":"data",
        "value":{
            "encoding":"utf8",
            "value":path.to_str().expect("percorso UTF-8")
        }
    })
}

fn expected_trace_debug<T: std::fmt::Debug>(value: &T) -> Value {
    serde_json::json!({
        "kind":"data",
        "value":{
            "format":"text_redacted_known_secret_assignments",
            "value":format!("{value:#?}")
        }
    })
}

fn expected_trace_person(patient: &PersonConfig) -> Value {
    serde_json::json!({
        "kind":"data",
        "value":{
            "id":patient.id,
            "display_name":patient.display_name,
            "source_documents":expected_trace_path(&patient.source_documents),
            "metadata_directory":expected_trace_path(&patient.metadata_directory),
            "local_build":expected_trace_path(&patient.local_build),
            "enabled":patient.enabled,
            "ui":expected_trace_debug(&patient.ui),
            "search":expected_trace_debug(&patient.search),
            "ingestion":expected_trace_debug(&patient.ingestion)
        }
    })
}

#[test]
fn trace_projections_redact_embedded_secret_assignments_and_keep_ordinary_values() {
    use super::{TxtDocument, trace_document_paths, trace_document_record, trace_person};
    use crate::metadata::DocumentRecord;

    let secret = "SYNTHETIC-TXT-PROJECTION-SECRET";
    let assignment = |key: &str, ordinary: &str| format!("{ordinary}; {key} = \"{secret}\"");
    let mut patient = person(
        Path::new("/synthetic/root"),
        Path::new("/synthetic/source"),
        Path::new("/synthetic/metadata"),
    );
    patient.id = assignment("api_key", "ordinary-person-id");
    patient.display_name = assignment("password", "ordinary-display-name");

    let person_projection = trace_person(&patient).to_json();
    let encoded_person = person_projection.to_string();
    assert!(!encoded_person.contains(secret));
    assert!(encoded_person.contains("ordinary-person-id"));
    assert!(encoded_person.contains("ordinary-display-name"));
    assert!(encoded_person.contains("[secret_omitted]"));

    let record = DocumentRecord {
        document_id: assignment("token", "ordinary-document-id"),
        patient_id: assignment("api_key", "ordinary-owner-id"),
        path: PathBuf::from(format!("/synthetic/source/api_key=\"{secret}\"/report.txt")),
        title: assignment("password", "ordinary-title"),
        category: assignment("secret", "ordinary-category"),
        kind: assignment("access_token", "ordinary-kind"),
        sha256: assignment("api_key", "ordinary-digest"),
        date: Some(assignment("client_secret", "ordinary-date")),
        series: Some(assignment("credential", "ordinary-series")),
        tags: vec![assignment("api_key", "ordinary-tag")],
        origin: assignment("password", "ordinary-origin"),
        container_id: Some(assignment("token", "ordinary-container-id")),
        internal_path: Some(assignment("secret", "ordinary-internal-path")),
    };
    let record_projection = trace_document_record(&record).to_json();
    let encoded_record = record_projection.to_string();
    assert!(!encoded_record.contains(secret));
    for ordinary in [
        "ordinary-document-id",
        "ordinary-owner-id",
        "ordinary-title",
        "ordinary-category",
        "ordinary-kind",
        "ordinary-digest",
        "ordinary-date",
        "ordinary-series",
        "ordinary-tag",
        "ordinary-origin",
        "ordinary-container-id",
        "ordinary-internal-path",
    ] {
        assert!(
            encoded_record.contains(ordinary),
            "valore perso: {ordinary}"
        );
    }
    assert!(encoded_record.contains("[secret_omitted]"));

    let document = TxtDocument {
        record,
        relative_path: "ordinary/report.txt".to_owned(),
        href: Some("ordinary/report.txt".to_owned()),
        text: "ordinary-document-content".to_owned(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
        tags: Vec::new(),
    };
    let paths_projection = trace_document_paths(&[document]).to_json();
    let encoded_paths = paths_projection.to_string();
    assert!(!encoded_paths.contains(secret));
    assert!(encoded_paths.contains("ordinary-document-id"));
    assert!(encoded_paths.contains("secret_omitted"));
    assert!(!encoded_paths.contains("synthetic/source"));
}

fn expected_trace_argument(name: &str, content: Value) -> Value {
    serde_json::json!({"name":name, "content":content})
}

fn expected_txt_pipeline_arguments(patient: &PersonConfig, heading: Option<&str>) -> Value {
    let mut arguments = vec![
        expected_trace_argument("person", expected_trace_person(patient)),
        expected_trace_argument(
            "source_documents",
            expected_trace_path(&patient.source_documents),
        ),
        expected_trace_argument(
            "metadata_directory",
            expected_trace_path(&patient.metadata_directory),
        ),
        expected_trace_argument("local_build", expected_trace_path(&patient.local_build)),
    ];
    if let Some(heading) = heading {
        arguments.extend([
            expected_trace_argument(
                "include_predicate",
                serde_json::json!({"kind":"omitted", "reason":"unsupported_type"}),
            ),
            expected_trace_argument(
                "reader",
                serde_json::json!({"kind":"omitted", "reason":"unsupported_type"}),
            ),
            expected_trace_argument(
                "heading",
                serde_json::json!({"kind":"data", "value":heading}),
            ),
        ]);
    }
    Value::Array(arguments)
}

#[test]
fn pipeline_error_trace_preserves_explicit_secret_classification() {
    use crate::logging::TraceValue;
    use crate::operation::{ErrorCode, OperationError};

    let secret_message = "synthetic-renderer-token-4921";
    let error = OperationError::new_secret(ErrorCode::Configuration, secret_message);

    let result = Err::<(), _>(error.clone());
    let result_trace = super::PipelineTraceOutput::trace_value(&result).to_json();
    let error_trace = super::PipelineTraceOutput::trace_value(&error).to_json();

    assert_eq!(
        error.trace_message_projection().to_json(),
        TraceValue::Secret.to_json()
    );
    assert_eq!(result_trace["value"]["message"]["kind"], "secret_omitted");
    assert_eq!(error_trace["value"]["message"]["kind"], "secret_omitted");
    assert!(!result_trace.to_string().contains(secret_message));
    assert!(!error_trace.to_string().contains(secret_message));
}

fn expected_pipeline_exit(result: &super::TxtPipelineResult) -> Value {
    serde_json::json!({
        "kind":"data",
        "value":{
            "result":expected_trace_debug(result),
            "path_projection":{
                "database":expected_trace_path(&result.database),
                "data":expected_trace_path(&result.data),
                "frontend":expected_trace_path(&result.frontend)
            }
        }
    })
}

#[test]
fn txt_pipeline_matches_the_synthetic_baseline_and_builds_searchable_outputs() {
    let root = repository_root();
    let corpus = root.join("docs/migration/corpus/minimal/patient-a");
    let output = TestDirectory::new();
    let person = person(
        output.path(),
        &corpus.join("documents"),
        &corpus.join("metadata"),
    );
    let original_path = person
        .source_documents
        .join("duplicate/20260102 Copia sintetica.txt");
    let original_bytes = fs::read(&original_path).expect("fixture TXT sintetica");
    let result = build_txt_pipeline(&person).expect("pipeline TXT sintetica");

    assert_eq!(result.documents, 1);
    let expected_document = serde_json::json!({
        "id": "f1c69fd460ac2e3f88c30c5fca12ea77adb1a06660d053dafcf2e19f642934f7",
        "path": "duplicate/20260102 Copia sintetica.txt",
        "title": "Copia sintetica",
        "category": "duplicate",
        "kind": "text",
        "date": "2026-01-02",
        "tags": []
    });
    let exported: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON documenti esportato"))
            .expect("JSON esportato valido");
    let actual_document = &exported["documents"][0];
    for key in ["id", "path", "title", "category", "kind", "date", "tags"] {
        assert_eq!(actual_document[key], expected_document[key], "campo {key}");
    }
    assert_eq!(actual_document["patient_id"], "patient-a");
    let expected_text = String::from_utf8_lossy(&original_bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    assert_eq!(actual_document["text"], expected_text);
    assert_eq!(
        actual_document["href"],
        "../documents/duplicate/20260102%20Copia%20sintetica.txt"
    );
    assert_eq!(
        fs::read(&original_path).expect("originale invariato"),
        original_bytes
    );

    let copied = person
        .local_build
        .join("documents/duplicate/20260102 Copia sintetica.txt");
    assert_eq!(fs::read(copied).expect("copia linkata"), original_bytes);
    let html = fs::read_to_string(&result.frontend).expect("pagina HTML");
    assert!(html.contains("<html lang=\"it\">"));
    assert!(html.contains("href=\"../documents/duplicate/20260102%20Copia%20sintetica.txt\""));
    assert!(html.contains("Referto di laboratorio sintetico"));
    assert!(!html.contains(person.source_documents.to_string_lossy().as_ref()));

    let connection = Connection::open(&result.database).expect("database SQLite");
    let count: i64 = connection
        .query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
        .expect("conteggio documenti");
    let indexed: i64 = connection
        .query_row(
            "SELECT count(*) FROM document_fts WHERE document_fts MATCH 'sintetico'",
            [],
            |row| row.get(0),
        )
        .expect("ricerca FTS5");
    assert_eq!(count, 1);
    assert_eq!(indexed, 1);
}

#[test]
fn txt_pipeline_replaces_invalid_utf8_and_escapes_html_and_urls() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    let category = source.join("laboratory");
    fs::create_dir_all(&category).expect("directory documenti");
    let filename = "20260102 <referto>.txt";
    let original = category.join(filename);
    fs::write(&original, [b'<', 0xff, b'\r', b'X']).expect("documento sintetico");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_txt_pipeline(&person).expect("pipeline con UTF-8 non valido");
    let json: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON esportato"))
            .expect("JSON valido");
    assert_eq!(json["documents"][0]["text"], "<�\nX");
    let html = fs::read_to_string(result.frontend).expect("pagina HTML");
    assert!(html.contains("&lt;referto&gt;"));
    assert!(html.contains("&lt;�\nX"));
    assert!(!html.contains("<referto>"));
    assert!(
        json["documents"][0]["href"]
            .as_str()
            .expect("href relativo")
            .contains("%20%3Creferto%3E.txt")
    );
}

#[test]
fn consultation_pipeline_copies_openable_sources_without_ocr_on_images() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    let images = source.join("images");
    let notes = source.join("notes");
    let pages = source.join("pages");
    let reports = source.join("reports");
    for path in [&images, &notes, &pages, &reports] {
        fs::create_dir_all(path).expect("directory sorgente sintetica");
    }

    let image_jpeg = images.join("20260102 Synthetic photo.JPG");
    let image_png = images.join("20260103 Synthetic scan.png");
    let markdown = notes.join("20260104 Synthetic note.md");
    let html = pages.join("20260105 Synthetic page.HTML");
    let text = notes.join("20260106 Synthetic note.txt");
    let pdf = reports.join("20260107 Synthetic report.pdf");
    let ignored_archive = source.join("support.zip");
    let originals = [
        (image_jpeg, b"synthetic jpeg bytes".to_vec()),
        (image_png, b"synthetic png bytes".to_vec()),
        (
            markdown,
            b"# Synthetic markdown\nSearchable synthetic content.".to_vec(),
        ),
        (
            html,
            b"<!doctype html><html><body>synthetic page</body></html>".to_vec(),
        ),
        (text, b"Synthetic plain text content.".to_vec()),
        (
            pdf,
            synthetic_pdf(&["Synthetic digital PDF content with enough searchable words."]),
        ),
    ];
    for (path, bytes) in &originals {
        fs::write(path, bytes).expect("file sorgente sintetico");
    }
    fs::write(&ignored_archive, b"synthetic archive").expect("archivio non apribile");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_consultation_pipeline(&person).expect("pipeline consultazione");

    assert_eq!(result.documents, originals.len());
    let exported: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON consultazione"))
            .expect("JSON valido");
    let documents = exported["documents"]
        .as_array()
        .expect("catalogo documenti");
    assert_eq!(documents.len(), originals.len());
    for (path, original) in &originals {
        let relative = path.strip_prefix(&source).expect("percorso relativo");
        let expected_href = format!(
            "../documents/{}",
            super::encode_url_path(&relative.to_string_lossy())
        );
        let record = documents
            .iter()
            .find(|record| record["path"] == relative.to_string_lossy().as_ref())
            .expect("documento nel catalogo");
        assert_eq!(record["href"], expected_href);
        assert_eq!(
            fs::read(person.local_build.join("documents").join(relative))
                .expect("copia consultabile tramite href relativo"),
            *original
        );
        assert_eq!(fs::read(path).expect("originale invariato"), *original);
    }

    for image_name in [
        "20260102 Synthetic photo.JPG",
        "20260103 Synthetic scan.png",
    ] {
        let image = documents
            .iter()
            .find(|record| {
                record["path"]
                    .as_str()
                    .is_some_and(|path| path.ends_with(image_name))
            })
            .expect("immagine catalogata");
        assert_eq!(image["kind"], "image");
        assert_eq!(image["text"], "");
        assert_eq!(image["warnings"], serde_json::json!([]));
    }
    let html_output = fs::read_to_string(&result.frontend).expect("frontend consultazione");
    assert!(html_output.contains("Documenti consultabili"));
    assert!(html_output.contains("20260102%20Synthetic%20photo.JPG"));
    assert!(!html_output.contains("support.zip"));
}

#[test]
fn consultation_pipeline_renders_office_derivatives_and_preserves_originals() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    fs::create_dir_all(&source).expect("directory sorgente sintetica");
    let office = source.join("20260108 Synthetic report.docx");
    let original = b"synthetic Office original bytes";
    fs::write(&office, original).expect("originale Office sintetico");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_consultation_pipeline_with_renderer(&person, synthetic_office_renderer)
        .expect("pipeline Office sintetica");

    let exported: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON Office"))
            .expect("JSON valido");
    let document = &exported["documents"][0];
    let document_id = document["id"].as_str().expect("id documento");
    let derived_href = format!("../rendered-documents/{document_id}/document.pdf");
    let derived_path = person
        .local_build
        .join("rendered-documents")
        .join(document_id)
        .join("document.pdf");
    assert_eq!(result.documents, 1);
    assert_eq!(document["href"], derived_href);
    assert!(document["text"].as_str().is_some_and(|text| {
        text.contains("Synthetic converted Office text with searchable content")
    }));
    assert_eq!(fs::read(&office).expect("originale invariato"), original);
    assert_eq!(
        fs::read(
            person
                .local_build
                .join("documents/20260108 Synthetic report.docx")
        )
        .expect("copia dell'originale"),
        original
    );
    assert!(derived_path.is_file());
    let html = fs::read_to_string(&result.frontend).expect("frontend Office");
    assert!(html.contains("Originale Office"));
    assert!(html.contains("document.pdf"));
}

#[test]
fn consultation_pipeline_keeps_office_original_when_converter_is_unavailable() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    fs::create_dir_all(&source).expect("directory sorgente sintetica");
    let office = source.join("20260109 Synthetic report.odt");
    let original = b"synthetic ODT original bytes";
    fs::write(&office, original).expect("originale ODT sintetico");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_consultation_pipeline_with_renderer(&person, missing_office_renderer)
        .expect("pipeline con convertitore assente");

    let exported: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON Office"))
            .expect("JSON valido");
    let document = &exported["documents"][0];
    assert!(document["href"].is_null());
    assert_eq!(document["text"], "");
    assert!(
        document["warnings"][0]
            .as_str()
            .is_some_and(|warning| warning.contains("Pandoc non installato"))
    );
    assert_eq!(fs::read(&office).expect("originale invariato"), original);
    assert_eq!(
        fs::read(
            person
                .local_build
                .join("documents/20260109 Synthetic report.odt")
        )
        .expect("copia dell'originale"),
        original
    );
    assert!(
        !person
            .local_build
            .join("rendered-documents")
            .join(document["id"].as_str().expect("id documento"))
            .join("document.pdf")
            .exists()
    );
    let html = fs::read_to_string(&result.frontend).expect("frontend Office");
    assert!(html.contains("Originale Office"));
    assert!(html.contains("Pandoc non installato"));
}

fn synthetic_office_renderer(
    _source: &Path,
    output_directory: &Path,
    _suffix_source: &Path,
) -> Result<OfficeRenderOutcome, OperationError> {
    fs::create_dir_all(output_directory).expect("directory PDF derivato");
    let path = output_directory.join("document.pdf");
    fs::write(
        &path,
        synthetic_pdf(&["Synthetic converted Office text with searchable content."]),
    )
    .expect("PDF derivato sintetico");
    Ok(OfficeRenderOutcome::Rendered(path))
}

fn missing_office_renderer(
    _source: &Path,
    _output_directory: &Path,
    _suffix_source: &Path,
) -> Result<OfficeRenderOutcome, OperationError> {
    Ok(OfficeRenderOutcome::Warning(
        "Pandoc non installato; conversione PDF saltata".to_owned(),
    ))
}

#[test]
fn pdf_pipeline_exports_digital_text_search_and_page_provenance() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    let reports = source.join("reports");
    fs::create_dir_all(&reports).expect("directory documenti sintetici");
    let source_pdf = reports.join("20260102 Synthetic report.pdf");
    let first = "Synthetic non-sensitive PDF text for PyMuPDF integration testing.";
    let second = "Second synthetic page with searchable clinical measurement values.";
    let original = synthetic_pdf(&[first, second]);
    fs::write(&source_pdf, &original).expect("PDF digitale sintetico");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_pdf_pipeline(&person).expect("pipeline PDF digitale");

    assert_eq!(result.documents, 1);
    assert_eq!(
        fs::read(&source_pdf).expect("originale invariato"),
        original
    );
    let exported: Value =
        serde_json::from_str(&fs::read_to_string(&result.data).expect("JSON PDF"))
            .expect("JSON PDF valido");
    let record = &exported["documents"][0];
    assert!(
        record["text"]
            .as_str()
            .expect("testo estratto")
            .contains(first)
    );
    assert!(
        record["text"]
            .as_str()
            .expect("testo estratto")
            .contains(second)
    );
    assert_eq!(record["warnings"], serde_json::json!([]));
    assert_eq!(
        record["page_spans"]
            .as_array()
            .expect("provenienza pagine")
            .len(),
        2
    );
    assert_eq!(
        record["href"],
        "../documents/reports/20260102%20Synthetic%20report.pdf"
    );
    assert_eq!(
        fs::read(
            person
                .local_build
                .join("documents/reports/20260102 Synthetic report.pdf")
        )
        .expect("PDF linkato"),
        original
    );
    let html = fs::read_to_string(&result.frontend).expect("frontend PDF");
    assert!(html.contains("Archivio PDF"));
    assert!(html.contains("Synthetic non-sensitive PDF text"));

    let connection = Connection::open(&result.database).expect("database SQLite");
    let indexed: i64 = connection
        .query_row(
            "SELECT count(*) FROM document_fts WHERE document_fts MATCH 'measurement'",
            [],
            |row| row.get(0),
        )
        .expect("ricerca FTS sul PDF");
    let page_rows: i64 = connection
        .query_row("SELECT count(*) FROM document_page_spans", [], |row| {
            row.get(0)
        })
        .expect("righe di provenienza pagine");
    let page_two_start: i64 = connection
        .query_row(
            "SELECT character_start FROM document_page_spans WHERE page_number = 2",
            [],
            |row| row.get(0),
        )
        .expect("offset pagina 2");
    assert_eq!(indexed, 1);
    assert_eq!(page_rows, 2);
    assert!(page_two_start > 0);
}

#[test]
fn pdf_pipeline_preserves_extraction_warnings_in_json() {
    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    fs::create_dir_all(&source).expect("directory documenti sintetici");
    fs::write(source.join("20260102 Broken.pdf"), b"not a PDF").expect("PDF malformato sintetico");
    let person = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );

    let result = build_pdf_pipeline(&person).expect("pipeline con PDF malformato");

    let exported: Value =
        serde_json::from_str(&fs::read_to_string(result.data).expect("JSON con warning"))
            .expect("JSON valido");
    assert!(
        exported["documents"][0]["text"]
            .as_str()
            .unwrap()
            .is_empty()
    );
    assert!(
        !exported["documents"][0]["warnings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        exported["documents"][0]["page_spans"],
        serde_json::json!([])
    );
}

#[test]
fn synthetic_trace_spans_record_txt_pipeline_arguments_results_and_limits() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    fs::create_dir_all(&source).expect("directory documenti sintetici");
    let secret = "synthetic-txt-secret-6172";
    let source_path = source.join("20260102 Nota clinica sintetica.txt");
    let mut source_bytes =
        format!("Risultato clinico sintetico; password = \"{secret}\".").into_bytes();
    source_bytes.push(0xff);
    fs::write(&source_path, &source_bytes).expect("documento TXT sintetico");

    let mut patient = person(
        directory.path(),
        &source,
        &directory.path().join("metadata"),
    );
    patient.local_build = directory.path().join("trace-output");

    let log_directory = directory.path().join("trace-logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let result = session
        .scoped(|| build_txt_pipeline(&patient))
        .expect("pipeline TXT sintetica");
    assert_eq!(result.documents, 1);
    drop(session);

    let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
    assert!(
        !contents.contains(secret),
        "un segreto noto è finito nel log"
    );
    let records = trace_records(&log_path);
    let build_txt = trace_entry(&records, "txt_pipeline::build_txt_pipeline");
    let build_txt_exit = trace_exit(&records, build_txt);
    let build_pipeline = trace_entry(&records, "txt_pipeline::build_pipeline");
    let build_pipeline_exit = trace_exit(&records, build_pipeline);
    let read_document = trace_entry(&records, "txt_pipeline::read_document");
    let read_document_exit = trace_exit(&records, read_document);
    let build_database = trace_entry(&records, "txt_pipeline::build_database");
    let build_database_exit = trace_exit(&records, build_database);

    assert!(build_txt["parent_call_id"].is_null());
    assert_eq!(build_pipeline["parent_call_id"], build_txt["call_id"]);
    assert_eq!(read_document["parent_call_id"], build_pipeline["call_id"]);
    assert_eq!(build_database["parent_call_id"], build_pipeline["call_id"]);

    assert_eq!(
        build_txt["arguments"],
        expected_txt_pipeline_arguments(&patient, None)
    );
    assert_eq!(
        build_pipeline["arguments"],
        expected_txt_pipeline_arguments(&patient, Some("Archivio TXT"))
    );

    // Questi controlli documentano omissioni e flusso annidato; gli argomenti
    // interni complessi non hanno expected completi indipendenti e non bastano
    // a dichiarare read_document o build_database coperti.
    assert_eq!(
        trace_argument(build_database, "sqlite_engine_internals")["content"],
        serde_json::json!({"kind":"omitted", "reason":"external_component"})
    );
    assert_eq!(
        trace_argument(build_database, "patient_id")["content"]["value"],
        "patient-a"
    );
    assert_eq!(
        trace_argument(build_database, "database_path")["content"]["value"]["value"],
        result.database.to_str().expect("percorso UTF-8")
    );
    let database_documents =
        trace_argument(build_database, "documents")["content"]["value"]["value"]
            .as_str()
            .expect("documenti serializzati");
    assert!(database_documents.contains("Risultato clinico sintetico"));
    assert!(database_documents.contains("[secret_omitted]"));
    assert_eq!(
        trace_argument(build_database, "document_paths")["content"]["value"][0]["source_path"]["value"]
            ["value"],
        source_path.to_str().expect("percorso UTF-8")
    );
    assert_eq!(
        trace_argument(read_document, "document_path")["content"]["value"]["value"],
        source_path.to_str().expect("percorso UTF-8")
    );
    assert_eq!(
        trace_argument(read_document, "record")["content"]["value"]["title"],
        "Nota clinica sintetica"
    );
    assert_eq!(
        trace_argument(read_document, "configured_tags")["content"]["kind"],
        "data"
    );
    assert_eq!(
        trace_argument(read_document, "options")["content"]["kind"],
        "data"
    );

    let expected_exit = expected_pipeline_exit(&result);
    assert_eq!(build_txt_exit["result"], expected_exit);
    assert_eq!(build_pipeline_exit["result"], expected_exit);
    assert_eq!(read_document_exit["result"]["kind"], "data");
    assert_eq!(
        read_document_exit["result"]["value"]["result"]["kind"],
        "data"
    );
    assert_eq!(
        read_document_exit["result"]["value"]["input_source_bytes"]["encoding"],
        "utf8_lossy"
    );
    assert_eq!(
        read_document_exit["result"]["value"]["input_source_bytes"]["raw_bytes"],
        serde_json::json!({
            "kind":"omitted",
            "reason":"invalid_utf8_byte_sequences_not_preserved"
        })
    );
    assert_eq!(
        read_document_exit["result"]["value"]["record_path"]["kind"],
        "data"
    );
    let read_result = read_document_exit["result"]["value"]["result"]["value"]["value"]
        .as_str()
        .expect("risultato TXT serializzato");
    assert!(read_result.contains("Risultato clinico sintetico"));
    assert!(read_result.contains("[secret_omitted]"));
    assert_eq!(build_database_exit["result"]["kind"], "data");
    assert_eq!(
        build_database_exit["result"]["value"]["result"]["kind"],
        "data"
    );
    assert_eq!(
        build_database_exit["result"]["value"]["result"]["value"]["value"],
        "()"
    );
    assert!(contents.contains("secret_omitted"));
    assert!(contents.contains("Risultato clinico sintetico"));
}

#[test]
fn synthetic_trace_spans_cover_txt_projection_helpers_without_logging_inputs() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let secret = "synthetic-helper-secret-8421";
    let (session, log_path) =
        Session::create_in_directory_with_level(directory.path(), Component::Core, Level::Trace)
            .expect("sessione Trace per helper sintetici");
    session.scoped(|| {
        assert_eq!(
            decode_html_text(&format!("&lt;p&gt;password = \"{secret}\"&lt;/p&gt;")),
            format!("<p>password = \"{secret}\"</p>")
        );
        let _ = trace_debug(&format!("password = \"{secret}\""));
        assert_eq!(
            true.trace_value().to_json(),
            serde_json::json!({"kind":"data", "value":true})
        );
    });
    drop(session);

    let contents = fs::read_to_string(&log_path).expect("log Trace dei helper");
    assert!(
        !contents.contains(secret),
        "un input segreto è finito nel log"
    );
    let records = trace_records(&log_path);
    for (function, argument_kind) in [
        ("txt_pipeline::decode_html_text", "secret_omitted"),
        ("txt_pipeline::trace_debug", "secret_omitted"),
        (
            "txt_pipeline::PipelineTraceOutput::bool::trace_value",
            "data",
        ),
    ] {
        let entry = trace_entry(&records, function);
        let exit = trace_exit(&records, entry);
        assert_eq!(
            trace_argument(entry, "value")["content"]["kind"],
            argument_kind
        );
        assert_eq!(exit["result"]["kind"], "data");
    }
}

#[test]
fn synthetic_trace_captures_pipeline_data_while_events_omit_it() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let source = directory.path().join("source");
    fs::create_dir_all(&source).expect("directory documenti sintetici");
    let secret = "synthetic-secret-txt-9384";
    let mut source_bytes =
        format!("Synthetic trace payload with a private clinical note; password = \"{secret}\".")
            .into_bytes();
    source_bytes.push(0xff);
    fs::write(
        source.join("20260102 Synthetic private note.txt"),
        source_bytes,
    )
    .expect("testo sintetico");
    let office_source = directory.path().join("office-source");
    fs::create_dir_all(&office_source).expect("directory Office sintetica");
    fs::write(
        office_source.join("20260103 Synthetic report.docx"),
        b"Synthetic Office source bytes",
    )
    .expect("Office sintetico");

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let logging = directory.path().join(format!("logs-{suffix}"));
        let (session, path) =
            Session::create_in_directory_with_level(&logging, Component::Core, level)
                .expect("sessione sintetica");
        let mut txt_person = person(
            directory.path(),
            &source,
            &directory.path().join("metadata"),
        );
        txt_person.local_build = directory.path().join(format!("generated-{suffix}"));
        let result = session
            .scoped(|| build_txt_pipeline(&txt_person))
            .expect("pipeline sintetica");
        assert_eq!(result.documents, 1);
        let mut office_person = person(
            directory.path(),
            &office_source,
            &directory.path().join("metadata"),
        );
        office_person.local_build = directory.path().join(format!("office-generated-{suffix}"));
        let office_result = session
            .scoped(|| {
                build_consultation_pipeline_with_renderer(&office_person, synthetic_office_renderer)
            })
            .expect("pipeline Office sintetica");
        assert_eq!(office_result.documents, 1);
        drop(session);

        let contents = fs::read_to_string(path).expect("log sintetico");
        if level == Level::Trace {
            assert!(contents.contains("txt_pipeline::build_txt_pipeline"));
            assert!(contents.contains("txt_pipeline::build_pipeline"));
            assert!(contents.contains("txt_pipeline::read_document"));
            assert!(contents.contains("txt_pipeline::build_database"));
            assert!(contents.contains("txt_pipeline::office_renderer_boundary"));
            assert!(contents.contains("Synthetic trace payload with a private clinical note"));
            assert!(contents.contains("input_source_bytes"));
            assert!(contents.contains("utf8_lossy"));
            assert!(contents.contains("invalid_utf8_byte_sequences_not_preserved"));
            assert!(contents.contains("secret_omitted"));
            assert!(
                !contents.contains(secret),
                "secret escaped via spans: {:?}",
                contents
                    .lines()
                    .filter(|line| line.contains(secret))
                    .map(|line| line.replace(secret, "<synthetic-secret>"))
                    .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
                    .map(|entry| {
                        format!(
                            "{} {}",
                            entry["function"].as_str().unwrap_or("unknown"),
                            entry["arguments"]
                        )
                    })
                    .collect::<Vec<_>>()
            );
            assert!(contents.contains("source_documents"));
            assert!(contents.contains("medical_archive.db"));
            assert!(contents.contains("sqlite_engine_internals"));
            assert!(contents.contains("filesystem_copy_contents"));
            assert!(contents.contains("external_component"));
        } else {
            assert!(!contents.contains("function_enter"));
            assert!(!contents.contains("Synthetic trace payload"));
            assert!(!contents.contains(secret));
            assert!(!contents.contains("20260102 Synthetic private note.txt"));
        }
    }
}
