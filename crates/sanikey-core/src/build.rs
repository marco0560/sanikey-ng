//! Build locali per una persona o per tutti i profili abilitati.

mod localization;

#[cfg(test)]
mod tests;

use crate::aifa::{
    LocalizedLeafletDownloadFailure, LocalizedLeafletDownloadResult,
    download_confirmed_leaflets_localized,
};
use crate::config::{AccountsConfig, PersonConfig};
use crate::containers::{ContainerStagingResult, stage_container_documents};
use crate::database::build_database;
use crate::dicom::{DicomStudy, generate_dicom_previews, prepare_dicom_media};
use crate::exports::generate_exports;
use crate::frontend::build_frontend;
use crate::inventory::{find_duplicate_documents, scan_document_inventory};
use crate::logging::{Component, TraceField, TraceValue, redact_secret_assignments, trace_current};
use crate::metadata::{
    CuratedMetadata, DocumentRecord, ObservationConflict,
    load_curated_metadata_for_build_with_exclusions, load_curated_metadata_with_current_imports,
    prepare_people_metadata_for_build,
};
use crate::observation_imports::ensure_observation_imports_current;
use crate::office::{OfficeRenderOutcome, render_office_document, supports_conversion};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use crate::parameter_reports::{write_parameter_extraction_reports, write_parameter_rejections};
use crate::parameter_rules::{
    ParameterBuildResult, ParameterRules, build_parameter_slices, load_patient_parameter_rules,
};
use crate::parameter_slices::{
    discover_configured_candidates, normalize_label, validate_discovery_settings_for_build,
};
use crate::pdf::{
    ExtractedText, PdfExtractionOptions, TextPageSpan, extract_pdf_text_with_worker_budget,
};
use crate::vital_signs::{extract_vital_signs, merge_vital_signs};
use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_SCHEMA_VERSION: u64 = 1;
const DIRECT_TEXT_EXTRACTION_VERSION: u64 = 1;
static NEXT_CLI_TEMP_DIRECTORY: AtomicU64 = AtomicU64::new(0);

macro_rules! trace_build_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths [$($result_path_name:literal => $result_path:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || {
            Vec::from([
                $(TraceField::new($name, trace_debug($value)),)*
                $(TraceField::new($path_name, TraceValue::path($path)),)*
                $(TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = ($body)();
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "format": "rust_debug",
                "value": redact_secret_assignments(&format!("{result:#?}")),
                "native_paths": Vec::<Value>::from([
                    $(json!({"name": $result_path_name, "value": $result_path(&result).to_json()}),)*
                ]),
            })));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths [$($result_path_name:literal => $result_path:expr),* $(,)?], $body:expr) => {{
        trace_build_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths [$($result_path_name => $result_path),*], $body)
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], $body:expr) => {{
        trace_build_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [$($field_name => $field_value),*], result_paths [], $body)
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], $body:expr) => {{
        trace_build_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths [], $body)
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        trace_build_call!($function, [$($name => $value),*], paths [], fields [], result_paths [], $body)
    };
}

macro_rules! trace_build_operation_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths [$($result_path_name:literal => $result_path:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || {
            Vec::from([
                $(TraceField::new($name, trace_debug($value)),)*
                $(TraceField::new($path_name, TraceValue::path($path)),)*
                $(TraceField::new($field_name, $field_value),)*
            ])
        });
        let result: Result<_, OperationError> = ($body)();
        if let Some(trace) = trace {
            let mut result_value = trace_build_operation_result(&result);
            result_value["native_paths"] = Value::Array(Vec::from([
                $(json!({"name": $result_path_name, "value": $result_path(&result).to_json()}),)*
            ]));
            let _ = trace.finish(TraceValue::Data(result_value));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths [$($result_path_name:literal => $result_path:expr),* $(,)?], $body:expr) => {
        trace_build_operation_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths [$($result_path_name => $result_path),*], $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], $body:expr) => {
        trace_build_operation_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [$($field_name => $field_value),*], result_paths [], $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], $body:expr) => {
        trace_build_operation_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths [], $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        trace_build_operation_call!($function, [$($name => $value),*], paths [], fields [], result_paths [], $body)
    };
}

macro_rules! trace_build_projection_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], data $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let projected = ($body)();
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(projected.clone()));
        }
        projected
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let projected = ($body)();
        if let Some(trace) = trace {
            let _ = trace.finish(projected.clone());
        }
        projected
    }};
    ($function:literal, $body:expr) => {
        trace_build_projection_call!($function, [], $body)
    };
}

#[cfg(test)]
use trace_build_operation_call;

fn trace_build_operation_result<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> Value {
    trace_build_projection_call!("build::trace_build_operation_result", [
        "result" => match result {
            Ok(_) => TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
            Err(error) => TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]),
        }
    ], data || match result {
        Ok(_) => json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{result:#?}")),
        }),
        Err(error) => json!({
            "format": "operation_error",
            "code": error.code().as_str(),
            "message": error.trace_message_projection().to_json(),
        }),
    })
}

fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    trace_build_projection_call!("build::trace_debug", [
        "value" => TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType)
    ], || {
        TraceValue::Data(json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{value:#?}")),
        }))
    })
}

fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    trace_build_projection_call!("build::trace_person_paths", [
        "person" => TraceValue::Data(json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{person:#?}"))
        })),
        "source_documents" => TraceValue::path(&person.source_documents),
        "metadata_directory" => TraceValue::path(&person.metadata_directory),
        "local_build" => TraceValue::path(&person.local_build),
        "optional_paths" => TraceValue::Data(json!({
            "ui.background_image": person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
            "search.dictionary": person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())
        }))
    ], || TraceValue::Data(json!([
        {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
        {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
        {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
        {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json())},
        {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())}
    ])))
}

fn trace_accounts_paths(config: &AccountsConfig) -> TraceValue {
    trace_build_projection_call!("build::trace_accounts_paths", [
        "config" => TraceValue::Data(json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{config:#?}"))
        })),
        "config_path" => TraceValue::path(&config.path),
        "global_optional_paths" => TraceValue::Data(json!({
            "ui.background_image": config.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
            "search.dictionary": config.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())
        })),
        "people" => TraceValue::Data(json!(config.people.iter().enumerate().map(|(index, person)| json!({
            "index": index,
            "id": redact_secret_assignments(&person.id),
            "paths": {
                "source_documents": TraceValue::path(&person.source_documents).to_json(),
                "metadata_directory": TraceValue::path(&person.metadata_directory).to_json(),
                "local_build": TraceValue::path(&person.local_build).to_json(),
                "ui.background_image": person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
                "search.dictionary": person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())
            }
        })).collect::<Vec<_>>()))
    ], || TraceValue::Data(json!({
        "config_path": TraceValue::path(&config.path).to_json(),
        "people": config.people.iter().enumerate().map(|(index, person)| json!({
            "index": index,
            "id": redact_secret_assignments(&person.id),
            "paths": trace_person_paths(person).to_json(),
        })).collect::<Vec<_>>(),
        "ui.background_image": config.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
        "search.dictionary": config.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())
    })))
}

fn trace_document_paths(documents: &[DocumentRecord]) -> TraceValue {
    trace_build_projection_call!("build::trace_document_paths", [
        "documents_debug" => TraceValue::Data(json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{documents:#?}"))
        })),
        "documents" => TraceValue::Data(Value::Array(documents.iter().enumerate().map(|(index, document)| json!({
            "index": index,
            "document_id": redact_secret_assignments(&document.document_id),
            "path": TraceValue::path(&document.path).to_json()
        })).collect()))
    ], || TraceValue::Data(Value::Array(
        documents
            .iter()
            .enumerate()
            .map(|(index, document)| {
                json!({
                    "index": index,
                    "document_id": redact_secret_assignments(&document.document_id),
                    "path": TraceValue::path(&document.path).to_json(),
                })
            })
            .collect(),
    )))
}

fn trace_path_vector(paths: &[PathBuf]) -> TraceValue {
    trace_build_projection_call!("build::trace_path_vector", [
        "paths" => TraceValue::Data(Value::Array(paths.iter().enumerate().map(|(index, path)| json!({
            "index": index,
            "path": TraceValue::path(path).to_json()
        })).collect()))
    ], || TraceValue::Data(json!({
        "format": "rust_debug_with_native_paths",
        "rust_debug": redact_secret_assignments(&format!("{paths:#?}")),
        "paths": paths.iter().enumerate().map(|(index, path)| json!({
            "index": index,
            "path": TraceValue::path(path).to_json(),
        })).collect::<Vec<_>>(),
    })))
}

fn trace_path_result(result: &Result<PathBuf, OperationError>) -> TraceValue {
    trace_build_projection_call!("build::trace_path_result", [
        "result" => match result {
            Ok(path) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("complete")),
                TraceField::new("path", TraceValue::path(path)),
            ]),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]),
        }
    ], || TraceValue::Data(json!({
        "state": if result.is_ok() {"complete"} else {"error"},
        "path": result.as_ref().ok().map(|path| TraceValue::path(path).to_json())
    })))
}

fn trace_path<T: AsRef<Path>>(path: &T) -> TraceValue {
    trace_build_projection_call!("build::trace_path", [
        "path" => TraceValue::path(path.as_ref())
    ], || TraceValue::path(path.as_ref()))
}

fn trace_document_result_paths<T: AsRef<[DocumentRecord]>>(documents: &T) -> TraceValue {
    trace_build_projection_call!("build::trace_document_result_paths", [
        "documents_debug" => TraceValue::Data(json!({
            "format": "rust_debug",
            "value": redact_secret_assignments(&format!("{:#?}", documents.as_ref()))
        })),
        "documents" => TraceValue::Data(Value::Array(documents.as_ref().iter().enumerate().map(|(index, document)| json!({
            "index": index,
            "document_id": redact_secret_assignments(&document.document_id),
            "path": TraceValue::path(&document.path).to_json()
        })).collect()))
    ], || {
        let documents = documents.as_ref();
        TraceValue::Data(Value::Array(documents.iter().enumerate().map(|(index, document)| json!({
            "index": index,
            "document_id": redact_secret_assignments(&document.document_id),
            "path": TraceValue::path(&document.path).to_json(),
        })).collect()))
    })
}

fn trace_patient_result_paths(result: &Result<PatientBuildResult, OperationError>) -> TraceValue {
    trace_build_projection_call!("build::trace_patient_result_paths", [
        "result" => match result {
            Ok(patient) => TraceValue::Data(json!({
                "format": "rust_debug",
                "value": redact_secret_assignments(&format!("{patient:#?}"))
            })),
            Err(error) => TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]),
        },
        "error" => result.as_ref().err().map_or_else(
            || TraceValue::data(Value::Null),
            |error| TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ])
        ),
        "patient_id" => result.as_ref().ok().map_or_else(
            || TraceValue::data(Value::Null),
            |patient| TraceValue::data(redact_secret_assignments(&patient.patient_id))
        ),
        "paths" => TraceValue::Data(result.as_ref().ok().map_or(Value::Null, |patient| json!([
            TraceValue::path(&patient.build_root).to_json(),
            TraceValue::path(&patient.database).to_json(),
            TraceValue::path(&patient.manifest).to_json(),
            TraceValue::path(&patient.checksums).to_json(),
            TraceValue::path(&patient.report).to_json()
        ])))
    ], || {
    let paths = result.as_ref().ok().map(|result| {
        json!([
            {"name":"build_root","path":TraceValue::path(&result.build_root).to_json()},
            {"name":"database","path":TraceValue::path(&result.database).to_json()},
            {"name":"manifest","path":TraceValue::path(&result.manifest).to_json()},
            {"name":"checksums","path":TraceValue::path(&result.checksums).to_json()},
            {"name":"report","path":TraceValue::path(&result.report).to_json()}
        ])
    });
    TraceValue::Data(
        json!({"state": if result.is_ok() {"complete"} else {"error"}, "paths": paths}),
    )
    })
}

fn trace_patient_results_paths(
    result: &Result<Vec<PatientBuildResult>, OperationError>,
) -> TraceValue {
    trace_build_projection_call!("build::trace_patient_results_paths", [
        "result" => match result {
            Ok(patients) => TraceValue::Data(json!({
                "format": "rust_debug",
                "value": redact_secret_assignments(&format!("{patients:#?}"))
            })),
            Err(error) => TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]),
        },
        "error" => result.as_ref().err().map_or_else(
            || TraceValue::data(Value::Null),
            |error| TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ])
        ),
        "patients" => TraceValue::Data(json!(result.as_ref().ok().map(|patients| patients.iter().enumerate().map(|(index, patient)| json!({
            "index": index,
            "patient_id": redact_secret_assignments(&patient.patient_id),
            "paths": [
                TraceValue::path(&patient.build_root).to_json(),
                TraceValue::path(&patient.database).to_json(),
                TraceValue::path(&patient.manifest).to_json(),
                TraceValue::path(&patient.checksums).to_json(),
                TraceValue::path(&patient.report).to_json()
            ]
        })).collect::<Vec<_>>())))
    ], || TraceValue::Data(json!({
        "state": if result.is_ok() {"complete"} else {"error"},
        "patients": result.as_ref().ok().map(|patients| patients.iter().enumerate().map(|(index, patient)| json!({
            "index": index,
            "patient_id": redact_secret_assignments(&patient.patient_id),
            "paths": [
                {"name":"build_root","path":TraceValue::path(&patient.build_root).to_json()},
                {"name":"database","path":TraceValue::path(&patient.database).to_json()},
                {"name":"manifest","path":TraceValue::path(&patient.manifest).to_json()},
                {"name":"checksums","path":TraceValue::path(&patient.checksums).to_json()},
                {"name":"report","path":TraceValue::path(&patient.report).to_json()}
            ]
        })).collect::<Vec<_>>())
    })))
}

/// Modalità di build disponibili.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BuildMode {
    /// Ricalcola il testo e ricostruisce gli artefatti.
    Full,
    /// Riutilizza il testo estratto quando identità e digest coincidono.
    #[default]
    Incremental,
    /// Ricostruisce gli artefatti senza riutilizzare il testo in cache.
    Validation,
}

impl BuildMode {
    fn as_str(self) -> &'static str {
        trace_build_call!("build::BuildMode::as_str", ["self" => &self], || {
            match self {
                Self::Full => "full",
                Self::Incremental => "incremental",
                Self::Validation => "validation",
            }
        })
    }
}

/// Opzioni condivise dalle build singole e multi-persona.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BuildOptions {
    /// Modalità di build.
    pub mode: BuildMode,
    /// Ripete l'OCR dei PDF che contengono già testo digitale sufficiente.
    pub force_pdf_ocr: bool,
    /// Riserva per il livello di diagnostica parametri della baseline.
    pub parameter_debug: bool,
}

/// Contatori della build di una persona.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BuildCounts {
    /// Documenti sorgente distinti.
    pub documents: usize,
    /// Documenti derivati dallo staging dei contenitori.
    pub derived_documents: usize,
    /// Istanze DICOM rilevate.
    pub dicom_instances: usize,
    /// Record sorgente e derivati complessivi.
    pub total_records: usize,
    /// Documenti estratti durante questa build.
    pub extracted_documents: usize,
    /// Documenti riutilizzati dalla cache.
    pub cached_documents: usize,
}

/// Esito della build locale per una persona.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PatientBuildResult {
    /// Identificatore stabile della persona.
    pub patient_id: String,
    /// Directory degli artefatti locali.
    pub build_root: PathBuf,
    /// Contatori dei documenti elaborati.
    pub counts: BuildCounts,
    /// Numero di gruppi di duplicati rilevati.
    pub duplicates: usize,
    /// Avvisi non bloccanti.
    pub warnings: usize,
    /// Messaggi degli avvisi non bloccanti.
    pub warning_messages: Vec<String>,
    /// Database SQLite prodotto.
    pub database: PathBuf,
    /// Manifest della build.
    pub manifest: PathBuf,
    /// Checksum di tutti gli artefatti locali.
    pub checksums: PathBuf,
    /// Report della build.
    pub report: PathBuf,
}

struct PreparedPatient {
    person: PersonConfig,
    metadata: CuratedMetadata,
    parameter_rules: Option<ParameterRules>,
}

#[derive(Debug)]
struct ExtractionResult {
    items: Vec<ExtractedText>,
    extracted: usize,
    cached: usize,
}

/// Costruisce gli artefatti locali per una persona.
///
/// La configurazione dei parametri viene validata prima di creare la directory
/// di build. La cache è limitata al testo estratto e resta sotto `local_build`.
///
/// # Errors
///
/// Restituisce un errore se la configurazione, i metadati, una fonte o un
/// artefatto della build non è valido o non può essere elaborato.
pub fn build_patient(
    person: &PersonConfig,
    options: BuildOptions,
) -> Result<PatientBuildResult, OperationError> {
    build_patient_with_excluded_sources(person, options, &[])
}

/// Costruisce gli artefatti locali omettendo dalla build i percorsi sorgente indicati.
///
/// I percorsi devono corrispondere a quelli restituiti dall'inventario della
/// persona. L'esclusione vale solo per questa build: gli originali non vengono
/// modificati e gli altri input mantengono il comportamento ordinario.
///
/// # Errors
///
/// Restituisce gli stessi errori di [`build_patient`]. I percorsi non presenti
/// nell'inventario vengono ignorati.
pub fn build_patient_with_excluded_sources(
    person: &PersonConfig,
    options: BuildOptions,
    excluded_source_paths: &[PathBuf],
) -> Result<PatientBuildResult, OperationError> {
    trace_build_operation_call!(
        "build::build_patient",
        ["person" => person, "options" => &options],
        paths [
            "source_documents" => &person.source_documents,
            "metadata_directory" => &person.metadata_directory,
            "local_build" => &person.local_build,
        ],
        fields [
            "person_native_paths" => trace_person_paths(person),
            "excluded_source_paths" => trace_path_vector(excluded_source_paths),
        ],
        result_paths ["patient_native_paths" => trace_patient_result_paths],
        || {
            let parameter_rules = load_person_parameter_rules(person)?;
            let metadata = load_curated_metadata_with_current_imports(
                &person.metadata_directory,
                &person.source_documents,
            )?;
            build_prepared_patient(
                person.clone(),
                metadata,
                parameter_rules,
                options,
                excluded_source_paths,
                &[],
                &mut |_| {},
            )
        }
    )
}

/// Costruisce una persona omettendo punti esplicitamente selezionati tra i conflitti correnti.
///
/// Le esclusioni sono verificate sui dati attuali e non modificano i file sorgente.
///
/// # Errors
///
/// Rifiuta selezioni obsolete, conflitti non esclusi e ogni errore ordinario della build.
pub fn build_patient_with_observation_exclusions(
    person: &PersonConfig,
    options: BuildOptions,
    excluded_source_paths: &[PathBuf],
    exclusions: &[ObservationConflict],
) -> Result<PatientBuildResult, OperationError> {
    build_patient_with_progress(
        person,
        options,
        excluded_source_paths,
        exclusions,
        &mut |_| {},
    )
}

/// Costruisce una persona notificando avanzamenti indicativi delle fasi completate.
///
/// I valori sono monotoni da 0 a 100; 100 è emesso solo dopo il successo.
/// Le fasi hanno pesi convenzionali e non rappresentano una stima del tempo.
///
/// # Errors
///
/// Restituisce gli stessi errori di [`build_patient_with_observation_exclusions`].
pub fn build_patient_with_progress(
    person: &PersonConfig,
    options: BuildOptions,
    excluded_source_paths: &[PathBuf],
    exclusions: &[ObservationConflict],
    progress: &mut dyn FnMut(u8),
) -> Result<PatientBuildResult, OperationError> {
    progress(0);
    trace_build_operation_call!(
        "build::build_patient_with_observation_exclusions",
        ["person" => person, "options" => &options],
        paths ["metadata_directory" => &person.metadata_directory],
        fields ["exclusion_count" => TraceValue::data(exclusions.len())],
        result_paths ["patient_native_paths" => trace_patient_result_paths],
        || {
            let parameter_rules = load_person_parameter_rules(person)?;
            let metadata = load_curated_metadata_for_build_with_exclusions(
                &person.metadata_directory,
                &person.source_documents,
                exclusions,
            )?;
            build_prepared_patient(person.clone(), metadata, parameter_rules, options, excluded_source_paths, exclusions, progress)
        }
    )
}

/// Costruisce in ordine tutte le persone abilitate e conserva gli output già
/// completati se una persona successiva fallisce.
///
/// Prima di iniziare verifica privacy e metadati di tutti i profili abilitati.
/// Dopo il preflight le build procedono in ordine di configurazione; un errore
/// interrompe la sequenza e la modalità incrementale permette di riprenderla.
///
/// # Errors
///
/// Restituisce il primo errore di preflight o della pipeline. Gli artefatti
/// già scritti per le persone precedenti restano disponibili.
pub fn build_all(
    config: &AccountsConfig,
    options: BuildOptions,
) -> Result<Vec<PatientBuildResult>, OperationError> {
    trace_build_operation_call!(
        "build::build_all",
        ["config" => config, "options" => &options],
        paths ["config_path" => &config.path],
        fields ["config_native_paths" => trace_accounts_paths(config)],
        result_paths ["patient_native_paths" => trace_patient_results_paths],
        || {
            let root = repository_root(&config.path);
            let prepared_metadata = prepare_people_metadata_for_build(config, &root)?;
            let metadata_by_person: HashMap<_, _> = prepared_metadata
                .into_iter()
                .map(|prepared| (prepared.person_id, prepared.metadata))
                .collect();
            let mut patients = Vec::new();
            for person in config.enabled_people() {
                let metadata = metadata_by_person
                    .get(&person.id)
                    .cloned()
                    .ok_or_else(|| {
                        structured_build_error(
                            format!("metadati preflight mancanti: {}", person.id),
                            "build.preflight_metadata_missing",
                            "metadati preflight mancanti: {person_id}",
                            "métadonnées de préflight manquantes : {person_id}",
                            &[("person_id", person.id.clone())],
                        )
                    })?;
                let parameter_rules = load_person_parameter_rules(person)?;
                patients.push(PreparedPatient {
                    person: person.clone(),
                    metadata,
                    parameter_rules,
                });
            }
            patients
                .into_iter()
                .map(|patient| {
                    build_prepared_patient(
                        patient.person,
                        patient.metadata,
                        patient.parameter_rules,
                        options,
                        &[],
                        &[],
                        &mut |_| {},
                    )
                })
                .collect()
        }
    )
}

fn build_prepared_patient(
    person: PersonConfig,
    mut metadata: CuratedMetadata,
    parameter_rules: Option<ParameterRules>,
    options: BuildOptions,
    excluded_source_paths: &[PathBuf],
    excluded_observations: &[ObservationConflict],
    progress: &mut dyn FnMut(u8),
) -> Result<PatientBuildResult, OperationError> {
    trace_build_operation_call!(
        "build::build_prepared_patient",
        [
            "person" => &person,
            "metadata" => &metadata,
            "parameter_rules" => &parameter_rules,
            "options" => &options,
        ],
        paths [],
        fields [
            "person_native_paths" => trace_person_paths(&person),
            "excluded_source_paths" => trace_path_vector(excluded_source_paths),
            "excluded_observation_count" => TraceValue::data(excluded_observations.len()),
        ],
        result_paths ["patient_native_paths" => trace_patient_result_paths],
        || {
    let build_root = &person.local_build;
    fs::create_dir_all(build_root).map_err(|cause| {
        filesystem_error(
            "impossibile creare la directory di build",
            build_root,
            cause,
        )
    })?;

    let downloads = download_confirmed_leaflets_localized(build_root, &metadata.medication_leaflets)?;
    ensure_leaflet_downloads_succeeded(&downloads)?;
    ensure_therapy_leaflets_complete(&person, &metadata)?;
    ensure_observation_imports_current(&person.metadata_directory, &person.source_documents)?;

    let excluded_source_paths: HashSet<_> = excluded_source_paths.iter().collect();
    progress(5);
    let inventory: Vec<_> = scan_document_inventory(&person)?
        .into_iter()
        .filter(|document| !excluded_source_paths.contains(&document.path))
        .collect();
    let documents = deduplicate_documents(&inventory);
    let staging = stage_container_documents(&person, &documents)?;
    let mut catalog_candidates = inventory;
    catalog_candidates.extend(staging.documents.iter().cloned());
    let duplicates = find_duplicate_documents(&catalog_candidates);
    let catalog_documents = deduplicate_documents(&catalog_candidates);
    let dicom_studies = crate::dicom::catalog_dicom_studies(&person, &catalog_documents);
    let dicom_media = prepare_dicom_media(&person, &dicom_studies)?;
    let dicom_previews = generate_dicom_previews(&person, &dicom_studies)?;

    let extraction_documents: Vec<_> = catalog_documents
        .iter()
        .filter(|document| !document.kind.starts_with("dicom_"))
        .cloned()
        .collect();
    progress(20);
    let extraction = extract_documents_with_progress(&person, &extraction_documents, options, &mut |done, total| {
        if let Some(completed) = (done * 50).checked_div(total) {
            progress(20 + completed as u8);
        }
    })?;
    progress(70);

    let mut parameter_discovery = None;
    let mut parameter_result = None;
    if let Some(rules) = &parameter_rules {
        // Validate first through the structured API. The legacy discovery API
        // retains its `String` error contract for its other callers.
        validate_discovery_settings_for_build(&rules.discovery)?;
        let discovery = discover_configured_candidates(
            &catalog_documents,
            &extraction.items,
            &rules
                .rules
                .iter()
                .filter(|rule| rule.enabled)
                .flat_map(|rule| rule.synonyms.iter().cloned())
                .collect::<Vec<_>>(),
            Some(&parameter_document_hrefs(&person, &catalog_documents)),
            &rules.discovery,
        )
        .map_err(build_error)?;
        let result = build_parameter_slices(&discovery.candidates, rules);
        metadata = merge_parameter_observations(&metadata, &result)?;
        write_parameter_extraction_reports(build_root, &result)?;
        parameter_discovery = Some(discovery);
        parameter_result = Some(result);
    }

    let vital_signs = extract_vital_signs(
        &catalog_documents,
        &extraction.items,
        Some(&parameter_document_hrefs(&person, &catalog_documents)),
    );
    metadata = merge_vital_signs(&metadata, &vital_signs);
    metadata.observation_points.retain(|point| {
        !excluded_observations.iter().any(|excluded| excluded.point_id() == point.id)
    });
    if let (Some(discovery), Some(result)) = (&parameter_discovery, &parameter_result) {
        write_parameter_rejections(build_root, discovery, result, &vital_signs.rejections)?;
    }

    progress(80);
    let render_warnings = prepare_consultation_documents(&person, &catalog_documents)?;
    let counts = BuildCounts {
        documents: documents.len(),
        derived_documents: staging.documents.len(),
        dicom_instances: catalog_documents
            .iter()
            .filter(|document| document.kind == "dicom_file")
            .count(),
        total_records: catalog_documents.len(),
        extracted_documents: extraction.extracted,
        cached_documents: extraction.cached,
    };
    let database = build_database(
        &person,
        &catalog_documents,
        &metadata,
        &dicom_studies,
        &extraction.items,
    )?;
    let exports = generate_exports(
        &person,
        &catalog_documents,
        &metadata,
        &dicom_studies,
        &extraction.items,
    )?;
    build_frontend(&person)?;
    let mut warning_messages =
        inspection_warnings(&documents, &duplicates, &dicom_studies, &staging);
    warning_messages.extend(excluded_observations.iter().map(|excluded| format!("Punto {} escluso dalle serie di osservazioni della build su scelta dell'utente; punti derivati, documenti originali e report di estrazione possono ancora contenere la misura.", excluded.point_id())));
    warning_messages.extend(static_document_warning_messages(&staging.documents));
    warning_messages.extend(extraction_warning_messages(
        &extraction_documents,
        &extraction.items,
    ));
    warning_messages.extend(render_warnings);
    warning_messages.extend(exports.warning_messages.iter().cloned());
    warning_messages.extend(
        dicom_media
            .iter()
            .flat_map(|media| media.warnings.iter().cloned()),
    );
    warning_messages.extend(
        dicom_previews
            .iter()
            .flat_map(|preview| preview.warnings.iter().cloned()),
    );

    progress(95);
    let manifest = write_manifest(
        &person,
        options.mode,
        counts.documents,
        warning_messages.len(),
    )?;
    let report = write_report(&person, &counts, duplicates.len(), &warning_messages)?;
    let checksums = write_checksums(build_root)?;
    progress(100);
    Ok(PatientBuildResult {
        patient_id: person.id,
        build_root: build_root.to_path_buf(),
        counts,
        duplicates: duplicates.len(),
        warnings: warning_messages.len(),
        warning_messages,
        database: database.path,
        manifest,
        checksums,
        report,
    })
        }
    )
}

fn load_person_parameter_rules(
    person: &PersonConfig,
) -> Result<Option<ParameterRules>, OperationError> {
    trace_build_operation_call!(
        "build::load_person_parameter_rules",
        ["person" => person],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        || {
    let patient_path = person.metadata_directory.join("parameters.toml");
    let common_path = person
        .search
        .dictionary
        .as_ref()
        .and_then(|path| path.parent())
        .map(|directory| directory.join("parameters.toml"))
        .unwrap_or_else(|| person.metadata_directory.join("parameters.common.toml"));
    if !patient_path.exists() && !common_path.exists() {
        return Ok(None);
    }
    load_patient_parameter_rules(&common_path, &patient_path, &person.search.dictionary_data)
        .map(Some)
        }
    )
}

fn deduplicate_documents(documents: &[DocumentRecord]) -> Vec<DocumentRecord> {
    trace_build_call!(
        "build::deduplicate_documents",
        ["documents" => documents],
        paths [],
        fields ["document_native_paths" => trace_document_paths(documents)],
        result_paths ["document_native_paths" => trace_document_result_paths],
        || {
    let mut seen = HashSet::new();
    documents
        .iter()
        .filter(|document| seen.insert(document.document_id.as_str()))
        .cloned()
        .collect()
        }
    )
}

/// Estrae il testo di un documento senza eseguire una build del paziente.
///
/// L'estrattore applicato e gli avvisi sono gli stessi usati dalla pipeline
/// locale; il risultato non viene scritto nella cache.
///
/// # Errors
///
/// Restituisce un errore quando una fonte supportata non può essere letta o
/// elaborata.
pub fn extract_document_text_for_cli(
    person: &PersonConfig,
    document: &DocumentRecord,
    force_pdf_ocr: bool,
) -> Result<ExtractedText, OperationError> {
    trace_build_operation_call!(
        "build::extract_document_text_for_cli",
        [
            "person" => person,
            "document" => document,
            "force_pdf_ocr" => &force_pdf_ocr,
        ],
        paths [],
        fields [
            "person_native_paths" => trace_person_paths(person),
            "document_native_path" => TraceValue::path(&document.path),
        ],
        || {
            with_temporary_cli_person(person, |isolated_person| {
                let mut extracted =
                    extract_document_text(isolated_person, document, force_pdf_ocr)?;
                if document.kind == "binary" && extracted.warnings.is_empty() {
                    let suffix = document
                        .path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .map_or_else(
                            || "file senza estensione".to_owned(),
                            |value| format!(".{value}"),
                        );
                    extracted
                        .warnings
                        .push(format!("estrazione testo non supportata per {suffix}"));
                }
                Ok(extracted)
            })
        }
    )
}

/// Esegue il preflight leggero di un archivio o documento Office senza
/// conservare file temporanei nella build del paziente.
///
/// # Errors
///
/// Restituisce un errore se lo staging temporaneo non può essere creato o
/// rimosso o se il core non riesce a controllare il documento.
pub fn preflight_document_for_cli(
    person: &PersonConfig,
    document: &DocumentRecord,
) -> Result<Vec<String>, OperationError> {
    trace_build_operation_call!(
        "build::preflight_document_for_cli",
        ["person" => person, "document" => document],
        paths [],
        fields [
            "person_native_paths" => trace_person_paths(person),
            "document_native_path" => TraceValue::path(&document.path),
        ],
        || {
            with_temporary_cli_person(person, |isolated_person| {
                if document.kind == "archive" {
                    let result =
                        stage_container_documents(isolated_person, std::slice::from_ref(document))?;
                    Ok(result.warning_messages)
                } else {
                    Ok(extract_document_text(isolated_person, document, false)?.warnings)
                }
            })
        }
    )
}

fn with_temporary_cli_person<T>(
    person: &PersonConfig,
    operation: impl FnOnce(&PersonConfig) -> Result<T, OperationError>,
) -> Result<T, OperationError>
where
    T: std::fmt::Debug,
{
    let trace = trace_current(Component::Core, "build::with_temporary_cli_person", || {
        vec![
            TraceField::new("person", trace_debug(person)),
            TraceField::new("person_native_paths", trace_person_paths(person)),
            TraceField::new(
                "operation_callback",
                TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
            ),
        ]
    });
    let mut temporary_root = None;
    let mut root_created = false;
    let mut operation_result = None;
    let mut cleanup_result = None;
    let result = (|| {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                let cause = error.to_string();
                structured_build_error(
                    format!("orologio di sistema non valido: {cause}"),
                    "build.system_clock_invalid",
                    "orologio di sistema non valido: {cause}",
                    "l’horloge système est invalide : {cause}",
                    &[("cause", cause)],
                )
            })?
            .as_nanos();
        let sequence = NEXT_CLI_TEMP_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sanikey-cli-extraction-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        temporary_root = Some(root.clone());
        fs::create_dir(&root).map_err(|cause| {
            filesystem_error(
                "impossibile creare la directory temporanea di estrazione",
                &root,
                cause,
            )
        })?;
        root_created = true;
        let mut isolated_person = person.clone();
        isolated_person.local_build.clone_from(&root);
        let operation = operation(&isolated_person);
        if trace.is_some() {
            operation_result = Some(trace_build_result(&operation));
        }
        let cleanup = fs::remove_dir_all(&root).map_err(|cause| {
            filesystem_error(
                "impossibile rimuovere la directory temporanea di estrazione",
                &root,
                cause,
            )
        });
        if trace.is_some() {
            cleanup_result = Some(trace_build_result(&cleanup));
        }
        match (operation, cleanup) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
        }
    })();
    if let Some(trace) = trace {
        let temporary_root = temporary_root
            .as_ref()
            .map_or(Value::Null, |path| TraceValue::path(path).to_json());
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new("temporary_root", TraceValue::data(temporary_root)),
            TraceField::new("root_created", TraceValue::data(root_created)),
            TraceField::new(
                "operation_result",
                TraceValue::data(operation_result.unwrap_or_else(|| json!({"state":"not_run"}))),
            ),
            TraceField::new(
                "cleanup_result",
                TraceValue::data(cleanup_result.unwrap_or_else(|| json!({"state":"not_run"}))),
            ),
            TraceField::new(
                "returned_result",
                TraceValue::data(trace_build_result(&result)),
            ),
        ]));
    }
    result
}

fn trace_build_result<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> Value {
    let trace = trace_current(Component::Core, "build::trace_build_result", || {
        vec![TraceField::new(
            "result",
            match result {
                Ok(_) => TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
                Err(error) => TraceValue::record(&[
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            },
        )]
    });
    let projected = match result {
        Ok(value) => json!({"state":"ok", "value":trace_debug(value).to_json()}),
        Err(error) => json!({"state":"error", "error":TraceValue::record(&[
            TraceField::new("code", TraceValue::data(error.code().as_str())),
            TraceField::new("message", error.trace_message_projection()),
        ]).to_json()}),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(projected.clone()));
    }
    projected
}

/// Carica dalla cache solo i testi ancora validi per i documenti correnti.
///
/// Non invoca estrattori né modifica la cache, come richiesto dai comandi di
/// scoperta e costruzione delle slice.
///
/// # Errors
///
/// Restituisce un errore se la cache manca, è vuota o non contiene un testo
/// valido per ogni documento richiesto.
pub fn load_cached_extracted_text(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> Result<Vec<ExtractedText>, OperationError> {
    trace_build_operation_call!(
        "build::load_cached_extracted_text",
        ["person" => person, "documents" => documents],
        paths [],
        fields [
            "person_native_paths" => trace_person_paths(person),
            "document_native_paths" => trace_document_paths(documents),
        ],
        || {
            let cache =
                read_extraction_cache(&person.local_build.join("cache/extracted_text.json"));
            if cache.is_empty() {
                return Err(structured_build_error(
                    "testo estratto non disponibile: eseguire prima build-patient",
                    "build.extracted_text_unavailable",
                    "testo estratto non disponibile: eseguire prima build-patient",
                    "le texte extrait n’est pas disponible : exécutez d’abord build-patient",
                    &[],
                ));
            }
            documents
                .iter()
                .map(|document| {
                    cache
                        .get(&document.document_id)
                        .and_then(|entry| cached_extracted_text(entry, document))
                        .ok_or_else(|| {
                            structured_build_error(
                                "testo estratto stale: eseguire prima build-patient",
                                "build.extracted_text_stale",
                                "testo estratto stale: eseguire prima build-patient",
                                "le texte extrait est périmé : exécutez d’abord build-patient",
                                &[],
                            )
                        })
                })
                .collect()
        }
    )
}

#[cfg(test)]
fn extract_documents(
    person: &PersonConfig,
    documents: &[DocumentRecord],
    options: BuildOptions,
) -> Result<ExtractionResult, OperationError> {
    extract_documents_with_progress(person, documents, options, &mut |_, _| {})
}

fn extract_documents_with_progress(
    person: &PersonConfig,
    documents: &[DocumentRecord],
    options: BuildOptions,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<ExtractionResult, OperationError> {
    trace_build_operation_call!(
        "build::extract_documents",
        ["person" => person, "documents" => documents, "options" => &options],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person), "document_native_paths" => trace_document_paths(documents)],
        || {
    let cache_path = person.local_build.join("cache/extracted_text.json");
    let cache = if options.mode == BuildMode::Incremental && !options.force_pdf_ocr {
        read_extraction_cache(&cache_path)
    } else {
        BTreeMap::new()
    };
    let mut next_cache = BTreeMap::new();
    let mut items = Vec::with_capacity(documents.len());
    let mut extracted = 0;
    let mut cached = 0;
    let budget = crate::parallelism::worker_budget();
    let mut chunk_start = 0;
    while chunk_start < documents.len() {
        // Other formats may fail or launch external tools. Process them in
        // order and only schedule adjacent PDFs together.
        let chunk_end = if documents[chunk_start].kind == "pdf" {
            let mut end = chunk_start + 1;
            while end < documents.len() && end - chunk_start < budget && documents[end].kind == "pdf" {
                end += 1;
            }
            end
        } else {
            chunk_start + 1
        };
        let chunk = &documents[chunk_start..chunk_end];
        let pending: Vec<_> = chunk.iter().enumerate().filter(|(_, document)| {
            document.kind == "pdf" && cache.get(&document.document_id)
                .and_then(|entry| cached_extracted_text(entry, document)).is_none()
        }).collect();
        let has_pending_pdf = !pending.is_empty();
        let page_workers = if pending.len() == 1 { budget } else { 1 };
        std::thread::scope(|scope| -> Result<(), OperationError> {
            let mut handles: Vec<_> = std::iter::repeat_with(|| None).take(chunk.len()).collect();
            for (index, document) in pending {
                let link = crate::logging::Session::current().filter(crate::logging::Session::trace_enabled)
                    .map(|session| session.trace_link());
                let handle = scope.spawn(move || {
                    let extract = || extract_document_text_with_pdf_budget(person, document, options.force_pdf_ocr, page_workers);
                    match link { Some(link) => link.scoped(extract), None => extract() }
                });
                handles[index] = Some(handle);
            }
    for (index_in_chunk, document) in chunk.iter().enumerate() {
        let cached_item = cache
            .get(&document.document_id)
            .and_then(|entry| cached_extracted_text(entry, document));
        let mut item = if let Some(item) = cached_item {
            cached += 1;
            item
        } else {
            extracted += 1;
            match handles[index_in_chunk].take() {
                Some(handle) => handle.join().expect("worker PDF terminato con panic")?,
                None => extract_document_text_with_pdf_budget(person, document, options.force_pdf_ocr, if has_pending_pdf { 1 } else { budget })?,
            }
        };
        if let Some(warning) = unsupported_binary_warning(document)
            && !item.warnings.contains(&warning)
        {
            item.warnings.push(warning);
        }
        next_cache.insert(
            document.document_id.clone(),
            extraction_cache_entry(document, &item),
        );
        items.push(item);
        progress(chunk_start + index_in_chunk + 1, documents.len());
    }
        Ok(())
        })?;
        chunk_start = chunk_end;
    }
    write_extraction_cache(&cache_path, &next_cache)?;
    Ok(ExtractionResult {
        items,
        extracted,
        cached,
    })
        }
    )
}

fn extract_document_text(
    person: &PersonConfig,
    document: &DocumentRecord,
    force_pdf_ocr: bool,
) -> Result<ExtractedText, OperationError> {
    extract_document_text_with_pdf_budget(
        person,
        document,
        force_pdf_ocr,
        crate::parallelism::worker_budget(),
    )
}

fn extract_document_text_with_pdf_budget(
    person: &PersonConfig,
    document: &DocumentRecord,
    force_pdf_ocr: bool,
    pdf_workers: usize,
) -> Result<ExtractedText, OperationError> {
    trace_build_operation_call!(
        "build::extract_document_text",
        ["person" => person, "document" => document, "force_pdf_ocr" => &force_pdf_ocr],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person), "document_native_path" => TraceValue::path(&document.path)],
        || {
    if document.kind == "pdf" {
        return Ok(extract_pdf_text_with_worker_budget(
            document,
            PdfExtractionOptions { force_pdf_ocr },
            pdf_workers,
        ));
    }
    if document.kind == "text" {
        let bytes = fs::read(&document.path).map_err(|cause| {
            filesystem_error(
                "impossibile leggere il documento testuale",
                &document.path,
                cause,
            )
        })?;
        let text = String::from_utf8_lossy(&bytes)
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        return Ok(ExtractedText {
            document_id: document.document_id.clone(),
            text,
            warnings: Vec::new(),
            page_spans: Vec::new(),
        });
    }
    if let Some(extracted) = crate::text_extraction::extract(document) {
        return Ok(extracted);
    }
    if document.kind == "office" && supports_conversion(document) {
        let directory = person
            .local_build
            .join("rendered-documents")
            .join(&document.document_id);
        return Ok(
            match render_office_document(&document.path, &directory, &document.path) {
                Ok(OfficeRenderOutcome::Rendered(path)) => {
                    let mut pdf = document.clone();
                    pdf.path = path;
                    pdf.kind = "pdf".to_owned();
                    let mut extracted =
                        extract_pdf_text_with_worker_budget(&pdf, PdfExtractionOptions { force_pdf_ocr }, pdf_workers);
                    extracted.document_id.clone_from(&document.document_id);
                    extracted
                }
                Ok(OfficeRenderOutcome::Warning(warning)) => {
                    empty_extraction(document, vec![warning])
                }
                Err(error) => empty_extraction(document, vec![error.message().to_owned()]),
            },
        );
    }
    if let Some(warning) = unsupported_binary_warning(document) {
        return Ok(empty_extraction(
            document,
            vec![warning],
        ));
    }
    Ok(empty_extraction(document, Vec::new()))
        }
    )
}

fn empty_extraction(document: &DocumentRecord, warnings: Vec<String>) -> ExtractedText {
    trace_build_call!(
        "build::empty_extraction",
        ["document" => document, "warnings" => &warnings],
        paths [],
        fields ["document_native_path" => TraceValue::path(&document.path)],
        || {
    ExtractedText {
        document_id: document.document_id.clone(),
        text: String::new(),
        warnings,
        page_spans: Vec::new(),
    }
        }
    )
}

fn unsupported_binary_warning(document: &DocumentRecord) -> Option<String> {
    trace_build_call!(
        "build::unsupported_binary_warning",
        ["document_kind" => &document.kind],
        paths ["document_path" => &document.path],
        || {
    if document.kind != "binary" {
        return None;
    }
    let suffix = document
        .path
        .extension()
        .and_then(|extension| extension.to_str())
        .map_or_else(
            || "file senza estensione".to_owned(),
            |value| format!(".{}", value.to_ascii_lowercase()),
        );
    Some(format!("estrazione testo non supportata per {suffix}"))
        }
    )
}

fn read_extraction_cache(path: &Path) -> BTreeMap<String, Value> {
    trace_build_call!(
        "build::read_extraction_cache",
        [],
        paths ["path" => path],
        || {
    let Ok(bytes) = fs::read(path) else {
        return BTreeMap::new();
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return BTreeMap::new();
    };
    if value["schema_version"].as_u64() != Some(CACHE_SCHEMA_VERSION) {
        return BTreeMap::new();
    }
    value["documents"]
        .as_object()
        .map(|entries| {
            entries
                .iter()
                .filter(|(_, entry)| entry.is_object())
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
        }
    )
}

fn cached_extracted_text(entry: &Value, document: &DocumentRecord) -> Option<ExtractedText> {
    trace_build_call!(
        "build::cached_extracted_text",
        ["entry" => entry, "document" => document],
        paths [],
        fields ["document_native_path" => TraceValue::path(&document.path)],
        || {
    let identity = cache_identity(document);
    if identity
        .iter()
        .any(|(key, value)| entry.get(key) != Some(value))
    {
        return None;
    }
    if direct_text_extraction_version(document).is_some_and(|version| {
        entry.get("text_extraction_version").and_then(Value::as_u64) != Some(version)
    }) {
        return None;
    }
    let text = entry.get("text")?.as_str()?.to_owned();
    let warnings = entry
        .get("warnings")?
        .as_array()?
        .iter()
        .map(|warning| warning.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()?;
    let raw_spans: &[Value] = match entry.get("page_spans") {
        Some(spans) => spans.as_array()?.as_slice(),
        None if document
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")) =>
        {
            return None;
        }
        None => &[],
    };
    let page_spans = raw_spans
        .iter()
        .map(|span| {
            Some(TextPageSpan {
                page_number: usize::try_from(span.get("page_number")?.as_u64()?).ok()?,
                character_start: usize::try_from(span.get("character_start")?.as_u64()?).ok()?,
                character_end: usize::try_from(span.get("character_end")?.as_u64()?).ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(ExtractedText {
        document_id: document.document_id.clone(),
        text,
        warnings,
        page_spans,
    })
        }
    )
}

fn extraction_cache_entry(document: &DocumentRecord, extracted: &ExtractedText) -> Value {
    trace_build_call!(
        "build::extraction_cache_entry",
        ["document" => document, "extracted" => extracted],
        paths [],
        fields ["document_native_path" => TraceValue::path(&document.path)],
        || {
    let mut entry: Map<String, Value> = cache_identity(document).into_iter().collect();
    if let Some(version) = direct_text_extraction_version(document) {
        entry.insert("text_extraction_version".to_owned(), json!(version));
    }
    entry.insert("text".to_owned(), json!(extracted.text));
    entry.insert("warnings".to_owned(), json!(extracted.warnings));
    entry.insert(
        "page_spans".to_owned(),
        json!(
            extracted
                .page_spans
                .iter()
                .map(|span| json!({
                    "page_number": span.page_number,
                    "character_start": span.character_start,
                    "character_end": span.character_end,
                }))
                .collect::<Vec<_>>()
        ),
    );
    Value::Object(entry)
        }
    )
}

fn direct_text_extraction_version(document: &DocumentRecord) -> Option<u64> {
    trace_build_call!(
        "build::direct_text_extraction_version",
        [],
        paths ["document_path" => &document.path],
        || {
    let filename = document
        .path
        .file_name()?
        .to_string_lossy()
        .to_ascii_lowercase();
    let changed_format = filename.ends_with(".tar.xz")
        || [
            ".doc", ".docx", ".htm", ".html", ".odt", ".rtf", ".ods", ".xls", ".xlsb", ".xlsm",
            ".xlsx", ".7z", ".rar", ".zip",
        ]
        .iter()
        .any(|suffix| filename.ends_with(suffix));
    changed_format.then_some(DIRECT_TEXT_EXTRACTION_VERSION)
        }
    )
}

fn cache_identity(document: &DocumentRecord) -> Vec<(String, Value)> {
    trace_build_call!(
        "build::cache_identity",
        ["document" => document],
        paths [],
        fields ["document_native_path" => TraceValue::path(&document.path)],
        || {
    vec![
        ("document_id".to_owned(), json!(document.document_id)),
        ("path".to_owned(), json!(document.path.to_string_lossy())),
        ("kind".to_owned(), json!(document.kind)),
        ("sha256".to_owned(), json!(document.sha256)),
        ("origin".to_owned(), json!(document.origin)),
        ("container_id".to_owned(), json!(document.container_id)),
        ("internal_path".to_owned(), json!(document.internal_path)),
    ]
        }
    )
}

fn write_extraction_cache(
    path: &Path,
    documents: &BTreeMap<String, Value>,
) -> Result<(), OperationError> {
    trace_build_operation_call!(
        "build::write_extraction_cache",
        ["documents" => documents],
        paths ["path" => path],
        || {
    let parent = path.parent().expect("cache con directory genitore");
    fs::create_dir_all(parent)
        .map_err(|cause| filesystem_error("impossibile creare la cache", parent, cause))?;
    let bytes = serde_json::to_vec_pretty(&json!({
        "schema_version": CACHE_SCHEMA_VERSION,
        "documents": documents,
    }))
    .map_err(|cause| {
        let cause = cause.to_string();
        structured_build_error(
            format!("cache di estrazione non serializzabile: {cause}"),
            "build.extraction_cache_serialization_failed",
            "cache di estrazione non serializzabile: {cause}",
            "impossible de sérialiser le cache d’extraction : {cause}",
            &[("cause", cause)],
        )
    })?;
    let mut output = bytes;
    output.push(b'\n');
    write_bytes(path, &output, "impossibile scrivere la cache di estrazione")
        }
    )
}

fn prepare_consultation_documents(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> Result<Vec<String>, OperationError> {
    trace_build_operation_call!(
        "build::prepare_consultation_documents",
        ["person" => person, "documents" => documents],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person), "document_native_paths" => trace_document_paths(documents)],
        || {
    let root = person.local_build.join("rendered-documents");
    match fs::remove_dir_all(&root) {
        Ok(()) => {}
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
        Err(cause) => {
            return Err(filesystem_error(
                "impossibile aggiornare i derivati",
                &root,
                cause,
            ));
        }
    }
    fs::create_dir_all(&root).map_err(|cause| {
        filesystem_error("impossibile creare i derivati consultabili", &root, cause)
    })?;
    let mut warnings = Vec::new();
    for document in documents {
        if document.kind.starts_with("dicom_")
            || matches!(document.kind.as_str(), "archive" | "binary")
        {
            continue;
        }
        let suffix = lower_suffix(&document.path);
        if document.origin == "container" && matches!(suffix.as_str(), ".htm" | ".html") {
            continue;
        }
        let browser_suffix = [
            ".pdf", ".txt", ".md", ".htm", ".html", ".jpg", ".jpeg", ".png",
        ]
        .contains(&suffix.as_str());
        if browser_suffix {
            if document.origin == "container" {
                let filename = format!("original{}", suffix);
                let target = root.join(&document.document_id).join(filename);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|cause| {
                        filesystem_error(
                            "impossibile creare la directory del documento derivato",
                            parent,
                            cause,
                        )
                    })?;
                }
                fs::copy(&document.path, &target).map_err(|cause| {
                    filesystem_error("impossibile copiare il documento derivato", &target, cause)
                })?;
            }
            continue;
        }
        if document.kind != "office" {
            continue;
        }
        let directory = root.join(&document.document_id);
        match render_office_document(&document.path, &directory, &document.path)? {
            OfficeRenderOutcome::Rendered(_) => {}
            OfficeRenderOutcome::Warning(warning) => {
                warnings.push(format!("{}: {warning}", document.path.display()));
            }
        }
    }
    Ok(warnings)
        }
    )
}

fn merge_parameter_observations(
    metadata: &CuratedMetadata,
    result: &ParameterBuildResult,
) -> Result<CuratedMetadata, OperationError> {
    trace_build_operation_call!(
        "build::merge_parameter_observations",
        ["metadata" => metadata, "result" => result],
        || {
    let mut merged = metadata.clone();
    let mut replacements = HashMap::new();
    let existing: HashMap<_, _> = metadata
        .observation_series
        .iter()
        .map(|series| (series.id.as_str(), series))
        .collect();
    let mut additions = Vec::new();
    for derived in &result.series {
        if let Some(old) = existing.get(derived.id.as_str()) {
            if !compatible_series(old, derived) {
                let series_id = derived.id.clone();
                return Err(structured_build_error(
                    format!("serie osservazioni incompatibile per parametro: {series_id}"),
                    "build.parameter_series_incompatible",
                    "serie osservazioni incompatibile per parametro: {series_id}",
                    "la série d’observations du paramètre est incompatible : {series_id}",
                    &[("series_id", series_id)],
                ));
            }
            continue;
        }
        let targets: Vec<_> = metadata
            .observation_series
            .iter()
            .filter(|series| normalize_label(&series.name) == normalize_label(&derived.name))
            .filter(|series| compatible_series(series, derived))
            .collect();
        match targets.as_slice() {
            [target] => {
                replacements.insert(derived.id.as_str(), target.id.as_str());
            }
            [] => additions.push(derived.clone()),
            _ => {
                let series_name = derived.name.clone();
                return Err(structured_build_error(
                    format!("serie osservazioni ambigua per parametro: {series_name}"),
                    "build.parameter_series_ambiguous",
                    "serie osservazioni ambigua per parametro: {series_name}",
                    "plusieurs séries d’observations correspondent au paramètre : {series_name}",
                    &[("series_name", series_name)],
                ));
            }
        }
    }
    merged.observation_series.extend(additions);
    merged
        .observation_points
        .extend(result.points.iter().cloned().map(|mut point| {
            if let Some(replacement) = replacements.get(point.series_id.as_str()) {
                point.series_id = (*replacement).to_owned();
            }
            point
        }));
    Ok(merged)
        }
    )
}

fn compatible_series(
    left: &crate::metadata::ObservationSeries,
    right: &crate::metadata::ObservationSeries,
) -> bool {
    trace_build_call!(
        "build::compatible_series",
        ["left" => left, "right" => right],
        || {
            left.value_type == right.value_type
                && match (&left.unit, &right.unit) {
                    (None, None) => true,
                    (Some(left), Some(right)) => normalize_label(left) == normalize_label(right),
                    _ => false,
                }
        }
    )
}

fn parameter_document_hrefs(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> HashMap<String, String> {
    trace_build_call!(
        "build::parameter_document_hrefs",
        ["person" => person, "documents" => documents],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person), "document_native_paths" => trace_document_paths(documents)],
        || {
            documents
                .iter()
                .filter(|document| document.origin == "source")
                .filter_map(|document| {
                    let relative = document.path.strip_prefix(&person.source_documents).ok()?;
                    Some((
                        document.document_id.clone(),
                        format!(
                            "../documents/{}",
                            relative.to_string_lossy().replace('\\', "/")
                        ),
                    ))
                })
                .collect()
        }
    )
}

fn inspection_warnings(
    documents: &[DocumentRecord],
    duplicates: &BTreeMap<String, Vec<DocumentRecord>>,
    studies: &[DicomStudy],
    staging: &ContainerStagingResult,
) -> Vec<String> {
    trace_build_call!(
        "build::inspection_warnings",
        ["documents" => documents, "duplicates" => duplicates, "studies" => studies, "staging" => staging],
        paths [],
        fields ["document_native_paths" => trace_document_paths(documents)],
        || {
    let mut warnings = Vec::new();
    for (digest, copies) in duplicates {
        if let Some(retained) = copies.first() {
            for skipped in copies.iter().skip(1) {
                warnings.push(format!(
                    "contenuto documento duplicato saltato. I file seguenti sono identici (sha256={digest}): \n{}\n{}",
                    retained.path.display(),
                    skipped.path.display()
                ));
            }
        }
    }
    warnings.extend(studies.iter().flat_map(|study| {
        study
            .warnings
            .iter()
            .map(|warning| format!("{}: {warning}", study.support_path.display()))
    }));
    warnings.extend(static_document_warning_messages(documents));
    warnings.extend(
        staging
            .warning_messages
            .iter()
            .filter(|warning| !warning.contains("contenitore DICOM non espanso"))
            .cloned(),
    );
    warnings
        }
    )
}

fn static_document_warning_messages(documents: &[DocumentRecord]) -> Vec<String> {
    trace_build_call!(
        "build::static_document_warning_messages",
        ["documents" => documents],
        paths [],
        fields ["document_native_paths" => trace_document_paths(documents)],
        || {
            documents
                .iter()
                .filter(|document| document.kind == "binary")
                .map(|document| {
                    let suffix = document
                        .path
                        .extension()
                        .map(|extension| format!(".{}", extension.to_string_lossy().to_lowercase()))
                        .unwrap_or_else(|| "file senza estensione".to_owned());
                    format!(
                        "{}: estrazione testo non supportata per {suffix}",
                        document.path.display()
                    )
                })
                .collect()
        }
    )
}

fn extraction_warning_messages(
    documents: &[DocumentRecord],
    extracted: &[ExtractedText],
) -> Vec<String> {
    trace_build_call!(
        "build::extraction_warning_messages",
        ["documents" => documents, "extracted" => extracted],
        || {
            documents
                .iter()
                .zip(extracted)
                .flat_map(|(document, item)| {
                    item.warnings
                        .iter()
                        .filter(|warning| {
                            unsupported_binary_warning(document).as_deref()
                                != Some(warning.as_str())
                        })
                        .map(|warning| format!("{}: {warning}", document.path.display()))
                        .collect::<Vec<_>>()
                })
                .collect()
        }
    )
}

fn ensure_leaflet_downloads_succeeded(
    downloads: &LocalizedLeafletDownloadResult,
) -> Result<(), OperationError> {
    trace_build_operation_call!(
        "build::ensure_leaflet_downloads_succeeded",
        ["downloads" => &downloads.result],
        || {
    if downloads.failures.is_empty() {
        return Ok(());
    }
    let italian_details = downloads
        .failures
        .iter()
        .map(|localized_failure| {
            let failure = &localized_failure.failure;
            format!(
                "farmaco={} documento={} {} {}",
                failure.medication_id, failure.kind, failure.reason, failure.url
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let details = downloads
        .failures
        .iter()
        .rev()
        .fold(None, |next, failure| {
            Some(localized_leaflet_failure_error(failure, next))
        })
        .expect("almeno un fallimento AIFA");
    let localized = LocalizedMessage::new(OperationMessageId::new(
        "build.aifa_leaflet_download_failed",
    ))
    .with_template(
        OperationLocale::ITALIAN,
        "download documenti AIFA non riuscito: {details}",
    )
    .with_template(
        OperationLocale::FRENCH,
        "échec du téléchargement des documents AIFA : {details}",
    )
    .with_template(OperationLocale::ENGLISH, "AIFA document download failed: {details}")
    .with_template(OperationLocale::GERMAN, "Download der AIFA-Dokumente fehlgeschlagen: {details}")
    .with_template(OperationLocale::SPANISH, "Falló la descarga de documentos AIFA: {details}")
    .with_template(OperationLocale::CHINESE, "AIFA 文档下载失败：{details}")
    .with_template(OperationLocale::ARABIC, "فشل تنزيل مستندات AIFA: {details}");
    let error = build_error(format!("download documenti AIFA non riuscito: {italian_details}"))
        .with_localized_message(localized)
        .with_nested_error("details", details);
    Err(error)
        }
    )
}

fn localized_leaflet_failure_error(
    localized_failure: &LocalizedLeafletDownloadFailure,
    next: Option<OperationError>,
) -> OperationError {
    let failure = &localized_failure.failure;
    let raw_reason = failure.reason.clone();
    let reason = OperationError::new_with_localized_message(
        ErrorCode::Configuration,
        raw_reason,
        localized_failure.reason.clone(),
    );
    let is_last = next.is_none();
    let (id, italian, french) = if is_last {
        (
            "build.aifa_leaflet_failure_detail",
            "farmaco={medication_id} documento={kind} {reason} {url}",
            "médicament={medication_id} document={kind} {reason} {url}",
        )
    } else {
        (
            "build.aifa_leaflet_failure_detail_with_next",
            "farmaco={medication_id} documento={kind} {reason} {url}; {next}",
            "médicament={medication_id} document={kind} {reason} {url} ; {next}",
        )
    };
    let localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french)
        .with_template(
            OperationLocale::ENGLISH,
            if is_last {
                "medication={medication_id} document={kind} {reason} {url}"
            } else {
                "medication={medication_id} document={kind} {reason} {url}; {next}"
            },
        )
        .with_template(
            OperationLocale::GERMAN,
            if is_last {
                "Arzneimittel={medication_id} Dokument={kind} {reason} {url}"
            } else {
                "Arzneimittel={medication_id} Dokument={kind} {reason} {url}; {next}"
            },
        )
        .with_template(
            OperationLocale::SPANISH,
            if is_last {
                "medicamento={medication_id} documento={kind} {reason} {url}"
            } else {
                "medicamento={medication_id} documento={kind} {reason} {url}; {next}"
            },
        )
        .with_template(
            OperationLocale::CHINESE,
            if is_last {
                "药物={medication_id} 文档={kind} {reason} {url}"
            } else {
                "药物={medication_id} 文档={kind} {reason} {url}；{next}"
            },
        )
        .with_template(
            OperationLocale::ARABIC,
            if is_last {
                "الدواء={medication_id} المستند={kind} {reason} {url}"
            } else {
                "الدواء={medication_id} المستند={kind} {reason} {url}؛ {next}"
            },
        )
        .with_argument("medication_id", failure.medication_id.clone())
        .with_argument("kind", failure.kind.clone())
        .with_argument("url", failure.url.clone());
    let raw_detail = format!(
        "farmaco={} documento={} {} {}",
        failure.medication_id, failure.kind, failure.reason, failure.url
    );
    let mut error =
        OperationError::new_with_localized_message(ErrorCode::Configuration, raw_detail, localized)
            .with_nested_error("reason", reason);
    if let Some(next) = next {
        error = error.with_nested_error("next", next);
    }
    error
}

fn ensure_therapy_leaflets_complete(
    person: &PersonConfig,
    metadata: &CuratedMetadata,
) -> Result<(), OperationError> {
    trace_build_operation_call!(
        "build::ensure_therapy_leaflets_complete",
        ["person" => person, "metadata" => metadata],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        || {
    let medication_ids: HashSet<_> = metadata
        .therapies
        .iter()
        .map(|therapy| therapy.medication_id.as_str())
        .collect();
    let references: HashSet<_> = metadata
        .medication_leaflets
        .iter()
        .map(|reference| reference.medication_id.as_str())
        .collect();
    let exclusions: HashSet<_> = metadata
        .medication_leaflet_exclusions
        .iter()
        .map(|exclusion| exclusion.medication_id.as_str())
        .collect();
    let mut unresolved: Vec<_> = medication_ids
        .difference(&references)
        .filter(|id| !exclusions.contains(**id))
        .copied()
        .collect();
    unresolved.sort_unstable();
    if !unresolved.is_empty() {
        let path = person
            .metadata_directory
            .join("medication_leaflets.toml")
            .display()
            .to_string();
        let medication_ids = unresolved.join(", ");
        return Err(structured_build_error(
            format!("{path}: farmaci in terapia senza riferimento AIFA o stato non_aifa: {medication_ids}"),
            "build.therapy_aifa_reference_missing",
            "{path}: farmaci in terapia senza riferimento AIFA o stato non_aifa: {medication_ids}",
            "{path} : des médicaments utilisés dans une thérapie n’ont ni référence AIFA ni statut non_aifa : {medication_ids}",
            &[("path", path), ("medication_ids", medication_ids)],
        ));
    }
    let mut incomplete = Vec::new();
    for medication_id in medication_ids.intersection(&references) {
        let directory = person
            .local_build
            .join("medication-leaflets")
            .join(medication_id);
        let missing: Vec<_> = ["foglio-illustrativo.pdf", "rcp.pdf"]
            .into_iter()
            .filter(|filename| !directory.join(filename).is_file())
            .collect();
        if !missing.is_empty() {
            incomplete.push(format!("{medication_id} ({})", missing.join(", ")));
        }
    }
    if incomplete.is_empty() {
        return Ok(());
    }
    incomplete.sort();
    let details = incomplete.join(", ");
    Err(structured_build_error(
        format!("documenti AIFA locali mancanti dopo il download: {details}"),
        "build.aifa_documents_missing_after_download",
        "documenti AIFA locali mancanti dopo il download: {details}",
        "des documents AIFA locaux manquent après le téléchargement : {details}",
        &[("details", details)],
    ))
        }
    )
}

fn write_manifest(
    person: &PersonConfig,
    mode: BuildMode,
    documents: usize,
    warnings: usize,
) -> Result<PathBuf, OperationError> {
    trace_build_operation_call!(
        "build::write_manifest",
        ["person" => person, "mode" => &mode, "documents" => &documents, "warnings" => &warnings],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths ["manifest_native_path" => trace_path_result],
        || {
    let path = person.local_build.join("manifests/manifest.json");
    let base = json!({
        "schema_version": 1,
        "patient_id": person.id,
        "build_mode": mode.as_str(),
        "documents": documents,
        "warnings": warnings,
    });
    let generated_at = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(|existing| {
            base.as_object().is_some_and(|fields| {
                fields
                    .iter()
                    .all(|(key, value)| existing.get(key) == Some(value))
            })
        })
        .and_then(|existing| existing.get("generated_at")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| Utc::now().to_rfc3339_opts(SecondsFormat::AutoSi, true));
    let mut payload = base;
    payload["generated_at"] = json!(generated_at);
    write_json(&path, &payload, "impossibile scrivere il manifest build")?;
    Ok(path)
        }
    )
}

fn write_report(
    person: &PersonConfig,
    counts: &BuildCounts,
    duplicates: usize,
    warning_messages: &[String],
) -> Result<PathBuf, OperationError> {
    trace_build_operation_call!(
        "build::write_report",
        ["person" => person, "counts" => counts, "duplicates" => &duplicates, "warning_messages" => warning_messages],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths ["report_native_path" => trace_path_result],
        || {
    let path = person.local_build.join("reports/build_report.json");
    write_json(
        &path,
        &json!({
            "patient_id": person.id,
            "documents": counts.documents,
            "derived_documents": counts.derived_documents,
            "dicom_instances": counts.dicom_instances,
            "total_records": counts.total_records,
            "duplicates": duplicates,
            "warnings": warning_messages.len(),
            "warning_messages": warning_messages,
        }),
        "impossibile scrivere il report build",
    )?;
    Ok(path)
        }
    )
}

fn write_checksums(build_root: &Path) -> Result<PathBuf, OperationError> {
    trace_build_operation_call!(
        "build::write_checksums",
        ["build_root" => build_root],
        paths [],
        fields ["build_root_native_path" => TraceValue::path(build_root)],
        result_paths ["checksums_native_path" => trace_path_result],
        || {
    let target = build_root.join("checksums.sha256");
    let mut paths = Vec::new();
    collect_files(build_root, &mut paths, 0)?;
    paths.sort();
    let mut rows = Vec::new();
    for path in paths.into_iter().filter(|path| path != &target) {
        rows.push(format!(
            "{}  {}",
            sha256_file(&path)?,
            path.strip_prefix(build_root)
                .expect("file checksum sotto build root")
                .to_string_lossy()
                .replace('\\', "/")
        ));
    }
    let mut contents = rows.join("\n");
    if !contents.is_empty() {
        contents.push('\n');
    }
    write_bytes(
        &target,
        contents.as_bytes(),
        "impossibile scrivere i checksum",
    )?;
    Ok(target)
        }
    )
}

fn collect_files(
    directory: &Path,
    files: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<(), OperationError> {
    let files_length_before = files.len();
    let trace = trace_current(Component::Core, "build::collect_files", || {
        if depth == 0 {
            Vec::from([
                TraceField::new("directory", TraceValue::path(directory)),
                TraceField::new("depth", trace_debug(&depth)),
                TraceField::new("files_before", trace_path_vector(files)),
            ])
        } else {
            Vec::from([
                TraceField::new("directory", TraceValue::path(directory)),
                TraceField::new("depth", trace_debug(&depth)),
                TraceField::new(
                    "files_state_reference",
                    TraceValue::Data(json!({
                        "base": "root_call_files_before",
                        "length_at_entry": files_length_before,
                        "root_call_resolution": "nearest depth=0 build::collect_files ancestor via parent_call_id/call_id",
                        "reconstruction": "follow call_id/parent_call_id tree; combine paths_added from the root subtree and select indices below length_at_entry",
                    })),
                ),
            ])
        }
    });
    let trace_enabled = trace.is_some();
    let mut paths_added = Vec::new();
    let result = (|| {
        for entry in fs::read_dir(directory).map_err(|cause| {
            filesystem_error("impossibile leggere la directory build", directory, cause)
        })? {
            let entry = entry.map_err(|cause| {
                filesystem_error("impossibile leggere un artefatto build", directory, cause)
            })?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|cause| {
                filesystem_error("impossibile determinare l'artefatto build", &path, cause)
            })?;
            if kind.is_dir() {
                collect_files(&path, files, depth + 1)?;
            } else if kind.is_file() {
                files.push(path);
                if trace_enabled {
                    let index = files.len() - 1;
                    paths_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&files[index]).to_json(),
                    }));
                }
            }
        }
        Ok(())
    })();
    if let Some(trace) = trace {
        let result = json!({
            "format": "rust_debug_with_reconstructible_path_delta",
            "value": {
                "return": match &result {
                    Ok(_) => json!(redact_secret_assignments(&format!("{result:#?}"))),
                    Err(_) => trace_build_operation_result(&result),
                },
                "depth": depth,
                "files_length_after": files.len(),
                "paths_added": paths_added,
                "files_after": if depth == 0 { Some(trace_path_vector(files).to_json()) } else { None },
            },
        });
        let _ = trace.finish(TraceValue::Data(result));
    }
    result
}

fn sha256_file(path: &Path) -> Result<String, OperationError> {
    trace_build_operation_call!("build::sha256_file", [], paths ["path" => path], || {
        let bytes = fs::read(path)
            .map_err(|cause| filesystem_error("impossibile calcolare il checksum", path, cause))?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    })
}

fn write_json(path: &Path, value: &Value, context: &str) -> Result<(), OperationError> {
    trace_build_operation_call!(
        "build::write_json",
        ["value" => value, "context" => &context],
        paths ["path" => path],
        || {
    let mut contents = serde_json::to_vec_pretty(value).map_err(|cause| {
        let cause = cause.to_string();
        structured_build_error(
            format!("serializzazione JSON build non riuscita: {cause}"),
            "build.json_serialization_failed",
            "serializzazione JSON build non riuscita: {cause}",
            "échec de la sérialisation JSON de la build : {cause}",
            &[("cause", cause)],
        )
    })?;
    contents.push(b'\n');
    write_bytes(path, &contents, context)
        }
    )
}

fn write_bytes(path: &Path, contents: &[u8], context: &str) -> Result<(), OperationError> {
    trace_build_operation_call!(
        "build::write_bytes",
        ["contents" => contents, "context" => &context],
        paths ["path" => path],
        || {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|cause| {
            filesystem_error("impossibile creare la directory build", parent, cause)
        })?;
    }
    fs::write(path, contents).map_err(|cause| filesystem_error(context, path, cause))
        }
    )
}

fn repository_root(config_path: &Path) -> PathBuf {
    trace_build_call!("build::repository_root", [], paths ["config_path" => config_path], result_paths ["repository_root_native_path" => trace_path], || {
        let directory = config_path.parent().unwrap_or_else(|| Path::new("."));
        if directory.file_name().is_some_and(|name| name == "config") {
            directory.parent().unwrap_or(directory).to_path_buf()
        } else {
            directory.to_path_buf()
        }
    })
}

fn lower_suffix(path: &Path) -> String {
    trace_build_call!("build::lower_suffix", [], paths ["path" => path], || {
        path.extension()
            .map(|extension| format!(".{}", extension.to_string_lossy().to_ascii_lowercase()))
            .unwrap_or_default()
    })
}

fn build_error(message: impl Into<String>) -> OperationError {
    let message = message.into();
    trace_build_call!("build::build_error", ["message" => &message], || {
        OperationError::new(ErrorCode::Configuration, message)
    })
}

fn structured_build_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let translations = match id {
        "build.preflight_metadata_missing" => Some((
            "preflight metadata is missing for {person_id}",
            "Preflight-Metadaten für {person_id} fehlen",
            "faltan los metadatos de preflight de {person_id}",
            "缺少 {person_id} 的预检元数据",
            "بيانات الفحص الأولي مفقودة للشخص {person_id}",
        )),
        "build.system_clock_invalid" => Some((
            "system clock is invalid: {cause}",
            "Systemuhr ist ungültig: {cause}",
            "el reloj del sistema no es válido: {cause}",
            "系统时钟无效：{cause}",
            "ساعة النظام غير صالحة: {cause}",
        )),
        "build.extracted_text_unavailable" => Some((
            "extracted text is unavailable; run build-patient first",
            "Extrahierter Text ist nicht verfügbar; zuerst build-patient ausführen",
            "el texto extraído no está disponible; ejecute build-patient primero",
            "提取的文本不可用；请先运行 build-patient",
            "النص المستخرج غير متاح؛ شغّل build-patient أولًا",
        )),
        "build.extracted_text_stale" => Some((
            "extracted text is stale; run build-patient first",
            "Extrahierter Text ist veraltet; zuerst build-patient ausführen",
            "el texto extraído está obsoleto; ejecute build-patient primero",
            "提取的文本已过期；请先运行 build-patient",
            "النص المستخرج قديم؛ شغّل build-patient أولًا",
        )),
        "build.extraction_cache_serialization_failed" => Some((
            "could not serialize extraction cache: {cause}",
            "Extraktionscache konnte nicht serialisiert werden: {cause}",
            "no se pudo serializar la caché de extracción: {cause}",
            "无法序列化提取缓存：{cause}",
            "تعذّرت تسلسلة ذاكرة التخزين المؤقت للاستخراج: {cause}",
        )),
        "build.parameter_series_incompatible" => Some((
            "observation series is incompatible for parameter: {series_id}",
            "Beobachtungsreihe ist für den Parameter inkompatibel: {series_id}",
            "la serie de observaciones no es compatible con el parámetro: {series_id}",
            "参数的观察序列不兼容：{series_id}",
            "سلسلة الملاحظات غير متوافقة مع المعلمة: {series_id}",
        )),
        "build.parameter_series_ambiguous" => Some((
            "multiple observation series match the parameter: {series_name}",
            "Mehrere Beobachtungsreihen passen zum Parameter: {series_name}",
            "varias series de observaciones corresponden al parámetro: {series_name}",
            "有多个观察序列与参数匹配：{series_name}",
            "تتطابق عدة سلاسل ملاحظات مع المعلمة: {series_name}",
        )),
        "build.therapy_aifa_reference_missing" => Some((
            "{path}: therapy medications lack an AIFA reference or non_aifa status: {medication_ids}",
            "{path}: Therapiemedikamenten fehlt eine AIFA-Referenz oder der Status non_aifa: {medication_ids}",
            "{path}: los medicamentos de la terapia carecen de referencia AIFA o estado non_aifa: {medication_ids}",
            "{path}：治疗用药缺少 AIFA 引用或 non_aifa 状态：{medication_ids}",
            "{path}: تفتقر أدوية العلاج إلى مرجع AIFA أو حالة non_aifa: {medication_ids}",
        )),
        "build.aifa_documents_missing_after_download" => Some((
            "local AIFA documents are missing after download: {details}",
            "Nach dem Download fehlen lokale AIFA-Dokumente: {details}",
            "faltan documentos AIFA locales después de la descarga: {details}",
            "下载后缺少本地 AIFA 文档：{details}",
            "مستندات AIFA المحلية مفقودة بعد التنزيل: {details}",
        )),
        "build.json_serialization_failed" => Some((
            "build JSON serialization failed: {cause}",
            "JSON-Serialisierung des Builds fehlgeschlagen: {cause}",
            "falló la serialización JSON de la compilación: {cause}",
            "构建 JSON 序列化失败：{cause}",
            "فشلت تسلسلة JSON للبناء: {cause}",
        )),
        _ => None,
    };
    if let Some((english, german, spanish, chinese, arabic)) = translations {
        localized = localized
            .with_template(OperationLocale::ENGLISH, english)
            .with_template(OperationLocale::GERMAN, german)
            .with_template(OperationLocale::SPANISH, spanish)
            .with_template(OperationLocale::CHINESE, chinese)
            .with_template(OperationLocale::ARABIC, arabic);
    }
    for (name, value) in arguments {
        localized = localized.with_argument(name, value.clone());
    }
    build_error(message).with_localized_message(localized)
}

fn filesystem_error(context: &str, path: &Path, cause: std::io::Error) -> OperationError {
    trace_build_call!(
        "build::filesystem_error",
        ["context" => &context, "path" => path, "cause" => &cause],
        || {
            let path = path.display().to_string();
            let cause = cause.to_string();
            let french_context = match context {
                "impossibile creare la directory di build" => "impossible de créer le dossier de build",
                "impossibile creare la directory temporanea di estrazione" => "impossible de créer le dossier temporaire d’extraction",
                "impossibile rimuovere la directory temporanea di estrazione" => "impossible de supprimer le dossier temporaire d’extraction",
                "impossibile leggere il documento testuale" => "impossible de lire le document texte",
                "impossibile creare la cache" => "impossible de créer le cache",
                "impossibile aggiornare i derivati" => "impossible de mettre à jour les documents dérivés",
                "impossibile creare i derivati consultabili" => "impossible de créer les documents dérivés consultables",
                "impossibile creare la directory del documento derivato" => "impossible de créer le dossier du document dérivé",
                "impossibile copiare il documento derivato" => "impossible de copier le document dérivé",
                "impossibile leggere la directory build" => "impossible de lire le dossier de build",
                "impossibile leggere un artefatto build" => "impossible de lire un artefact de build",
                "impossibile determinare l'artefatto build" => "impossible de déterminer l’artefact de build",
                "impossibile calcolare il checksum" => "impossible de calculer la somme de contrôle",
                "impossibile creare la directory build" => "impossible de créer le dossier de build",
                "impossibile scrivere la cache di estrazione" => "impossible d’écrire le cache d’extraction",
                "impossibile scrivere il manifest build" => "impossible d’écrire le manifeste de build",
                "impossibile scrivere il report build" => "impossible d’écrire le rapport de build",
                "impossibile scrivere i checksum" => "impossible d’écrire les sommes de contrôle",
                _ => "échec de l’opération sur le système de fichiers",
            };
            let raw = format!("{context} {path}: {cause}");
            let [english, german, spanish, chinese, arabic] = localization::filesystem_templates(context);
            let localized = LocalizedMessage::new(OperationMessageId::new(
                "build.filesystem_operation_failed",
            ))
            .with_template(OperationLocale::ITALIAN, "{context} {path}: {cause}")
            .with_template(
                OperationLocale::FRENCH,
                "{french_context} {path} : {cause}",
            )
            .with_template(OperationLocale::ENGLISH, english)
            .with_template(OperationLocale::GERMAN, german)
            .with_template(OperationLocale::SPANISH, spanish)
            .with_template(OperationLocale::CHINESE, chinese)
            .with_template(OperationLocale::ARABIC, arabic)
            .with_argument("context", context)
            .with_argument("french_context", french_context)
            .with_argument("path", path)
            .with_argument("cause", cause);
            build_error(raw).with_localized_message(localized)
        }
    )
}
