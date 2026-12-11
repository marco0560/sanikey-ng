//! Prove sintetiche dell'estrazione diretta di documenti non PDF.

use super::*;
use crate::logging::{Component, Level, Session};
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);

/// Crea e rimuove una directory isolata per i test dell'estrazione.
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sanikey-text-extraction-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

/// Elimina i file temporanei delle prove anche quando il test termina.
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Finds the nearest parent outside the text tracing helper.
fn application_parent(records: &[Value], entry: &Value) -> Value {
    let mut parent = entry["parent_call_id"].clone();
    while let Some(id) = parent.as_u64() {
        let Some(span) = records.iter().find(|record| {
            record["type"] == "function_enter" && record["call_id"].as_u64() == Some(id)
        }) else {
            break;
        };
        if span["function"] != "text_extraction::finish_text_trace" {
            break;
        }
        parent = span["parent_call_id"].clone();
    }
    parent
}

fn trace_field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Array(values) => values.iter().find_map(|value| trace_field(value, name)),
        Value::Object(values) => {
            if values.get("name").and_then(Value::as_str) == Some(name) {
                values
                    .get("content")
                    .and_then(|content| content.get("value"))
            } else {
                values.values().find_map(|value| trace_field(value, name))
            }
        }
        _ => None,
    }
}

fn read_trace_records(path: PathBuf) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect()
}

fn assert_trace_span(records: &[Value], function: &str) -> u64 {
    let entry = records
        .iter()
        .find(|record| record["type"] == "function_enter" && record["function"] == function)
        .unwrap_or_else(|| panic!("manca ingresso Trace per {function}"));
    let call_id = entry["call_id"].as_u64().unwrap();
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == function
            && record["call_id"] == call_id
            && record["duration_ms"].as_u64().is_some()
    }));
    call_id
}

fn trace_call_for_input<'a>(
    records: &'a [Value],
    function: &str,
    input_marker: &str,
) -> (u64, &'a Value, &'a Value) {
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record.to_string().contains(input_marker)
        })
        .unwrap_or_else(|| panic!("manca l'ingresso {function} per {input_marker}"));
    let call_id = entry["call_id"].as_u64().unwrap();
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == call_id
                && record["duration_ms"].as_u64().is_some()
        })
        .unwrap_or_else(|| panic!("manca l'uscita {function} per call_id {call_id}"));
    (call_id, entry, exit)
}

fn write_xlsx_fixture(path: &Path) {
    let entries = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
        ),
        (
            "xl/workbook.xml",
            "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Vitals\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
        ),
        (
            "xl/_rels/workbook.xml.rels",
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        ),
        (
            "xl/worksheets/sheet1.xml",
            "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>Tipo</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>Valore</t></is></c></row><row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>Intero</t></is></c><c r=\"B2\"><v>70</v></c></row><row r=\"3\"><c r=\"A3\" t=\"inlineStr\"><is><t>Float</t></is></c><c r=\"B3\"><v>70.5</v></c></row><row r=\"4\"><c r=\"A4\" t=\"inlineStr\"><is><t>Data</t></is></c><c r=\"B4\" s=\"1\"><v>46022</v></c></row><row r=\"5\"><c r=\"A5\" t=\"inlineStr\"><is><t>Boolean</t></is></c><c r=\"B5\" t=\"b\"><v>1</v></c></row></sheetData></worksheet>",
        ),
        (
            "xl/styles.xml",
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><numFmts count=\"0\"/><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"14\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>",
        ),
    ];
    let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, contents) in entries {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn document(path: PathBuf, kind: &str) -> DocumentRecord {
    DocumentRecord {
        document_id: "synthetic-id".into(),
        patient_id: "synthetic-patient".into(),
        path,
        title: "Synthetic document".into(),
        category: "uncategorized".into(),
        kind: kind.into(),
        sha256: "synthetic-sha".into(),
        date: None,
        series: None,
        tags: Vec::new(),
        origin: "source".into(),
        container_id: None,
        internal_path: None,
    }
}

#[test]
fn zip_extraction_matches_reference_fixture_sorted_member_inventory() {
    let temp = Temp::new();
    let path = temp.0.join("archive.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    for name in ["z/report.txt", "a/result.csv"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"synthetic").unwrap();
    }
    zip.finish().unwrap();

    let extracted = extract(&document(path, "archive")).unwrap();

    assert_eq!(
        extracted.text,
        "contenuto archivio zip:\na/result.csv\nz/report.txt"
    );
    assert!(extracted.warnings.is_empty());
}

#[test]
fn zip_extraction_trace_captures_success_error_and_declares_omissions() {
    let temp = Temp::new();
    let valid_path = temp.0.join("archivio-sintetico.zip");
    let mut zip = zip::ZipWriter::new(File::create(&valid_path).unwrap());
    for (name, contents) in [
        (
            "cartella/referto-sintetico.txt",
            b"contenuto sintetico, non estratto".as_slice(),
        ),
        (
            "api_key=synthetic-text-secret.txt",
            b"altro contenuto sintetico".as_slice(),
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap();
    let invalid_path = temp.0.join("archivio-corrotto.zip");
    std::fs::write(&invalid_path, b"archivio sintetico non valido").unwrap();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();

    session.scoped(|| {
        let extracted = extract(&document(valid_path.clone(), "archive")).unwrap();
        assert!(extracted.text.contains("cartella/referto-sintetico.txt"));
        assert!(extracted.text.contains("api_key=synthetic-text-secret.txt"));
        assert!(extracted.warnings.is_empty());

        let failed = extract(&document(invalid_path.clone(), "archive")).unwrap();
        assert!(failed.text.is_empty());
        assert_eq!(failed.warnings.len(), 1);
    });
    drop(session);

    let records = std::fs::read_to_string(log_path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let entry = |function: &str, path: &str| {
        records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record.to_string().contains(path)
            })
            .unwrap()
    };
    let extract_entry = entry("text_extraction::extract", "archivio-sintetico.zip");
    let archive_entry = entry("text_extraction::extract_archive", "archivio-sintetico.zip");
    let zip_entry = entry("text_extraction::zip_names", "archivio-sintetico.zip");
    assert_eq!(
        application_parent(&records, archive_entry),
        extract_entry["call_id"]
    );
    assert_eq!(
        application_parent(&records, zip_entry),
        archive_entry["call_id"]
    );
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "text_extraction::extract_archive"
            && record["call_id"] == archive_entry["call_id"]
            && record["outcome"] == "returned"
    }));
    let valid_zip_call_id = zip_entry["call_id"].as_u64().unwrap();
    let valid_zip_result = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "text_extraction::zip_names"
                && record["call_id"] == valid_zip_call_id
        })
        .unwrap();
    let valid_extract_result = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "text_extraction::extract"
                && record["call_id"] == extract_entry["call_id"]
        })
        .unwrap();
    assert_eq!(
        trace_field(&valid_extract_result["result"], "helper_details").unwrap(),
        "route .zip has nested spans"
    );
    assert_eq!(
        trace_field(&valid_zip_result["result"], "state").unwrap(),
        "ok"
    );
    assert_eq!(
        trace_field(&valid_zip_result["result"], "member_names").unwrap()[0],
        "cartella/referto-sintetico.txt"
    );
    assert!(
        trace_field(&valid_zip_result["result"], "member_names").unwrap()[1]
            .as_str()
            .unwrap()
            .contains("secret_omitted")
    );
    assert!(
        trace_field(&valid_zip_result["result"], "archive_bytes")
            .unwrap()
            .to_string()
            .contains("binary_archive_bytes_not_captured")
    );
    let log = records
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!log.contains("synthetic-text-secret"));
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("contenuto sintetico, non estratto"));

    let invalid_zip_entry = entry("text_extraction::zip_names", "archivio-corrotto.zip");
    let invalid_zip_call_id = invalid_zip_entry["call_id"].as_u64().unwrap();
    let invalid_zip_result = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "text_extraction::zip_names"
                && record["call_id"] == invalid_zip_call_id
        })
        .unwrap();
    assert_eq!(
        trace_field(&invalid_zip_result["result"], "state").unwrap(),
        "error"
    );
    assert!(
        trace_field(&invalid_zip_result["result"], "error").unwrap()["value"]
            .as_str()
            .is_some()
    );
}

#[test]
fn extraction_trace_reports_nested_route_coverage() {
    let extracted = Some(ExtractedText {
        document_id: "synthetic-id".to_owned(),
        text: "fixture sintetica".to_owned(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
    });
    let projection = trace_extract_result(".xlsx", &extracted).to_json();
    assert!(
        projection
            .to_string()
            .contains("route .xlsx has nested spans")
    );
}

#[test]
fn trace_helpers_capture_classified_values_and_finish_before_their_parent() {
    let temp = Temp::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("helper-trace"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let projector_calls = AtomicUsize::new(0);

    session.scoped(|| {
        let parent = crate::logging::trace_current(
            Component::Core,
            "text_extraction::synthetic_parent",
            Vec::new,
        );
        let result = finish_text_trace(
            parent,
            |value: &String| {
                projector_calls.fetch_add(1, Ordering::Relaxed);
                trace_sensitive_text(value)
            },
            || "api_key=synthetic-helper-secret".to_owned(),
        );
        assert_eq!(result, "api_key=synthetic-helper-secret");

        let _ = trace_debug(&"token=synthetic-debug-secret");
        let _ = trace_omission("synthetic_unavailable_field");
        let _ = trace_bytes(b"api_key=synthetic-bytes-secret");
        let _ = trace_bytes(&[0xff, 0x00, b'A']);
        let _ = trace_archive_names_result(&Ok(vec!["report-sintetico.txt".to_owned()]));
        let extracted = ExtractedText {
            document_id: "synthetic-document".to_owned(),
            text: "password=synthetic-extracted-secret".to_owned(),
            warnings: Vec::new(),
            page_spans: Vec::new(),
        };
        let _ = trace_extract_result(".html", &Some(extracted.clone()));
        let _ = trace_external_text_result(&extracted);
        let _ = trace_spreadsheet_result(&extracted);
        let _ = trace_captured_command_result(&Err(CapturedCommandFailure::Launch(
            io::Error::other("password=synthetic-command-secret"),
        )));
        let _ = trace_io_result(&Ok::<_, io::Error>("synthetic-io-value"));
        let _ = trace_io_result::<String>(&Err(io::Error::other("token=synthetic-io-secret")));
        let _ = trace_io_error(&io::Error::other("password=synthetic-io-error-secret"));
        let classified_error = crate::operation::OperationError::new_with_trace_projection(
            crate::operation::ErrorCode::Privacy,
            "messaggio privato sintetico",
            TraceValue::Secret,
        );
        let _ = trace_io_result::<String>(&Err(io::Error::other(classified_error)));

        let no_parent_result = finish_text_trace(
            None,
            |_| {
                projector_calls.fetch_add(1, Ordering::Relaxed);
                TraceValue::data("must not be projected")
            },
            || 42_u8,
        );
        assert_eq!(no_parent_result, 42);
    });
    drop(session);

    let records = read_trace_records(log_path);
    let entry = |function: &str| {
        records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .unwrap_or_else(|| panic!("manca ingresso Trace per {function}"))
    };
    let exit = |function: &str, call_id: &Value| {
        records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == *call_id
            })
            .unwrap_or_else(|| panic!("manca uscita Trace per {function}"))
    };
    let parent_entry = entry("text_extraction::synthetic_parent");
    let parent_exit = exit(
        "text_extraction::synthetic_parent",
        &parent_entry["call_id"],
    );
    let helper_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "text_extraction::finish_text_trace"
                && application_parent(&records, record) == parent_entry["call_id"]
                && record.to_string().contains("parent_span_active")
        })
        .unwrap();
    assert!(helper_entry["arguments"].as_array().is_some_and(|fields| {
        fields.iter().any(|field| {
            field["name"] == "parent_span" && field["content"]["reason"] == "unsupported_type"
        })
    }));
    let helper_exit = exit(
        "text_extraction::finish_text_trace",
        &helper_entry["call_id"],
    );
    let parent_exit_position = records
        .iter()
        .position(|record| std::ptr::eq(record, parent_exit))
        .unwrap();
    let helper_exit_position = records
        .iter()
        .position(|record| std::ptr::eq(record, helper_exit))
        .unwrap();
    assert!(helper_exit_position < parent_exit_position);
    assert_eq!(
        application_parent(&records, helper_entry),
        parent_entry["call_id"]
    );
    assert_eq!(projector_calls.load(Ordering::Relaxed), 1);
    assert_eq!(
        parent_exit["result"]["value"]["value"],
        "api_key=[secret_omitted]"
    );

    for function in [
        "trace_debug",
        "trace_omission",
        "trace_bytes",
        "trace_archive_names_result",
        "trace_extract_result",
        "trace_external_text_result",
        "trace_spreadsheet_result",
        "trace_captured_command_result",
        "trace_io_result",
        "trace_io_error",
    ] {
        assert_trace_span(&records, &format!("text_extraction::{function}"));
    }
    let debug_exit = exit(
        "text_extraction::trace_debug",
        &entry("text_extraction::trace_debug")["call_id"],
    );
    assert!(debug_exit["result"].to_string().contains("secret_omitted"));
    let byte_exit = exit(
        "text_extraction::trace_bytes",
        &entry("text_extraction::trace_bytes")["call_id"],
    );
    assert!(byte_exit["result"].to_string().contains("secret_omitted"));
    let archive_exit = exit(
        "text_extraction::trace_archive_names_result",
        &entry("text_extraction::trace_archive_names_result")["call_id"],
    );
    assert!(
        archive_exit["result"]
            .to_string()
            .contains("report-sintetico.txt")
    );
    let binary_bytes_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "text_extraction::trace_bytes"
                && trace_field(&record["arguments"], "bytes")
                    .is_some_and(|bytes| *bytes == serde_json::json!([255, 0, 65]))
        })
        .unwrap();
    let binary_bytes_exit = exit(
        "text_extraction::trace_bytes",
        &binary_bytes_entry["call_id"],
    );
    assert_eq!(
        binary_bytes_exit["result"]["value"],
        serde_json::json!([255, 0, 65])
    );
    assert!(records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "text_extraction::trace_io_result"
            && record["arguments"]
                .to_string()
                .contains("\"kind\":\"secret_omitted\"")
    }));

    let log = records
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    for secret in [
        "synthetic-helper-secret",
        "synthetic-debug-secret",
        "synthetic-bytes-secret",
        "synthetic-extracted-secret",
        "synthetic-command-secret",
        "synthetic-io-secret",
        "synthetic-io-error-secret",
    ] {
        assert!(!log.contains(secret), "il trace ha esposto {secret}");
    }
    let unparented_finish = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "text_extraction::finish_text_trace"
                && record["result"]["reason"] == "unsupported_type"
        })
        .unwrap();
    assert_eq!(unparented_finish["outcome"], "returned");
}

#[test]
fn trace_completion_projector_stays_lazy_when_trace_is_disabled() {
    let temp = Temp::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("events"),
        Component::Core,
        Level::Events,
    )
    .unwrap();
    let projector_calls = AtomicUsize::new(0);
    session.scoped(|| {
        let result = finish_text_trace(
            None,
            |_| {
                projector_calls.fetch_add(1, Ordering::Relaxed);
                TraceValue::data("unexpected")
            },
            || "body ran".to_owned(),
        );
        assert_eq!(result, "body ran");
    });
    drop(session);
    assert_eq!(projector_calls.load(Ordering::Relaxed), 0);
    let log = std::fs::read_to_string(log_path).unwrap();
    assert!(!log.contains("text_extraction::finish_text_trace"));
}

#[test]
fn text_extraction_trace_is_absent_at_events_level() {
    let temp = Temp::new();
    let path = temp.0.join("archivio-privato-sintetico.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    zip.start_file(
        "nome-sintetico.txt",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"contenuto privato sintetico").unwrap();
    zip.finish().unwrap();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Events,
    )
    .unwrap();

    session.scoped(|| {
        assert!(extract(&document(path, "archive")).is_some());
    });
    drop(session);

    let log = std::fs::read_to_string(log_path).unwrap();
    assert!(!log.contains("text_extraction::"));
    assert!(!log.contains("archivio-privato-sintetico.zip"));
    assert!(!log.contains("nome-sintetico.txt"));
    assert!(!log.contains("contenuto privato sintetico"));
}

#[test]
fn tar_xz_extraction_matches_reference_fixture_sorted_file_inventory() {
    let temp = Temp::new();
    let path = temp.0.join("archive.tar.xz");
    let encoder = xz2::write::XzEncoder::new(Vec::new(), 6);
    let mut archive = tar::Builder::new(encoder);
    for name in ["z.txt", "a.txt"] {
        let bytes = name.as_bytes();
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive.append_data(&mut header, name, bytes).unwrap();
    }
    let encoder = archive.into_inner().unwrap();
    std::fs::write(path, encoder.finish().unwrap()).unwrap();

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let extracted = session
        .scoped(|| extract(&document(temp.0.join("archive.tar.xz"), "archive")))
        .unwrap();
    drop(session);

    assert_eq!(extracted.text, "contenuto archivio tar.xz:\na.txt\nz.txt");
    assert!(extracted.warnings.is_empty());
    let records = read_trace_records(log_path);
    assert_trace_span(&records, "text_extraction::tar_xz_names");
}

#[test]
fn seven_zip_inventory_uses_the_rust_library_without_a_system_executable() {
    let temp = Temp::new();
    let source = temp.0.join("source");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("report.txt"), b"synthetic").unwrap();
    let path = temp.0.join("archive.7z");
    sevenz_rust2::compress_to_path(&source, &path).unwrap();

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let extracted = session
        .scoped(|| extract(&document(path, "archive")))
        .unwrap();
    drop(session);

    assert!(extracted.text.contains("contenuto archivio 7z:"));
    assert!(extracted.text.contains("report.txt"));
    assert!(extracted.warnings.is_empty());
    let records = read_trace_records(log_path);
    assert_trace_span(&records, "text_extraction::seven_zip_names");
}

#[test]
fn xlsx_extraction_matches_reference_fixture_sheet_and_tab_separated_cells() {
    let temp = Temp::new();
    let path = temp.0.join("workbook.xlsx");
    write_xlsx_fixture(&path);

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let extracted = session
        .scoped(|| extract(&document(path, "office")))
        .unwrap();
    drop(session);

    assert_eq!(
        extracted.text,
        "[Vitals]\nTipo\tValore\nIntero\t70.0\nFloat\t70.5\nData\t2025-12-31\nBoolean\tTrue"
    );
    assert!(extracted.warnings.is_empty());
    let records = read_trace_records(log_path);
    let extract_id = assert_trace_span(&records, "text_extraction::extract");
    let spreadsheet_id = assert_trace_span(&records, "text_extraction::extract_spreadsheet");
    assert_trace_span(&records, "text_extraction::cell_text");
    assert!(records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "text_extraction::extract_spreadsheet"
            && record["call_id"] == spreadsheet_id
            && application_parent(&records, record) == extract_id
    }));
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "text_extraction::extract_spreadsheet"
            && record
                .to_string()
                .contains("workbook_parser_internals_not_observed")
    }));
}

#[test]
fn html_extraction_returns_plain_text_or_the_baseline_dependency_warning() {
    let temp = Temp::new();
    let source = temp.0.join("report.html");
    std::fs::write(&source, "<h1>Titolo</h1><p>Testo sintetico</p>").unwrap();
    let has_pandoc = find_program("pandoc").is_some();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let extracted = session
        .scoped(|| extract(&document(source, "office")))
        .unwrap();
    drop(session);

    if has_pandoc {
        assert_eq!(extracted.text, "Titolo\n\nTesto sintetico\n");
        assert!(extracted.warnings.is_empty());
    } else {
        assert!(extracted.text.is_empty());
        assert_eq!(
            extracted.warnings,
            ["Pandoc non installato; estrazione testo del documento saltata"]
        );
    }
    let records = read_trace_records(log_path);
    let extract_id = assert_trace_span(&records, "text_extraction::extract");
    assert_trace_span(&records, "text_extraction::known_suffix");
    assert_trace_span(&records, "text_extraction::find_program");
    let pandoc_id = assert_trace_span(&records, "text_extraction::extract_with_pandoc");
    assert!(records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "text_extraction::extract_with_pandoc"
            && record["call_id"] == pandoc_id
            && application_parent(&records, record) == extract_id
    }));
    if has_pandoc {
        assert_trace_span(&records, "text_extraction::run_captured");
    }
}

#[test]
fn docx_and_odt_extraction_match_reference_fixture_pandoc_output() {
    if find_program("pandoc").is_none() {
        return;
    }
    let pandoc = find_program("pandoc").unwrap();
    let temp = Temp::new();
    let source = temp.0.join("source.md");
    std::fs::write(&source, "Synthetic Office comparison text").unwrap();

    for extension in ["docx", "odt"] {
        let path = temp.0.join(format!("sample.{extension}"));
        let output = Command::new(&pandoc)
            .args(["--from", "markdown", "--to", extension, "--output"])
            .arg(&path)
            .arg(&source)
            .output()
            .unwrap();
        assert!(output.status.success());

        let extracted = extract(&document(path, "office")).unwrap();

        assert_eq!(extracted.text, "Synthetic Office comparison text\n");
        assert!(extracted.warnings.is_empty());
    }
}

#[test]
fn rtf_extraction_matches_reference_fixture_pandoc_output() {
    if find_program("pandoc").is_none() {
        return;
    }
    let temp = Temp::new();
    let path = temp.0.join("sample.rtf");
    std::fs::write(&path, r"{\rtf1\ansi Testo RTF sintetico}").unwrap();

    let extracted = extract(&document(path, "office")).unwrap();

    assert_eq!(extracted.text, "Testo RTF sintetico\n");
    assert!(extracted.warnings.is_empty());
}

#[test]
fn rar_inventory_matches_reference_fixture_sorted_member_names() {
    let Some(rar) = find_program("rar") else {
        return;
    };
    let temp = Temp::new();
    std::fs::write(temp.0.join("a.txt"), b"a").unwrap();
    std::fs::write(temp.0.join("z.txt"), b"z").unwrap();
    let path = temp.0.join("archive.rar");
    let output = Command::new(rar)
        .current_dir(&temp.0)
        .args(["a", "-idq", "archive.rar", "a.txt", "z.txt"])
        .output()
        .unwrap();
    assert!(output.status.success());

    let extracted = extract(&document(path, "archive")).unwrap();

    assert_eq!(extracted.text, "contenuto archivio rar:\na.txt\nz.txt");
    assert!(extracted.warnings.is_empty());
}

#[cfg(unix)]
#[test]
fn legacy_word_extraction_uses_private_temp_and_always_cleans_it() {
    use std::os::unix::fs::PermissionsExt;

    let temp = Temp::new();
    let source = temp.0.join("legacy.final.doc");
    let marker = temp.0.join("workspace-path");
    let mode = temp.0.join("workspace-mode");
    let program = temp.0.join("fake-libreoffice");
    std::fs::write(&source, b"synthetic legacy office").unwrap();
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = \"--outdir\" ]; then shift; output=\"$1\"; fi; shift; done\nprintf '%s' \"$output\" > '{}'\nstat -c '%a' \"$output\" > '{}'\nprintf 'legacy office text' > \"$output/legacy.final.txt\"\n",
            marker.display(),
            mode.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let extracted =
        session.scoped(|| extract_legacy_word_with_program(&document(source, "office"), &program));
    drop(session);

    assert_eq!(extracted.text, "legacy office text");
    assert!(extracted.warnings.is_empty());
    assert_eq!(std::fs::read_to_string(mode).unwrap(), "700\n");
    assert!(!PathBuf::from(std::fs::read_to_string(marker).unwrap()).exists());
    let records = read_trace_records(log_path);
    let conversion_id = assert_trace_span(
        &records,
        "text_extraction::extract_legacy_word_with_program",
    );
    let process_id = assert_trace_span(&records, "text_extraction::run_captured");
    assert_trace_span(&records, "text_extraction::read_pipe");
    assert_trace_span(&records, "text_extraction::read_text_file");
    assert_trace_span(&records, "text_extraction::PrivateOfficeWorkspace::create");
    assert_trace_span(&records, "text_extraction::PrivateOfficeWorkspace::drop");
    assert!(records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "text_extraction::run_captured"
            && record["call_id"] == process_id
            && application_parent(&records, record) == conversion_id
    }));
    let process_readers = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "text_extraction::read_pipe"
        })
        .collect::<Vec<_>>();
    assert_eq!(process_readers.len(), 2);
    assert!(
        process_readers
            .iter()
            .all(|record| application_parent(&records, record) == process_id)
    );
}

#[cfg(unix)]
#[test]
fn office_html_and_spreadsheet_trace_batch_links_inputs_results_and_children() {
    use std::os::unix::fs::PermissionsExt;

    let temp = Temp::new();
    let html_path = temp.0.join("batch-report.html");
    std::fs::write(
        &html_path,
        "<h1>Titolo batch</h1><p>Testo HTML sintetico</p>",
    )
    .unwrap();
    let has_pandoc = find_program("pandoc").is_some();

    let legacy_path = temp.0.join("batch-legacy.final.doc");
    let legacy_program = temp.0.join("fake-libreoffice");
    std::fs::write(&legacy_path, b"documento Office sintetico").unwrap();
    std::fs::write(
        &legacy_program,
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = \"--outdir\" ]; then shift; output=\"$1\"; fi; shift; done\nprintf 'Office sintetico batch' > \"$output/batch-legacy.final.txt\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&legacy_program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let workbook_path = temp.0.join("batch-workbook.xlsx");
    write_xlsx_fixture(&workbook_path);
    let expected_workbook =
        "[Vitals]\nTipo\tValore\nIntero\t70.0\nFloat\t70.5\nData\t2025-12-31\nBoolean\tTrue";

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .unwrap();
    let (html_result, office_result, workbook_result) = session.scoped(|| {
        let html_result = extract(&document(html_path.clone(), "office")).unwrap();
        let office_result = extract_legacy_word_with_program(
            &document(legacy_path.clone(), "office"),
            &legacy_program,
        );
        let workbook_result = extract(&document(workbook_path.clone(), "office")).unwrap();
        (html_result, office_result, workbook_result)
    });
    drop(session);

    if has_pandoc {
        assert_eq!(html_result.text, "Titolo batch\n\nTesto HTML sintetico\n");
        assert!(html_result.warnings.is_empty());
    } else {
        assert!(html_result.text.is_empty());
        assert_eq!(
            html_result.warnings,
            ["Pandoc non installato; estrazione testo del documento saltata"]
        );
    }
    assert_eq!(office_result.text, "Office sintetico batch");
    assert!(office_result.warnings.is_empty());
    assert_eq!(workbook_result.text, expected_workbook);
    assert!(workbook_result.warnings.is_empty());

    let records = read_trace_records(log_path);
    let (html_dispatch_id, html_dispatch_entry, html_dispatch_exit) =
        trace_call_for_input(&records, "text_extraction::extract", "batch-report.html");
    let (html_suffix_id, html_suffix_entry, html_suffix_exit) = trace_call_for_input(
        &records,
        "text_extraction::known_suffix",
        "batch-report.html",
    );
    assert!(
        html_suffix_entry["arguments"]
            .to_string()
            .contains("batch-report.html")
    );
    assert!(
        html_suffix_exit["result"]["value"]
            .to_string()
            .contains(".html")
    );
    assert!(html_suffix_id < html_dispatch_id);
    assert!(
        trace_field(&html_dispatch_entry["arguments"], "suffix")
            .unwrap()
            .to_string()
            .contains(".html")
    );
    assert!(
        trace_field(&html_dispatch_exit["result"], "extracted_result")
            .unwrap()
            .to_string()
            .contains(if has_pandoc {
                "Titolo batch"
            } else {
                "Pandoc non installato"
            })
    );

    let (html_pandoc_id, html_pandoc_entry, html_pandoc_exit) = trace_call_for_input(
        &records,
        "text_extraction::extract_with_pandoc",
        "batch-report.html",
    );
    assert_eq!(
        application_parent(&records, html_pandoc_entry),
        html_dispatch_id
    );
    assert!(
        trace_field(&html_pandoc_entry["arguments"], "document")
            .unwrap()
            .to_string()
            .contains("batch-report.html")
    );
    assert!(
        html_pandoc_exit["result"]
            .to_string()
            .contains(if has_pandoc {
                "external_process_internal_execution_not_observed"
            } else {
                "Pandoc non installato"
            })
    );
    let (pandoc_discovery_id, pandoc_discovery_entry, pandoc_discovery_exit) =
        trace_call_for_input(&records, "text_extraction::find_program", "pandoc");
    assert_eq!(
        application_parent(&records, pandoc_discovery_entry),
        html_pandoc_id
    );
    assert!(
        trace_field(&pandoc_discovery_entry["arguments"], "name")
            .unwrap()
            .to_string()
            .contains("pandoc")
    );
    assert_eq!(
        pandoc_discovery_exit["result"]["value"]
            .to_string()
            .contains("Some"),
        has_pandoc
    );

    let (office_id, office_entry, office_exit) = trace_call_for_input(
        &records,
        "text_extraction::extract_legacy_word_with_program",
        "batch-legacy.final.doc",
    );
    assert!(
        trace_field(&office_entry["arguments"], "program")
            .unwrap()
            .to_string()
            .contains("fake-libreoffice")
    );
    assert!(
        trace_field(&office_exit["result"], "extracted_result")
            .unwrap()
            .to_string()
            .contains("Office sintetico batch")
    );
    assert!(
        office_exit["result"]
            .to_string()
            .contains("external_process_internal_execution_not_observed")
    );

    let (office_process_id, office_process_entry, office_process_exit) = trace_call_for_input(
        &records,
        "text_extraction::run_captured",
        "fake-libreoffice",
    );
    assert_eq!(
        application_parent(&records, office_process_entry),
        office_id
    );
    assert!(
        office_process_entry["arguments"]
            .to_string()
            .contains("--convert-to")
    );
    assert_eq!(
        trace_field(&office_process_exit["result"], "success").unwrap(),
        true
    );
    for reader in records.iter().filter(|record| {
        record["type"] == "function_enter"
            && record["function"] == "text_extraction::read_pipe"
            && application_parent(&records, record) == office_process_id
    }) {
        let reader_id = reader["call_id"].as_u64().unwrap();
        assert!(reader["arguments"].to_string().contains("unsupported_type"));
        let reader_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "text_extraction::read_pipe"
                    && record["call_id"] == reader_id
                    && record["outcome"] == "returned"
            })
            .unwrap();
        assert_eq!(reader_exit["result"]["value"], json!([]));
    }
    assert_eq!(
        records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "text_extraction::read_pipe"
                    && application_parent(&records, record) == office_process_id
            })
            .count(),
        2
    );
    let (office_read_id, office_read_entry, office_read_exit) = trace_call_for_input(
        &records,
        "text_extraction::read_text_file",
        "batch-legacy.final.txt",
    );
    assert_eq!(application_parent(&records, office_read_entry), office_id);
    assert!(
        office_read_exit["result"]
            .to_string()
            .contains("Office sintetico batch")
    );
    assert!(office_read_id > office_id);
    let workspace_create_id =
        assert_trace_span(&records, "text_extraction::PrivateOfficeWorkspace::create");
    let workspace_create_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "text_extraction::PrivateOfficeWorkspace::create"
                && record["call_id"] == workspace_create_id
        })
        .unwrap();
    let workspace_create_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "text_extraction::PrivateOfficeWorkspace::create"
                && record["call_id"] == workspace_create_id
        })
        .unwrap();
    assert_eq!(
        application_parent(&records, workspace_create_entry),
        office_id
    );
    assert!(
        workspace_create_entry["arguments"]
            .to_string()
            .contains(&std::env::temp_dir().display().to_string())
    );
    assert!(
        workspace_create_exit["result"]
            .to_string()
            .contains("sanikey-text-")
    );
    let (workspace_drop_id, workspace_drop_entry, workspace_drop_exit) = trace_call_for_input(
        &records,
        "text_extraction::PrivateOfficeWorkspace::drop",
        "sanikey-text-",
    );
    assert_eq!(
        application_parent(&records, workspace_drop_entry),
        office_id
    );
    assert!(workspace_drop_exit["result"].to_string().contains("ok"));
    assert!(workspace_drop_exit["result"].to_string().contains("()"));
    assert!(workspace_drop_id > office_id);

    let (office_result_id, office_result_entry, office_result_exit) = trace_call_for_input(
        &records,
        "text_extraction::result",
        "Office sintetico batch",
    );
    assert_eq!(application_parent(&records, office_result_entry), office_id);
    assert!(
        office_result_exit["result"]
            .to_string()
            .contains("Office sintetico batch")
    );
    assert!(office_result_id > office_id);

    let (workbook_dispatch_id, workbook_dispatch_entry, workbook_dispatch_exit) =
        trace_call_for_input(&records, "text_extraction::extract", "batch-workbook.xlsx");
    let (_, workbook_suffix_entry, workbook_suffix_exit) = trace_call_for_input(
        &records,
        "text_extraction::known_suffix",
        "batch-workbook.xlsx",
    );
    assert!(
        workbook_suffix_entry["arguments"]
            .to_string()
            .contains("batch-workbook.xlsx")
    );
    assert!(workbook_suffix_exit["result"].to_string().contains(".xlsx"));
    assert!(
        trace_field(&workbook_dispatch_entry["arguments"], "document")
            .unwrap()
            .to_string()
            .contains("batch-workbook.xlsx")
    );
    assert!(
        trace_field(&workbook_dispatch_exit["result"], "extracted_result")
            .unwrap()
            .to_string()
            .contains("Intero")
    );
    assert!(
        trace_field(&workbook_dispatch_exit["result"], "extracted_result")
            .unwrap()
            .to_string()
            .contains("70.0")
    );
    let (spreadsheet_id, spreadsheet_entry, spreadsheet_exit) = trace_call_for_input(
        &records,
        "text_extraction::extract_spreadsheet",
        "batch-workbook.xlsx",
    );
    assert_eq!(
        application_parent(&records, spreadsheet_entry),
        workbook_dispatch_id
    );
    assert!(
        spreadsheet_exit["result"]
            .to_string()
            .contains("workbook_parser_internals_not_observed")
    );
    assert!(spreadsheet_exit["result"].to_string().contains("Intero"));
    assert!(spreadsheet_exit["result"].to_string().contains("70.0"));
    let cell_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "text_extraction::cell_text"
                && application_parent(&records, record) == spreadsheet_id
                && record.to_string().contains("70.0")
        })
        .unwrap();
    let cell_id = cell_entry["call_id"].as_u64().unwrap();
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["function"] == "text_extraction::cell_text"
            && record["call_id"] == cell_id
            && record["result"].to_string().contains("70.0")
    }));
    let (workbook_result_id, workbook_result_entry, workbook_result_exit) =
        trace_call_for_input(&records, "text_extraction::result", "[Vitals]");
    assert_eq!(
        application_parent(&records, workbook_result_entry),
        spreadsheet_id
    );
    assert!(
        workbook_result_exit["result"]
            .to_string()
            .contains("[Vitals]")
    );
    assert!(workbook_result_id > spreadsheet_id);

    if has_pandoc {
        let (pandoc_process_id, pandoc_process_entry, pandoc_process_exit) = trace_call_for_input(
            &records,
            "text_extraction::run_captured",
            "batch-report.html",
        );
        assert_eq!(
            application_parent(&records, pandoc_process_entry),
            html_pandoc_id
        );
        assert!(
            pandoc_process_entry["arguments"]
                .to_string()
                .contains("--from")
        );
        assert_eq!(
            trace_field(&pandoc_process_exit["result"], "success").unwrap(),
            true
        );
        assert!(
            pandoc_process_exit["result"]
                .to_string()
                .contains("stdout_bytes")
        );
        assert!(records.iter().any(|record| {
            record["type"] == "function_enter"
                && record["function"] == "text_extraction::read_pipe"
                && application_parent(&records, record) == pandoc_process_id
        }));
    }
    assert_ne!(pandoc_discovery_id, workbook_dispatch_id);
}

#[test]
fn captured_external_commands_are_killed_at_the_timeout() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 5 & wait"]);
    let started = std::time::Instant::now();

    let output = run_captured(&mut command, std::time::Duration::from_millis(50));

    assert!(matches!(
        output,
        Err(CapturedCommandFailure::Process(ProcessFailure::Timeout))
    ));
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
}
