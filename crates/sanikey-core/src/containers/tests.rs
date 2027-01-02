//! Fixture sintetiche per estrazione e staging dei contenitori.

#[test]
fn container_filesystem_error_localizes_template_and_keeps_trace_projection() {
    use super::{ContainerFilesystemError, filesystem_error};
    use crate::logging::{Component, Level, Session, trace_sensitive_text};
    use crate::operation::OperationLocale;

    let path = PathBuf::from("synthetic/private-container-output");
    let cause = "SYNTHETIC_CONTAINER_IO_CAUSE";
    let error = filesystem_error(
        ContainerFilesystemError::WriteManifest,
        &path,
        std::io::Error::other(cause),
    );
    let legacy = format!(
        "impossibile scrivere il manifest contenitori {}: {cause}",
        path.display()
    );

    assert_eq!(error.message(), legacy);
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("containers.filesystem.write_manifest")
    );
    assert_eq!(
        error.localized_message(OperationLocale::ITALIAN).as_deref(),
        Some(legacy.as_str())
    );
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("message français");
    assert!(french.starts_with("impossible d'écrire le manifeste des conteneurs "));
    assert!(french.contains(&path.display().to_string()));
    assert!(french.ends_with(cause));
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let rendered = error.localized_message(locale).unwrap();
        assert_ne!(rendered, legacy, "{locale:?}");
        assert!(rendered.contains(&path.display().to_string()));
        assert!(rendered.ends_with(cause));
    }
    assert_eq!(
        error.trace_message_projection().to_json(),
        trace_sensitive_text(&legacy).to_json()
    );

    let directory = TestDirectory::new();
    let (session, log_path) =
        Session::create_in_directory_with_level(directory.path(), Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let traced_error = session.scoped(|| {
        filesystem_error(
            ContainerFilesystemError::WriteManifest,
            &path,
            std::io::Error::other(cause),
        )
    });
    drop(session);
    let log = fs::read_to_string(log_path).expect("Trace filesystem sintetico");
    assert!(log.contains("containers::filesystem_error"));
    assert!(log.contains("impossibile scrivere il manifest contenitori"));
    assert_eq!(traced_error.message(), legacy);
}

#[test]
fn container_error_projection_keeps_explicit_secret_classification() {
    use super::ContainerTraceOutput;
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-CONTAINER-SECRET";
    let error = OperationError::new_secret(ErrorCode::Configuration, secret);
    let direct = error.trace_value().to_json().to_string();
    assert!(!direct.contains(secret));
    assert!(direct.contains("secret_omitted"));
    let result: Result<u64, OperationError> = Err(error);
    let encoded = result.trace_value().to_json().to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

#[test]
fn trace_projections_have_spans_redact_secrets_and_work_without_trace() {
    use super::{
        ContainerStagingResult, ContainerTraceOutput, StagedContainerMember, run_container_body,
        trace_document, trace_documents, trace_member_result, trace_process_output,
        trace_staging_result,
    };
    use crate::operation::{ErrorCode, OperationError};

    let secret = "api_key=SYNTHETIC-CONTAINER-PROJECTION-SECRET";
    let document = DocumentRecord {
        document_id: secret.to_owned(),
        patient_id: "patient-a".to_owned(),
        path: PathBuf::from("synthetic/report.txt"),
        title: secret.to_owned(),
        category: "reports".to_owned(),
        kind: "text".to_owned(),
        sha256: "synthetic-digest".to_owned(),
        date: None,
        series: None,
        tags: vec![secret.to_owned()],
        origin: "container".to_owned(),
        container_id: Some("container-id".to_owned()),
        internal_path: Some("report.txt".to_owned()),
    };
    let staging = ContainerStagingResult {
        documents: vec![document.clone()],
        members: vec![StagedContainerMember {
            container_id: "container-id".to_owned(),
            document_id: secret.to_owned(),
            internal_path: "report.txt".to_owned(),
            path: "synthetic/report.txt".to_owned(),
            kind: "text".to_owned(),
            sha256: "synthetic-digest".to_owned(),
            size: 12,
            mtime_ns: 34,
        }],
        warning_messages: vec![],
        manifest: PathBuf::from("synthetic/manifest.json"),
        nested_containers: vec![],
    };
    let directory = TestDirectory::new();
    let (session, path) =
        Session::create_in_directory_with_level(directory.path(), Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    session.scoped(|| {
        assert!(
            trace_document(&document)
                .to_json()
                .to_string()
                .contains("secret_omitted")
        );
        assert!(
            trace_documents(std::slice::from_ref(&document))
                .to_json()
                .to_string()
                .contains("secret_omitted")
        );
        let staged = trace_staging_result(&Ok(staging));
        assert!(staged.to_json().to_string().contains("secret_omitted"));
        let error = OperationError::new_secret(ErrorCode::Configuration, secret);
        assert!(
            trace_member_result(&Err(error), Path::new("synthetic/report.txt"))
                .to_json()
                .to_string()
                .contains("secret_omitted")
        );
        assert!(
            trace_process_output(secret.as_bytes())
                .to_json()
                .to_string()
                .contains("secret_omitted")
        );
        let result: Result<u64, OperationError> = Ok(42);
        assert!(result.trace_value().to_json().to_string().contains("42"));
        let error: Result<u64, OperationError> =
            Err(OperationError::new_secret(ErrorCode::Configuration, secret));
        assert!(
            error
                .trace_value()
                .to_json()
                .to_string()
                .contains("secret_omitted")
        );
        assert_eq!(run_container_body(|| 7), 7);
    });
    drop(session);

    let log = fs::read_to_string(path).expect("log Trace sintetico");
    assert!(!log.contains("SYNTHETIC-CONTAINER-PROJECTION-SECRET"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    for function in [
        "containers::trace_document",
        "containers::trace_documents",
        "containers::trace_staging_result",
        "containers::trace_member_result",
        "containers::trace_process_output",
        "containers::ContainerTraceOutput<Result<T, OperationError>>::trace_value",
        "containers::run_container_body",
    ] {
        let entry = records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .unwrap_or_else(|| panic!("span assente: {function}"));
        assert!(
            records
                .iter()
                .any(|record| record["type"] == "function_exit"
                    && record["call_id"] == entry["call_id"]),
            "uscita correlata {function}"
        );
    }
    let generic_error_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"]
                    == "containers::ContainerTraceOutput<Result<T, OperationError>>::trace_value"
                && record["arguments"][0]["content"]["kind"] == "data"
        })
        .expect("input errore classificato");
    let error_fields = generic_error_entry["arguments"][0]["content"]["value"]
        .as_array()
        .expect("campi input errore");
    assert!(
        error_fields
            .iter()
            .any(|field| field["name"] == "code" && field["content"]["value"] == "configuration")
    );
    assert!(error_fields.iter().any(|field| {
        field["name"] == "message" && field["content"]["kind"] == "secret_omitted"
    }));

    let calls = std::cell::Cell::new(0);
    assert_eq!(
        run_container_body(|| {
            calls.set(calls.get() + 1);
            9
        }),
        9
    );
    assert_eq!(calls.get(), 1, "callback eseguita una volta senza Trace");
}

#[cfg(unix)]
#[test]
fn process_outcome_helpers_trace_results_and_redact_known_secrets() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    let directory = TestDirectory::new();
    let (session, path) =
        Session::create_in_directory_with_level(directory.path(), Component::Core, Level::Trace)
            .expect("sessione sintetica");
    session.scoped(|| {
        assert!(
            super::ProcessExtractionOutcome::before_start("api_key=SYNTHETIC-SECRET".into())
                .into_result()
                .is_err()
        );
        assert!(
            super::ProcessExtractionOutcome::status_unknown("unavailable".into())
                .into_result()
                .is_err()
        );
        assert!(
            super::ProcessExtractionOutcome::exited(ExitStatus::from_raw(0), Ok(()))
                .into_result()
                .is_ok()
        );
        assert!(
            super::ProcessExtractionOutcome::timed_out(None)
                .into_result()
                .is_err()
        );
    });
    session.finish(Component::Core).expect("chiusura sessione");
    let log = fs::read_to_string(path).expect("lettura log sintetico");
    assert!(!log.contains("SYNTHETIC-SECRET"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for name in [
        "before_start",
        "status_unknown",
        "exited",
        "timed_out",
        "into_result",
    ] {
        let function = format!("containers::ProcessExtractionOutcome::{name}");
        let entry = records
            .iter()
            .find(|r| r["type"] == "function_enter" && r["function"] == function)
            .expect("ingresso");
        let exit = records
            .iter()
            .find(|r| r["type"] == "function_exit" && r["call_id"] == entry["call_id"])
            .expect("uscita correlata");
        assert!(exit["duration_ms"].is_number());
    }
    assert!(records.iter().any(
        |r| r["function"] == "containers::process_exit_signal" && r["type"] == "function_exit"
    ));
}

use super::{
    cached_staging, cleanup_staging_work, copy_member_stream, extract_7z_external_fallback,
    extract_disk_image_with_programs, extract_process_to_file, extract_rar_with_program,
    is_container_path, parse_7z_listing, safe_member_path, stage_container_documents, write_member,
};
use crate::config::{IngestionConfig, PersonConfig, SearchConfig, UiConfig};
use crate::inventory::scan_document_inventory;
use crate::logging::{Component, Level, Session};
use crate::metadata::DocumentRecord;
use serde_json::{Value, json};
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct TestDirectory(PathBuf);

/// Gestisce le directory temporanee create dai test contenitori.
impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sanikey-ng-containers-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("directory temporanea");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Rimuove gli artefatti temporanei al termine del test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path) -> PersonConfig {
    PersonConfig {
        id: "patient-a".to_owned(),
        display_name: "Patient A".to_owned(),
        source_documents: root.join("documents"),
        metadata_directory: root.join("metadata"),
        local_build: root.join("generated"),
        usb_uuid: "1A2B-3C4D".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    zip_bytes_with_method(entries, zip::CompressionMethod::Deflated)
}

#[cfg(target_os = "linux")]
fn fake_executable(directory: &Path, name: &str, source: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = directory.join(name);
    fs::write(&path, source).expect("script sintetico");
    let mut permissions = fs::metadata(&path).expect("metadata script").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("permessi script");
    path
}

fn zip_bytes_with_method(entries: &[(&str, &[u8])], method: zip::CompressionMethod) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(
                *name,
                zip::write::SimpleFileOptions::default().compression_method(method),
            )
            .expect("membro ZIP sintetico");
        writer.write_all(bytes).expect("contenuto ZIP sintetico");
    }
    writer.finish().expect("ZIP sintetico").into_inner()
}

#[test]
fn reads_zip_compression_methods() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    for (name, method) in [
        ("deflate.zip", zip::CompressionMethod::Deflated),
        ("bzip2.zip", zip::CompressionMethod::Bzip2),
    ] {
        fs::write(
            person.source_documents.join(name),
            zip_bytes_with_method(&[("report.txt", b"Synthetic report")], method),
        )
        .expect("archivio ZIP sintetico");
    }
    fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/zip-lzma.zip"),
        person.source_documents.join("lzma.zip"),
    )
    .expect("fixture ZIP LZMA sintetica");

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging ZIP con i metodi della baseline");

    assert_eq!(result.documents.len(), 3);
    assert!(result.warning_messages.is_empty());
    for document in result.documents {
        assert_eq!(
            fs::read(document.path).expect("contenuto ZIP"),
            b"Synthetic report"
        );
    }
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    fs::write(path, zip_bytes(entries)).expect("archivio ZIP sintetico");
}

fn source_inventory(person: &PersonConfig) -> Vec<crate::metadata::DocumentRecord> {
    scan_document_inventory(person).expect("inventario sintetico")
}

fn command_available(name: &str) -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|directory| {
        [name.to_owned(), format!("{name}.exe")]
            .iter()
            .any(|candidate| directory.join(candidate).is_file())
    })
}

fn expected_text_trace(value: &str) -> Value {
    json!({
        "kind": "data",
        "value": {
            "format": "text_redacted_known_secret_assignments",
            "value": value,
        }
    })
}

fn expected_path_trace(path: &Path) -> Value {
    json!({
        "kind": "data",
        "value": {"encoding": "utf8", "value": path.to_str().expect("path sintetico UTF-8")}
    })
}

fn expected_arguments(fields: Vec<(&str, Value)>) -> Value {
    Value::Array(
        fields
            .into_iter()
            .map(|(name, content)| json!({"name": name, "content": content}))
            .collect(),
    )
}

fn assert_complete_trace_calls(records: &[Value], function: &str, expected: Vec<(Value, Value)>) {
    let entries: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(entries.len(), expected.len(), "numero ingressi: {function}");
    let mut unmatched = entries;
    for (arguments, result) in expected {
        let index = unmatched
            .iter()
            .position(|entry| entry["arguments"] == arguments)
            .unwrap_or_else(|| {
                panic!(
                    "argomenti completi assenti per {function}: {arguments}; osservati: {unmatched:?}"
                )
            });
        let entry = unmatched.remove(index);
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita correlata: {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned", "esito: {function}");
        assert!(
            exits[0]["duration_ms"].is_u64(),
            "durata assente: {function}#{call_id}"
        );
        assert_eq!(exits[0]["result"], result, "risultato: {function}");
    }
    assert!(unmatched.is_empty());
}

#[test]
fn traced_container_helpers_match_complete_arguments_results_and_omissions() {
    let directory = TestDirectory::new();
    let container_path = Path::new("archive.TAR.XZ");
    let target = directory.path().join("staging");
    let member_name = "./reports/Report.txt";
    let expected_member_path = target.join("reports/Report.txt");
    let listing = concat!(
        "7-Zip synthetic listing\n",
        "----------\n",
        "Path = reports\n",
        "Folder = +\n",
        "----------\n",
        "Path = api_key=SYNTHETIC-CONTAINER-NAME/report.txt\n",
        "Size = 3\n",
        "----------\n",
        "Path = ignored.bin\n",
        "Folder = +\n",
    );
    let secret_member_path = "api_key=[secret_omitted]";
    let output_path = directory.path().join("members/nested/report.txt");
    let member_bytes = b"SYNTHETIC-CONTAINER-CONTENT";
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");

    let (is_container, parsed, safe_path, write_result) = session.scoped(|| {
        let is_container = is_container_path(container_path);
        let parsed = parse_7z_listing(listing);
        let safe_path = safe_member_path(&target, member_name);
        let mut input = Cursor::new(member_bytes.as_slice());
        let write_result = write_member(&mut input, &output_path);
        (is_container, parsed, safe_path, write_result)
    });
    drop(session);

    assert!(is_container);
    assert_eq!(
        parsed,
        ["api_key=SYNTHETIC-CONTAINER-NAME/report.txt".to_owned()]
    );
    assert_eq!(safe_path, Ok(expected_member_path.clone()));
    write_result.expect("scrittura membro sintetico");
    assert_eq!(
        fs::read(&output_path).expect("membro scritto"),
        member_bytes
    );

    let log = fs::read_to_string(log_path).expect("log trace sintetico");
    assert!(!log.contains("SYNTHETIC-CONTAINER-NAME"));
    assert!(!log.contains("SYNTHETIC-CONTAINER-CONTENT"));
    assert!(log.contains("secret_omitted"));
    assert!(log.contains("unsupported_type"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
        .collect();

    let container_arguments =
        expected_arguments(vec![("path", expected_path_trace(container_path))]);
    assert_complete_trace_calls(
        &records,
        "containers::is_container_path",
        vec![(
            container_arguments.clone(),
            json!({"kind": "data", "value": true}),
        )],
    );
    assert_complete_trace_calls(
        &records,
        "containers::is_container_path_impl",
        vec![(container_arguments, json!({"kind": "data", "value": true}))],
    );

    let redacted_listing =
        listing.replace("SYNTHETIC-CONTAINER-NAME/report.txt", "[secret_omitted]");
    let listing_arguments = expected_arguments(vec![
        ("listing", expected_text_trace(&redacted_listing)),
        (
            "encoding",
            json!({"kind": "data", "value": "utf8_lossy_upstream"}),
        ),
    ]);
    let parsed_result = json!({
        "kind": "data",
        "value": [expected_text_trace(secret_member_path)],
    });
    assert_complete_trace_calls(
        &records,
        "containers::parse_7z_listing",
        vec![(listing_arguments, parsed_result.clone())],
    );
    assert_complete_trace_calls(
        &records,
        "containers::parse_7z_listing_impl",
        vec![(
            expected_arguments(vec![("listing", expected_text_trace(&redacted_listing))]),
            parsed_result,
        )],
    );

    let safe_arguments = expected_arguments(vec![
        ("target", expected_path_trace(&target)),
        ("member_name", expected_text_trace(member_name)),
    ]);
    let safe_result = expected_path_trace(&expected_member_path);
    assert_complete_trace_calls(
        &records,
        "containers::safe_member_path",
        vec![(safe_arguments.clone(), safe_result.clone())],
    );
    assert_complete_trace_calls(
        &records,
        "containers::safe_member_path_impl",
        vec![(safe_arguments, safe_result)],
    );

    let output_arguments = expected_arguments(vec![
        ("path", expected_path_trace(&output_path)),
        (
            "member_contents",
            json!({"kind": "omitted", "reason": "unsupported_type"}),
        ),
    ]);
    assert_complete_trace_calls(
        &records,
        "containers::write_member",
        vec![(
            output_arguments,
            json!({"kind": "data", "value": "succeeded"}),
        )],
    );
    let create_result = json!({
        "kind": "data",
        "value": [
            {"name": "state", "content": {"kind": "data", "value": "succeeded"}},
            {"name": "file_handle", "content": {"kind": "omitted", "reason": "unsupported_type"}},
        ]
    });
    assert_complete_trace_calls(
        &records,
        "containers::create_member",
        vec![(
            expected_arguments(vec![("path", expected_path_trace(&output_path))]),
            create_result,
        )],
    );
}

#[cfg(target_os = "linux")]
#[test]
fn extract_process_trace_records_status_and_unobserved_streams_without_changing_file_output() {
    let directory = TestDirectory::new();
    let (trace_session, trace_path) = Session::create_in_directory_with_level(
        &directory.path().join("process-trace"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace processo sintetico");

    for (name, code) in [("success", 0), ("failure", 37)] {
        let output_path = directory.path().join(format!("{name}.member"));
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg("printf 'SYNTHETIC_MEMBER'; printf 'SYNTHETIC_STDERR' >&2; exit \"$1\"")
            .arg("synthetic-extractor")
            .arg(code.to_string());
        let result = trace_session.scoped(|| {
            extract_process_to_file(
                &mut command,
                fs::File::create(&output_path).expect("file membro sintetico"),
                None,
            )
        });
        if code == 0 {
            result.expect("estrazione sintetica riuscita");
        } else {
            assert_eq!(
                result.expect_err("exit non zero atteso"),
                "estrazione del membro non riuscita"
            );
        }
        assert_eq!(
            fs::read(output_path).expect("output del processo sintetico"),
            b"SYNTHETIC_MEMBER"
        );
    }
    drop(trace_session);

    let trace_records: Vec<Value> = fs::read_to_string(trace_path)
        .expect("log Trace del processo")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record Trace JSON valido"))
        .collect();
    let entries: Vec<_> = trace_records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "containers::extract_process_to_file_impl"
        })
        .collect();
    assert_eq!(entries.len(), 2);
    for (entry, (expected_code, expected_state)) in
        entries.into_iter().zip([(0, "succeeded"), (37, "error")])
    {
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let arguments = entry["arguments"].to_string();
        assert!(arguments.contains("stdout_capture"));
        assert!(arguments.contains("stderr_capture"));
        assert!(arguments.contains("member_file_contents"));
        let exit = trace_records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "containers::extract_process_to_file_impl"
                    && record["call_id"] == call_id
            })
            .expect("uscita correlata tramite call_id");
        assert!(exit["duration_ms"].as_u64().is_some());
        let output = &exit["result"]["value"];
        assert_eq!(output["process_state"], "exited");
        assert_eq!(output["exit_code"], expected_code);
        assert!(output["signal"].is_null());
        assert_eq!(output["result"]["state"], expected_state);
        for stream in ["stdout", "stderr", "member_file_contents"] {
            assert_eq!(output[stream]["kind"], "omitted");
            assert_eq!(output[stream]["reason"], "external_component");
        }
    }

    let (events_session, events_path) = Session::create_in_directory_with_level(
        &directory.path().join("process-events"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events processo sintetico");
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("printf 'SYNTHETIC_MEMBER'; printf 'SYNTHETIC_STDERR' >&2; exit 0");
    events_session
        .scoped(|| {
            extract_process_to_file(
                &mut command,
                fs::File::create(directory.path().join("events.member"))
                    .expect("file membro Events sintetico"),
                None,
            )
        })
        .expect("estrazione Events sintetica");
    drop(events_session);
    let events_log = fs::read_to_string(events_path).expect("log Events del processo");
    assert!(!events_log.contains("SYNTHETIC_MEMBER"));
    assert!(!events_log.contains("SYNTHETIC_STDERR"));
    assert!(!events_log.contains("function_enter"));
}

#[test]
fn stages_zip_members_and_writes_a_provenance_manifest() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let archive = person.source_documents.join("archive.ZIP");
    write_zip(
        &archive,
        &[
            ("reports/20260102_result.txt", b"Synthetic report"),
            ("technical/source.bin", b"ignored by the document pipeline"),
        ],
    );

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging ZIP sintetico");

    assert_eq!(result.documents.len(), 1);
    assert_eq!(result.members.len(), 2);
    assert_eq!(
        result.documents[0].internal_path.as_deref(),
        Some("reports/20260102_result.txt")
    );
    assert_eq!(result.documents[0].origin, "container");
    assert!(
        result.documents[0]
            .path
            .starts_with(person.local_build.join("staging/containers"))
    );
    assert_eq!(
        fs::read(&result.documents[0].path).expect("membro estratto"),
        b"Synthetic report"
    );

    let manifest: Value = serde_json::from_slice(&fs::read(&result.manifest).expect("manifest"))
        .expect("JSON manifest");
    assert_eq!(manifest["schema_version"], 1);
    assert_eq!(manifest["patient_id"], "patient-a");
    assert_eq!(manifest["members"].as_array().expect("membri").len(), 2);
    assert!(manifest["warnings"].as_array().expect("warning").is_empty());
}

#[test]
fn reuses_verified_staging_and_reextracts_changed_members() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let archive = person.source_documents.join("archive.zip");
    write_zip(&archive, &[("report.txt", b"original synthetic data")]);
    let inventory = source_inventory(&person);
    let first = stage_container_documents(&person, &inventory).expect("primo staging");
    let member = first.documents[0].path.clone();
    let target = member.parent().expect("directory staging");
    assert!(cached_staging(&person, &inventory[0], target).is_some());
    #[cfg(unix)]
    let original_inode = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&member).expect("metadata").ino()
    };
    let second = stage_container_documents(&person, &inventory).expect("riuso staging");
    assert_eq!(first.documents, second.documents);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            original_inode,
            fs::metadata(&member).expect("metadata").ino()
        );
    }
    fs::write(&member, b"tampered data").expect("modifica membro");
    assert!(cached_staging(&person, &inventory[0], target).is_none());
    stage_container_documents(&person, &inventory).expect("ricostruzione staging");
    assert_eq!(
        fs::read(&member).expect("membro ripristinato"),
        b"original synthetic data"
    );

    write_zip(&archive, &[("report.txt", b"new synthetic data")]);
    assert!(cached_staging(&person, &inventory[0], target).is_none());
    let updated = source_inventory(&person);
    let result = stage_container_documents(&person, &updated).expect("staging archivio aggiornato");
    assert_eq!(
        fs::read(&result.documents[0].path).expect("nuovo membro"),
        b"new synthetic data"
    );
    assert!(!member.exists(), "lo staging obsoleto deve essere rimosso");
}

#[test]
fn detects_extra_staged_files_before_reuse() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("archive.zip"),
        &[("report.txt", b"synthetic")],
    );
    let inventory = source_inventory(&person);
    let first = stage_container_documents(&person, &inventory).expect("staging");
    let target = first.documents[0].path.parent().expect("directory staging");
    let extra = target.join("injected.txt");
    fs::write(&extra, b"unexpected").expect("file aggiuntivo");
    assert!(cached_staging(&person, &inventory[0], target).is_none());
    let rebuilt = stage_container_documents(&person, &inventory).expect("ricostruzione");
    assert!(!extra.exists());
    assert_eq!(rebuilt.documents.len(), 1);
}

#[cfg(unix)]
#[test]
fn refuses_symlink_staging_and_does_not_clean_symlink_cache() {
    use std::os::unix::fs::symlink;

    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("archive.zip"),
        &[("report.txt", b"synthetic")],
    );
    let inventory = source_inventory(&person);
    let outside = directory.path().join("outside");
    fs::create_dir_all(&outside).expect("directory esterna");
    let sentinel = outside.join("must-remain.txt");
    fs::write(&sentinel, b"untouched").expect("sentinella");
    let staging = person.local_build.join("staging");
    fs::create_dir_all(&staging).expect("staging parent");
    let root = staging.join("containers");
    symlink(&outside, &root).expect("collegamento staging");
    assert!(stage_container_documents(&person, &inventory).is_err());
    assert_eq!(
        fs::read(&sentinel).expect("sentinella integra"),
        b"untouched"
    );
    fs::remove_file(&root).expect("rimuovi collegamento");
    symlink(&outside, staging.join("container-cache")).expect("collegamento cache");
    stage_container_documents(&person, &inventory).expect("staging senza riuso cache non sicura");
    assert_eq!(
        fs::read(&sentinel).expect("sentinella integra"),
        b"untouched"
    );
}

#[test]
fn rejects_invalid_container_identifiers_before_touching_staging_paths() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("archive.zip"),
        &[("report.txt", b"synthetic")],
    );
    let mut inventory = source_inventory(&person);
    inventory[0].document_id = "../outside".to_owned();
    assert!(stage_container_documents(&person, &inventory).is_err());
    assert!(!person.local_build.join("outside").exists());
}

#[test]
fn final_ids_do_not_collide_with_other_container_work_paths() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("a.zip"),
        &[("report.txt", b"first")],
    );
    write_zip(
        &person.source_documents.join("b.zip"),
        &[("report.txt", b"second")],
    );
    let mut inventory = source_inventory(&person);
    inventory[0].document_id = ".a.new".to_owned();
    inventory[1].document_id = "a".to_owned();
    let result = stage_container_documents(&person, &inventory).expect("staging isolato");
    let contents: Vec<_> = result
        .documents
        .iter()
        .map(|doc| fs::read(&doc.path).expect("membro"))
        .collect();
    assert_eq!(contents, [b"first".to_vec(), b"second".to_vec()]);
    assert!(
        person
            .local_build
            .join("staging/containers/.a.new/report.txt")
            .is_file()
    );
}

#[test]
fn cleanup_work_preserves_unrelated_entries() {
    let directory = TestDirectory::new();
    let root = directory.path().join("work");
    fs::create_dir_all(root.join("slot-3.new")).expect("temporary staging");
    fs::write(root.join("other.txt"), b"preserve").expect("unrelated file");
    cleanup_staging_work(&root).expect("cleanup");
    assert!(!root.join("slot-3.new").exists());
    assert_eq!(
        fs::read(root.join("other.txt")).expect("file preserved"),
        b"preserve"
    );
}

#[cfg(unix)]
#[test]
fn refuses_symlink_work_directory_without_touching_its_target() {
    use std::os::unix::fs::symlink;
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("archive.zip"),
        &[("report.txt", b"synthetic")],
    );
    let staging = person.local_build.join("staging");
    fs::create_dir_all(&staging).expect("directory staging");
    let outside = directory.path().join("outside-work");
    fs::create_dir_all(&outside).expect("directory esterna");
    fs::write(outside.join("sentinel"), b"untouched").expect("sentinella");
    symlink(&outside, staging.join("container-work")).expect("collegamento");
    assert!(stage_container_documents(&person, &source_inventory(&person)).is_err());
    assert_eq!(
        fs::read(outside.join("sentinel")).expect("sentinella"),
        b"untouched"
    );
}

#[test]
fn stages_independent_archives_in_inventory_order_and_reuses_them() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    for (name, data) in [
        ("a.zip", b"first".as_slice()),
        ("b.zip", b"second"),
        ("c.zip", b"third"),
    ] {
        write_zip(&person.source_documents.join(name), &[("report.txt", data)]);
    }
    let inventory = source_inventory(&person);
    let first = stage_container_documents(&person, &inventory).expect("primo staging");
    let second = stage_container_documents(&person, &inventory).expect("staging riutilizzato");
    assert_eq!(first, second);
    let contents: Vec<_> = first
        .documents
        .iter()
        .map(|doc| fs::read(&doc.path).expect("membro"))
        .collect();
    assert_eq!(
        contents,
        [b"first".to_vec(), b"second".to_vec(), b"third".to_vec()]
    );
}

#[test]
fn container_trace_records_archive_boundary_and_keeps_events_terse() {
    let directory = TestDirectory::new();
    let base_person = person(directory.path());
    fs::create_dir_all(&base_person.source_documents).expect("directory documenti");
    #[cfg(unix)]
    let archive_name = {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(b"private-\xff.zip".to_vec())
    };
    #[cfg(not(unix))]
    let archive_name = std::ffi::OsString::from("private.zip");

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let mut config = base_person.clone();
        config.local_build = directory.path().join(format!("build-{suffix}"));
        let archive = config.source_documents.join(&archive_name);
        write_zip(
            &archive,
            &[("private/report.txt", b"Synthetic private archive member")],
        );
        let inventory = source_inventory(&config);
        let logs = directory.path().join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        let result = session
            .scoped(|| stage_container_documents(&config, &inventory))
            .expect("staging archivio sintetico");
        assert_eq!(result.documents.len(), 1);
        assert_eq!(
            fs::read(&result.documents[0].path).expect("membro estratto"),
            b"Synthetic private archive member"
        );
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(log.contains("containers::stage_container_documents"));
            assert!(log.contains("containers::extract_container"));
            assert!(log.contains("containers::extract_zip"));
            assert!(log.contains("archive_payload"));
            assert!(log.contains("member_contents"));
            assert!(log.contains("external_component"));
            assert!(log.contains("members"));
            assert!(log.contains("sha256"));
            #[cfg(unix)]
            assert!(log.contains("unix_bytes"));
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("Synthetic private archive member"));
            assert!(!log.contains("private-"));
        }
    }
}

#[test]
fn member_stream_trace_records_transfer_count_and_sanitized_io_errors() {
    struct FailingReader;

    /// Simulates an I/O failure while reading an archive member.
    impl std::io::Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("api_key=synthetic-copy-secret"))
        }
    }

    let directory = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("trace"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let mut copied = Vec::new();
    let mut error_output = Vec::new();
    let (success, failure) = session.scoped(|| {
        let success = copy_member_stream(&mut Cursor::new(b"synthetic binary member"), &mut copied);
        let failure = copy_member_stream(&mut FailingReader, &mut error_output);
        (success, failure)
    });
    assert_eq!(success.expect("copia binaria riuscita"), 23);
    assert_eq!(copied, b"synthetic binary member");
    assert_eq!(failure.unwrap_err().kind(), std::io::ErrorKind::Other);
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains("synthetic-copy-secret"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    let calls: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "containers::copy_member_stream"
        })
        .collect();
    assert_eq!(calls.len(), 2);
    let exits: Vec<_> = calls
        .iter()
        .map(|call| {
            records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "containers::copy_member_stream"
                        && record["call_id"] == call["call_id"]
                })
                .expect("uscita copia correlata")
        })
        .collect();
    assert_eq!(exits[0]["result"]["value"]["state"], "succeeded");
    assert_eq!(exits[0]["result"]["value"]["bytes_copied"], 23);
    assert_eq!(exits[1]["result"]["value"]["state"], "error");
    assert_eq!(exits[1]["result"]["value"]["error_kind"], "Other");
    assert_eq!(
        exits[1]["result"]["value"]["bytes_copied"]["reason"],
        "unsupported_type"
    );
    for exit in exits {
        assert_eq!(
            exit["result"]["value"]["member_payload"]["reason"],
            "unsupported_type"
        );
    }
}

#[test]
fn trace_redacts_secret_assignments_in_member_names_and_records_impl_spans() {
    let directory = TestDirectory::new();
    let mut config = person(directory.path());
    config.local_build = directory.path().join("build-trace");
    fs::create_dir_all(&config.source_documents).expect("directory documenti sintetica");
    let archive = config.source_documents.join("private.zip");
    let secret = "SECRET-SYNTHETIC-MEMBER";
    let member_name = format!("api_key={secret}/report.txt");
    write_zip(&archive, &[("report.txt", b"contenuto sintetico")]);
    let inventory = source_inventory(&config);
    let logs = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione trace sintetica");

    let result = session
        .scoped(|| {
            let listing = format!("----------\nPath = {member_name}\nSize = 19\n");
            super::parse_7z_listing(&listing);
            let _ = safe_member_path(&config.local_build, &member_name);
            stage_container_documents(&config, &inventory)
        })
        .expect("staging ZIP sintetico");
    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        result.documents[0].internal_path.as_deref(),
        Some("report.txt")
    );
    assert_eq!(
        fs::read(&result.documents[0].path).unwrap(),
        b"contenuto sintetico"
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log trace sintetico");
    assert!(!log.contains(secret));
    assert!(log.contains("secret_omitted"));
    for function in [
        "containers::stage_container_documents_impl",
        "containers::extract_container_impl",
        "containers::extract_zip_impl",
        "containers::parse_7z_listing_impl",
        "containers::safe_member_path_impl",
        "containers::checked_output_path",
        "containers::write_member",
        "containers::create_member",
        "containers::regular_files",
        "containers::member_record",
        "containers::write_manifest",
    ] {
        assert!(log.contains(function), "span mancante: {function}");
    }
}

#[test]
fn ingestion_config_trace_redacts_secret_assignments_and_keeps_private_values() {
    let directory = TestDirectory::new();
    let ingestion = IngestionConfig {
        exclude_patterns: vec!["api_key=synthetic-ingestion-secret".to_owned()],
        include_patterns: vec!["private-pattern-synthetic".to_owned()],
    };
    let document = DocumentRecord {
        document_id: "document-synthetic".to_owned(),
        patient_id: "patient-synthetic".to_owned(),
        path: directory.path().join("document.txt"),
        title: "Titolo privato sintetico".to_owned(),
        category: "uncategorized".to_owned(),
        kind: "text".to_owned(),
        sha256: "digest-synthetic".to_owned(),
        date: None,
        series: None,
        tags: Vec::new(),
        origin: "source".to_owned(),
        container_id: None,
        internal_path: None,
    };
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");

    assert!(session.scoped(|| super::should_ingest_staged_document(&ingestion, &document)));
    drop(session);

    let contents = fs::read_to_string(log_path).expect("log sintetico");
    assert!(
        contents.contains("private-pattern-synthetic"),
        "ordinary private pattern missing from trace: {contents}"
    );
    assert!(contents.contains("Titolo privato sintetico"));
    assert!(contents.contains("secret_omitted"));
    assert!(!contents.contains("synthetic-ingestion-secret"));
}

#[test]
fn writes_an_empty_manifest_when_the_inventory_has_no_containers() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("report.txt"),
        b"Synthetic report",
    )
    .expect("documento sintetico");

    let result =
        stage_container_documents(&person, &source_inventory(&person)).expect("manifest vuoto");

    assert!(result.documents.is_empty());
    assert!(result.members.is_empty());
    assert!(result.warning_messages.is_empty());
    let manifest: Value = serde_json::from_slice(&fs::read(result.manifest).expect("manifest"))
        .expect("JSON manifest");
    assert!(manifest["members"].as_array().expect("membri").is_empty());
}

#[test]
fn rejects_zip_traversal_without_writing_outside_the_staging_root() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("unsafe.zip"),
        &[("../../escape.txt", b"must not be written")],
    );

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("errore del singolo archivio come warning");

    assert!(result.documents.is_empty());
    assert!(result.members.is_empty());
    assert_eq!(result.warning_messages.len(), 1);
    assert!(!directory.path().join("escape.txt").exists());
}

#[test]
fn recursively_stages_nested_archives_once_and_applies_ingestion_filters() {
    let directory = TestDirectory::new();
    let mut person = person(directory.path());
    person.ingestion.exclude_patterns = vec!["*.txt".to_owned()];
    person.ingestion.include_patterns = vec!["keep.txt".to_owned()];
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let nested = zip_bytes(&[("KEEP.TXT", b"included"), ("skip.txt", b"excluded")]);
    write_zip(
        &person.source_documents.join("outer.zip"),
        &[("nested.zip", &nested), ("outer.txt", b"excluded")],
    );

    let result =
        stage_container_documents(&person, &source_inventory(&person)).expect("staging ricorsivo");

    assert_eq!(result.nested_containers.len(), 1);
    assert_eq!(result.members.len(), 4);
    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        result.documents[0].internal_path.as_deref(),
        Some("KEEP.TXT")
    );
    assert_eq!(
        result.documents[0]
            .path
            .file_name()
            .and_then(|name| name.to_str()),
        Some("KEEP.TXT")
    );
}

#[test]
fn reuses_nested_staging_after_outer_changes_and_repairs_tampering() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let nested = zip_bytes(&[("inner.txt", b"nested synthetic")]);
    let outer = person.source_documents.join("outer.zip");
    write_zip(&outer, &[("nested.zip", &nested), ("other.txt", b"first")]);
    let first =
        stage_container_documents(&person, &source_inventory(&person)).expect("primo staging");
    let nested_id = first.nested_containers[0].document_id.clone();
    let nested_member = first
        .members
        .iter()
        .find(|member| member.container_id == nested_id)
        .expect("membro annidato");
    let nested_path = PathBuf::from(&nested_member.path);
    #[cfg(unix)]
    let initial_inode = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&nested_path).expect("metadata").ino()
    };
    write_zip(
        &outer,
        &[("nested.zip", &nested), ("other.txt", b"changed")],
    );
    let second =
        stage_container_documents(&person, &source_inventory(&person)).expect("riuso annidato");
    assert_eq!(second.nested_containers[0].document_id, nested_id);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            initial_inode,
            fs::metadata(&nested_path).expect("metadata").ino()
        );
    }
    fs::write(&nested_path, b"tampered").expect("modifica membro");
    stage_container_documents(&person, &source_inventory(&person)).expect("riparazione annidata");
    assert_eq!(fs::read(&nested_path).expect("membro"), b"nested synthetic");
}

#[test]
fn skips_repeated_container_documents_by_content_identity() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    write_zip(
        &person.source_documents.join("archive.zip"),
        &[("report.txt", b"Synthetic report")],
    );
    let mut inventory = source_inventory(&person);
    inventory.push(inventory[0].clone());

    let result = stage_container_documents(&person, &inventory).expect("container deduplicato");

    assert_eq!(result.members.len(), 1);
    assert_eq!(result.documents.len(), 1);
}

#[test]
fn tar_xz_stages_regular_members_and_skips_links() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let archive_path = person.source_documents.join("records.tar.xz");
    let mut tar_bytes = Vec::new();
    {
        let mut archive = tar::Builder::new(&mut tar_bytes);
        let mut header = tar::Header::new_gnu();
        header.set_size(13);
        header.set_mode(0o644);
        header.set_cksum();
        archive
            .append_data(&mut header, "records/report.txt", &b"Synthetic TXT"[..])
            .expect("membro TAR sintetico");
        archive.finish().expect("TAR completo");
    }
    let midpoint = tar_bytes.len() / 2;
    let mut compressed = Vec::new();
    for chunk in [&tar_bytes[..midpoint], &tar_bytes[midpoint..]] {
        let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 6);
        encoder.write_all(chunk).expect("stream XZ sintetico");
        compressed.extend(encoder.finish().expect("stream XZ completo"));
    }
    fs::write(&archive_path, compressed).expect("archivio TAR.XZ sintetico");

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging TAR.XZ sintetico");

    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        fs::read(&result.documents[0].path).expect("membro TAR estratto"),
        b"Synthetic TXT"
    );
}

#[test]
fn stages_7z_members_with_the_validated_extraction_callback() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    let input = directory.path().join("input");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::create_dir_all(&input).expect("directory sorgente 7z");
    fs::write(input.join("report.txt"), b"Synthetic 7z report").expect("membro sintetico");
    let archive = person.source_documents.join("records.7z");
    sevenz_rust2::compress_to_path(&input, &archive).expect("archivio 7z sintetico");

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging 7z sintetico");

    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        fs::read(&result.documents[0].path).expect("membro 7z estratto"),
        b"Synthetic 7z report"
    );
}

#[test]
fn disk_image_suffix_uses_external_listing_and_streamed_member_extraction() {
    if !command_available("7zz") && !command_available("7z") {
        return;
    }
    let directory = TestDirectory::new();
    let person = person(directory.path());
    let input = directory.path().join("image-input");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::create_dir_all(&input).expect("directory immagine sintetica");
    fs::write(input.join("report.txt"), b"Synthetic image member").expect("membro sintetico");
    let image = person.source_documents.join("sample.iso");
    sevenz_rust2::compress_to_path(&input, &image).expect("archivio sintetico col suffisso ISO");

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging del percorso immagini");

    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        fs::read(&result.documents[0].path).expect("membro immagine estratto"),
        b"Synthetic image member"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn disk_image_listing_trace_captures_success_failure_and_bsdtar_fallback() {
    let directory = TestDirectory::new();
    let seven_zip_success = fake_executable(
        directory.path(),
        "7z-success",
        "#!/bin/sh\nif [ \"$1\" = l ]; then printf 'listing-header\\n----------\\nPath = report.txt\\n'; printf 'synthetic 7z diagnostic\\n' >&2; exit 0; fi\nif [ \"$1\" = x ]; then printf 'Synthetic seven zip member'; exit 0; fi\nexit 64\n",
    );
    let seven_zip_failure = fake_executable(
        directory.path(),
        "7z-failure",
        "#!/bin/sh\nif [ \"$1\" = l ]; then printf 'synthetic primary listing output\\n'; printf 'api_key=synthetic-listing-secret\\n' >&2; exit 7; fi\nexit 64\n",
    );
    let bsdtar_success = fake_executable(
        directory.path(),
        "bsdtar-success",
        "#!/bin/sh\nif [ \"$1\" = -tf ]; then printf 'report.txt\\n'; printf 'synthetic bsdtar diagnostic\\n' >&2; exit 0; fi\nif [ \"$1\" = -xOf ]; then printf 'Synthetic bsdtar member'; exit 0; fi\nexit 64\n",
    );
    let bsdtar_failure = fake_executable(
        directory.path(),
        "bsdtar-failure",
        "#!/bin/sh\nif [ \"$1\" = -tf ]; then printf 'synthetic fallback listing output\\n'; printf 'synthetic bsdtar failure\\n' >&2; exit 9; fi\nexit 64\n",
    );
    let source = directory.path().join("synthetic-disk-image.iso");
    fs::write(&source, b"synthetic image marker").expect("immagine sintetica");
    let targets = ["primary-success", "fallback-success", "fallback-failure"]
        .map(|name| directory.path().join(name));
    for target in &targets {
        fs::create_dir_all(target).expect("target sintetico");
    }

    let trace_directory = directory.path().join("trace");
    let (session, log_path) =
        Session::create_in_directory_with_level(&trace_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let (primary_success, fallback_success, fallback_failure) = session.scoped(|| {
        let primary_success = extract_disk_image_with_programs(
            &source,
            &targets[0],
            Some(seven_zip_success.clone()),
            || Some(bsdtar_success.clone()),
        );
        let fallback_success = extract_disk_image_with_programs(
            &source,
            &targets[1],
            Some(seven_zip_failure.clone()),
            || Some(bsdtar_success.clone()),
        );
        let fallback_failure = extract_disk_image_with_programs(
            &source,
            &targets[2],
            Some(seven_zip_failure.clone()),
            || Some(bsdtar_failure.clone()),
        );
        (primary_success, fallback_success, fallback_failure)
    });
    assert!(primary_success.is_ok());
    assert!(fallback_success.is_ok());
    assert!(fallback_failure.is_err());
    assert_eq!(
        fs::read(targets[0].join("report.txt")).expect("membro 7z"),
        b"Synthetic seven zip member"
    );
    assert_eq!(
        fs::read(targets[1].join("report.txt")).expect("membro bsdtar"),
        b"Synthetic bsdtar member"
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains("synthetic-listing-secret"));
    assert!(log.contains("synthetic primary listing output"));
    assert!(log.contains("synthetic 7z diagnostic"));
    assert!(log.contains("synthetic bsdtar diagnostic"));
    assert!(log.contains("synthetic bsdtar failure"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    let listings: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "containers::run_disk_image_listing"
        })
        .collect();
    assert_eq!(listings.len(), 5, "tre tentativi primari e due fallback");
    let strategies: Vec<_> = listings
        .iter()
        .map(|entry| {
            entry["arguments"]
                .as_array()
                .unwrap()
                .iter()
                .find(|argument| argument["name"] == "strategy")
                .unwrap()["content"]["value"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        strategies,
        [
            "7z_primary",
            "7z_primary",
            "bsdtar_fallback",
            "7z_primary",
            "bsdtar_fallback"
        ]
    );
    let mut observed_codes = Vec::new();
    for entry in listings {
        let strategy = entry["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|argument| argument["name"] == "strategy")
            .unwrap()["content"]["value"]
            .as_str()
            .unwrap();
        let fallback = entry["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|argument| argument["name"] == "fallback")
            .unwrap();
        assert_eq!(fallback["content"]["value"], strategy == "bsdtar_fallback");
        let argv = entry["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|argument| argument["name"] == "argv")
            .unwrap()["content"]["value"]
            .as_array()
            .unwrap();
        if strategy == "7z_primary" {
            assert_eq!(&argv[..3], ["l", "-slt", "-p-"]);
        } else {
            assert_eq!(&argv[..1], ["-tf"]);
        }
        assert_eq!(
            argv.last().unwrap()["value"]["value"],
            source.to_string_lossy().as_ref()
        );
        let call_id = entry["call_id"].as_u64().unwrap();
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "containers::run_disk_image_listing"
                    && record["call_id"] == call_id
            })
            .expect("uscita listing correlata");
        assert_eq!(exit["outcome"], "returned");
        observed_codes.push(exit["result"]["value"]["code"].as_i64().unwrap());
        assert_eq!(
            exit["result"]["value"]["external_internal_execution"]["reason"],
            "external_component"
        );
        assert!(exit["result"]["value"]["stdout"].is_object());
        assert!(exit["result"]["value"]["stderr"].is_object());
    }
    assert_eq!(observed_codes, [0, 7, 0, 7, 9]);

    let events_directory = directory.path().join("events");
    let (events, events_path) =
        Session::create_in_directory_with_level(&events_directory, Component::Core, Level::Events)
            .expect("sessione Events sintetica");
    let events_result = events.scoped(|| {
        extract_disk_image_with_programs(&source, &targets[0], Some(seven_zip_success), || {
            Some(bsdtar_success)
        })
    });
    assert!(events_result.is_ok());
    drop(events);
    let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!events_log.contains("function_enter"));
    assert!(!events_log.contains("synthetic 7z diagnostic"));
    assert!(!events_log.contains("synthetic seven zip member"));
    assert!(!events_log.contains("synthetic-disk-image.iso"));
}

#[cfg(target_os = "linux")]
#[test]
fn seven_zip_and_rar_process_boundaries_trace_capture_and_omissions() {
    let directory = TestDirectory::new();
    let seven_zip_success = fake_executable(
        directory.path(),
        "7z-fallback-success",
        "#!/bin/sh\nif [ \"$1\" = l ]; then printf 'header\\n----------\\nPath = report.txt\\n'; printf 'synthetic 7z fallback stderr\\n' >&2; exit 0; fi\nif [ \"$1\" = x ]; then printf 'Synthetic 7z fallback member'; exit 0; fi\nexit 64\n",
    );
    let seven_zip_failure = fake_executable(
        directory.path(),
        "7z-fallback-failure",
        "#!/bin/sh\nif [ \"$1\" = l ]; then printf 'synthetic 7z fallback stdout failure\\n'; printf 'api_key=synthetic-process-secret\\n' >&2; exit 7; fi\nexit 64\n",
    );
    let unrar_success = fake_executable(
        directory.path(),
        "unrar-success",
        "#!/bin/sh\ncase \"$1\" in\nt) printf 'synthetic unrar validation stdout\\n'; printf 'synthetic unrar validation stderr\\n' >&2; exit 0 ;;\nlb) printf 'report.txt\\n'; printf 'synthetic unrar listing stderr\\n' >&2; exit 0 ;;\np) printf 'Synthetic RAR member'; exit 0 ;;\nesac\nexit 64\n",
    );
    let unrar_validation_failure = fake_executable(
        directory.path(),
        "unrar-validation-failure",
        "#!/bin/sh\nif [ \"$1\" = t ]; then printf 'synthetic validation failure stdout\\n'; printf 'synthetic validation failure stderr\\n' >&2; exit 5; fi\nexit 64\n",
    );
    let unrar_listing_failure = fake_executable(
        directory.path(),
        "unrar-listing-failure",
        "#!/bin/sh\nif [ \"$1\" = t ]; then exit 0; fi\nif [ \"$1\" = lb ]; then printf 'synthetic RAR listing failure stdout\\n'; printf 'synthetic RAR listing failure stderr\\n' >&2; exit 9; fi\nexit 64\n",
    );
    let source = directory.path().join("synthetic-archive.rar");
    fs::write(&source, b"synthetic archive marker").expect("archivio sintetico");
    let targets =
        ["7z-success", "rar-success", "rar-failure"].map(|name| directory.path().join(name));
    for target in &targets {
        fs::create_dir_all(target).expect("target sintetico");
    }

    let trace_directory = directory.path().join("process-boundary-trace");
    let (session, log_path) =
        Session::create_in_directory_with_level(&trace_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let outcomes = session.scoped(|| {
        let seven_zip_success = extract_7z_external_fallback(
            &source,
            &targets[0],
            &seven_zip_success,
            "synthetic Rust decoder failure",
        );
        let seven_zip_failure = extract_7z_external_fallback(
            &source,
            &targets[0],
            &seven_zip_failure,
            "synthetic Rust decoder failure",
        );
        let rar_success = extract_rar_with_program(&source, &targets[1], &unrar_success);
        let rar_validation_failure =
            extract_rar_with_program(&source, &targets[2], &unrar_validation_failure);
        let rar_listing_failure =
            extract_rar_with_program(&source, &targets[2], &unrar_listing_failure);
        (
            seven_zip_success,
            seven_zip_failure,
            rar_success,
            rar_validation_failure,
            rar_listing_failure,
        )
    });
    assert!(outcomes.0.is_ok());
    assert!(outcomes.1.is_err());
    assert!(outcomes.2.is_ok());
    assert!(outcomes.3.is_err());
    assert!(outcomes.4.is_err());
    assert_eq!(
        fs::read(targets[0].join("report.txt")).expect("membro 7z fallback"),
        b"Synthetic 7z fallback member"
    );
    assert_eq!(
        fs::read(targets[1].join("report.txt")).expect("membro RAR"),
        b"Synthetic RAR member"
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log processi Trace sintetici");
    assert!(!log.contains("synthetic-process-secret"));
    assert!(log.contains("synthetic 7z fallback stdout failure"));
    assert!(log.contains("synthetic RAR listing failure stdout"));
    assert!(!log.contains("synthetic unrar validation stdout"));
    assert!(!log.contains("synthetic unrar validation stderr"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON"))
        .collect();
    let output_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "containers::run_archive_process_output"
        })
        .collect();
    assert_eq!(output_entries.len(), 4);
    let output_codes: Vec<_> = output_entries
        .iter()
        .map(|entry| {
            let arguments = entry["arguments"].as_array().unwrap();
            let strategy = arguments[0]["content"]["value"].as_str().unwrap();
            let argv = arguments[2]["content"]["value"].as_array().unwrap();
            assert_eq!(arguments[3]["content"]["value"], true);
            assert_eq!(arguments[4]["content"]["value"], false);
            if strategy == "7z_rust_fallback_listing" {
                assert_eq!(&argv[..3], ["l", "-slt", "-p-"]);
            } else {
                assert_eq!(strategy, "rar_listing");
                assert_eq!(&argv[..2], ["lb", "-p-"]);
            }
            assert_eq!(
                argv.last().unwrap()["value"]["value"],
                source.to_string_lossy().as_ref()
            );
            let call_id = entry["call_id"].as_u64().unwrap();
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "containers::run_archive_process_output"
                        && record["call_id"] == call_id
                })
                .expect("uscita listing correlata");
            assert_eq!(exit["outcome"], "returned");
            assert_eq!(
                exit["result"]["value"]["stderr"]["reason"],
                "external_component"
            );
            assert_eq!(exit["result"]["value"]["stdout"]["kind"], "data");
            exit["result"]["value"]["code"].as_i64().unwrap()
        })
        .collect();
    assert_eq!(output_codes, [0, 7, 0, 9]);

    let status_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "containers::run_archive_process_status"
        })
        .collect();
    assert_eq!(status_entries.len(), 3);
    let status_codes: Vec<_> = status_entries
        .iter()
        .map(|entry| {
            let arguments = entry["arguments"].as_array().unwrap();
            assert_eq!(arguments[0]["content"]["value"], "rar_validation");
            assert_eq!(
                &arguments[2]["content"]["value"].as_array().unwrap()[..2],
                ["t", "-p-"]
            );
            assert_eq!(
                arguments[2]["content"]["value"]
                    .as_array()
                    .unwrap()
                    .last()
                    .unwrap()["value"]["value"],
                source.to_string_lossy().as_ref()
            );
            assert_eq!(arguments[3]["content"]["value"], false);
            assert_eq!(arguments[4]["content"]["value"], false);
            let call_id = entry["call_id"].as_u64().unwrap();
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "containers::run_archive_process_status"
                        && record["call_id"] == call_id
                })
                .expect("uscita validation correlata");
            assert_eq!(
                exit["result"]["value"]["stdout"]["reason"],
                "external_component"
            );
            assert_eq!(
                exit["result"]["value"]["stderr"]["reason"],
                "external_component"
            );
            exit["result"]["value"]["code"].as_i64().unwrap()
        })
        .collect();
    assert_eq!(status_codes, [0, 5, 0]);

    let events_directory = directory.path().join("process-boundary-events");
    let (events, events_path) =
        Session::create_in_directory_with_level(&events_directory, Component::Core, Level::Events)
            .expect("sessione Events sintetica");
    let events_result =
        events.scoped(|| extract_rar_with_program(&source, &targets[1], &unrar_success));
    assert!(events_result.is_ok());
    drop(events);
    let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!events_log.contains("function_enter"));
    assert!(!events_log.contains("synthetic unrar listing stderr"));
    assert!(!events_log.contains("Synthetic RAR member"));
}

#[cfg(target_os = "linux")]
#[test]
fn external_container_helpers_trace_arguments_results_and_boundaries() {
    let directory = TestDirectory::new();
    let seven_zip = fake_executable(
        directory.path(),
        "7z-trace",
        "#!/bin/sh\nif [ \"$1\" = l ]; then printf 'header\\n----------\\nPath = report.txt\\n'; exit 0; fi\nif [ \"$1\" = x ]; then printf 'Synthetic member'; exit 0; fi\nexit 64\n",
    );
    let unrar = fake_executable(
        directory.path(),
        "unrar-trace",
        "#!/bin/sh\ncase \"$1\" in\nt) exit 0 ;;\nlb) printf 'report.txt\\n'; exit 0 ;;\np) printf 'Synthetic member'; exit 0 ;;\nesac\nexit 64\n",
    );
    let source = directory.path().join("synthetic-container.img");
    fs::write(&source, b"synthetic container marker").expect("contenitore sintetico");
    let targets = ["seven", "rar", "image"].map(|name| directory.path().join(name));
    for target in &targets {
        fs::create_dir_all(target).expect("target sintetico");
    }

    let trace_directory = directory.path().join("external-helper-trace");
    let (session, log_path) =
        Session::create_in_directory_with_level(&trace_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let outcomes = session.scoped(|| {
        let seven = extract_7z_external_fallback(
            &source,
            &targets[0],
            &seven_zip,
            "api_key=synthetic-rust-error-secret",
        );
        let rar = extract_rar_with_program(&source, &targets[1], &unrar);
        let image =
            extract_disk_image_with_programs(&source, &targets[2], Some(seven_zip.clone()), || {
                None
            });
        (seven, rar, image)
    });
    assert!(outcomes.0.is_ok());
    assert!(outcomes.1.is_ok());
    assert!(outcomes.2.is_ok());
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains("synthetic-rust-error-secret"));
    for (function, program) in [
        (
            "containers::extract_7z_external_fallback",
            seven_zip.as_path(),
        ),
        ("containers::extract_rar_with_program", unrar.as_path()),
        (
            "containers::extract_disk_image_with_programs",
            seven_zip.as_path(),
        ),
    ] {
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        let entry = records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .expect("ingresso helper tracciato");
        let arguments = entry["arguments"].as_array().expect("argomenti trace");
        let named = |name: &str| {
            arguments
                .iter()
                .find(|argument| argument["name"] == name)
                .unwrap_or_else(|| panic!("argomento {name} mancante per {function}"))
        };
        assert_eq!(
            named("source")["content"]["value"]["value"],
            source.to_string_lossy().as_ref()
        );
        let program_field = if function == "containers::extract_disk_image_with_programs" {
            "seven_zip_program"
        } else {
            "program"
        };
        assert_eq!(
            named(program_field)
                .get("content")
                .and_then(|value| value.get("value"))
                .and_then(|value| value.get("value")),
            Some(&json!(program.to_string_lossy().as_ref()))
        );
        assert_eq!(
            named("archive_password")["content"]["reason"],
            "external_component"
        );
        assert_eq!(
            named("member_contents")["content"]["reason"],
            "external_component"
        );
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == entry["call_id"]
            })
            .expect("uscita helper correlata");
        assert_eq!(exit["outcome"], "returned");
        assert_eq!(exit["result"]["value"], "succeeded");
    }
    assert!(log.contains("secret_omitted"));
}

#[test]
fn recursively_stages_nested_disk_image_members() {
    if !command_available("7zz") && !command_available("7z") {
        return;
    }
    let directory = TestDirectory::new();
    let person = person(directory.path());
    let nested_source = directory.path().join("nested-image");
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::create_dir_all(nested_source.join("DICOM")).expect("directory DICOM sintetica");
    let mut dicom = vec![0; 128];
    dicom.extend_from_slice(b"DICM");
    fs::write(nested_source.join("DICOM/IM000001.dcm"), dicom).expect("DICOM sintetico");
    let nested_image = directory.path().join("study-image.iso");
    sevenz_rust2::compress_to_path(&nested_source, &nested_image)
        .expect("contenitore 7z sintetico con suffisso ISO");
    write_zip(
        &person.source_documents.join("study.zip"),
        &[(
            "Study.iso",
            &fs::read(nested_image).expect("immagine sintetica"),
        )],
    );

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging annidato ZIP e immagine");

    assert_eq!(result.warning_messages, Vec::<String>::new());
    assert_eq!(result.documents.len(), 2);
    assert_eq!(
        result.documents[0].internal_path.as_deref(),
        Some("Study.iso")
    );
    assert_eq!(
        result.documents[1].internal_path.as_deref(),
        Some("DICOM/IM000001.dcm")
    );
    assert_eq!(result.documents[1].kind, "dicom_file");
}

#[test]
fn invalid_rar_is_reported_without_aborting_the_manifest() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(person.source_documents.join("broken.rar"), b"not a RAR")
        .expect("contenitore RAR corrotto sintetico");

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("warning RAR non fatale");

    assert!(result.documents.is_empty());
    assert!(result.members.is_empty());
    assert_eq!(result.warning_messages.len(), 1);
}

#[test]
fn stages_rar_members_through_stdout_without_using_archive_paths() {
    if !command_available("unrar") {
        return;
    }
    let Some(rar) = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|directory| directory.join(if cfg!(windows) { "rar.exe" } else { "rar" }))
            .find(|candidate| candidate.is_file())
    }) else {
        return;
    };
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let input = directory.path().join("rar-input.txt");
    fs::write(&input, b"Synthetic RAR report").expect("membro RAR sintetico");
    let archive = person.source_documents.join("records.rar");
    let created = std::process::Command::new(rar)
        .args(["a", "-idq"])
        .arg(&archive)
        .arg(&input)
        .output()
        .expect("creazione RAR sintetico");
    assert!(
        created.status.success(),
        "RAR sintetico: {:?}",
        created.status
    );

    let result = stage_container_documents(&person, &source_inventory(&person))
        .expect("staging RAR sintetico");

    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        fs::read(&result.documents[0].path).expect("membro RAR estratto"),
        b"Synthetic RAR report"
    );
}

#[test]
fn member_paths_reject_posix_and_windows_traversal() {
    let root = Path::new("/staging/container");
    for name in [
        "/etc/passwd",
        "../../escape.txt",
        "..\\..\\escape.txt",
        "C:\\outside\\file.txt",
        "D:/outside.txt",
    ] {
        assert!(safe_member_path(root, name).is_err(), "{name}");
    }
    assert!(safe_member_path(root, "reports/file.txt").is_ok());
    if cfg!(windows) {
        for name in ["CON", "NUL.txt", "COM1.log", "report:stream", "trailing. "] {
            assert!(safe_member_path(root, name).is_err(), "{name}");
        }
    }
    assert!(is_container_path(Path::new("case.TAR.XZ")));
    assert!(is_container_path(Path::new("nested.ISO")));
    assert!(!is_container_path(Path::new("document.pdf")));
}

#[test]
fn corrupt_archive_emits_warning_and_still_writes_empty_manifest() {
    let directory = TestDirectory::new();
    let person = person(directory.path());
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(person.source_documents.join("broken.zip"), b"not a ZIP")
        .expect("contenitore corrotto sintetico");

    let result =
        stage_container_documents(&person, &source_inventory(&person)).expect("warning non fatale");

    assert!(result.documents.is_empty());
    assert!(result.members.is_empty());
    assert_eq!(result.warning_messages.len(), 1);
    assert!(result.manifest.is_file());
}

#[test]
fn structured_catalog_covers_production_ids_and_preserves_opaque_arguments() {
    use crate::operation::{ErrorCode, OperationError, OperationLocale};
    use regex::Regex;
    use std::collections::BTreeSet;

    let source = include_str!("../containers.rs");
    // Filesystem tuples have an additional legacy prefix before the two templates.
    let declarations = Regex::new(
        r#"(?s)\"(containers\.[a-z_.]+)\"\s*,\s*(?:\"(?:\\.|[^\"\\])*\"\s*,\s*)?\"((?:\\.|[^\"\\])*)\"\s*,\s*\"((?:\\.|[^\"\\])*)\""#,
    )
    .unwrap();
    let placeholders = Regex::new(r"\{([a-z_]+)\}").unwrap();
    let names = |template: &str| {
        placeholders
            .captures_iter(template)
            .map(|capture| capture[1].to_owned())
            .collect::<BTreeSet<_>>()
    };
    let mut ids = BTreeSet::new();
    for declaration in declarations.captures_iter(source) {
        let id = declaration.get(1).unwrap().as_str();
        let italian = declaration.get(2).unwrap().as_str();
        let french = declaration.get(3).unwrap().as_str();
        ids.insert(id);
        let template = super::localization::message(id, italian, french);
        let mut message = template.clone();
        let mut arguments = Vec::new();
        for capture in placeholders.captures_iter(italian) {
            let name = capture.get(1).unwrap().as_str();
            let value = format!("synthetic-private-{name}-{{cause}}-{{opaque}}");
            message = message.with_argument(name, value.clone());
            arguments.push((name, value));
        }
        let error = OperationError::new_secret(ErrorCode::Configuration, "original diagnostic")
            .with_localized_message(message);
        let original_trace = error.trace_message_projection().to_json();
        for locale in [
            OperationLocale::ITALIAN,
            OperationLocale::FRENCH,
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let localized_template = template.render_for(locale).unwrap();
            assert_eq!(
                names(&localized_template),
                names(italian),
                "{id}, {locale:?}"
            );
            if locale != OperationLocale::ITALIAN {
                assert_ne!(
                    localized_template, italian,
                    "Italian fallback for {id}, {locale:?}"
                );
            }
            let rendered = error.localized_message(locale).unwrap();
            for (name, value) in &arguments {
                assert!(rendered.contains(value), "lost {name} for {id}, {locale:?}");
            }
            assert_eq!(error.message(), "original diagnostic");
            assert_eq!(error.trace_message_projection().to_json(), original_trace);
        }
    }
    assert_eq!(ids.len(), 11, "review structured containers inventory");
    let id_pattern = Regex::new(r#"\"(containers\.[a-z_.]+)\""#).unwrap();
    let catalog_ids = id_pattern
        .captures_iter(include_str!("localization.rs"))
        .map(|capture| capture.get(1).unwrap().as_str())
        .collect::<BTreeSet<_>>();
    let production_ids = id_pattern
        .captures_iter(source)
        .map(|capture| capture.get(1).unwrap().as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids, production_ids, "every production ID must be tested");
    assert_eq!(
        ids, catalog_ids,
        "production and translated catalog must agree"
    );
}
