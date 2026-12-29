//! Fixture sintetiche per catalogazione e anteprime DICOM.

use super::{
    DicomStudy, catalog_dicom_studies, coalesce_and_link, generate_dicom_previews,
    prepare_dicom_media, trace_studies,
};
use crate::config::{IngestionConfig, PersonConfig, SearchConfig, UiConfig};
use crate::logging::{Component, Level, Session, TraceValue};
use crate::metadata::DocumentRecord;
use crate::operation::OperationLocale;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[test]
fn dicom_filesystem_error_localizes_context_and_preserves_legacy_values() {
    use crate::logging::trace_sensitive_text;

    let temp = TempDir::new();
    let path = temp.path().join("synthetic-private-output");
    let cause = "SYNTHETIC_IO_CAUSE";
    let error = super::filesystem_error(
        super::DicomFilesystemError::WriteManifest,
        &path,
        std::io::Error::other(cause),
    );
    let legacy = format!(
        "impossibile scrivere il manifest: {}: {cause}",
        path.display()
    );

    assert_eq!(error.message(), legacy);
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("dicom.filesystem.write_manifest")
    );
    assert_eq!(
        error.localized_message(OperationLocale::ITALIAN).as_deref(),
        Some(legacy.as_str())
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some(
            format!(
                "impossible d'écrire le manifeste : {} : {cause}",
                path.display()
            )
            .as_str()
        )
    );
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
}

#[test]
fn dicom_unsupported_output_type_has_localized_descriptor() {
    let temp = TempDir::new();
    let path = temp.path().join("synthetic-private-output");
    let error = super::unsupported_output_type_error(&path);

    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("dicom.output.unsupported_kind")
    );
    assert_eq!(
        error.localized_message(OperationLocale::ITALIAN).as_deref(),
        Some(error.message())
    );
    assert!(error.message().contains(&path.display().to_string()));
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("message français");
    assert!(french.starts_with("type de sortie non pris en charge : "));
    assert!(french.contains(&path.display().to_string()));
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let rendered = error.localized_message(locale).unwrap();
        assert_ne!(rendered, error.message(), "{locale:?}");
        assert!(rendered.contains(&path.display().to_string()));
    }
}

struct TempDir(PathBuf);

/// Gestisce la directory temporanea condivisa dalle fixture DICOM.
impl TempDir {
    fn new() -> Self {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("sanikey-dicom-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).expect("directory temporanea");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Rimuove i file temporanei al termine del test.
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn preserve_interop_fixture(name: &str, source: &Path) {
    let Some(root) = std::env::var_os("SANIKEY_DICOM_INTEROP_FIXTURE_DIR") else {
        return;
    };
    let root = PathBuf::from(root);
    if source.is_dir() {
        let destination = root.join(name);
        fs::create_dir_all(&destination).expect("directory fixture interoperabilità");
        for entry in fs::read_dir(source).expect("lettura fixture interoperabilità") {
            let entry = entry.expect("entry fixture interoperabilità");
            let path = entry.path();
            let filename = entry.file_name();
            if entry
                .file_type()
                .expect("tipo fixture interoperabilità")
                .is_dir()
            {
                preserve_interop_directory(&path, &destination.join(filename));
            } else if path.is_file() {
                fs::copy(&path, destination.join(filename))
                    .expect("copia fixture interoperabilità");
            }
        }
    } else {
        fs::create_dir_all(&root).expect("directory fixture interoperabilità");
        fs::copy(source, root.join(name)).expect("copia fixture interoperabilità");
    }
}

fn preserve_interop_directory(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("directory fixture interoperabilità");
    for entry in fs::read_dir(source).expect("lettura fixture interoperabilità") {
        let entry = entry.expect("entry fixture interoperabilità");
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if entry
            .file_type()
            .expect("tipo fixture interoperabilità")
            .is_dir()
        {
            preserve_interop_directory(&path, &target);
        } else if path.is_file() {
            fs::copy(&path, target).expect("copia fixture interoperabilità");
        }
    }
}

fn person(root: &Path) -> PersonConfig {
    PersonConfig {
        id: "persona-test".to_owned(),
        display_name: "Persona di test".to_owned(),
        source_documents: root.join("source"),
        metadata_directory: root.join("metadata"),
        local_build: root.join("build"),
        usb_uuid: String::new(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn document(path: PathBuf, kind: &str, id: &str, container_id: Option<&str>) -> DocumentRecord {
    DocumentRecord {
        document_id: id.to_owned(),
        patient_id: "persona-test".to_owned(),
        path,
        title: "DICOM sintetico".to_owned(),
        category: "uncategorized".to_owned(),
        kind: kind.to_owned(),
        sha256: id.to_owned(),
        date: None,
        series: None,
        tags: Vec::new(),
        origin: if container_id.is_some() {
            "container"
        } else {
            "source"
        }
        .to_owned(),
        container_id: container_id.map(str::to_owned),
        internal_path: None,
    }
}

fn dicom_file(path: &Path, uid: Option<&str>, date: Option<&str>, description: Option<&str>) {
    let mut dataset = Vec::new();
    if let Some(date) = date {
        element(&mut dataset, (0x0008, 0x0020), "DA", date.as_bytes());
    }
    if let Some(description) = description {
        element(&mut dataset, (0x0008, 0x1030), "LO", description.as_bytes());
    }
    if let Some(uid) = uid {
        element(&mut dataset, (0x0020, 0x000d), "UI", uid.as_bytes());
    }
    write_dicom(path, dataset);
}

fn dicom_image(path: &Path) {
    let mut dataset = Vec::new();
    element(
        &mut dataset,
        (0x0008, 0x0016),
        "UI",
        b"1.2.840.10008.5.1.4.1.1.2",
    );
    element(
        &mut dataset,
        (0x0008, 0x0018),
        "UI",
        b"1.2.826.0.1.3680043.10.999.2",
    );
    element(&mut dataset, (0x0008, 0x0020), "DA", b"20260102");
    element(&mut dataset, (0x0008, 0x0030), "TM", b"000000");
    element(&mut dataset, (0x0008, 0x0060), "CS", b"CT");
    element(&mut dataset, (0x0010, 0x0010), "PN", b"SYNTHETIC^PATIENT");
    element(&mut dataset, (0x0010, 0x0020), "LO", b"synthetic-patient");
    element(
        &mut dataset,
        (0x0020, 0x000d),
        "UI",
        b"1.2.826.0.1.3680043.10.999.3",
    );
    element(
        &mut dataset,
        (0x0020, 0x000e),
        "UI",
        b"1.2.826.0.1.3680043.10.999.4",
    );
    element(&mut dataset, (0x0020, 0x0010), "SH", b"1");
    element(&mut dataset, (0x0020, 0x0011), "IS", b"1");
    element(&mut dataset, (0x0020, 0x0013), "IS", b"1");
    element(&mut dataset, (0x0028, 0x0002), "US", &1_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0004), "CS", b"MONOCHROME2");
    element(&mut dataset, (0x0028, 0x0010), "US", &2_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0011), "US", &2_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0100), "US", &8_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0101), "US", &8_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0102), "US", &7_u16.to_le_bytes());
    element(&mut dataset, (0x0028, 0x0103), "US", &0_u16.to_le_bytes());
    element(&mut dataset, (0x7fe0, 0x0010), "OW", &[0, 64, 128, 255]);
    write_dicom_with_meta(
        path,
        dataset,
        "1.2.840.10008.5.1.4.1.1.2",
        "1.2.826.0.1.3680043.10.999.2",
    );
}

fn dicomdir(path: &Path, records: &[(&str, &str, &str)]) {
    let mut sequence = Vec::new();
    for (uid, date, description) in records {
        let mut item = Vec::new();
        element(&mut item, (0x0004, 0x1430), "CS", b"STUDY");
        element(&mut item, (0x0008, 0x0020), "DA", date.as_bytes());
        element(&mut item, (0x0008, 0x1030), "LO", description.as_bytes());
        element(&mut item, (0x0020, 0x000d), "UI", uid.as_bytes());
        sequence.extend_from_slice(&[0xfe, 0xff, 0x00, 0xe0]);
        sequence.extend_from_slice(&(item.len() as u32).to_le_bytes());
        sequence.extend_from_slice(&item);
    }
    let mut dataset = Vec::new();
    dataset.extend_from_slice(&[0x04, 0x00, 0x20, 0x12]);
    dataset.extend_from_slice(b"SQ\0\0");
    dataset.extend_from_slice(&(sequence.len() as u32).to_le_bytes());
    dataset.extend_from_slice(&sequence);
    write_dicom(path, dataset);
}

fn dicom_encapsulated_document_without_mime_type(path: &Path) {
    let mut dataset = Vec::new();
    element(
        &mut dataset,
        (0x0008, 0x0016),
        "UI",
        b"1.2.840.10008.5.1.4.1.1.104.1",
    );
    element(
        &mut dataset,
        (0x0008, 0x0018),
        "UI",
        b"1.2.826.0.1.3680043.10.999.2",
    );
    element(&mut dataset, (0x0008, 0x0020), "DA", b"20260102");
    element(&mut dataset, (0x0008, 0x0030), "TM", b"000000");
    element(&mut dataset, (0x0010, 0x0010), "PN", b"SYNTHETIC^PATIENT");
    element(&mut dataset, (0x0010, 0x0020), "LO", b"synthetic-patient");
    element(
        &mut dataset,
        (0x0020, 0x000d),
        "UI",
        b"1.2.826.0.1.3680043.10.999.3",
    );
    element(
        &mut dataset,
        (0x0020, 0x000e),
        "UI",
        b"1.2.826.0.1.3680043.10.999.4",
    );
    element(&mut dataset, (0x0020, 0x0010), "SH", b"1");
    element(&mut dataset, (0x0020, 0x0011), "IS", b"1");
    element(&mut dataset, (0x0020, 0x0013), "IS", b"1");
    write_dicom_with_meta(
        path,
        dataset,
        "1.2.840.10008.5.1.4.1.1.104.1",
        "1.2.826.0.1.3680043.10.999.2",
    );
}

fn dicom_verified_sr_without_verification_datetime(path: &Path) {
    const SOP_CLASS_UID: &str = "1.2.840.10008.5.1.4.1.1.88.11";
    const SOP_INSTANCE_UID: &str = "1.2.826.0.1.3680043.10.999.2";
    let mut concept = Vec::new();
    element(&mut concept, (0x0008, 0x0100), "SH", b"113000");
    element(&mut concept, (0x0008, 0x0102), "SH", b"DCM");
    element(&mut concept, (0x0008, 0x0104), "LO", b"Summary");
    let mut sequence = vec![0xfe, 0xff, 0x00, 0xe0];
    sequence.extend_from_slice(&(concept.len() as u32).to_le_bytes());
    sequence.extend_from_slice(&concept);

    let mut dataset = Vec::new();
    element(
        &mut dataset,
        (0x0008, 0x0016),
        "UI",
        SOP_CLASS_UID.as_bytes(),
    );
    element(
        &mut dataset,
        (0x0008, 0x0018),
        "UI",
        SOP_INSTANCE_UID.as_bytes(),
    );
    element(&mut dataset, (0x0008, 0x0020), "DA", b"20260102");
    element(&mut dataset, (0x0008, 0x0030), "TM", b"000000");
    element(&mut dataset, (0x0008, 0x0060), "CS", b"SR");
    element(&mut dataset, (0x0008, 0x0023), "DA", b"20260102");
    element(&mut dataset, (0x0008, 0x0033), "TM", b"000000");
    element(&mut dataset, (0x0010, 0x0010), "PN", b"SYNTHETIC^PATIENT");
    element(&mut dataset, (0x0010, 0x0020), "LO", b"synthetic-patient");
    element(
        &mut dataset,
        (0x0020, 0x000d),
        "UI",
        b"1.2.826.0.1.3680043.10.999.3",
    );
    element(
        &mut dataset,
        (0x0020, 0x000e),
        "UI",
        b"1.2.826.0.1.3680043.10.999.4",
    );
    element(&mut dataset, (0x0020, 0x0010), "SH", b"1");
    element(&mut dataset, (0x0020, 0x0011), "IS", b"1");
    element(&mut dataset, (0x0020, 0x0013), "IS", b"1");
    element(&mut dataset, (0x0040, 0xa491), "CS", b"COMPLETE");
    element(&mut dataset, (0x0040, 0xa493), "CS", b"VERIFIED");
    element(&mut dataset, (0x0040, 0xa043), "SQ", &sequence);
    write_dicom_with_meta(path, dataset, SOP_CLASS_UID, SOP_INSTANCE_UID);
}

fn dicomdir_with_image_reference(path: &Path, referenced_file_id: &str) {
    let mut item = Vec::new();
    element(&mut item, (0x0004, 0x1430), "CS", b"IMAGE");
    element(
        &mut item,
        (0x0004, 0x1500),
        "CS",
        referenced_file_id.as_bytes(),
    );
    let mut sequence = vec![0xfe, 0xff, 0x00, 0xe0];
    sequence.extend_from_slice(&(item.len() as u32).to_le_bytes());
    sequence.extend_from_slice(&item);

    let mut dataset = Vec::new();
    dataset.extend_from_slice(&[0x04, 0x00, 0x20, 0x12]);
    dataset.extend_from_slice(b"SQ\0\0");
    dataset.extend_from_slice(&(sequence.len() as u32).to_le_bytes());
    dataset.extend_from_slice(&sequence);
    write_dicom(path, dataset);
}

fn write_dicom(path: &Path, dataset: Vec<u8>) {
    write_dicom_with_meta(
        path,
        dataset,
        "1.2.840.10008.1.3.10",
        "1.2.826.0.1.3680043.10.999.1",
    );
}

fn write_dicom_with_meta(path: &Path, dataset: Vec<u8>, sop_class: &str, sop_instance: &str) {
    let mut meta = Vec::new();
    element(&mut meta, (0x0002, 0x0001), "OB", &[0, 1]);
    element(&mut meta, (0x0002, 0x0002), "UI", sop_class.as_bytes());
    element(&mut meta, (0x0002, 0x0003), "UI", sop_instance.as_bytes());
    element(&mut meta, (0x0002, 0x0010), "UI", b"1.2.840.10008.1.2.1");
    element(
        &mut meta,
        (0x0002, 0x0012),
        "UI",
        b"1.2.826.0.1.3680043.10.999",
    );
    let mut bytes = vec![0; 128];
    bytes.extend_from_slice(b"DICM");
    element(
        &mut bytes,
        (0x0002, 0x0000),
        "UL",
        &(meta.len() as u32).to_le_bytes(),
    );
    bytes.extend_from_slice(&meta);
    bytes.extend_from_slice(&dataset);
    fs::write(path, bytes).expect("scrittura DICOM sintetico");
}

fn element(output: &mut Vec<u8>, tag: (u16, u16), vr: &str, value: &[u8]) {
    let mut value = value.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(if vr == "UI" { 0 } else { b' ' });
    }
    output.extend_from_slice(&tag.0.to_le_bytes());
    output.extend_from_slice(&tag.1.to_le_bytes());
    output.extend_from_slice(vr.as_bytes());
    if matches!(vr, "OB" | "OW" | "SQ" | "UN" | "UT") {
        output.extend_from_slice(&[0, 0]);
        output.extend_from_slice(&(value.len() as u32).to_le_bytes());
    } else {
        output.extend_from_slice(&(value.len() as u16).to_le_bytes());
    }
    output.extend_from_slice(&value);
}

fn remove_short_explicit_vr_element(path: &Path, tag: (u16, u16)) {
    let mut bytes = fs::read(path).expect("lettura DICOM sintetico");
    let needle = [
        tag.0.to_le_bytes()[0],
        tag.0.to_le_bytes()[1],
        tag.1.to_le_bytes()[0],
        tag.1.to_le_bytes()[1],
    ];
    let start = bytes
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("elemento esplicito presente");
    let value_length = u16::from_le_bytes([bytes[start + 6], bytes[start + 7]]) as usize;
    bytes.drain(start..start + 8 + value_length);
    fs::write(path, bytes).expect("aggiornamento DICOM sintetico");
}

fn studies(root: &Path, documents: &[DocumentRecord]) -> Vec<DicomStudy> {
    catalog_dicom_studies(&person(root), documents)
}

fn traced<R>(directory: &TempDir, operation: impl FnOnce() -> R) -> (R, String, Vec<Value>) {
    static NEXT_TRACE: AtomicU64 = AtomicU64::new(0);
    let logs = directory.path().join(format!(
        "logs-{}",
        NEXT_TRACE.fetch_add(1, Ordering::Relaxed)
    ));
    let (session, path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let result = session.scoped(operation);
    session.finish(Component::Core).expect("chiusura Trace");
    let contents = fs::read_to_string(path).expect("log Trace sintetico");
    let records = contents
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
        .collect();
    (result, contents, records)
}

fn logical_parent_call_id(records: &[Value], parent_call_id: Option<u64>) -> Option<u64> {
    let mut parent = parent_call_id;
    while let Some(call_id) = parent {
        let Some(entry) = records.iter().find(|record| {
            record["type"] == "function_enter" && record["call_id"].as_u64() == Some(call_id)
        }) else {
            break;
        };
        if entry["function"] != "dicom::run_dicom_body" {
            break;
        }
        parent = entry["parent_call_id"].as_u64();
    }
    parent
}

fn function_span(records: &[Value], function: &str) -> (Value, Value) {
    let enters: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(enters.len(), 1, "ingresso univoco di {function}");
    let mut enter = enters[0].clone();
    let call_id = enter["call_id"]
        .as_u64()
        .unwrap_or_else(|| panic!("call_id ingresso non numerico: {function}"));
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "uscita correlata di {function}");
    let mut exit = exits[0].clone();
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    enter["parent_call_id"] =
        logical_parent_call_id(records, enter["parent_call_id"].as_u64()).into();
    exit["parent_call_id"] =
        logical_parent_call_id(records, exit["parent_call_id"].as_u64()).into();
    (enter, exit)
}

fn function_span_for_path(
    records: &[Value],
    function: &str,
    argument_name: &str,
    path: &Path,
) -> (Value, Value) {
    let path_value = TraceValue::path(path).to_json();
    let enters: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["arguments"].as_array().is_some_and(|arguments| {
                    arguments.iter().any(|argument| {
                        argument["name"] == argument_name && argument["content"] == path_value
                    })
                })
        })
        .collect();
    assert_eq!(
        enters.len(),
        1,
        "ingresso univoco di {function} per {}",
        path.display()
    );
    let mut enter = enters[0].clone();
    let call_id = enter["call_id"]
        .as_u64()
        .unwrap_or_else(|| panic!("call_id ingresso non numerico: {function}"));
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "uscita correlata di {function}#{call_id}");
    let mut exit = exits[0].clone();
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    enter["parent_call_id"] =
        logical_parent_call_id(records, enter["parent_call_id"].as_u64()).into();
    exit["parent_call_id"] =
        logical_parent_call_id(records, exit["parent_call_id"].as_u64()).into();
    (enter, exit)
}

fn assert_path_content(content: &Value, path: &Path) {
    assert_eq!(content["kind"], "data");
    assert_eq!(content["value"]["encoding"], "utf8");
    assert_eq!(
        content["value"]["value"],
        path.to_str().expect("percorso sintetico UTF-8")
    );
}

#[test]
fn catalog_groups_instances_by_uid_and_keeps_sorted_provenance() {
    let temp = TempDir::new();
    let one = temp.path().join("z.dcm");
    let two = temp.path().join("a.dcm");
    dicom_file(&one, Some("1.2.3"), Some("20260102"), Some("Studio"));
    dicom_file(&two, Some("1.2.3"), Some("20260102"), Some("Studio"));

    let result = studies(
        temp.path(),
        &[
            document(one, "dicom_file", "id-z", None),
            document(two.clone(), "dicom_file", "id-a", None),
        ],
    );

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].support_kind, "dicom_study");
    assert_eq!(result[0].study_instance_uid.as_deref(), Some("1.2.3"));
    assert_eq!(result[0].study_date.as_deref(), Some("2026-01-02"));
    assert_eq!(result[0].study_description.as_deref(), Some("Studio"));
    assert_eq!(result[0].instance_count, 2);
    assert_eq!(
        result[0].support_paths,
        vec![two, temp.path().join("z.dcm")]
    );
}

#[test]
fn catalog_keeps_distinct_and_uid_less_instances_as_separate_records() {
    let temp = TempDir::new();
    let first = temp.path().join("first.dcm");
    let second = temp.path().join("second.dcm");
    dicom_file(&first, Some("1.2.3"), None, None);
    dicom_file(&second, None, None, None);

    let result = studies(
        temp.path(),
        &[
            document(first, "dicom_file", "id-1", None),
            document(second, "dicom_file", "id-2", None),
        ],
    );

    assert_eq!(result.len(), 2);
    assert!(
        result
            .iter()
            .any(|study| study.study_instance_uid.as_deref() == Some("1.2.3"))
    );
    assert!(
        result
            .iter()
            .any(|study| study.warnings.iter().any(|warning| warning.contains("UID")))
    );
}

#[test]
fn catalog_reads_dicomdir_and_prefers_instances_when_coalescing_uid() {
    let temp = TempDir::new();
    let directory = temp.path().join("DICOMDIR");
    let instance = temp.path().join("instance.dcm");
    dicomdir(
        &directory,
        &[
            ("1.2.3", "20260102", "Dal DICOMDIR"),
            ("1.2.3", "20260102", "Duplicato"),
            ("1.2.4", "20260103", "Secondo studio"),
        ],
    );
    dicom_file(
        &instance,
        Some("1.2.3"),
        Some("20260102"),
        Some("Dall'istanza"),
    );

    let result = studies(
        temp.path(),
        &[
            document(directory, "binary", "id-dir", None),
            document(instance.clone(), "dicom_file", "id-instance", None),
        ],
    );

    assert_eq!(result.len(), 2);
    let merged = result
        .iter()
        .find(|study| study.study_instance_uid.as_deref() == Some("1.2.3"))
        .unwrap();
    assert_eq!(merged.support_kind, "dicom_study");
    assert_eq!(merged.instance_count, 1);
    assert_eq!(merged.support_paths, vec![instance]);
    assert!(
        result
            .iter()
            .any(|study| study.study_instance_uid.as_deref() == Some("1.2.4"))
    );
}

#[test]
fn coalesce_trace_captures_merged_values_and_append_unique_calls() {
    use crate::logging::trace_sensitive_text;

    let temp = TempDir::new();
    let support_a = temp.path().join("a.dcm");
    let support_shared = temp.path().join("shared.dcm");
    let support_b = temp.path().join("b.dcm");
    let viewer_shared = temp.path().join("viewer-shared");
    let viewer_b = temp.path().join("viewer-b");
    let warning_a = "api_key=synthetic-append-unique-secret".to_owned();
    let warning_shared = "warning-shared".to_owned();
    let warning_b = "warning-b".to_owned();

    #[cfg(unix)]
    let viewer_a = {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        temp.path()
            .join(OsString::from_vec(b"viewer-\xff".to_vec()))
    };
    #[cfg(not(unix))]
    let viewer_a = temp.path().join("viewer-a");

    let input = vec![
        DicomStudy {
            study_id: "same-study".to_owned(),
            patient_id: "synthetic-patient".to_owned(),
            support_path: support_a.clone(),
            support_kind: "dicom_study".to_owned(),
            extracted_path: None,
            viewer_paths: vec![viewer_a.clone(), viewer_shared.clone()],
            html_viewer_path: None,
            warnings: vec![warning_a.clone(), warning_shared.clone()],
            study_instance_uid: Some("1.2.3".to_owned()),
            study_date: Some("2026-01-01".to_owned()),
            study_description: None,
            instance_count: 2,
            support_paths: vec![support_a.clone(), support_shared.clone()],
        },
        DicomStudy {
            study_id: "same-study".to_owned(),
            patient_id: "synthetic-patient".to_owned(),
            support_path: temp.path().join("b-support"),
            support_kind: "dicomdir_study".to_owned(),
            extracted_path: Some(temp.path().join("staging")),
            viewer_paths: vec![viewer_shared.clone(), viewer_b.clone()],
            html_viewer_path: Some(temp.path().join("index.html")),
            warnings: vec![warning_shared.clone(), warning_b.clone()],
            study_instance_uid: Some("1.2.3".to_owned()),
            study_date: Some("2026-01-02".to_owned()),
            study_description: Some("Metadato completato".to_owned()),
            instance_count: 3,
            support_paths: vec![support_shared.clone(), support_b.clone()],
        },
    ];
    let trace_input = input.clone();

    let (result, log, records) = traced(&temp, || coalesce_and_link(input));

    assert_eq!(result.len(), 1);
    let merged = &result[0];
    assert_eq!(merged.study_id, "same-study");
    assert_eq!(merged.support_path, support_a);
    assert_eq!(merged.extracted_path, Some(temp.path().join("staging")));
    assert_eq!(merged.study_date.as_deref(), Some("2026-01-01"));
    assert_eq!(
        merged.study_description.as_deref(),
        Some("Metadato completato")
    );
    assert_eq!(merged.instance_count, 3);
    assert_eq!(
        merged.viewer_paths,
        vec![viewer_a.clone(), viewer_shared.clone(), viewer_b.clone()]
    );
    assert_eq!(
        merged.html_viewer_path,
        Some(temp.path().join("index.html"))
    );
    assert_eq!(
        merged.warnings,
        vec![warning_a.clone(), warning_shared.clone(), warning_b.clone()]
    );
    assert!(merged.warnings[0].contains("synthetic-append-unique-secret"));
    assert_eq!(
        merged.support_paths,
        vec![support_a.clone(), support_shared.clone(), support_b.clone()]
    );

    let (enter, exit) = function_span(&records, "dicom::coalesce_and_link");
    let call_id = enter["call_id"]
        .as_u64()
        .expect("call_id coalesce numerico");
    assert_eq!(enter["parent_call_id"], Value::Null);
    assert_eq!(exit["call_id"].as_u64(), Some(call_id));
    let arguments = enter["arguments"].as_array().expect("argomenti coalesce");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "studies");
    assert_eq!(
        arguments[0]["content"],
        trace_studies(&trace_input).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        trace_studies(&result).to_json()
    );

    let append_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "dicom::append_unique"
        })
        .collect();
    assert_eq!(append_entries.len(), 3);
    let expected_inputs = [
        (
            trace_sensitive_text(&format!(
                "{:?}",
                vec![viewer_a.clone(), viewer_shared.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![viewer_shared.clone(), viewer_b.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![viewer_a.clone(), viewer_shared.clone(), viewer_b.clone()]
            ))
            .to_json(),
        ),
        (
            trace_sensitive_text(&format!(
                "{:?}",
                vec![support_a.clone(), support_shared.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![support_shared.clone(), support_b.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![support_a.clone(), support_shared.clone(), support_b.clone()]
            ))
            .to_json(),
        ),
        (
            trace_sensitive_text(&format!(
                "{:?}",
                vec![warning_a.clone(), warning_shared.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![warning_shared.clone(), warning_b.clone()]
            ))
            .to_json(),
            trace_sensitive_text(&format!(
                "{:?}",
                vec![warning_a.clone(), warning_shared.clone(), warning_b.clone()]
            ))
            .to_json(),
        ),
    ];
    for (entry, (target_before, source, target_after)) in append_entries.iter().zip(expected_inputs)
    {
        let child_call_id = entry["call_id"]
            .as_u64()
            .expect("call_id append_unique numerico");
        assert_eq!(
            logical_parent_call_id(&records, entry["parent_call_id"].as_u64()),
            Some(call_id)
        );
        let args = entry["arguments"]
            .as_array()
            .expect("argomenti append_unique");
        assert_eq!(args.len(), 4);
        assert_eq!(args[0]["name"], "target_values");
        assert_eq!(args[0]["content"], target_before);
        assert_eq!(args[1]["name"], "source_values");
        assert_eq!(args[1]["content"], source);
        assert_eq!(args[2]["name"], "target_length");
        assert_eq!(args[2]["content"]["value"], 2);
        assert_eq!(args[3]["name"], "source_length");
        assert_eq!(args[3]["content"]["value"], 2);

        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "dicom::append_unique"
                    && record["call_id"].as_u64() == Some(child_call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita append_unique#{child_call_id}");
        let child_exit = exits[0];
        assert_eq!(child_exit["outcome"], "returned");
        assert!(child_exit["duration_ms"].as_u64().is_some());
        assert_eq!(child_exit["result"]["value"]["target_values"], target_after);
        assert_eq!(child_exit["result"]["value"]["target_length_before"], 2);
        assert_eq!(child_exit["result"]["value"]["source_length"], 2);
        assert_eq!(child_exit["result"]["value"]["target_length_after"], 3);
        assert_eq!(child_exit["result"]["value"]["items_added"], 1);
    }
    assert!(!log.contains("synthetic-append-unique-secret"));
}

#[test]
fn catalog_preserves_staged_container_provenance() {
    let temp = TempDir::new();
    let container = document(
        temp.path().join("studio.iso"),
        "dicom_iso",
        "container-1",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-1");
    let instance_path = stage.join("IM000001.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_file(&instance_path, Some("1.2.3"), None, None);
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-1",
        Some("container-1"),
    );

    let result = studies(temp.path(), &[container.clone(), instance]);
    let grouped = result
        .iter()
        .find(|study| study.support_kind == "dicom_study")
        .unwrap();

    assert_eq!(grouped.support_path, container.path);
    assert_eq!(grouped.extracted_path.as_deref(), Some(stage.as_path()));
    assert_eq!(grouped.instance_count, 1);
    assert!(
        result
            .iter()
            .find(|study| study.study_id == "container-1")
            .unwrap()
            .warnings
            .is_empty()
    );
}

#[test]
fn catalog_reports_damaged_dicom_without_discarding_its_provenance() {
    let temp = TempDir::new();
    let path = temp.path().join("damaged.dcm");
    fs::write(&path, b"fixture DICOM danneggiato sintetico").unwrap();

    let result = studies(
        temp.path(),
        &[document(path.clone(), "dicom_file", "damaged-id", None)],
    );

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].study_id, "damaged-id");
    assert_eq!(result[0].support_path, path);
    assert_eq!(result[0].instance_count, 1);
    assert!(!result[0].warnings.is_empty());
}

#[test]
fn synthetic_trace_records_catalog_arguments_grouping_fallback_and_span() {
    use crate::logging::trace_sensitive_text;
    use sha2::{Digest, Sha256};

    let temp = TempDir::new();
    let first_path = temp.path().join("a-instance.dcm");
    let second_path = temp.path().join("b-instance.dcm");
    let damaged_path = temp.path().join("damaged.dcm");
    let uid = "1.2.826.0.1.3680043.10.999.31";
    dicom_file(
        &first_path,
        Some(uid),
        Some("20260304"),
        Some("Studio sintetico"),
    );
    dicom_file(
        &second_path,
        Some(uid),
        Some("20260304"),
        Some("Studio sintetico"),
    );
    fs::write(&damaged_path, b"fixture DICOM danneggiato sintetico")
        .expect("file DICOM danneggiato sintetico");

    let person = person(temp.path());
    let mut documents = [
        document(first_path.clone(), "dicom_file", "instance-a", None),
        document(second_path.clone(), "dicom_file", "instance-b", None),
        document(damaged_path.clone(), "dicom_file", "damaged-id", None),
    ];
    documents[0].title = "Studio sintetico, istanza A".to_owned();
    documents[0].category = "imaging".to_owned();
    documents[0].date = Some("2026-03-04".to_owned());
    documents[0].series = Some("serie-sintetica".to_owned());
    documents[0].tags = vec!["dicom".to_owned(), "test".to_owned()];
    documents[1].title = "Studio sintetico, istanza B".to_owned();
    documents[1].category = "imaging".to_owned();
    documents[1].date = Some("2026-03-04".to_owned());
    documents[1].series = Some("serie-sintetica".to_owned());
    documents[1].tags = vec!["dicom".to_owned(), "test".to_owned()];
    documents[2].title = "Documento danneggiato sintetico".to_owned();
    documents[2].category = "imaging".to_owned();
    documents[2].tags = vec!["damaged".to_owned()];
    let (studies, _log, records) = traced(&temp, || catalog_dicom_studies(&person, &documents));

    let study_id = format!(
        "{:x}",
        Sha256::digest(format!("dicom-study\0{}\0{uid}", person.id).as_bytes())
    );
    let expected_studies = vec![
        DicomStudy {
            study_id: study_id.clone(),
            patient_id: person.id.clone(),
            support_path: first_path.clone(),
            support_kind: "dicom_study".to_owned(),
            extracted_path: None,
            viewer_paths: Vec::new(),
            html_viewer_path: None,
            warnings: Vec::new(),
            study_instance_uid: Some(uid.to_owned()),
            study_date: Some("2026-03-04".to_owned()),
            study_description: Some("Studio sintetico".to_owned()),
            instance_count: 2,
            support_paths: vec![first_path.clone(), second_path.clone()],
        },
        DicomStudy {
            study_id: "damaged-id".to_owned(),
            patient_id: "persona-test".to_owned(),
            support_path: damaged_path.clone(),
            support_kind: "dicom_file".to_owned(),
            extracted_path: None,
            viewer_paths: Vec::new(),
            html_viewer_path: None,
            warnings: vec!["metadati DICOM non leggibili".to_owned()],
            study_instance_uid: None,
            study_date: None,
            study_description: None,
            instance_count: 1,
            support_paths: vec![damaged_path.clone()],
        },
    ];
    assert_eq!(studies, expected_studies);

    let (enter, exit) = function_span(&records, "dicom::catalog_dicom_studies");
    let call_id = enter["call_id"].as_u64().expect("call_id catalog numerico");
    assert_eq!(exit["call_id"].as_u64(), Some(call_id));
    assert_eq!(enter["parent_call_id"], serde_json::Value::Null);
    let arguments = enter["arguments"].as_array().expect("argomenti catalog");
    assert_eq!(arguments.len(), 3);
    assert_eq!(arguments[0]["name"], "person");
    assert_eq!(
        arguments[0]["content"],
        trace_sensitive_text(&format!("{person:#?}")).to_json()
    );
    assert_eq!(arguments[1]["name"], "person_paths");
    assert_eq!(
        arguments[1]["content"],
        serde_json::json!({
            "kind":"data",
            "value":{
                "source_documents":TraceValue::path(&person.source_documents).to_json(),
                "metadata_directory":TraceValue::path(&person.metadata_directory).to_json(),
                "local_build":TraceValue::path(&person.local_build).to_json(),
                "background_image":null,
                "search_dictionary":null,
            }
        })
    );
    assert_eq!(arguments[2]["name"], "documents");
    assert_eq!(
        arguments[2]["content"],
        serde_json::json!({
            "kind":"data",
            "value":documents.iter().map(|document| serde_json::json!({
                "kind":"data",
                "value":{
                    "document_id":document.document_id,
                    "patient_id":document.patient_id,
                    "path":TraceValue::path(&document.path).to_json(),
                    "title":document.title,
                    "category":document.category,
                    "kind":document.kind,
                    "sha256":document.sha256,
                    "date":document.date,
                    "series":document.series,
                    "tags":document.tags,
                    "origin":document.origin,
                    "container_id":document.container_id,
                    "internal_path":document.internal_path,
                }
            })).collect::<Vec<_>>(),
        })
    );

    let path_list = |paths: &[PathBuf]| {
        TraceValue::Data(serde_json::Value::Array(
            paths
                .iter()
                .enumerate()
                .map(|(index, path)| {
                    serde_json::json!({
                        "index":index,
                        "path":TraceValue::path(path).to_json(),
                    })
                })
                .collect(),
        ))
        .to_json()
    };
    let expected_output = serde_json::json!({
        "kind":"data",
        "value":[
            {
                "kind":"data",
                "value":{
                    "study_id":study_id,
                    "patient_id":person.id,
                    "support_path":TraceValue::path(&first_path).to_json(),
                    "support_kind":"dicom_study",
                    "extracted_path":null,
                    "viewer_paths":path_list(&[]),
                    "html_viewer_path":null,
                    "warnings":[],
                    "study_instance_uid":uid,
                    "study_date":"2026-03-04",
                    "study_description":"Studio sintetico",
                    "instance_count":2,
                    "support_paths":path_list(&[first_path.clone(), second_path.clone()]),
                }
            },
            {
                "kind":"data",
                "value":{
                    "study_id":"damaged-id",
                    "patient_id":"persona-test",
                    "support_path":TraceValue::path(&damaged_path).to_json(),
                    "support_kind":"dicom_file",
                    "extracted_path":null,
                    "viewer_paths":path_list(&[]),
                    "html_viewer_path":null,
                    "warnings":["metadati DICOM non leggibili"],
                    "study_instance_uid":null,
                    "study_date":null,
                    "study_description":null,
                    "instance_count":1,
                    "support_paths":path_list(std::slice::from_ref(&damaged_path)),
                }
            }
        ]
    });
    assert_eq!(exit["result"]["value"]["output"], expected_output);

    let (fallback_entry, fallback_exit) = function_span(&records, "dicom::fallback_study");
    assert_eq!(fallback_entry["parent_call_id"].as_u64(), Some(call_id));
    assert_eq!(
        fallback_entry["arguments"],
        serde_json::json!([
            {
                "name":"document",
                "content":TraceValue::Data(super::trace_document(&documents[2])).to_json(),
            },
            {
                "name":"warning",
                "content":TraceValue::data("metadati DICOM non leggibili").to_json(),
            },
        ])
    );
    assert_eq!(
        fallback_exit["result"]["value"]["output"],
        TraceValue::Data(super::trace_study(&expected_studies[1])).to_json()
    );
}

#[test]
fn collect_files_trace_records_file_as_directory_read_error() {
    let temp = TempDir::new();
    let file_as_directory = temp.path().join("not-a-directory");
    fs::write(&file_as_directory, b"synthetic regular file").expect("file sintetico");
    let existing_file = temp.path().join("already-collected.dcm");
    fs::write(&existing_file, b"existing collected path").expect("file sentinella");
    let initial_files = vec![existing_file.clone()];
    let read_error =
        fs::read_dir(&file_as_directory).expect_err("read_dir deve rifiutare un file regolare");
    let expected_error = format!("{:?}: {read_error}", read_error.kind());

    let (files, _, records) = traced(&temp, || {
        let mut files = initial_files.clone();
        super::collect_files(&file_as_directory, &mut files);
        files
    });

    assert_eq!(files, initial_files);
    let files_trace = TraceValue::Data(serde_json::Value::Array(vec![serde_json::json!({
        "index": 0,
        "path": TraceValue::path(&existing_file).to_json(),
    })]))
    .to_json();
    let (collect_entry, collect_exit) = function_span(&records, "dicom::collect_files");
    let collect_id = collect_entry["call_id"]
        .as_u64()
        .expect("call_id collect_files numerico");
    assert_eq!(collect_entry["parent_call_id"], Value::Null);
    assert_eq!(collect_exit["call_id"].as_u64(), Some(collect_id));
    assert_eq!(
        collect_entry["arguments"],
        serde_json::json!([
            {"name":"directory", "content":TraceValue::path(&file_as_directory).to_json()},
            {"name":"files_before", "content":files_trace},
        ])
    );
    assert_eq!(
        collect_exit["result"]["value"]["output"]["paths_added"],
        serde_json::json!([])
    );
    assert_eq!(
        collect_exit["result"]["value"]["output"]["files_after"],
        files_trace
    );

    let (recursive_entry, recursive_exit) =
        function_span(&records, "dicom::collect_files_recursive");
    let recursive_id = recursive_entry["call_id"]
        .as_u64()
        .expect("call_id collect_files_recursive numerico");
    assert_eq!(recursive_entry["parent_call_id"].as_u64(), Some(collect_id));
    assert_eq!(recursive_exit["call_id"].as_u64(), Some(recursive_id));
    assert_eq!(
        recursive_entry["arguments"],
        serde_json::json!([
            {"name":"root", "content":TraceValue::path(&file_as_directory).to_json()},
            {"name":"directory", "content":TraceValue::path(&file_as_directory).to_json()},
            {"name":"files_length_at_entry", "content":TraceValue::data(1).to_json()},
        ])
    );
    assert_eq!(
        recursive_exit["result"]["value"]["output"]["paths_added"],
        serde_json::json!([])
    );
    assert_eq!(
        recursive_exit["result"]["value"]["output"]["files_length_after"],
        1
    );
    assert_eq!(
        recursive_exit["result"]["value"]["output"]["errors"],
        serde_json::json!([crate::logging::trace_sensitive_text(&expected_error).to_json()])
    );
}

#[test]
fn media_copies_original_instances_and_a_resolvable_dicomdir() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-2",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-2");
    fs::create_dir_all(&stage).unwrap();
    let instance_path = stage.join("PT000000/ST000000/SE000000/IM000000");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_image(&instance_path);
    let original_bytes = fs::read(&instance_path).unwrap();
    let directory_bytes = include_bytes!("fixtures/DICOMDIR");
    fs::write(stage.join("DICOMDIR"), directory_bytes).unwrap();
    let instance = document(
        instance_path.clone(),
        "dicom_file",
        "instance-2",
        Some("container-2"),
    );
    let directory = document(
        stage.join("DICOMDIR"),
        "binary",
        "dicomdir-2",
        Some("container-2"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance, directory]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert_eq!(media.len(), 1);
    assert_eq!(media[0].instance_count, 1);
    assert!(media[0].directory.join("DICOMDIR").is_file());
    assert_eq!(
        fs::read(media[0].directory.join("DICOMDIR")).unwrap(),
        directory_bytes
    );
    assert_eq!(
        fs::read(
            media[0]
                .directory
                .join("PT000000/ST000000/SE000000/IM000000")
        )
        .unwrap(),
        original_bytes
    );
    assert!(media[0].warnings.is_empty());
    assert!(
        person
            .local_build
            .join("manifests/dicom_media.json")
            .is_file()
    );
}

#[test]
fn media_generates_a_dicomdir_for_a_support_without_an_index() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-generated",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-generated");
    let instance_path = stage.join("IM000001.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_image(&instance_path);
    let original_bytes = fs::read(&instance_path).unwrap();
    let instance = document(
        instance_path.clone(),
        "dicom_file",
        "instance-generated",
        Some("container-generated"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert_eq!(media.len(), 1);
    assert_eq!(media[0].instance_count, 1);
    assert!(media[0].warnings.is_empty(), "{:?}", media[0].warnings);
    let dicomdir = media[0].directory.join("DICOMDIR");
    let generated_instance = media[0]
        .directory
        .join("PT000001/ST000001/SE000001/IM000001");
    assert!(
        super::validate_dicomdir(&dicomdir, &media[0].directory),
        "{:?}",
        media[0].warnings
    );
    assert_eq!(fs::read(&generated_instance).unwrap(), original_bytes);
    assert_eq!(fs::read(&instance_path).unwrap(), original_bytes);
}

#[test]
fn synthetic_trace_covers_generated_media_index_and_viewer_rewrite() {
    let temp = TempDir::new();
    let source_root = temp.path().join("api_key=synthetic-dicom-secret/source");
    let source_instance = source_root.join("images/IM000001.dcm");
    fs::create_dir_all(source_instance.parent().unwrap()).unwrap();
    dicom_image(&source_instance);
    let destination = temp.path().join("media");
    fs::create_dir_all(destination.join("viewer")).unwrap();
    fs::write(
        destination.join("viewer/index.html"),
        "<a href='../images/IM000001.dcm'>immagine</a>",
    )
    .unwrap();
    let mut warnings = Vec::new();

    let (file_ids, log, records) = traced(&temp, || {
        let file_ids = super::generate_dicom_media_index(
            std::slice::from_ref(&source_instance),
            &source_root,
            &destination,
            "synthetic-media-id",
            &mut warnings,
        )
        .expect("indice DICOM sintetico generato");
        super::rewrite_viewer_dicom_links(
            &destination.join("viewer/index.html"),
            Path::new("viewer/index.html"),
            &file_ids,
            &mut warnings,
        );
        file_ids
    });

    assert_eq!(file_ids.len(), 1);
    assert!(destination.join("DICOMDIR").is_file());
    assert!(
        fs::read_to_string(destination.join("viewer/index.html"))
            .unwrap()
            .contains("../PT000001/ST000001/SE000001/IM000001")
    );
    assert!(!log.contains("synthetic-dicom-secret"));
    assert!(log.contains("synthetic-media-id"));
    for (function, expected_calls) in [
        ("dicom::generate_dicom_media_index", 1),
        ("dicom::rewrite_viewer_dicom_links", 1),
        ("dicom::relative_path_url", 2),
    ] {
        let enters = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect::<Vec<_>>();
        let exits = records
            .iter()
            .filter(|record| record["type"] == "function_exit" && record["function"] == function)
            .collect::<Vec<_>>();
        assert_eq!(enters.len(), expected_calls, "ingressi di {function}");
        assert_eq!(exits.len(), expected_calls, "uscite di {function}");
        for enter in enters {
            let exit = exits
                .iter()
                .find(|exit| exit["call_id"] == enter["call_id"])
                .expect("uscita correlata");
            assert!(exit["duration_ms"].is_number());
            assert!(!exit["result"].is_null());
        }
    }
}

#[test]
fn media_generation_deduplicates_repeated_sop_instance_uids() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-duplicates",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-duplicates");
    fs::create_dir_all(&stage).unwrap();
    let first_path = stage.join("IM000001.dcm");
    let second_path = stage.join("IM000002.dcm");
    dicom_image(&first_path);
    fs::copy(&first_path, &second_path).unwrap();
    let first = document(
        first_path.clone(),
        "dicom_file",
        "instance-duplicate-1",
        Some("container-duplicates"),
    );
    let second = document(
        second_path.clone(),
        "dicom_file",
        "instance-duplicate-2",
        Some("container-duplicates"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, first, second]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert_eq!(media[0].instance_count, 2);
    assert!(media[0].warnings.is_empty());
    assert!(
        media[0]
            .directory
            .join("PT000001/ST000001/SE000001/IM000001")
            .is_file()
    );
    assert_eq!(
        fs::read(media[0].directory.join("IM000001.dcm")).unwrap(),
        fs::read(&first_path).unwrap()
    );
    assert_eq!(
        fs::read(media[0].directory.join("IM000002.dcm")).unwrap(),
        fs::read(&second_path).unwrap()
    );
    assert!(
        !media[0]
            .directory
            .join("PT000002/ST000002/SE000002/IM000002")
            .exists()
    );
    let dicomdir = media[0].directory.join("DICOMDIR");
    assert!(super::validate_dicomdir(&dicomdir, &media[0].directory));
}

#[test]
fn media_replaces_an_invalid_dicomdir_with_a_generated_file_set() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-invalid-index",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-invalid-index");
    let instance_path = stage.join("IM000001.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_image(&instance_path);
    let original_bytes = fs::read(&instance_path).unwrap();
    dicomdir_with_image_reference(&stage.join("DICOMDIR"), "PT\\ST\\SE\\MISSING");
    let instance = document(
        instance_path.clone(),
        "dicom_file",
        "instance-invalid-index",
        Some("container-invalid-index"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    let dicomdir = media[0].directory.join("DICOMDIR");
    assert!(
        super::validate_dicomdir(&dicomdir, &media[0].directory),
        "{:?}",
        media[0].warnings
    );
    assert_eq!(media[0].instance_count, 1);
    assert!(media[0].warnings.is_empty());
    assert_eq!(
        fs::read(
            media[0]
                .directory
                .join("PT000001/ST000001/SE000001/IM000001")
        )
        .unwrap(),
        original_bytes
    );
    assert_eq!(fs::read(&instance_path).unwrap(), original_bytes);
}

#[test]
fn media_keeps_original_when_baseline_rejects_missing_file_set_metadata() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-missing-required-key",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-missing-required-key");
    let instance_path = stage.join("IM000001.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_image(&instance_path);
    remove_short_explicit_vr_element(&instance_path, (0x0008, 0x0030));
    let original_bytes = fs::read(&instance_path).unwrap();
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-missing-required-key",
        Some("container-missing-required-key"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert_eq!(media[0].instance_count, 1);
    assert!(!media[0].directory.join("DICOMDIR").exists());
    assert!(media[0].warnings.iter().any(|warning| {
        warning.contains("DICOMDIR non rigenerato") && warning.contains("istanze originali")
    }));
    assert_eq!(
        fs::read(media[0].directory.join("IM000001.dcm")).unwrap(),
        original_bytes
    );
}

#[test]
fn media_keeps_encapsulated_doc_when_required_mime_type_is_missing() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-encapsulated-doc",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-encapsulated-doc");
    let instance_path = stage.join("encapsulated.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_encapsulated_document_without_mime_type(&instance_path);
    let original_bytes = fs::read(&instance_path).unwrap();
    let instance = document(
        instance_path.clone(),
        "dicom_file",
        "instance-encapsulated-doc",
        Some("container-encapsulated-doc"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert_eq!(media[0].instance_count, 1);
    assert!(!media[0].directory.join("DICOMDIR").exists());
    assert!(media[0].warnings.iter().any(|warning| {
        warning.contains("DICOMDIR non rigenerato") && warning.contains("chiavi obbligatorie")
    }));
    assert_eq!(
        fs::read(media[0].directory.join("encapsulated.dcm")).unwrap(),
        original_bytes
    );
    assert_eq!(fs::read(&instance_path).unwrap(), original_bytes);
    preserve_interop_fixture("encapsulated-doc.dcm", &instance_path);
    preserve_interop_fixture("encapsulated-doc-media", &media[0].directory);
}

#[test]
fn media_reports_nonfatal_dicomdir_warnings_without_dataset_values() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-sr-warning",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-sr-warning");
    let instance_path = stage.join("sr.dcm");
    fs::create_dir_all(instance_path.parent().unwrap()).unwrap();
    dicom_verified_sr_without_verification_datetime(&instance_path);
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-sr-warning",
        Some("container-sr-warning"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);

    let media = prepare_dicom_media(&person, &studies).unwrap();

    assert!(media[0].directory.join("DICOMDIR").is_file());
    assert_eq!(
        media[0].warnings,
        ["DICOMDIR generato con metadati non completi; verificare le istanze originali"]
    );
    preserve_interop_fixture("dicomdir", &media[0].directory);
}

#[test]
fn synthesized_optional_study_uid_does_not_force_the_fallback_path() {
    assert!(!super::index_requires_attribute(
        "STUDY",
        "StudyInstanceUID"
    ));
    assert!(super::index_requires_attribute("STUDY", "StudyDate"));
    assert!(super::index_requires_attribute("IMAGE", "InstanceNumber"));
}

#[test]
fn media_keeps_relative_html_assets_and_excludes_native_launchers() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-3",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-3");
    let viewer = stage.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    fs::create_dir_all(viewer.parent().unwrap()).unwrap();
    fs::write(
        &viewer,
        "<html><img src='../image.jpg'><a href='../../../IM000001.dcm'>DICOM</a></html>",
    )
    .unwrap();
    fs::write(stage.join("IHE_PDI/PAGES/image.jpg"), [0xff, 0xd8, 0xff]).unwrap();
    fs::write(stage.join("viewer.exe"), b"synthetic executable marker").unwrap();
    let instance_path = stage.join("IM000001.dcm");
    dicom_image(&instance_path);
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-3",
        Some("container-3"),
    );
    let person = person(temp.path());
    let studies = catalog_dicom_studies(&person, &[support, instance]);
    let catalogued = studies
        .iter()
        .find(|study| study.support_kind == "dicom_iso")
        .unwrap();

    assert_eq!(
        catalogued.html_viewer_path.as_deref(),
        Some(viewer.as_path())
    );
    let media = prepare_dicom_media(&person, &studies).unwrap();
    let copied_viewer = media[0].directory.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    assert!(copied_viewer.is_file());
    assert!(media[0].directory.join("IHE_PDI/PAGES/image.jpg").is_file());
    assert!(!media[0].directory.join("viewer.exe").exists());
    assert!(super::validate_dicomdir(
        &media[0].directory.join("DICOMDIR"),
        &media[0].directory
    ));
    assert!(media[0].warnings.is_empty());
    let copied_html = fs::read_to_string(&copied_viewer).unwrap();
    let remapped_instance = "../../../PT000001/ST000001/SE000001/IM000001";
    assert!(copied_html.contains(remapped_instance));
    assert!(!copied_html.contains("../../../IM000001.dcm"));
    assert!(
        copied_viewer
            .parent()
            .unwrap()
            .join(remapped_instance)
            .is_file()
    );
    assert!(
        fs::read_to_string(viewer)
            .unwrap()
            .contains("../../../IM000001.dcm")
    );
    assert!(!copied_html.contains("https://"));
}

#[test]
fn catalog_prefers_offline_ihe_pages_and_applies_path_exclusions() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-4",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-4");
    let preferred = stage.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    fs::create_dir_all(preferred.parent().unwrap()).unwrap();
    fs::write(&preferred, "<html>offline viewer</html>").unwrap();
    let fallback = stage.join("index.html");
    fs::write(&fallback, "<html>fallback</html>").unwrap();
    let excluded = stage.join("Help/index.htm");
    fs::create_dir_all(excluded.parent().unwrap()).unwrap();
    fs::write(&excluded, "<html>help</html>").unwrap();
    let instance_path = stage.join("IM000001.dcm");
    dicom_image(&instance_path);
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-4",
        Some("container-4"),
    );
    let mut person = person(temp.path());
    person.ingestion.exclude_patterns = vec!["**/Help/**".to_owned()];

    let studies = catalog_dicom_studies(&person, &[support, instance]);
    let support_study = studies
        .iter()
        .find(|study| study.support_kind == "dicom_iso")
        .unwrap();

    assert_eq!(
        support_study.html_viewer_path.as_deref(),
        Some(preferred.as_path())
    );
    assert!(support_study.viewer_paths.contains(&fallback));
    assert!(!support_study.viewer_paths.contains(&excluded));
}

#[test]
fn catalog_rejects_viewer_pages_with_external_runtime_dependencies() {
    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-5",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-5");
    let page = stage.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    fs::create_dir_all(page.parent().unwrap()).unwrap();
    fs::write(
        &page,
        "<script src='https://example.invalid/viewer.js'></script>",
    )
    .unwrap();
    let instance_path = stage.join("IM000001.dcm");
    dicom_image(&instance_path);
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-5",
        Some("container-5"),
    );

    let studies = studies(temp.path(), &[support, instance]);

    let support_study = studies
        .iter()
        .find(|study| study.support_kind == "dicom_iso")
        .unwrap();
    assert_eq!(support_study.html_viewer_path, None);
}

#[test]
fn synthetic_trace_catalogs_offline_viewers_and_traces_recursive_filters() {
    use crate::logging::trace_sensitive_text;
    use std::collections::{BTreeMap, BTreeSet};

    let temp = TempDir::new();
    let support = document(
        temp.path().join("source/studio.iso"),
        "dicom_iso",
        "container-viewers",
        None,
    );
    let stage = temp
        .path()
        .join("build/staging/containers/container-viewers");
    let preferred = stage.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    fs::create_dir_all(preferred.parent().expect("directory viewer IHE"))
        .expect("directory viewer IHE sintetica");
    let preferred_source = "<html>api_key=synthetic-viewer-secret</html>";
    fs::write(&preferred, preferred_source).expect("viewer IHE offline sintetico");

    let fallback = stage.join("index.html");
    let fallback_source = "<html>fallback offline sintetico</html>";
    fs::write(&fallback, fallback_source).expect("viewer fallback sintetico");
    let external = stage.join("external.html");
    let external_source = "<script src='https://example.invalid/viewer.js'></script>";
    fs::write(&external, external_source).expect("viewer esterno sintetico");

    let excluded = stage.join("Help/index.htm");
    fs::create_dir_all(excluded.parent().expect("directory Help"))
        .expect("directory Help sintetica");
    fs::write(&excluded, "<html>Help sintetico</html>").expect("viewer escluso sintetico");

    let instance_path = stage.join("IM000001.dcm");
    dicom_image(&instance_path);
    let instance = document(
        instance_path.clone(),
        "dicom_file",
        "instance-viewers",
        Some("container-viewers"),
    );
    let mut person = person(temp.path());
    person.ingestion.exclude_patterns = vec!["**/Help/**".to_owned()];

    let (studies, log, records) = traced(&temp, || {
        catalog_dicom_studies(&person, &[support.clone(), instance.clone()])
    });
    let support_study = studies
        .iter()
        .find(|study| study.support_kind == "dicom_iso")
        .expect("studio del contenitore sintetico");
    assert_eq!(
        support_study.html_viewer_path.as_deref(),
        Some(preferred.as_path())
    );
    assert_eq!(support_study.viewer_paths, vec![fallback.clone()]);

    let (catalog_entry, catalog_exit) = function_span(&records, "dicom::catalog_dicom_studies");
    let catalog_call_id = catalog_entry["call_id"]
        .as_u64()
        .expect("call_id catalog numerico");
    assert_eq!(catalog_exit["call_id"].as_u64(), Some(catalog_call_id));
    assert_eq!(catalog_entry["parent_call_id"], serde_json::Value::Null);

    let (support_entry, support_exit) = function_span(&records, "dicom::is_dicom_support");
    assert_eq!(
        support_entry["parent_call_id"].as_u64(),
        Some(catalog_call_id)
    );
    assert_eq!(support_entry["arguments"].as_array().unwrap().len(), 1);
    assert_eq!(support_entry["arguments"][0]["name"], "document");
    assert_eq!(
        support_entry["arguments"][0]["content"],
        TraceValue::Data(super::trace_document(&support)).to_json()
    );
    assert_eq!(
        support_exit["result"]["value"]["output"],
        TraceValue::data(true).to_json()
    );

    let (discover_entry, discover_exit) = function_span(&records, "dicom::discover_viewers");
    let discover_call_id = discover_entry["call_id"]
        .as_u64()
        .expect("call_id discover numerico");
    assert_eq!(
        discover_entry["parent_call_id"].as_u64(),
        Some(catalog_call_id)
    );
    assert_eq!(
        discover_entry["arguments"],
        serde_json::json!([
            {
                "name":"person",
                "content":trace_sensitive_text(&format!("{person:#?}")).to_json(),
            },
            {
                "name":"person_paths",
                "content":super::trace_person_paths(&person).to_json(),
            },
            {"name":"root", "content":TraceValue::path(&stage).to_json()},
        ])
    );
    let viewer_paths = &discover_exit["result"]["value"]["output"]["value"]["viewer_paths"];
    let viewer_path_set = viewer_paths["value"]
        .as_array()
        .expect("lista viewer proiettata")
        .iter()
        .map(|entry| entry["path"]["value"]["value"].as_str().unwrap().to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        viewer_path_set,
        BTreeSet::from([fallback.to_str().unwrap().to_owned()])
    );
    assert_eq!(
        discover_exit["result"]["value"]["output"]["value"]["html_viewer_path"],
        TraceValue::path(&preferred).to_json()
    );

    let expected_files = [
        preferred.clone(),
        fallback.clone(),
        external.clone(),
        excluded.clone(),
        instance_path.clone(),
    ];
    let path_list_to_set = |value: &Value| {
        value["value"]
            .as_array()
            .expect("lista percorsi proiettata")
            .iter()
            .map(|entry| entry["path"]["value"]["value"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>()
    };
    let expected_file_set = expected_files
        .iter()
        .map(|path| path.to_str().unwrap().to_owned())
        .collect::<BTreeSet<_>>();

    let (collect_entry, collect_exit) = function_span(&records, "dicom::collect_files");
    let collect_call_id = collect_entry["call_id"]
        .as_u64()
        .expect("call_id collect_files numerico");
    assert_eq!(
        collect_entry["parent_call_id"].as_u64(),
        Some(discover_call_id)
    );
    assert_eq!(collect_entry["arguments"][0]["name"], "directory");
    assert_path_content(&collect_entry["arguments"][0]["content"], &stage);
    assert_eq!(collect_entry["arguments"][1]["name"], "files_before");
    assert_eq!(
        collect_entry["arguments"][1]["content"],
        serde_json::json!({"kind":"data", "value":[]})
    );
    let collect_paths_added = collect_exit["result"]["value"]["output"]["paths_added"]
        .as_array()
        .expect("paths_added raccolta file");
    assert_eq!(
        collect_paths_added
            .iter()
            .map(|entry| entry["path"]["value"]["value"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>(),
        expected_file_set
    );
    assert_eq!(
        path_list_to_set(&collect_exit["result"]["value"]["output"]["files_after"]),
        expected_file_set
    );

    let recursive_directories = [
        stage.clone(),
        stage.join("IHE_PDI"),
        stage.join("IHE_PDI/PAGES"),
        stage.join("IHE_PDI/PAGES/STUDIES"),
        stage.join("Help"),
    ];
    let recursive_spans = recursive_directories
        .iter()
        .map(|directory| {
            let span = function_span_for_path(
                &records,
                "dicom::collect_files_recursive",
                "directory",
                directory,
            );
            (directory.clone(), span)
        })
        .collect::<BTreeMap<_, _>>();
    let recursive_ids = recursive_spans
        .iter()
        .map(|(directory, (entry, _))| {
            (
                directory.clone(),
                entry["call_id"]
                    .as_u64()
                    .expect("call_id ricorsivo numerico"),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut recursively_added = BTreeSet::new();
    for (directory, (entry, exit)) in &recursive_spans {
        assert_eq!(entry["arguments"][0]["name"], "root");
        assert_path_content(&entry["arguments"][0]["content"], &stage);
        assert_eq!(entry["arguments"][1]["name"], "directory");
        assert_path_content(&entry["arguments"][1]["content"], directory);
        assert_eq!(entry["arguments"][2]["name"], "files_length_at_entry");
        assert!(entry["arguments"][2]["content"]["value"].is_u64());
        let parent_call_id = if directory == &stage {
            collect_call_id
        } else {
            recursive_ids[directory.parent().expect("parent directory")]
        };
        assert_eq!(entry["parent_call_id"].as_u64(), Some(parent_call_id));
        let output = &exit["result"]["value"]["output"];
        assert!(output["errors"].as_array().unwrap().is_empty());
        for added in output["paths_added"].as_array().unwrap() {
            recursively_added.insert(added["path"]["value"]["value"].as_str().unwrap().to_owned());
        }
    }
    assert_eq!(recursively_added, expected_file_set);

    for (path, should_exclude) in [
        (&preferred, false),
        (&fallback, false),
        (&external, false),
        (&excluded, true),
        (&instance_path, false),
    ] {
        let (entry, exit) =
            function_span_for_path(&records, "dicom::is_excluded_path", "path", path);
        assert_eq!(entry["parent_call_id"].as_u64(), Some(discover_call_id));
        assert_eq!(entry["arguments"][2]["name"], "root");
        assert_path_content(&entry["arguments"][2]["content"], &stage);
        assert_eq!(exit["result"]["value"]["output"]["value"], should_exclude);
    }

    for (path, source, compatible) in [
        (&preferred, preferred_source, true),
        (&fallback, fallback_source, true),
        (&external, external_source, false),
    ] {
        let (entry, exit) = function_span_for_path(
            &records,
            "dicom::viewer_is_offline_compatible",
            "path",
            path,
        );
        assert_eq!(entry["parent_call_id"].as_u64(), Some(discover_call_id));
        assert_eq!(entry["arguments"].as_array().unwrap().len(), 1);
        let output = &exit["result"]["value"]["output"];
        assert_eq!(output["compatible"], compatible);
        assert_eq!(
            output["source_contents"],
            crate::logging::trace_sensitive_text(source).to_json()
        );
        assert!(!log.contains("synthetic-viewer-secret"));
        if source.contains("api_key=") {
            assert!(log.contains("secret_omitted"));
        }
        assert_eq!(exit["result"]["value"]["return"], compatible);
    }

    let missing_viewer = temp.path().join("missing-viewer.html");
    assert!(!missing_viewer.exists());
    let (compatible, _, missing_records) = traced(&temp, || {
        super::viewer_is_offline_compatible(&missing_viewer)
    });
    assert!(!compatible);
    let (missing_entry, missing_exit) =
        function_span(&missing_records, "dicom::viewer_is_offline_compatible");
    let call_id = missing_entry["call_id"]
        .as_u64()
        .expect("call_id viewer_is_offline_compatible numerico");
    assert_eq!(missing_entry["parent_call_id"], Value::Null);
    assert_eq!(missing_entry["arguments"].as_array().unwrap().len(), 1);
    assert_eq!(missing_entry["arguments"][0]["name"], "path");
    assert_path_content(&missing_entry["arguments"][0]["content"], &missing_viewer);
    assert_eq!(missing_exit["call_id"].as_u64(), Some(call_id));
    assert_eq!(
        missing_exit["result"]["value"]["output"],
        serde_json::json!({
            "compatible": false,
            "source_contents": TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json(),
        })
    );
    assert_eq!(missing_exit["result"]["value"]["return"], false);
}

#[test]
fn previews_decode_supported_pixels_and_preserve_the_original() {
    let temp = TempDir::new();
    let path = temp.path().join("image.dcm");
    dicom_image(&path);
    let original_bytes = fs::read(&path).unwrap();
    let person = person(temp.path());
    let document = document(path, "dicom_file", "image-id", None);
    let studies = catalog_dicom_studies(&person, &[document]);

    let previews = generate_dicom_previews(&person, &studies).unwrap();

    assert_eq!(previews.len(), 1);
    assert_eq!(previews[0].instance_count, 1, "{:?}", previews[0].warnings);
    let preview = person
        .local_build
        .join("dicom-previews")
        .join(&studies[0].study_id);
    let jpeg = fs::read(preview.join("00001.jpg")).unwrap();
    assert_eq!(&jpeg[..3], &[0xff, 0xd8, 0xff]);
    assert!(
        fs::read_to_string(preview.join("index.html"))
            .unwrap()
            .contains("non diagnostica")
    );
    assert_eq!(
        fs::read(&studies[0].support_paths[0]).unwrap(),
        original_bytes
    );
    assert!(
        person
            .local_build
            .join("manifests/dicom_previews.json")
            .is_file()
    );
}

#[test]
fn previews_report_unsupported_pixels_without_losing_the_instance() {
    let temp = TempDir::new();
    let path = temp.path().join("metadata-only.dcm");
    dicom_file(&path, Some("1.2.3"), None, None);
    let original_bytes = fs::read(&path).unwrap();
    let person = person(temp.path());
    let document = document(path, "dicom_file", "metadata-only", None);
    let studies = catalog_dicom_studies(&person, &[document]);

    let previews = generate_dicom_previews(&person, &studies).unwrap();

    assert_eq!(previews[0].instance_count, 0);
    assert!(!previews[0].warnings.is_empty());
    assert!(previews[0].warnings[0].contains("metadata-only.dcm"));
    assert_eq!(
        fs::read(&studies[0].support_paths[0]).unwrap(),
        original_bytes
    );
}

#[test]
fn trace_redacts_secret_in_preview_warning_without_changing_the_warning() {
    let temp = TempDir::new();
    let secret = "synthetic-dicom-path-secret";
    let path = temp.path().join(format!("api_key={secret}.dcm"));
    dicom_file(&path, Some("1.2.3"), None, None);
    let person = person(temp.path());
    let document = document(path, "dicom_file", "metadata-only", None);
    let studies = catalog_dicom_studies(&person, &[document]);

    let (previews, log, records) = traced(&temp, || {
        generate_dicom_previews(&person, &studies).expect("anteprime DICOM sintetiche")
    });

    let warning = &previews[0].warnings[0];
    assert!(warning.contains(secret));

    let (preview_entry, exit) = function_span(&records, "dicom::generate_dicom_previews");
    let preview_call_id = preview_entry["call_id"]
        .as_u64()
        .expect("call_id generate_dicom_previews numerico");
    let trace_warning = exit["result"]["value"]["output"]["value"][0]["warnings"][0]
        .as_str()
        .expect("warning proiettato in Trace");
    assert!(trace_warning.contains("[secret_omitted]"));
    assert!(!trace_warning.contains(secret));
    assert!(!log.contains(secret));

    let (decoder_entry, decoder_exit) = function_span(&records, "dicom::pixel_decoder_boundary");
    let decoder_call_id = decoder_entry["call_id"]
        .as_u64()
        .expect("call_id pixel_decoder_boundary numerico");
    assert_eq!(
        decoder_entry["parent_call_id"].as_u64(),
        Some(preview_call_id)
    );
    assert_eq!(decoder_exit["call_id"].as_u64(), Some(decoder_call_id));
    assert_eq!(
        decoder_entry["arguments"],
        serde_json::json!([
            {
                "name":"source_path",
                "content":TraceValue::Secret.to_json(),
            },
            {
                "name":"study_id",
                "content":TraceValue::data(studies[0].study_id.as_str()).to_json(),
            },
            {
                "name":"pixel_data",
                "content":TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json(),
            },
            {
                "name":"decoded_image_bytes",
                "content":TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json(),
            },
            {"name":"jpeg_quality", "content":TraceValue::data(95).to_json()},
        ])
    );
    let decoder_result = &decoder_exit["result"]["value"];
    assert_eq!(decoder_result["return"]["kind"], "data");
    assert!(
        decoder_result["return"]["value"]["value"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(decoder_result["output"]["preview_path"], Value::Null);
    assert_eq!(decoder_result["output"]["dimensions"], Value::Null);
    assert_eq!(
        decoder_result["output"]["jpeg_bytes"],
        TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json()
    );
}

#[test]
fn synthetic_trace_projects_media_operation_errors_and_correlates_children() {
    use crate::logging::trace_sensitive_text;

    let temp = TempDir::new();
    let mut person = person(temp.path());
    let blocked_build = temp.path().join("api_key=synthetic-media-error-secret");
    fs::write(&blocked_build, b"file fixture blocking child output paths")
        .expect("file sintetico che blocca le directory");
    person.local_build = blocked_build.clone();

    let assert_error_span =
        |records: &[Value], log: &str, function: &str, error: &crate::operation::OperationError| {
            assert_eq!(error.code().as_str(), "configuration");
            let (enter, exit) = function_span(records, function);
            let call_id = enter["call_id"].as_u64().expect("call_id numerico");
            assert_eq!(exit["call_id"].as_u64(), Some(call_id));
            let arguments = enter["arguments"].as_array().expect("argomenti operation");
            assert_eq!(arguments.len(), 3);
            assert_eq!(arguments[0]["name"], "person");
            assert_eq!(
                arguments[0]["content"],
                trace_sensitive_text(&format!("{person:#?}")).to_json()
            );
            assert_eq!(arguments[1]["name"], "person_paths");
            assert_eq!(
                arguments[1]["content"]["value"]["local_build"],
                TraceValue::path(&blocked_build).to_json()
            );
            assert_eq!(arguments[2]["name"], "studies");
            assert_eq!(arguments[2]["content"]["value"], serde_json::json!([]));

            let output = &exit["result"]["value"]["output"]["value"];
            assert_eq!(output["state"], "failed");
            assert_eq!(output["code"], "configuration");
            assert_eq!(
                output["message"],
                trace_sensitive_text(error.message()).to_json()
            );
            assert!(output["message"].to_string().contains("secret_omitted"));
            assert!(!log.contains("synthetic-media-error-secret"));

            let (reset_enter, reset_exit) = function_span(records, "dicom::reset_directory");
            let reset_call_id = reset_enter["call_id"]
                .as_u64()
                .expect("call_id reset_directory numerico");
            assert_eq!(reset_exit["call_id"].as_u64(), Some(reset_call_id));
            assert_eq!(reset_enter["parent_call_id"].as_u64(), Some(call_id));
            let reset_output = &reset_exit["result"]["value"]["output"]["value"];
            assert_eq!(reset_output["state"], "error");
            assert_eq!(reset_output["code"], "configuration");

            let (filesystem_enter, filesystem_exit) =
                function_span(records, "dicom::filesystem_error");
            assert_eq!(
                filesystem_enter["parent_call_id"].as_u64(),
                Some(reset_call_id)
            );
            assert_eq!(
                filesystem_exit["call_id"].as_u64(),
                filesystem_enter["call_id"].as_u64()
            );
        };

    let (media_result, media_log, media_records) =
        traced(&temp, || prepare_dicom_media(&person, &[]));
    let media_error = media_result.expect_err("media rifiutato dal file sintetico");
    assert_error_span(
        &media_records,
        &media_log,
        "dicom::prepare_dicom_media",
        &media_error,
    );

    let (preview_result, preview_log, preview_records) =
        traced(&temp, || generate_dicom_previews(&person, &[]));
    let preview_error = preview_result.expect_err("anteprime rifiutate dal file sintetico");
    assert_error_span(
        &preview_records,
        &preview_log,
        "dicom::generate_dicom_previews",
        &preview_error,
    );
}

#[test]
fn synthetic_trace_records_directory_reset_and_manifest_success_and_failure() {
    use crate::logging::trace_sensitive_text;

    let temp = TempDir::new();

    let reset_path = temp.path().join("reset-output");
    fs::create_dir_all(&reset_path).expect("directory output precedente");
    fs::write(reset_path.join("stale.txt"), b"stale output").expect("output precedente");
    let (reset_result, _, reset_records) = traced(&temp, || super::reset_directory(&reset_path));
    reset_result.expect("reset directory sintetica");
    assert!(reset_path.is_dir());
    assert_eq!(fs::read_dir(&reset_path).unwrap().count(), 0);
    let (reset_entry, reset_exit) = function_span(&reset_records, "dicom::reset_directory");
    let reset_id = reset_entry["call_id"].as_u64().expect("call_id reset");
    assert_eq!(reset_entry["parent_call_id"], Value::Null);
    assert_eq!(reset_exit["call_id"].as_u64(), Some(reset_id));
    assert_eq!(
        reset_entry["arguments"],
        serde_json::json!([{"name":"path", "content":TraceValue::path(&reset_path).to_json()}])
    );
    assert_eq!(
        reset_exit["result"]["value"]["output"],
        TraceValue::Data(serde_json::json!("ok")).to_json()
    );

    let manifest_path = temp.path().join("manifests/synthetic.json");
    let manifest_value = serde_json::json!({
        "schema": 1,
        "studies": [{"study_id": "synthetic-study", "instance_count": 2}],
    });
    let (manifest_result, _, manifest_records) = traced(&temp, || {
        super::write_json_manifest(&manifest_path, manifest_value.clone())
    });
    manifest_result.expect("manifest sintetico scritto");
    let mut expected_manifest = serde_json::to_vec_pretty(&manifest_value).unwrap();
    expected_manifest.push(b'\n');
    assert_eq!(fs::read(&manifest_path).unwrap(), expected_manifest);
    let (manifest_entry, manifest_exit) =
        function_span(&manifest_records, "dicom::write_json_manifest");
    let manifest_id = manifest_entry["call_id"]
        .as_u64()
        .expect("call_id manifest");
    assert_eq!(manifest_entry["parent_call_id"], Value::Null);
    assert_eq!(manifest_exit["call_id"].as_u64(), Some(manifest_id));
    assert_eq!(
        manifest_entry["arguments"],
        serde_json::json!([
            {"name":"path", "content":TraceValue::path(&manifest_path).to_json()},
            {"name":"value", "content":super::trace_json_value(&manifest_value).to_json()},
        ])
    );
    assert_eq!(
        manifest_exit["result"]["value"]["output"]["value"]["result"],
        "ok"
    );
    assert_eq!(
        manifest_exit["result"]["value"]["output"]["value"]["serialized_length"],
        expected_manifest.len()
    );

    let blocked_parent = temp.path().join("file-blocker/child");
    fs::write(temp.path().join("file-blocker"), b"not a directory")
        .expect("file sintetico che blocca il parent");
    let probe_error =
        fs::create_dir_all(&blocked_parent).expect_err("il parent sintetico deve essere un file");
    let blocked_manifest = blocked_parent.join("manifest.json");
    let failed_value = serde_json::json!({"status": "must not be written"});
    let (failed_result, _, failed_records) = traced(&temp, || {
        super::write_json_manifest(&blocked_manifest, failed_value.clone())
    });
    let error = failed_result.expect_err("scrittura bloccata dal parent-file sintetico");
    assert_eq!(error.code().as_str(), "configuration");
    let (failed_entry, failed_exit) = function_span(&failed_records, "dicom::write_json_manifest");
    let failed_id = failed_entry["call_id"]
        .as_u64()
        .expect("call_id manifest fallito");
    assert_eq!(failed_entry["parent_call_id"], Value::Null);
    assert_eq!(failed_exit["call_id"].as_u64(), Some(failed_id));
    assert_eq!(
        failed_entry["arguments"],
        serde_json::json!([
            {"name":"path", "content":TraceValue::path(&blocked_manifest).to_json()},
            {"name":"value", "content":super::trace_json_value(&failed_value).to_json()},
        ])
    );
    let failed_output = &failed_exit["result"]["value"]["output"]["value"];
    assert_eq!(failed_output["result"]["state"], "error");
    assert_eq!(failed_output["result"]["code"], "configuration");
    assert_eq!(failed_output["serialized_length"], Value::Null);
    assert_eq!(
        failed_output["result"]["message"],
        trace_sensitive_text(error.message()).to_json()
    );

    let (filesystem_entry, filesystem_exit) =
        function_span(&failed_records, "dicom::filesystem_error");
    let filesystem_id = filesystem_entry["call_id"]
        .as_u64()
        .expect("call_id errore filesystem");
    assert_eq!(filesystem_entry["parent_call_id"].as_u64(), Some(failed_id));
    assert_eq!(filesystem_exit["call_id"].as_u64(), Some(filesystem_id));
    assert_eq!(
        filesystem_entry["arguments"],
        serde_json::json!([
            {
                "name":"message",
                "content":trace_sensitive_text("impossibile creare la directory dei manifest").to_json(),
            },
            {"name":"path", "content":TraceValue::path(&blocked_parent).to_json()},
            {
                "name":"io_error",
                "content":TraceValue::Data(serde_json::json!({
                    "kind": format!("{:?}", probe_error.kind()),
                    "raw_os_error": probe_error.raw_os_error(),
                    "message": trace_sensitive_text(&probe_error.to_string()).to_json(),
                })).to_json(),
            },
        ])
    );
    assert_eq!(
        filesystem_exit["result"]["value"]["output"],
        trace_sensitive_text(error.message()).to_json()
    );
}

#[test]
fn synthetic_trace_records_complete_dicom_helper_calls() {
    use crate::logging::trace_sensitive_text;
    use sha2::{Digest, Sha256};

    let temp = TempDir::new();

    let invalid_date = "api_key=synthetic-date-secret";
    let (normalized, date_log, date_records) =
        traced(&temp, || super::normalize_date(invalid_date.to_owned()));
    assert_eq!(normalized, invalid_date);
    assert!(!date_log.contains("synthetic-date-secret"));
    let (enter, exit) = function_span(&date_records, "dicom::normalize_date");
    let arguments = enter["arguments"].as_array().expect("argomenti data");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "value");
    assert_eq!(
        arguments[0]["content"],
        trace_sensitive_text(invalid_date).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        trace_sensitive_text(&normalized).to_json()
    );

    let patient_id = "persona-sintetica";
    let uid = "1.2.826.0.1.3680043.10.999.21";
    let expected_id = format!(
        "{:x}",
        Sha256::digest(format!("dicom-study\0{patient_id}\0{uid}").as_bytes())
    );
    let (id, _id_log, id_records) = traced(&temp, || super::study_id(patient_id, uid));
    assert_eq!(id, expected_id);
    let (enter, exit) = function_span(&id_records, "dicom::study_id");
    let arguments = enter["arguments"].as_array().expect("argomenti study_id");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "patient_id");
    assert_eq!(
        arguments[0]["content"],
        TraceValue::data(patient_id).to_json()
    );
    assert_eq!(arguments[1]["name"], "study_instance_uid");
    assert_eq!(arguments[1]["content"], TraceValue::data(uid).to_json());
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::data(expected_id.as_str()).to_json()
    );

    let container_id = "container-synthetic-7";
    let staging = temp
        .path()
        .join("build/staging/containers")
        .join(container_id);
    let instance_path = staging.join("instance.dcm");
    let (root, _root_log, root_records) =
        traced(&temp, || super::staging_root(&instance_path, container_id));
    assert_eq!(root.as_deref(), Some(staging.as_path()));
    let (enter, exit) = function_span(&root_records, "dicom::staging_root");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti staging_root");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &instance_path);
    assert_eq!(arguments[1]["name"], "container_id");
    assert_eq!(
        arguments[1]["content"],
        TraceValue::data(container_id).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({"kind":"data", "value":TraceValue::path(&staging).to_json()})
    );

    let extracted = temp
        .path()
        .join("api_key=synthetic-viewer-secret/staging/extracted");
    let html = extracted.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    let expected_viewer_root = extracted.join("IHE_PDI");
    let (viewer_root, viewer_log, viewer_records) =
        traced(&temp, || super::viewer_root(&extracted, &html));
    assert_eq!(viewer_root, expected_viewer_root);
    assert!(!viewer_log.contains("synthetic-viewer-secret"));
    let (enter, exit) = function_span(&viewer_records, "dicom::viewer_root");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti viewer_root");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "extracted");
    assert_eq!(arguments[0]["content"]["kind"], "secret_omitted");
    assert_eq!(arguments[1]["name"], "html");
    assert_eq!(arguments[1]["content"]["kind"], "secret_omitted");
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({"kind":"secret_omitted"})
    );

    let root = temp.path().join("extracted");
    let preferred = root.join("IHE_PDI/PAGES/STUDIES/STUDY1.HTM");
    let (priority, _priority_log, priority_records) =
        traced(&temp, || super::viewer_priority(&root, &preferred));
    assert_eq!(priority, 0);
    let (enter, exit) = function_span(&priority_records, "dicom::viewer_priority");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti viewer_priority");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "root");
    assert_path_content(&arguments[0]["content"], &root);
    assert_eq!(arguments[1]["name"], "path");
    assert_path_content(&arguments[1]["content"], &preferred);
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::data(0_u8).to_json()
    );

    let executable = temp.path().join("private/viewer.EXE");
    let (is_executable, _executable_log, executable_records) =
        traced(&temp, || super::is_executable_or_installer(&executable));
    assert!(is_executable);
    let (enter, exit) = function_span(&executable_records, "dicom::is_executable_or_installer");
    let arguments = enter["arguments"].as_array().expect("argomenti executable");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &executable);
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::data(true).to_json()
    );

    let dicom_path = temp.path().join("metadata.dcm");
    dicom_file(
        &dicom_path,
        Some(uid),
        Some("20260203"),
        Some("Studio sintetico"),
    );
    let (metadata, _metadata_log, metadata_records) =
        traced(&temp, || super::read_dicom_metadata(&dicom_path));
    assert_eq!(
        metadata,
        Some(super::DicomMetadata {
            study_instance_uid: Some(uid.to_owned()),
            study_date: Some("2026-02-03".to_owned()),
            study_description: Some("Studio sintetico".to_owned()),
        })
    );
    let (enter, exit) = function_span(&metadata_records, "dicom::read_dicom_metadata");
    let arguments = enter["arguments"].as_array().expect("argomenti metadata");
    assert_eq!(arguments.len(), 3);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &dicom_path);
    assert_eq!(arguments[1]["name"], "dicom_dataset_bytes");
    assert_eq!(
        arguments[1]["content"],
        serde_json::json!({"kind":"omitted", "reason":"external_component"})
    );
    assert_eq!(arguments[2]["name"], "read_until_tag");
    assert_eq!(
        arguments[2]["content"],
        TraceValue::data(format!("{:?}", dicom_core::Tag(0x7fe0, 0x0010))).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({
            "kind":"data",
            "value":{
                "metadata":{
                    "study_instance_uid":uid,
                    "study_date":"2026-02-03",
                    "study_description":"Studio sintetico"
                },
                "parser_error":null
            }
        })
    );

    let (is_instance, _instance_log, instance_records) =
        traced(&temp, || super::is_dicom_instance_path(&dicom_path));
    assert!(is_instance);
    let (enter, exit) = function_span(&instance_records, "dicom::is_dicom_instance_path");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti is_instance");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &dicom_path);
    assert_eq!(
        exit["result"]["value"],
        serde_json::json!({
            "return":true,
            "output":{"preamble_marker":[68,73,67,77], "is_dicom":true}
        })
    );

    let (required, required_log, required_records) = traced(&temp, || {
        super::index_requires_attribute("STUDY", "StudyDate")
    });
    assert!(required);
    let (enter, exit) = function_span(&required_records, "dicom::index_requires_attribute");
    assert_eq!(enter["arguments"][0]["name"], "record_type");
    assert_eq!(
        enter["arguments"][0]["content"],
        trace_sensitive_text("STUDY").to_json()
    );
    assert_eq!(enter["arguments"][1]["name"], "attribute");
    assert_eq!(
        enter["arguments"][1]["content"],
        trace_sensitive_text("StudyDate").to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::data(true).to_json()
    );
    assert!(!required_log.contains("synthetic-rule-secret"));
    let (secret_rule, secret_rule_log, secret_rule_records) = traced(&temp, || {
        super::index_requires_attribute("api_key=synthetic-rule-secret", "StudyDate")
    });
    assert!(!secret_rule);
    assert!(!secret_rule_log.contains("synthetic-rule-secret"));
    let (enter, _) = function_span(&secret_rule_records, "dicom::index_requires_attribute");
    assert_eq!(
        enter["arguments"][0]["content"],
        trace_sensitive_text("api_key=synthetic-rule-secret").to_json()
    );

    let warning = "STUDY FILEID: Type 1 key StudyDate is missing in the instance; written empty";
    let (fallback, warning_log, warning_records) = traced(&temp, || {
        super::dcmnorm_warning_requires_dicomdir_fallback(warning)
    });
    assert_eq!(fallback, Some(true));
    let (enter, exit) = function_span(
        &warning_records,
        "dicom::dcmnorm_warning_requires_dicomdir_fallback",
    );
    assert_eq!(enter["arguments"][0]["name"], "warning");
    assert_eq!(
        enter["arguments"][0]["content"],
        trace_sensitive_text(warning).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        crate::logging::trace_json_value(&serde_json::json!(Some(true))).to_json()
    );
    assert!(!warning_log.contains("synthetic-warning-secret"));

    let source_root = temp.path().join("api_key=synthetic-root-join-secret");
    let relative = Path::new("images/instance.dcm");
    let expected_path = source_root.join(relative);
    let (joined, join_log, join_records) =
        traced(&temp, || super::source_root_join(&source_root, relative));
    assert_eq!(joined.as_deref(), Some(expected_path.as_path()));
    let (enter, exit) = function_span(&join_records, "dicom::source_root_join");
    assert_eq!(enter["arguments"][0]["content"]["kind"], "secret_omitted");
    assert_path_content(&enter["arguments"][1]["content"], relative);
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::path(&expected_path).to_json()
    );
    assert!(!join_log.contains("synthetic-root-join-secret"));

    let traversal = Path::new("../outside.dcm");
    let (rejected, _, rejected_records) =
        traced(&temp, || super::source_root_join(&source_root, traversal));
    assert_eq!(rejected, None);
    let (_, exit) = function_span(&rejected_records, "dicom::source_root_join");
    assert_eq!(
        exit["result"]["value"]["output"],
        TraceValue::Data(Value::Null).to_json()
    );
}

#[test]
fn is_dicom_instance_path_traces_success_missing_and_invalid_markers() {
    let temp = TempDir::new();
    let valid_path = temp.path().join("valid.dcm");
    let mut valid_bytes = vec![0; 128];
    valid_bytes.extend_from_slice(b"DICM");
    fs::write(&valid_path, valid_bytes).expect("preambolo DICOM sintetico");

    let missing_path = temp.path().join("missing.dcm");
    let short_path = temp.path().join("short.dcm");
    fs::write(&short_path, vec![0; 131]).expect("file DICOM corto sintetico");
    let invalid_marker_path = temp.path().join("invalid-marker.dcm");
    let mut invalid_marker_bytes = vec![0; 128];
    invalid_marker_bytes.extend_from_slice(b"NOPE");
    fs::write(&invalid_marker_path, invalid_marker_bytes).expect("marker DICOM errato sintetico");

    for (path, expected_return, expected_marker) in [
        (&valid_path, true, Some(vec![68, 73, 67, 77])),
        (&missing_path, false, None),
        (&short_path, false, None),
        (&invalid_marker_path, false, Some(vec![78, 79, 80, 69])),
    ] {
        let (result, _, records) = traced(&temp, || super::is_dicom_instance_path(path));
        assert_eq!(result, expected_return, "risultato per {}", path.display());

        let (enter, exit) = function_span(&records, "dicom::is_dicom_instance_path");
        let call_id = enter["call_id"]
            .as_u64()
            .expect("call_id is_dicom_instance_path numerico");
        assert_eq!(enter["parent_call_id"], Value::Null);
        assert_eq!(enter["arguments"].as_array().unwrap().len(), 1);
        assert_eq!(enter["arguments"][0]["name"], "path");
        assert_path_content(&enter["arguments"][0]["content"], path);
        assert_eq!(exit["call_id"].as_u64(), Some(call_id));
        assert_eq!(
            exit["result"]["value"],
            serde_json::json!({
                "return": expected_return,
                "output": {
                    "preamble_marker": expected_marker,
                    "is_dicom": expected_return,
                }
            }),
            "risultato Trace per {}",
            path.display()
        );
    }
}

#[test]
fn short_digest_and_preview_html_trace_inputs_outputs_and_correlation() {
    let temp = TempDir::new();
    let utf8_bytes = b"synthetic DICOM digest payload";
    let binary_bytes = [0, 0xff, 0xfe];

    for (bytes, expected_input, expected_digest) in [
        (
            utf8_bytes.as_slice(),
            crate::logging::trace_sensitive_text("synthetic DICOM digest payload").to_json(),
            "afeaf1f5df9181ac",
        ),
        (
            binary_bytes.as_slice(),
            TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType).to_json(),
            "d590f90f7944340f",
        ),
    ] {
        let (digest, _, records) = traced(&temp, || super::short_digest(bytes));
        assert_eq!(digest, expected_digest);
        let (entry, exit) = function_span(&records, "dicom::short_digest");
        let call_id = entry["call_id"]
            .as_u64()
            .expect("call_id short_digest numerico");
        assert_eq!(entry["parent_call_id"], Value::Null);
        assert_eq!(
            entry["arguments"],
            serde_json::json!([
                {"name":"bytes", "content":expected_input},
            ])
        );
        assert_eq!(exit["call_id"].as_u64(), Some(call_id));
        assert_eq!(
            exit["result"]["value"]["output"],
            TraceValue::data(expected_digest).to_json()
        );
    }

    let image_data_uri = "data:image/jpeg;base64,c3ludGhldGlj";
    let (html, _, records) = traced(&temp, || super::preview_html(&[image_data_uri.to_owned()]));
    let (entry, exit) = function_span(&records, "dicom::preview_html");
    let call_id = entry["call_id"]
        .as_u64()
        .expect("call_id preview_html numerico");
    assert_eq!(entry["parent_call_id"], Value::Null);
    assert_eq!(
        entry["arguments"],
        serde_json::json!([
            {
                "name":"images",
                "content":crate::logging::trace_json_value(
                    &serde_json::json!([image_data_uri])
                ).to_json(),
            },
        ])
    );
    assert!(html.contains("Anteprima DICOM non diagnostica"));
    assert!(html.contains("const images=[\"data:image/jpeg;base64,c3ludGhldGlj\"]"));
    assert_eq!(exit["call_id"].as_u64(), Some(call_id));
    assert_eq!(
        exit["result"]["value"]["output"],
        crate::logging::trace_sensitive_text(&html).to_json()
    );
}

#[test]
fn dicom_projection_helpers_and_body_runner_trace_inputs_and_finish() {
    use std::collections::HashMap;

    let temp = TempDir::new();
    let path = temp.path().join("instance.dcm");
    let config = person(temp.path());
    let record = document(path.clone(), "dicom_file", "synthetic-document", None);
    let study = super::DicomStudy {
        study_id: "synthetic-study".to_owned(),
        patient_id: "synthetic-person".to_owned(),
        support_path: path.clone(),
        support_kind: "dicom_file".to_owned(),
        extracted_path: None,
        viewer_paths: vec![],
        html_viewer_path: None,
        warnings: vec!["api_key=synthetic-warning-secret".to_owned()],
        study_instance_uid: Some("1.2.3".to_owned()),
        study_date: None,
        study_description: None,
        instance_count: 1,
        support_paths: vec![path.clone()],
    };
    let media = super::DicomMedia {
        media_id: "synthetic-media".to_owned(),
        study_ids: vec![study.study_id.clone()],
        directory: temp.path().join("media"),
        instance_count: 1,
        warnings: vec![],
    };
    let preview = super::DicomPreview {
        study_id: study.study_id.clone(),
        instance_count: 1,
        warnings: vec![],
    };
    let mut file_ids = HashMap::new();
    file_ids.insert(path.clone(), PathBuf::from("IM000001"));

    let (digest, log, records) = traced(&temp, || {
        super::trace_path_list(std::slice::from_ref(&path));
        super::trace_file_ids(&file_ids);
        super::trace_warnings(&study.warnings);
        super::trace_person_paths(&config);
        super::trace_document(&record);
        super::trace_documents(std::slice::from_ref(&record));
        super::trace_study(&study);
        super::trace_studies(std::slice::from_ref(&study));
        super::trace_media(std::slice::from_ref(&media));
        super::trace_previews(std::slice::from_ref(&preview));
        super::trace_dicom_bytes(b"api_key=synthetic-byte-secret");
        super::short_digest(b"runner input").to_owned()
    });

    assert_eq!(digest.len(), 16);
    assert!(!log.contains("synthetic-warning-secret"));
    assert!(!log.contains("synthetic-byte-secret"));
    for function in [
        "trace_path_list",
        "trace_file_ids",
        "trace_warnings",
        "trace_person_paths",
        "trace_document",
        "trace_documents",
        "trace_study",
        "trace_studies",
        "trace_media",
        "trace_previews",
        "trace_dicom_bytes",
        "run_dicom_body",
    ] {
        let name = format!("dicom::{function}");
        let enters = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == name)
            .collect::<Vec<_>>();
        assert!(!enters.is_empty(), "span d'ingresso per {name}");
        for enter in enters {
            let call_id = enter["call_id"].as_u64().expect("call_id numerico");
            let exits = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == name
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect::<Vec<_>>();
            assert_eq!(exits.len(), 1, "uscita correlata per {name}#{call_id}");
            assert!(exits[0]["duration_ms"].as_u64().is_some());
        }
    }

    let (digest_entry, _) = function_span(&records, "dicom::short_digest");
    let (runner_entry, runner_exit) = function_span(&records, "dicom::run_dicom_body");
    assert_eq!(
        runner_entry["parent_call_id"].as_u64(),
        digest_entry["call_id"].as_u64()
    );
    assert_eq!(
        runner_entry["arguments"][0]["content"],
        TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType).to_json()
    );
    assert_eq!(
        runner_exit["result"]["value"]["output"],
        TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType).to_json()
    );
}

#[test]
fn copy_file_missing_source_traces_warning_and_failure_result() {
    let temp = TempDir::new();
    let source = temp.path().join("missing-source.dcm");
    let target = temp.path().join("media").join("missing-source.dcm");
    let mut warnings = vec!["warning precedente".to_owned()];

    let (copied, _, records) = traced(&temp, || super::copy_file(&source, &target, &mut warnings));

    assert!(!copied);
    assert!(target.parent().unwrap().is_dir());
    assert!(!target.exists());
    assert_eq!(warnings.len(), 2);
    assert_eq!(warnings[0], "warning precedente");
    assert!(warnings[1].starts_with(&format!(
        "{}: copia nel media non riuscita:",
        source.display()
    )));

    let (entry, exit) = function_span(&records, "dicom::copy_file");
    let call_id = entry["call_id"]
        .as_u64()
        .expect("call_id copy_file numerico");
    assert_eq!(entry["parent_call_id"], Value::Null);
    assert_eq!(
        entry["arguments"],
        serde_json::json!([
            {"name":"source", "content":TraceValue::path(&source).to_json()},
            {"name":"target", "content":TraceValue::path(&target).to_json()},
            {"name":"transferred_contents", "content":TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json()},
        ])
    );
    assert_eq!(exit["call_id"].as_u64(), Some(call_id));
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({
            "kind":"data",
            "value":{
                "copied":false,
                "bytes_copied":null,
                "warnings_added":[warnings[1]],
            }
        })
    );
}

#[test]
fn copy_file_trace_redacts_secret_path_in_failure_warning() {
    let temp = TempDir::new();
    let secret = "synthetic-dicom-copy-secret";
    let source = temp.path().join(format!("api_key={secret}.dcm"));
    let target = temp.path().join("media").join("image.dcm");
    let mut warnings = Vec::new();

    let (copied, log, records) =
        traced(&temp, || super::copy_file(&source, &target, &mut warnings));

    assert!(!copied);
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].contains(secret),
        "warning applicativo invariato"
    );
    assert!(!log.contains(secret));
    assert!(log.contains("[secret_omitted]"));

    let (entry, exit) = function_span(&records, "dicom::copy_file");
    let call_id = entry["call_id"].as_u64().expect("call_id copy_file");
    assert_eq!(
        entry["arguments"][0]["content"],
        TraceValue::Secret.to_json()
    );
    assert_eq!(exit["call_id"].as_u64(), Some(call_id));
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["warnings_added"][0],
        crate::logging::redact_secret_assignments(&warnings[0])
    );
}

#[test]
fn read_dicom_metadata_trace_redacts_secret_dataset_text() {
    let temp = TempDir::new();
    let secret = "synthetic-dicom-tag-secret";
    let path = temp.path().join("metadata.dcm");
    dicom_file(
        &path,
        Some("1.2.3"),
        Some("20260102"),
        Some(&format!("api_key={secret}")),
    );

    let (metadata, log, records) = traced(&temp, || super::read_dicom_metadata(&path));

    assert_eq!(
        metadata
            .as_ref()
            .and_then(|value| value.study_description.clone()),
        Some(format!("api_key={secret}"))
    );
    assert!(!log.contains(secret));
    assert!(log.contains("[secret_omitted]"));
    let (_, exit) = function_span(&records, "dicom::read_dicom_metadata");
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["metadata"]["study_description"],
        "api_key=[secret_omitted]"
    );
}

#[test]
fn synthetic_trace_records_dicom_boundaries_and_events_omit_private_details() {
    use crate::logging::{Component, Level, Session};

    let temp = TempDir::new();
    let container = document(
        temp.path().join("source/study.iso"),
        "dicom_iso",
        "container-trace",
        None,
    );
    let stage = temp.path().join("build/staging/containers/container-trace");
    fs::create_dir_all(&stage).expect("staging sintetico");
    #[cfg(unix)]
    let instance_path = {
        use std::os::unix::ffi::OsStringExt;
        stage.join(std::ffi::OsString::from_vec(b"IM-\xff.dcm".to_vec()))
    };
    #[cfg(not(unix))]
    let instance_path = stage.join("IM-trace.dcm");
    dicom_image(&instance_path);
    let dicomdir_path = stage.join("DICOMDIR");
    dicomdir(
        &dicomdir_path,
        &[(
            "1.2.826.0.1.3680043.10.999.3",
            "20260102",
            "Studio sintetico",
        )],
    );
    let instance = document(
        instance_path,
        "dicom_file",
        "instance-trace",
        Some("container-trace"),
    );
    let directory = document(
        dicomdir_path,
        "binary",
        "dicomdir-trace",
        Some("container-trace"),
    );

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let logs = temp.path().join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        let mut config = person(temp.path());
        config.local_build = temp.path().join(format!(
            "build-{suffix}-api_key=synthetic-dicom-path-secret"
        ));
        let result = session.scoped(|| {
            let _ = super::short_digest(b"api_key = synthetic-digest-secret; private bytes");
            let _ = super::preview_html(&["password = synthetic-preview-secret".to_owned()]);
            let studies = catalog_dicom_studies(
                &config,
                &[container.clone(), instance.clone(), directory.clone()],
            );
            let media = prepare_dicom_media(&config, &studies)?;
            let previews = generate_dicom_previews(&config, &studies)?;
            let manifest = config.local_build.join("synthetic-manifest.json");
            super::write_json_manifest(
                &manifest,
                serde_json::json!({
                    "nested": {"api_key": "synthetic-dicom-secret"},
                    "private_detail": "synthetic DICOM metadata",
                }),
            )?;
            Ok::<_, crate::operation::OperationError>((studies, media, previews))
        });
        let (studies, media, previews) = result.expect("pipeline DICOM sintetica");
        assert!(!studies.is_empty());
        assert_eq!(media.len(), 1);
        assert!(previews.iter().any(|preview| preview.instance_count == 1));
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            let records: Vec<Value> = log
                .lines()
                .map(|record| serde_json::from_str(record).expect("record JSON valido"))
                .collect();
            let person_trace =
                crate::logging::trace_sensitive_text(&format!("{config:#?}")).to_json();
            let person_paths_trace = super::trace_person_paths(&config).to_json();
            let studies_trace = super::trace_studies(&studies).to_json();

            let (media_entry, media_exit) = function_span(&records, "dicom::prepare_dicom_media");
            let media_call_id = media_entry["call_id"]
                .as_u64()
                .expect("call_id prepare_dicom_media numerico");
            assert_eq!(media_entry["parent_call_id"], Value::Null);
            assert_eq!(
                media_entry["arguments"],
                serde_json::json!([
                    {"name":"person", "content":person_trace},
                    {"name":"person_paths", "content":person_paths_trace},
                    {"name":"studies", "content":studies_trace},
                ])
            );
            assert_eq!(media_exit["call_id"].as_u64(), Some(media_call_id));
            assert_eq!(
                media_exit["result"]["value"]["output"],
                super::trace_media(&media).to_json()
            );
            let media_output = &media_exit["result"]["value"]["output"]["value"];
            assert_eq!(media_output.as_array().unwrap().len(), 1);
            assert_eq!(media_output[0]["value"]["instance_count"], 1);

            let (previews_entry, previews_exit) =
                function_span(&records, "dicom::generate_dicom_previews");
            let previews_call_id = previews_entry["call_id"]
                .as_u64()
                .expect("call_id generate_dicom_previews numerico");
            assert_ne!(media_call_id, previews_call_id);
            assert_eq!(previews_entry["parent_call_id"], Value::Null);
            assert_eq!(
                previews_entry["arguments"],
                serde_json::json!([
                    {"name":"person", "content":person_trace},
                    {"name":"person_paths", "content":person_paths_trace},
                    {"name":"studies", "content":studies_trace},
                ])
            );
            assert_eq!(previews_exit["call_id"].as_u64(), Some(previews_call_id));
            assert_eq!(
                previews_exit["result"]["value"]["output"],
                super::trace_previews(&previews).to_json()
            );
            let previews_output = &previews_exit["result"]["value"]["output"]["value"];
            assert_eq!(previews_output.as_array().unwrap().len(), previews.len());
            assert!(
                previews_output
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|preview| preview["instance_count"] == 1)
            );

            let decoder_entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == "dicom::pixel_decoder_boundary"
                })
                .collect();
            assert_eq!(
                decoder_entries.len(),
                previews
                    .iter()
                    .map(|preview| preview.instance_count)
                    .sum::<usize>()
            );
            for decoder_entry in decoder_entries {
                let decoder_call_id = decoder_entry["call_id"]
                    .as_u64()
                    .expect("call_id pixel_decoder_boundary numerico");
                assert_eq!(
                    logical_parent_call_id(&records, decoder_entry["parent_call_id"].as_u64()),
                    Some(previews_call_id)
                );
                let decoder_exits: Vec<_> = records
                    .iter()
                    .filter(|record| {
                        record["type"] == "function_exit"
                            && record["function"] == "dicom::pixel_decoder_boundary"
                            && record["call_id"].as_u64() == Some(decoder_call_id)
                    })
                    .collect();
                assert_eq!(decoder_exits.len(), 1);
                let decoder_exit = decoder_exits[0];
                assert_eq!(decoder_exit["outcome"], "returned");
                assert!(decoder_exit["duration_ms"].as_u64().is_some());
                assert_eq!(decoder_exit["call_id"].as_u64(), Some(decoder_call_id));

                let decoder_args = decoder_entry["arguments"].as_array().unwrap();
                assert_eq!(decoder_args.len(), 5);
                assert_eq!(decoder_args[0]["name"], "source_path");
                assert_eq!(
                    decoder_args[0]["content"],
                    TraceValue::path(&instance.path).to_json()
                );
                assert_eq!(decoder_args[1]["name"], "study_id");
                let study_id = decoder_args[1]["content"]["value"].as_str().unwrap();
                assert!(studies.iter().any(|study| study.study_id == study_id));
                assert_eq!(
                    decoder_args[1]["content"],
                    TraceValue::data(study_id).to_json()
                );
                assert_eq!(decoder_args[2]["name"], "pixel_data");
                assert_eq!(
                    decoder_args[2]["content"],
                    TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json()
                );
                assert_eq!(decoder_args[3]["name"], "decoded_image_bytes");
                assert_eq!(
                    decoder_args[3]["content"],
                    TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json()
                );
                assert_eq!(decoder_args[4]["name"], "jpeg_quality");
                assert_eq!(decoder_args[4]["content"], TraceValue::data(95).to_json());

                let decoder_result = &decoder_exit["result"]["value"];
                assert_eq!(decoder_result["return"], "ok");
                let preview_path = config
                    .local_build
                    .join("dicom-previews")
                    .join(study_id)
                    .join("00001.jpg");
                assert_eq!(
                    decoder_result["output"]["preview_path"],
                    TraceValue::path(&preview_path).to_json()
                );
                assert!(preview_path.is_file());
                assert_eq!(
                    decoder_result["output"]["dimensions"],
                    serde_json::json!([2, 2])
                );
                assert_eq!(
                    decoder_result["output"]["jpeg_bytes"],
                    TraceValue::Omitted(crate::logging::TraceOmission::ExternalComponent).to_json()
                );
            }

            assert!(log.contains("dicom::catalog_dicom_studies"));
            assert!(log.contains("dicom::studies_from_dicomdir"));
            assert!(log.contains("directory_record_sequence"));
            assert!(log.contains("dicom::read_dicom_metadata"));
            assert!(log.contains("dicom_dataset_bytes"));
            assert!(log.contains("dicom::validate_dicomdir"));
            assert!(log.contains("dicom::copy_file"));
            assert!(log.contains("dicom::write_json_manifest"));
            assert!(log.contains("private bytes"));
            assert!(log.contains("secret_omitted"));
            assert!(log.contains("synthetic DICOM metadata"));
            assert!(log.contains("secret_omitted"));
            assert!(!log.contains("synthetic-dicom-path-secret"));
            assert!(!log.contains("synthetic-dicom-secret"));
            assert!(!log.contains("synthetic-digest-secret"));
            assert!(!log.contains("synthetic-preview-secret"));
            assert!(log.contains("transferred_contents"));
            assert!(log.contains("dicom::pixel_decoder_boundary"));
            assert!(log.contains("pixel_data"));
            assert!(log.contains("decoded_image_bytes"));
            assert!(log.contains("jpeg_bytes"));
            assert!(log.contains("external_component"));
            assert!(log.contains("1.2.826.0.1.3680043.10.999.3"));
            #[cfg(unix)]
            {
                assert!(log.contains("unix_bytes"));
                assert!(log.contains("255"));
            }
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("1.2.826.0.1.3680043.10.999.3"));
            assert!(!log.contains("SYNTHETIC^PATIENT"));
            assert!(!log.contains("synthetic DICOM metadata"));
            assert!(!log.contains("private bytes"));
            assert!(!log.contains("synthetic-digest-secret"));
            assert!(!log.contains("synthetic-preview-secret"));
            assert!(!log.contains("synthetic-dicom-secret"));
        }
    }
}

#[test]
fn synthetic_trace_validates_dicomdir_image_references_and_rejections() {
    let temp = TempDir::new();
    let source_root = temp.path().join("source");
    let valid_instance = source_root.join("PT/ST/SE/IM000001");
    fs::create_dir_all(valid_instance.parent().expect("directory istanza"))
        .expect("directory DICOM sintetica");
    dicom_image(&valid_instance);

    let check_validation = |path: &Path, expected: bool| {
        let (result, _log, records) =
            traced(&temp, || super::validate_dicomdir(path, &source_root));
        assert_eq!(result, expected);
        let (entry, exit) = function_span(&records, "dicom::validate_dicomdir");
        let call_id = entry["call_id"].as_u64().expect("call_id validator");
        assert_eq!(entry["parent_call_id"], Value::Null);
        assert_eq!(
            entry["arguments"],
            serde_json::json!([
                {"name":"path", "content":TraceValue::path(path).to_json()},
                {"name":"source_root", "content":TraceValue::path(&source_root).to_json()},
                {
                    "name":"directory_record_sequence",
                    "content":{"kind":"omitted", "reason":"external_component"},
                },
            ])
        );
        assert_eq!(exit["call_id"].as_u64(), Some(call_id));
        assert_eq!(
            exit["result"]["value"]["output"],
            TraceValue::data(expected).to_json()
        );
    };

    let valid_directory = temp.path().join("DICOMDIR-valid-image");
    dicomdir_with_image_reference(&valid_directory, "PT\\ST\\SE\\IM000001");
    check_validation(&valid_directory, true);

    let traversal_directory = temp.path().join("DICOMDIR-path-traversal");
    dicomdir_with_image_reference(&traversal_directory, "..\\outside.dcm");
    check_validation(&traversal_directory, false);

    let missing_target_directory = temp.path().join("DICOMDIR-missing-target");
    dicomdir_with_image_reference(&missing_target_directory, "PT\\ST\\SE\\MISSING");
    check_validation(&missing_target_directory, false);
}

#[test]
fn dicomdir_trace_distinguishes_open_and_sequence_outcomes_while_events_stay_terse() {
    let temp = TempDir::new();
    let config = person(temp.path());
    let assert_read_state = |record: DocumentRecord,
                             expected_state: &str,
                             expected_items: Option<usize>,
                             expected_studies: Option<usize>,
                             expected_result_count: usize,
                             expect_parser_error: bool| {
        let (studies, _log, records) =
            traced(&temp, || super::studies_from_dicomdir(&config, &record));
        assert_eq!(studies.len(), expected_result_count);
        let (_, exit) = function_span(&records, "dicom::studies_from_dicomdir");
        let output = &exit["result"]["value"]["output"]["value"];
        assert_eq!(output["directory_record_sequence_state"], expected_state);
        assert_eq!(
            output["directory_record_item_count"],
            serde_json::json!(expected_items)
        );
        assert_eq!(
            output["distinct_study_count"],
            serde_json::json!(expected_studies)
        );
        assert_eq!(
            output["parser_error"]["kind"] == "data",
            expect_parser_error
        );
        assert_eq!(output["studies"]["kind"], "data");
    };

    let missing_path = temp.path().join("missing-DICOMDIR");
    assert_read_state(
        document(missing_path, "binary", "dicomdir-open-error", None),
        "open_failed",
        None,
        None,
        0,
        true,
    );

    let missing_sequence_path = temp.path().join("DICOMDIR-missing-sequence");
    dicom_file(
        &missing_sequence_path,
        Some("1.2.826.0.1.3680043.10.999.10"),
        None,
        None,
    );
    assert_read_state(
        document(
            missing_sequence_path,
            "binary",
            "dicomdir-missing-sequence",
            None,
        ),
        "sequence_missing",
        None,
        None,
        0,
        false,
    );

    let non_sequence_path = temp.path().join("DICOMDIR-non-sequence");
    let mut non_sequence_dataset = Vec::new();
    element(
        &mut non_sequence_dataset,
        (0x0004, 0x1220),
        "LO",
        b"not a sequence",
    );
    write_dicom(&non_sequence_path, non_sequence_dataset);
    assert_read_state(
        document(non_sequence_path, "binary", "dicomdir-non-sequence", None),
        "sequence_not_sequence",
        None,
        None,
        0,
        false,
    );

    let empty_sequence_path = temp.path().join("DICOMDIR-empty-sequence");
    dicomdir(&empty_sequence_path, &[]);
    assert_read_state(
        document(
            empty_sequence_path,
            "binary",
            "dicomdir-empty-sequence",
            None,
        ),
        "sequence_empty",
        Some(0),
        Some(0),
        0,
        false,
    );

    let successful_path = temp.path().join("DICOMDIR-success");
    dicomdir(
        &successful_path,
        &[(
            "1.2.826.0.1.3680043.10.999.11",
            "20260102",
            "Studio DICOMDIR sintetico",
        )],
    );
    assert_read_state(
        document(successful_path.clone(), "binary", "dicomdir-success", None),
        "sequence_read",
        Some(1),
        Some(1),
        1,
        false,
    );

    let successful_document = document(successful_path.clone(), "binary", "dicomdir-trace", None);
    let (_, _, records) = traced(&temp, || {
        super::studies_from_dicomdir(&config, &successful_document)
    });
    let (parser_entry, _) = function_span(&records, "dicom::studies_from_dicomdir");
    let parser_call_id = parser_entry["call_id"]
        .as_u64()
        .expect("call_id parser DICOMDIR numerico");
    assert_eq!(parser_entry["parent_call_id"], Value::Null);

    for (tag, expected_value) in [
        (super::DIRECTORY_RECORD_TYPE, Some("STUDY")),
        (
            super::STUDY_INSTANCE_UID,
            Some("1.2.826.0.1.3680043.10.999.11"),
        ),
        (super::STUDY_DATE, Some("20260102")),
        (super::STUDY_DESCRIPTION, Some("Studio DICOMDIR sintetico")),
    ] {
        let expected_tag = TraceValue::data(format!("{tag:?}")).to_json();
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "dicom::element_text"
                    && record["arguments"][0]["name"] == "tag"
                    && record["arguments"][0]["content"] == expected_tag
            })
            .collect();
        assert_eq!(entries.len(), 1, "span unica element_text per {tag:?}");
        let entry = entries[0];
        let call_id = entry["call_id"]
            .as_u64()
            .expect("call_id element_text numerico");
        assert_eq!(
            logical_parent_call_id(&records, entry["parent_call_id"].as_u64()),
            Some(parser_call_id)
        );
        assert_eq!(entry["arguments"].as_array().unwrap().len(), 2);
        assert_eq!(
            entry["arguments"][1]["content"],
            serde_json::json!({"kind":"omitted", "reason":"external_component"})
        );

        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "dicom::element_text"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita element_text correlata per {tag:?}");
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        assert_eq!(
            exit["result"]["value"]["output"],
            TraceValue::data(expected_value).to_json()
        );
    }

    let (events, events_path) = Session::create_in_directory_with_level(
        &temp.path().join("dicomdir-events"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let event_result = events.scoped(|| {
        super::studies_from_dicomdir(
            &config,
            &document(successful_path, "binary", "dicomdir-events", None),
        )
    });
    assert_eq!(event_result.len(), 1);
    drop(events);
    let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!events_log.contains("function_enter"));
    assert!(!events_log.contains("directory_record_sequence_state"));
    assert!(!events_log.contains("sequence_read"));
}

#[test]
fn structured_catalog_covers_production_ids_and_preserves_opaque_arguments() {
    use crate::operation::{ErrorCode, OperationError, OperationLocale};
    use regex::Regex;
    use std::collections::BTreeSet;

    let source = include_str!("../dicom.rs");
    // Filesystem tuples have an additional legacy prefix before the two templates.
    let declarations = Regex::new(
        r#"(?s)\"(dicom\.[a-z_.]+)\"\s*,\s*(?:\"(?:\\.|[^\"\\])*\"\s*,\s*)?\"((?:\\.|[^\"\\])*)\"\s*,\s*\"((?:\\.|[^\"\\])*)\""#,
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
    assert_eq!(ids.len(), 11, "review structured dicom inventory");
    let id_pattern = Regex::new(r#"\"(dicom\.[a-z_.]+)\""#).unwrap();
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
