//! Scansione deterministica dei file sorgente e identificazione dei duplicati.

mod classify;
mod filters;

#[cfg(test)]
mod tests;

use crate::config::PersonConfig;
use crate::inventory::filters::IngestionMatcher;
use crate::logging::{
    Component as LogComponent, Session, TraceField, TraceOmission, TraceValue,
    redact_secret_assignments, trace_current,
};
use crate::metadata::DocumentRecord;
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

macro_rules! trace_inventory_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || {
            Vec::from([
                $(TraceField::new($name, trace_debug($value)),)*
                $(TraceField::new($path_name, TraceValue::path($path)),)*
                $(TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = $body();
        if let Some(trace) = trace {
            let result_trace = result.trace_projection();
            let _ = trace.finish(TraceValue::Data(json!({
                "format":result_trace["format"],
                "value":result_trace["value"],
                "native_paths":$result_paths(&result).to_json(),
            })));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], $body:expr) => {
        trace_inventory_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [$($field_name => $field_value),*], result_paths trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        trace_inventory_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], $body:expr) => {
        trace_inventory_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        trace_inventory_call!($function, [$($name => $value),*], paths [], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        trace_inventory_call!($function, [$($name => $value),*], paths [], fields [], result_paths trace_no_paths, $body)
    };
}

macro_rules! trace_inventory_projection {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let result = $body;
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(result.clone()));
        }
        result
    }};
}

macro_rules! trace_inventory_value {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let result: TraceValue = $body;
        if let Some(trace) = trace {
            let _ = trace.finish(result.clone());
        }
        result
    }};
}

macro_rules! trace_document_fields {
    ($document:expr) => {{
        let document = $document;
        json!({
            "document_id":redact_secret_assignments(&document.document_id),
            "patient_id":redact_secret_assignments(&document.patient_id),
            "path":TraceValue::path(&document.path).to_json(),
            "title":redact_secret_assignments(&document.title),
            "category":redact_secret_assignments(&document.category),
            "kind":redact_secret_assignments(&document.kind),
            "sha256":redact_secret_assignments(&document.sha256),
            "date":document.date.as_deref().map(redact_secret_assignments),
            "series":document.series.as_deref().map(redact_secret_assignments),
            "tags":document.tags.iter().map(|tag| redact_secret_assignments(tag)).collect::<Vec<_>>(),
            "origin":redact_secret_assignments(&document.origin),
            "container_id":document.container_id.as_deref().map(redact_secret_assignments),
            "internal_path":document.internal_path.as_deref().map(redact_secret_assignments),
        })
    }};
}

fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_debug",
        [
            "input" => TraceValue::Omitted(TraceOmission::UnsupportedType),
            "input_type" => TraceValue::data(std::any::type_name::<T>()),
        ],
        TraceValue::Data(
        json!({"format":"rust_debug","value":redact_secret_assignments(&format!("{value:#?}"))}),
        )
    )
}

/// Projects inventory results into classified trace values.
trait TraceInventoryReturn {
    fn trace_projection(&self) -> Value;
}

/// Projects successful results and classified operation errors.
impl<T: std::fmt::Debug> TraceInventoryReturn for Result<T, OperationError> {
    fn trace_projection(&self) -> Value {
        let trace = trace_current(
            LogComponent::Core,
            "inventory::TraceInventoryReturn<Result>::trace_projection",
            || match self {
                Ok(_) => vec![
                    TraceField::new("result_state", TraceValue::data("ok")),
                    TraceField::new(
                        "ok_value",
                        TraceValue::Omitted(TraceOmission::UnsupportedType),
                    ),
                    TraceField::new("ok_type", TraceValue::data(std::any::type_name::<T>())),
                ],
                Err(error) => vec![
                    TraceField::new("result_state", TraceValue::data("error")),
                    TraceField::new("error_code", TraceValue::data(error.code().as_str())),
                    TraceField::new("error_message", error.trace_message_projection()),
                ],
            },
        );
        let result = trace_operation_result(self);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(result.clone()));
        }
        result
    }
}

fn trace_operation_result<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> Value {
    let trace = trace_current(
        LogComponent::Core,
        "inventory::trace_operation_result",
        || match result {
            Ok(_) => vec![
                TraceField::new("result_state", TraceValue::data("ok")),
                TraceField::new(
                    "ok_value",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new("ok_type", TraceValue::data(std::any::type_name::<T>())),
            ],
            Err(error) => vec![
                TraceField::new("result_state", TraceValue::data("error")),
                TraceField::new("error_code", TraceValue::data(error.code().as_str())),
                TraceField::new("error_message", error.trace_message_projection()),
            ],
        },
    );
    let result = match result {
        Ok(_) => json!({
            "format":"rust_debug",
            "value":redact_secret_assignments(&format!("{result:#?}")),
        }),
        Err(error) => trace_operation_error(error),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(result.clone()));
    }
    result
}

fn trace_operation_error(error: &OperationError) -> Value {
    trace_inventory_projection!(
        "inventory::trace_operation_error",
        [
            "error_code" => TraceValue::data(error.code().as_str()),
            "error_message" => error.trace_message_projection(),
        ],
        json!({
        "format":"classified_operation_error",
        "value":{
            "state":"error",
            "code":error.code().as_str(),
            "message":error.trace_message_projection().to_json(),
        },
        })
    )
}

/// Projects grouped inventory documents.
impl TraceInventoryReturn for BTreeMap<String, Vec<DocumentRecord>> {
    fn trace_projection(&self) -> Value {
        trace_inventory_projection!(
            "inventory::TraceInventoryReturn<BTreeMap>::trace_projection",
            ["groups" => TraceValue::Data(Value::Array(self.iter().map(|(digest, documents)| json!({
                "digest":digest,
                "documents":documents.iter().map(|document| trace_document_fields!(document)).collect::<Vec<_>>(),
            })).collect()))],
            trace_debug_return(self)
        )
    }
}

/// Projects an inventory error without exposing identified secrets.
impl TraceInventoryReturn for OperationError {
    fn trace_projection(&self) -> Value {
        trace_inventory_projection!(
            "inventory::TraceInventoryReturn<OperationError>::trace_projection",
            [
                "error_code" => TraceValue::data(self.code().as_str()),
                "error_message" => self.trace_message_projection(),
            ],
            trace_operation_error(self)
        )
    }
}

/// Projects a boolean inventory decision.
impl TraceInventoryReturn for bool {
    fn trace_projection(&self) -> Value {
        trace_inventory_projection!(
            "inventory::TraceInventoryReturn<bool>::trace_projection",
            ["value" => TraceValue::data(*self)],
            trace_debug_return(self)
        )
    }
}

fn trace_debug_return<T: std::fmt::Debug + ?Sized>(value: &T) -> Value {
    trace_inventory_projection!(
        "inventory::trace_debug_return",
        [
            "input" => TraceValue::Omitted(TraceOmission::UnsupportedType),
            "input_type" => TraceValue::data(std::any::type_name::<T>()),
        ],
        json!({
        "format":"rust_debug",
        "value":redact_secret_assignments(&format!("{value:#?}")),
        })
    )
}

#[cfg(test)]
fn trace_operation_errors_for_test(ordinary: OperationError, secret: OperationError) {
    let trace = trace_current(
        LogComponent::Core,
        "inventory::trace_operation_errors_for_test",
        || {
            vec![
                TraceField::new(
                    "ordinary_error",
                    TraceValue::Data(json!({
                        "code":ordinary.code().as_str(),
                        "message":ordinary.trace_message_projection().to_json(),
                    })),
                ),
                TraceField::new(
                    "explicit_secret_error",
                    TraceValue::Data(json!({
                        "code":secret.code().as_str(),
                        "message":secret.trace_message_projection().to_json(),
                    })),
                ),
            ]
        },
    );
    let ordinary_result =
        trace_inventory_call!("inventory::test_ordinary_operation_error", [], || Err::<
            (),
            _,
        >(
            ordinary.clone()
        ));
    let secret_result = trace_inventory_call!(
        "inventory::test_explicit_secret_operation_error",
        [],
        || Err::<(), _>(secret.clone())
    );
    let ordinary_direct = trace_inventory_call!(
        "inventory::test_ordinary_operation_error_direct",
        [],
        || ordinary
    );
    let secret_direct = trace_inventory_call!(
        "inventory::test_explicit_secret_operation_error_direct",
        [],
        || secret
    );
    assert!(ordinary_result.is_err());
    assert!(secret_result.is_err());
    assert_eq!(ordinary_direct.code(), ErrorCode::Configuration);
    assert_eq!(secret_direct.code(), ErrorCode::Configuration);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::data(json!({
            "ordinary_error":trace_operation_error(&ordinary_direct),
            "explicit_secret_error":trace_operation_error(&secret_direct),
        })));
    }
}

#[cfg(test)]
fn trace_disabled_projector_for_test() -> (bool, usize) {
    static PROJECTOR_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    PROJECTOR_CALLS.store(0, std::sync::atomic::Ordering::Relaxed);
    let result = trace_inventory_call!(
        "inventory::test_lazy_trace_projector",
        [],
        result_paths |_: &bool| {
            PROJECTOR_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            TraceValue::Data(json!([]))
        },
        || true
    );
    (
        result,
        PROJECTOR_CALLS.load(std::sync::atomic::Ordering::Relaxed),
    )
}

fn trace_no_paths<T: std::fmt::Debug + ?Sized>(_value: &T) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_no_paths",
        ["value" => TraceValue::Omitted(TraceOmission::UnsupportedType)],
        TraceValue::Data(json!([]))
    )
}

fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_person_paths",
        ["person_paths" => TraceValue::Data(json!([
            TraceValue::path(&person.source_documents).to_json(),
            TraceValue::path(&person.metadata_directory).to_json(),
            TraceValue::path(&person.local_build).to_json(),
            person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json()),
            person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json()),
        ]))],
        TraceValue::Data(json!([
        {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
        {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
        {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
        {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
        {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
        ]))
    )
}

fn trace_document_paths(documents: &[DocumentRecord]) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_document_paths",
        ["documents" => TraceValue::Data(Value::Array(documents.iter().map(|document| trace_document_fields!(document)).collect()))],
        TraceValue::Data(Value::Array(
        documents
            .iter()
            .enumerate()
            .map(|(index, document)| {
                json!({
                    "index":index,
                    "document_id":redact_secret_assignments(&document.document_id),
                    "path":TraceValue::path(&document.path).to_json(),
                })
            })
            .collect(),
        ))
    )
}

fn trace_document_result(result: &Result<Vec<DocumentRecord>, OperationError>) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_document_result",
        ["input" => TraceValue::Data(match result {
            Ok(documents) => json!({
                "state":"ok",
                "documents":documents.iter().map(|document| trace_document_fields!(document)).collect::<Vec<_>>(),
            }),
            Err(error) => json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            }),
        })],
        TraceValue::Data(
        result
            .as_ref()
            .map(|documents| trace_document_paths(documents).to_json())
            .unwrap_or_else(|_| json!({"state":"error","paths":[]})),
        )
    )
}

fn trace_document(result: &Result<DocumentRecord, OperationError>) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_document",
        ["input" => TraceValue::Data(match result {
            Ok(document) => json!({
                "state":"ok",
                "document":trace_document_fields!(document),
            }),
            Err(error) => json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            }),
        })],
        TraceValue::Data(
        result
            .as_ref()
            .map(|document| json!({"path":TraceValue::path(&document.path).to_json()}))
            .unwrap_or_else(|_| json!({"state":"error","paths":[]})),
        )
    )
}

fn trace_duplicate_paths(duplicates: &BTreeMap<String, Vec<DocumentRecord>>) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_duplicate_paths",
            ["duplicate_groups" => TraceValue::Data(Value::Array(duplicates.iter().map(|(digest, documents)| json!({
            "digest":digest,
                "documents":documents.iter().map(|document| trace_document_fields!(document)).collect::<Vec<_>>(),
        })).collect()))],
        TraceValue::Data(Value::Array(duplicates.iter().map(|(digest, documents)| json!({"digest":digest,"documents":trace_document_paths(documents).to_json()})).collect()))
    )
}

fn trace_collected_paths(files: &[(String, PathBuf)]) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_collected_paths",
        ["files" => TraceValue::Data(Value::Array(files.iter().map(|(relative, path)| json!({
            "relative_path":redact_secret_assignments(relative),
            "path":TraceValue::path(path).to_json(),
        })).collect()))],
        TraceValue::Data(Value::Array(
        files
            .iter()
            .enumerate()
            .map(|(index, (relative, path))| {
                json!({
                    "index":index,
                    "relative_path":redact_secret_assignments(relative),
                    "path":TraceValue::path(path).to_json(),
                })
            })
            .collect(),
        ))
    )
}

fn trace_source_paths(paths: &[PathBuf]) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_source_paths",
        ["paths" => TraceValue::Data(Value::Array(paths.iter().map(|path| TraceValue::path(path).to_json()).collect()))],
        TraceValue::Data(Value::Array(
        paths
            .iter()
            .enumerate()
            .map(|(index, path)| json!({"index":index,"path":TraceValue::path(path).to_json()}))
            .collect(),
        ))
    )
}

fn trace_source_path_result(result: &Result<Vec<PathBuf>, OperationError>) -> TraceValue {
    trace_inventory_value!(
        "inventory::trace_source_path_result",
        ["input" => TraceValue::Data(match result {
            Ok(paths) => json!({
                "state":"ok",
                "paths":paths.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
            }),
            Err(error) => json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            }),
        })],
        TraceValue::Data(
        result
            .as_ref()
            .map(|paths| trace_source_paths(paths).to_json())
            .unwrap_or_else(|_| json!({"state":"error","paths":[]})),
        )
    )
}

/// Scansiona ogni file sorgente ammesso e conserva anche i duplicati.
///
/// I risultati sono ordinati per percorso relativo POSIX. Una directory
/// sorgente inesistente o non-directory produce un inventario vuoto; errori
/// durante l'attraversamento o la lettura di un file vengono restituiti.
/// Le regole include prevalgono sempre sulle esclusioni.
///
/// # Errors
///
/// Restituisce `ErrorCode::Configuration` per errori del filesystem durante
/// l'attraversamento o il calcolo dei digest.
pub fn scan_document_inventory(
    person: &PersonConfig,
) -> Result<Vec<DocumentRecord>, OperationError> {
    trace_inventory_call!(
        "inventory::scan_document_inventory",
        ["person" => person],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths trace_document_result,
        || scan_document_inventory_inner(person, |_| {})
    )
}

/// Avanzamento della scansione dell'inventario dopo il censimento iniziale.
///
/// I pesi sono unità convenzionali: gli archivi valgono 4 e tutti gli altri
/// file valgono 1. Non rappresentano byte né una stima del tempo rimanente.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventoryProgress {
    /// File completati nell'ordine deterministico della scansione.
    pub completed_files: usize,
    /// File inclusi nel censimento iniziale.
    pub total_files: usize,
    /// Unità di lavoro completate.
    pub completed_weight: u64,
    /// Unità di lavoro totali, note prima del calcolo dei digest.
    pub total_weight: u64,
    /// Percorso relativo del file appena completato; assente nell'evento iniziale.
    pub current_file: Option<PathBuf>,
}

/// Scansiona l'inventario e invia il progresso dopo il censimento iniziale e
/// dopo il completamento di ciascun file.
///
/// Il callback iniziale riceve `completed_files = 0` e il totale esatto dei
/// file ammessi e dei loro pesi convenzionali. I callback successivi seguono
/// lo stesso ordine lessicografico relativo di [`scan_document_inventory`].
/// Il peso è 4 per i file classificati come archivio e 1 per tutti gli altri;
/// è un indicatore convenzionale, non una previsione precisa del tempo, perché
/// il costo effettivo del digest dipende anche dalla dimensione dei file.
///
/// # Errors
///
/// Restituisce gli stessi errori di [`scan_document_inventory`].
pub fn scan_document_inventory_with_progress(
    person: &PersonConfig,
    mut progress: impl FnMut(&InventoryProgress),
) -> Result<Vec<DocumentRecord>, OperationError> {
    trace_inventory_call!(
        "inventory::scan_document_inventory_with_progress",
        ["person" => person],
        paths [],
        fields [
            "person_native_paths" => trace_person_paths(person),
            "progress_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        ],
        result_paths trace_document_result,
        || scan_document_inventory_inner(person, &mut progress)
    )
}

fn scan_document_inventory_inner(
    person: &PersonConfig,
    mut progress: impl FnMut(&InventoryProgress),
) -> Result<Vec<DocumentRecord>, OperationError> {
    let trace = trace_current(
        LogComponent::Core,
        "inventory::scan_document_inventory_inner",
        || {
            vec![
                TraceField::new("source_root", TraceValue::Secret),
                TraceField::new(
                    "progress_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
    );
    let mut total_files = 0;
    let mut total_weight = 0;
    let mut completed_files = 0;
    let mut completed_weight = 0;
    let result = (|| {
        let root = &person.source_documents;
        match fs::metadata(root) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                progress(&InventoryProgress {
                    completed_files: 0,
                    total_files: 0,
                    completed_weight: 0,
                    total_weight: 0,
                    current_file: None,
                });
                return Ok(Vec::new());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                progress(&InventoryProgress {
                    completed_files: 0,
                    total_files: 0,
                    completed_weight: 0,
                    total_weight: 0,
                    current_file: None,
                });
                return Ok(Vec::new());
            }
            Err(error) => {
                return Err(filesystem_error(
                    "impossibile leggere la directory",
                    root,
                    error,
                ));
            }
        };
        let filters = IngestionMatcher::new(&person.ingestion);
        let mut files = Vec::new();
        collect_files(root, root, &filters, &mut files, 0)?;
        files.sort_by(|left, right| left.0.cmp(&right.0));

        let weighted_files = files
            .into_iter()
            .map(|(relative, path)| {
                let weight = if classify::kind(&path) == "archive" {
                    4
                } else {
                    1
                };
                (relative, path, weight)
            })
            .collect::<Vec<_>>();
        total_files = weighted_files.len();
        total_weight = weighted_files.iter().map(|(_, _, weight)| *weight).sum();
        progress(&InventoryProgress {
            completed_files: 0,
            total_files,
            completed_weight: 0,
            total_weight,
            current_file: None,
        });

        inventory_records_for_files(
            &weighted_files,
            root,
            &person.id,
            crate::parallelism::worker_budget(),
            |index, relative, weight| {
                completed_files = index + 1;
                completed_weight += weight;
                progress(&InventoryProgress {
                    completed_files,
                    total_files,
                    completed_weight,
                    total_weight,
                    current_file: Some(PathBuf::from(relative)),
                });
            },
        )
    })();
    if let Some(trace) = trace {
        let result_fields = match &result {
            Ok(_) => vec![
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("total_files", TraceValue::data(total_files)),
                TraceField::new("total_weight", TraceValue::data(total_weight)),
                TraceField::new("completed_files", TraceValue::data(completed_files)),
                TraceField::new("completed_weight", TraceValue::data(completed_weight)),
            ],
            Err(error) => vec![
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error_code", TraceValue::data(error.code().as_str())),
                TraceField::new("total_files", TraceValue::data(total_files)),
                TraceField::new("total_weight", TraceValue::data(total_weight)),
                TraceField::new("completed_files", TraceValue::data(completed_files)),
                TraceField::new("completed_weight", TraceValue::data(completed_weight)),
            ],
        };
        let _ = trace.finish(TraceValue::record(&result_fields));
    }
    result
}

/// Hash independent files concurrently while publishing results in inventory order.
fn inventory_records_for_files(
    files: &[(String, PathBuf, u64)],
    root: &Path,
    patient_id: &str,
    worker_budget: usize,
    mut completed: impl FnMut(usize, &str, u64),
) -> Result<Vec<DocumentRecord>, OperationError> {
    let workers = worker_budget.max(1).min(files.len());
    let mut records = Vec::with_capacity(files.len());
    if workers <= 1 {
        for (index, (relative, path, weight)) in files.iter().enumerate() {
            records.push(document_record(path.clone(), root, patient_id)?);
            completed(index, relative, *weight);
        }
        return Ok(records);
    }

    let next = AtomicUsize::new(0);
    let link = Session::current()
        .filter(Session::trace_enabled)
        .map(|session| session.trace_link());
    std::thread::scope(|scope| {
        let (sender, receiver) = std::sync::mpsc::channel();
        for _ in 0..workers {
            let sender = sender.clone();
            let link = link.clone();
            let next = &next;
            scope.spawn(move || {
                let run = || loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some((_, path, _)) = files.get(index) else {
                        break;
                    };
                    if sender
                        .send((index, document_record(path.clone(), root, patient_id)))
                        .is_err()
                    {
                        break;
                    }
                };
                if let Some(link) = link {
                    link.scoped(run);
                } else {
                    run();
                }
            });
        }
        drop(sender);
        let mut pending = BTreeMap::new();
        for (index, result) in receiver {
            pending.insert(index, result);
            while let Some(result) = pending.remove(&records.len()) {
                let index = records.len();
                records.push(result?);
                let (relative, _, weight) = &files[index];
                completed(index, relative, *weight);
            }
        }
        assert_eq!(
            records.len(),
            files.len(),
            "inventory worker stopped unexpectedly"
        );
        Ok(records)
    })
}

/// Restituisce i file regolari esclusi dalle regole d'ingestione.
///
/// I percorsi sono ordinati lessicograficamente e le regole `include` hanno
/// la stessa precedenza applicata da [`scan_document_inventory`].
///
/// # Errors
///
/// Restituisce gli errori del filesystem incontrati durante l'attraversamento.
pub fn excluded_source_files(person: &PersonConfig) -> Result<Vec<PathBuf>, OperationError> {
    trace_inventory_call!(
        "inventory::excluded_source_files",
        ["person" => person],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths trace_source_path_result,
        || {
    let root = &person.source_documents;
    match fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Ok(Vec::new()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(filesystem_error(
                "impossibile leggere la directory",
                root,
                error,
            ));
        }
    }
    let filters = IngestionMatcher::new(&person.ingestion);
    let mut paths = Vec::new();
    collect_all_file_paths(root, root, &filters, &mut paths, 0)?;
    paths.sort();
    Ok(paths)
        }
    )
}

/// Scansiona i documenti e mantiene la prima occorrenza di ciascun digest.
///
/// La prima occorrenza segue l'ordinamento deterministico di
/// [`scan_document_inventory`].
///
/// # Errors
///
/// Restituisce gli errori del filesystem prodotti dalla scansione.
pub fn scan_documents(person: &PersonConfig) -> Result<Vec<DocumentRecord>, OperationError> {
    trace_inventory_call!(
        "inventory::scan_documents",
        ["person" => person],
        paths [],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths trace_document_result,
        || {
    let mut seen = HashSet::new();
    Ok(scan_document_inventory(person)?
        .into_iter()
        .filter(|document| seen.insert(document.sha256.clone()))
        .collect())
        }
    )
}

/// Raggruppa i documenti con contenuto identico in ordine di digest.
#[must_use]
pub fn find_duplicate_documents(
    documents: &[DocumentRecord],
) -> BTreeMap<String, Vec<DocumentRecord>> {
    trace_inventory_call!(
        "inventory::find_duplicate_documents",
        ["documents" => documents],
        paths [],
        fields ["document_native_paths" => trace_document_paths(documents)],
        result_paths trace_duplicate_paths,
        || {
    let mut grouped: BTreeMap<String, Vec<DocumentRecord>> = BTreeMap::new();
    for document in documents {
        grouped
            .entry(document.sha256.clone())
            .or_default()
            .push(document.clone());
    }
    grouped.retain(|_, documents| documents.len() > 1);
    grouped
        }
    )
}

fn collect_files(
    root: &Path,
    directory: &Path,
    filters: &IngestionMatcher,
    files: &mut Vec<(String, PathBuf)>,
    depth: usize,
) -> Result<(), OperationError> {
    let files_length_before = files.len();
    let trace = trace_current(LogComponent::Core, "inventory::collect_files", || {
        let mut fields = vec![
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("directory", TraceValue::path(directory)),
            TraceField::new("depth", trace_debug(&depth)),
            TraceField::new("filters", TraceValue::Data(filters.trace_summary())),
        ];
        if depth == 0 {
            fields.push(TraceField::new(
                "files_before",
                trace_collected_paths(files),
            ));
        } else {
            fields.push(TraceField::new(
                "files_state_reference",
                TraceValue::Data(json!({
                    "base":"root_call_files_before",
                    "length_at_entry":files_length_before,
                    "root_call_resolution":"nearest depth=0 inventory::collect_files ancestor via parent_call_id/call_id",
                    "reconstruction":"combine subtree paths_added by absolute index; sequence is event order, not append order",
                })),
            ));
        }
        fields
    });
    let trace_enabled = trace.is_some();
    let mut paths_added = Vec::new();
    let result = (|| {
        let entries = fs::read_dir(directory).map_err(|error| {
            filesystem_error("impossibile scandire la directory", directory, error)
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                filesystem_error(
                    "impossibile leggere un elemento della directory",
                    directory,
                    error,
                )
            })?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|error| {
                filesystem_error("impossibile determinare il tipo del percorso", &path, error)
            })?;

            if file_type.is_dir() {
                collect_files(root, &path, filters, files, depth + 1)?;
            } else if file_type.is_file() || file_type.is_symlink() {
                let metadata = match fs::metadata(&path) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        return Err(filesystem_error(
                            "impossibile leggere il percorso",
                            &path,
                            error,
                        ));
                    }
                };
                if !metadata.is_file() {
                    continue;
                }
                let relative = path.strip_prefix(root).map_err(|error| {
                    inventory_error(
                        format!("percorso sorgente fuori dalla directory configurata: {error}"),
                        "inventory.source_path_outside_root",
                        "percorso sorgente fuori dalla directory configurata: {cause}",
                        "le chemin source est en dehors du dossier configuré : {cause}",
                        &[("cause", error.to_string())],
                    )
                })?;
                let relative = relative
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                if !filters.is_excluded(&relative) {
                    files.push((relative, path));
                    if trace_enabled {
                        let index = files.len() - 1;
                        paths_added.push(json!({
                            "index":index,
                            "relative_path":redact_secret_assignments(&files[index].0),
                            "path":TraceValue::path(&files[index].1).to_json(),
                        }));
                    }
                }
            }
        }
        Ok(())
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "format":"rust_debug_with_reconstructible_path_delta",
            "value":{
                "return":trace_operation_result(&result),
                "depth":depth,
                "files_length_after":files.len(),
                "paths_added":paths_added,
                "files_after":if depth==0 {Some(trace_collected_paths(files).to_json())} else {None},
            }
        })));
    }
    result
}

fn collect_all_file_paths(
    root: &Path,
    directory: &Path,
    filters: &IngestionMatcher,
    paths: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<(), OperationError> {
    let paths_length_before = paths.len();
    let trace = trace_current(
        LogComponent::Core,
        "inventory::collect_all_file_paths",
        || {
            let mut fields = vec![
                TraceField::new("root", TraceValue::path(root)),
                TraceField::new("directory", TraceValue::path(directory)),
                TraceField::new("filters", TraceValue::Data(filters.trace_summary())),
                TraceField::new("depth", trace_debug(&depth)),
            ];
            if depth == 0 {
                fields.push(TraceField::new("paths_before", trace_source_paths(paths)));
            } else {
                fields.push(TraceField::new(
                "paths_state_reference",
                TraceValue::Data(json!({
                    "base":"root_call_paths_before",
                    "length_at_entry":paths_length_before,
                    "root_call_resolution":"nearest root directory inventory::collect_all_file_paths ancestor via parent_call_id/call_id",
                    "reconstruction":"combine subtree paths_added in event order",
                })),
            ));
            }
            fields
        },
    );
    let trace_enabled = trace.is_some();
    let mut paths_added = Vec::new();
    let result = (|| {
        for entry in fs::read_dir(directory).map_err(|error| {
            filesystem_error("impossibile scandire la directory", directory, error)
        })? {
            let entry = entry.map_err(|error| {
                filesystem_error(
                    "impossibile leggere un elemento della directory",
                    directory,
                    error,
                )
            })?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|error| {
                filesystem_error("impossibile determinare il tipo del percorso", &path, error)
            })?;
            if file_type.is_dir() {
                collect_all_file_paths(root, &path, filters, paths, depth + 1)?;
            } else if file_type.is_file() || file_type.is_symlink() {
                let metadata = match fs::metadata(&path) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        return Err(filesystem_error(
                            "impossibile leggere il percorso",
                            &path,
                            error,
                        ));
                    }
                };
                if !metadata.is_file() {
                    continue;
                }
                let relative = path.strip_prefix(root).map_err(|error| {
                    inventory_error(
                        format!("percorso sorgente fuori dalla directory configurata: {error}"),
                        "inventory.source_path_outside_root",
                        "percorso sorgente fuori dalla directory configurata: {cause}",
                        "le chemin source est en dehors du dossier configuré : {cause}",
                        &[("cause", error.to_string())],
                    )
                })?;
                let relative = relative
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                if filters.is_excluded(&relative) {
                    paths.push(path);
                    if trace_enabled {
                        paths_added.push(json!({
                            "index":paths.len()-1,
                            "path":TraceValue::path(paths.last().expect("path appena aggiunto")).to_json(),
                        }));
                    }
                }
            }
        }
        Ok(())
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "format":"rust_debug_with_reconstructible_path_delta",
            "value":{
                "return":match &result {
                    Ok(_) => json!(redact_secret_assignments(&format!("{result:#?}"))),
                    Err(error) => trace_operation_error(error),
                },
                "paths_length_after":paths.len(),
                "paths_added":paths_added,
                "depth":depth,
                "paths_after":if depth==0 {Some(trace_source_paths(paths).to_json())} else {None},
            }
        })));
    }
    result
}

fn document_record(
    path: PathBuf,
    root: &Path,
    patient_id: &str,
) -> Result<DocumentRecord, OperationError> {
    trace_inventory_call!(
        "inventory::document_record",
        ["patient_id" => &patient_id],
        paths ["path" => &path, "root" => root],
        result_paths trace_document,
        || {
    let digest = sha256_file(&path)?;
    let relative = path.strip_prefix(root).map_err(|error| {
        inventory_error(
            format!("percorso sorgente fuori dalla directory configurata: {error}"),
            "inventory.source_path_outside_root",
            "percorso sorgente fuori dalla directory configurata: {cause}",
            "le chemin source est en dehors du dossier configuré : {cause}",
            &[("cause", error.to_string())],
        )
    })?;
    let (date, title) = classify::title_from_path(&path);
    let category = classify::category(relative);
    let kind = classify::kind(&path);
    Ok(DocumentRecord {
        document_id: digest.clone(),
        patient_id: patient_id.to_owned(),
        path,
        title,
        category,
        kind,
        sha256: digest,
        date,
        series: None,
        tags: Vec::new(),
        origin: "source".to_owned(),
        container_id: None,
        internal_path: None,
    })
        }
    )
}

pub(crate) fn staged_document_record(
    path: PathBuf,
    root: &Path,
    patient_id: &str,
    container_id: &str,
) -> Result<DocumentRecord, OperationError> {
    trace_inventory_call!(
        "inventory::staged_document_record",
        ["patient_id" => &patient_id, "container_id" => &container_id],
        paths ["path" => &path, "root" => root],
        result_paths trace_document,
        || {
    let mut record = document_record(path, root, patient_id)?;
    record.origin = "container".to_owned();
    record.container_id = Some(container_id.to_owned());
    record.internal_path = Some(
        record
            .path
            .strip_prefix(root)
            .map_err(|error| {
                inventory_error(
                    format!("percorso membro fuori dallo staging: {error}"),
                    "inventory.staged_member_outside_root",
                    "percorso membro fuori dallo staging: {cause}",
                    "le chemin du membre est en dehors de la zone de staging : {cause}",
                    &[("cause", error.to_string())],
                )
            })?
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    );
    Ok(record)
        }
    )
}

pub(crate) fn is_ingestion_excluded(config: &crate::config::IngestionConfig, path: &str) -> bool {
    trace_inventory_call!(
        "inventory::is_ingestion_excluded",
        ["config" => config, "path" => &path],
        paths [],
        fields ["path_native" => TraceValue::path(Path::new(path))],
        || IngestionMatcher::new(config).is_excluded(path)
    )
}

fn sha256_file(path: &Path) -> Result<String, OperationError> {
    trace_inventory_call!("inventory::sha256_file", [], paths ["path" => path], || {
    let mut file = File::open(path)
        .map_err(|error| filesystem_error("impossibile aprire il documento", path, error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| filesystem_error("impossibile leggere il documento", path, error))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
    })
}

fn filesystem_error(action: &str, path: &Path, cause: io::Error) -> OperationError {
    trace_inventory_call!("inventory::filesystem_error", ["action" => &action, "cause" => &cause], paths ["path" => path], || {
        let path = path.display().to_string();
        let cause = cause.to_string();
        let [french_action, english_action, german_action, spanish_action, chinese_action, arabic_action] = match action {
            "impossibile leggere la directory" => [
                "impossible de lire le dossier", "Could not read the directory", "Das Verzeichnis konnte nicht gelesen werden", "No se pudo leer la carpeta", "无法读取目录", "تعذّرت قراءة المجلد",
            ],
            "impossibile scandire la directory" => [
                "impossible de parcourir le dossier", "Could not scan the directory", "Das Verzeichnis konnte nicht durchsucht werden", "No se pudo explorar la carpeta", "无法扫描目录", "تعذّر فحص المجلد",
            ],
            "impossibile leggere un elemento della directory" => [
                "impossible de lire une entrée du dossier", "Could not read a directory entry", "Ein Verzeichniseintrag konnte nicht gelesen werden", "No se pudo leer una entrada de la carpeta", "无法读取目录条目", "تعذّرت قراءة عنصر في المجلد",
            ],
            "impossibile determinare il tipo del percorso" => [
                "impossible de déterminer le type du chemin", "Could not determine the path type", "Der Pfadtyp konnte nicht bestimmt werden", "No se pudo determinar el tipo de la ruta", "无法确定路径类型", "تعذّر تحديد نوع المسار",
            ],
            "impossibile leggere il percorso" => [
                "impossible de lire le chemin", "Could not read the path", "Der Pfad konnte nicht gelesen werden", "No se pudo leer la ruta", "无法读取路径", "تعذّرت قراءة المسار",
            ],
            "impossibile aprire il documento" => [
                "impossible d’ouvrir le document", "Could not open the document", "Das Dokument konnte nicht geöffnet werden", "No se pudo abrir el documento", "无法打开文档", "تعذّر فتح المستند",
            ],
            "impossibile leggere il documento" => [
                "impossible de lire le document", "Could not read the document", "Das Dokument konnte nicht gelesen werden", "No se pudo leer el documento", "无法读取文档", "تعذّرت قراءة المستند",
            ],
            _ => [
                "échec de l’opération sur le système de fichiers", "Filesystem operation failed", "Dateisystemvorgang fehlgeschlagen", "Falló la operación del sistema de archivos", "文件系统操作失败", "فشلت عملية نظام الملفات",
            ],
        };
        inventory_error(
            format!("{action} {path}: {cause}"),
            "inventory.filesystem_operation_failed",
            "{action} {path}: {cause}",
            "{french_action} {path} : {cause}",
            &[
                ("action", action.to_owned()),
                ("french_action", french_action.to_owned()),
                ("english_action", english_action.to_owned()),
                ("german_action", german_action.to_owned()),
                ("spanish_action", spanish_action.to_owned()),
                ("chinese_action", chinese_action.to_owned()),
                ("arabic_action", arabic_action.to_owned()),
                ("path", path),
                ("cause", cause),
            ],
        )
    })
}

fn inventory_error(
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
        "inventory.source_path_outside_root" => Some([
            "Source path is outside the configured directory: {cause}",
            "Der Quellpfad liegt außerhalb des konfigurierten Verzeichnisses: {cause}",
            "La ruta de origen está fuera de la carpeta configurada: {cause}",
            "源路径不在配置的目录中：{cause}",
            "مسار المصدر خارج المجلد المُعدّ: {cause}",
        ]),
        "inventory.staged_member_outside_root" => Some([
            "Member path is outside the staging directory: {cause}",
            "Der Elementpfad liegt außerhalb des Staging-Verzeichnisses: {cause}",
            "La ruta del elemento está fuera de la carpeta de preparación: {cause}",
            "成员路径不在暂存目录中：{cause}",
            "مسار العنصر خارج مجلد التجهيز: {cause}",
        ]),
        "inventory.filesystem_operation_failed" => Some([
            "{english_action} {path}: {cause}",
            "{german_action} {path}: {cause}",
            "{spanish_action} {path}: {cause}",
            "{chinese_action} {path}：{cause}",
            "{arabic_action} {path}: {cause}",
        ]),
        _ => None,
    };
    if let Some([english, german, spanish, chinese, arabic]) = translations {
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
    OperationError::new(ErrorCode::Configuration, message).with_localized_message(localized)
}
