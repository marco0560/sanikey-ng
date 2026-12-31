//! Assemblaggio e verifica di immagini USB multi-persona.

#[cfg(test)]
mod tests;

use crate::config::{AccountsConfig, PersonConfig};
use crate::inventory::scan_document_inventory;
use crate::logging::{
    Component as LogComponent, TraceField, TraceOmission, TraceValue, redact_secret_assignments,
    trace_current,
};
mod localization;

use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
    OperationPhase, OperationProgress,
};
use crate::{build::PatientBuildResult, version};
use chrono::Utc;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_STAGING: AtomicUsize = AtomicUsize::new(0);

macro_rules! trace_usb_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths $result_paths:expr, classified_result, $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || {
            Vec::from([
                $(TraceField::new($name, trace_debug($value)),)*
                $(TraceField::new($path_name, TraceValue::path($path)),)*
                $(TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = run_usb_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "value": match trace_usb_result(&result) { TraceValue::Data(value) => value, other => other.to_json() },
                "native_paths": $result_paths(&result).to_json(),
            })));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || {
            Vec::from([
                $(TraceField::new($name, trace_debug($value)),)*
                $(TraceField::new($path_name, TraceValue::path($path)),)*
                $(TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = run_usb_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "format": "rust_debug",
                "value": redact_secret_assignments(&format!("{result:#?}")),
                "native_paths": $result_paths(&result).to_json(),
            })));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], $body:expr) => {
        trace_usb_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [$($field_name => $field_value),*], result_paths trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        trace_usb_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], $body:expr) => {
        trace_usb_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        trace_usb_call!($function, [$($name => $value),*], paths [], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        trace_usb_call!($function, [$($name => $value),*], paths [], fields [], result_paths trace_no_paths, $body)
    };
}

macro_rules! trace_usb_projection {
    ($function:literal, $arguments:expr, $body:expr, $project:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, $arguments);
        let result = $body;
        if let Some(trace) = trace {
            let _ = trace.finish(($project)(&result));
        }
        result
    }};
}

fn run_usb_body<R>(body: impl FnOnce() -> R) -> R {
    let trace = trace_current(LogComponent::Core, "usb_image::run_usb_body", || {
        vec![TraceField::new(
            "body",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_debug",
        || vec![TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )],
        TraceValue::Data(json!({
            "format":"rust_debug",
            "value":redact_secret_assignments(&format!("{value:#?}")),
        })),
        |value: &TraceValue| value.clone()
    )
}

fn trace_usb_result<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_usb_result",
        || vec![TraceField::new(
            "result",
            match result {
                Ok(_) => TraceValue::Omitted(TraceOmission::UnsupportedType),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            },
        )],
        match result {
            Ok(value) => TraceValue::Data(json!({
                "format": "rust_debug",
                "value": redact_secret_assignments(&format!("{value:#?}")),
            })),
            Err(error) => TraceValue::Data(json!({
                "state": "error",
                "code": error.code().as_str(),
                "message": error.trace_message_projection().to_json(),
            })),
        },
        |value: &TraceValue| value.clone()
    )
}

fn trace_no_paths<T: ?Sized>(_: &T) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_no_paths",
        || vec![TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )],
        TraceValue::Data(json!([])),
        |value: &TraceValue| value.clone()
    )
}

fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_person_paths",
        || vec![
            TraceField::new("person", trace_debug(person)),
            TraceField::new(
                "person_native_paths",
                TraceValue::Data(json!([
                    {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                    {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                    {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                    {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json())},
                    {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())}
                ]))
            ),
        ],
        TraceValue::Data(json!([
        {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
        {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
        {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
        {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json())},
        {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())}
        ])),
        |value: &TraceValue| value.clone()
    )
}

fn trace_config_paths(config: &AccountsConfig) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_config_paths",
        || vec![
            TraceField::new("config", trace_debug(config)),
            TraceField::new(
                "config_native_paths",
                TraceValue::Data(json!({
                    "config_path": TraceValue::path(&config.path).to_json(),
                    "people": config.people.iter().enumerate().map(|(index, person)| json!({
                        "index": index,
                        "id": redact_secret_assignments(&person.id),
                        "paths": [
                            TraceValue::path(&person.source_documents).to_json(),
                            TraceValue::path(&person.metadata_directory).to_json(),
                            TraceValue::path(&person.local_build).to_json(),
                            person.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
                            person.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json()),
                        ],
                    })).collect::<Vec<_>>(),
                    "background_image": config.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
                    "dictionary": config.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json()),
                }))
            ),
        ],
        TraceValue::Data(json!({
        "config_path": TraceValue::path(&config.path).to_json(),
        "people": config.people.iter().enumerate().map(|(index, person)| json!({"index":index,"id":redact_secret_assignments(&person.id),"paths":trace_person_paths(person).to_json()})).collect::<Vec<_>>(),
        "ui.background_image": config.ui.background_image.as_deref().map(TraceValue::path).map(|path| path.to_json()),
        "search.dictionary": config.search.dictionary.as_deref().map(TraceValue::path).map(|path| path.to_json())
        })),
        |value: &TraceValue| value.clone()
    )
}

fn trace_build_result_paths(build: &PatientBuildResult) -> Value {
    trace_usb_projection!(
        "usb_image::trace_build_result_paths",
        || vec![
            TraceField::new("build", trace_debug(build)),
            TraceField::new(
                "build_native_paths",
                TraceValue::Data(json!([
                    {"name":"build_root","path":TraceValue::path(&build.build_root).to_json()},
                    {"name":"database","path":TraceValue::path(&build.database).to_json()},
                    {"name":"manifest","path":TraceValue::path(&build.manifest).to_json()},
                    {"name":"checksums","path":TraceValue::path(&build.checksums).to_json()},
                    {"name":"report","path":TraceValue::path(&build.report).to_json()}
                ]))
            ),
        ],
        json!({"patient_id":redact_secret_assignments(&build.patient_id),"paths":[
        {"name":"build_root","path":TraceValue::path(&build.build_root).to_json()},
        {"name":"database","path":TraceValue::path(&build.database).to_json()},
        {"name":"manifest","path":TraceValue::path(&build.manifest).to_json()},
        {"name":"checksums","path":TraceValue::path(&build.checksums).to_json()},
        {"name":"report","path":TraceValue::path(&build.report).to_json()}
        ]}),
        |value: &Value| TraceValue::Data(value.clone())
    )
}

fn trace_builds_paths(builds: &[PatientBuildResult]) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_builds_paths",
        || vec![TraceField::new(
            "build_paths",
            TraceValue::Data(Value::Array(
                builds.iter().enumerate().map(|(index, build)| json!({
                    "index": index,
                    "build": trace_debug(build).to_json(),
                    "paths": [
                        TraceValue::path(&build.build_root).to_json(),
                        TraceValue::path(&build.database).to_json(),
                        TraceValue::path(&build.manifest).to_json(),
                        TraceValue::path(&build.checksums).to_json(),
                        TraceValue::path(&build.report).to_json(),
                    ],
                })).collect(),
            )),
        )],
        TraceValue::Data(Value::Array(
        builds
            .iter()
            .enumerate()
            .map(|(index, build)| json!({
                "index": index,
                "paths": {
                    "patient_id": redact_secret_assignments(&build.patient_id),
                    "paths": [
                        {"name":"build_root","path":TraceValue::path(&build.build_root).to_json()},
                        {"name":"database","path":TraceValue::path(&build.database).to_json()},
                        {"name":"manifest","path":TraceValue::path(&build.manifest).to_json()},
                        {"name":"checksums","path":TraceValue::path(&build.checksums).to_json()},
                        {"name":"report","path":TraceValue::path(&build.report).to_json()},
                    ],
                },
            }))
            .collect(),
        )),
        |value: &TraceValue| value.clone()
    )
}

fn trace_usb_result_paths(result: &Result<UsbImageResult, OperationError>) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_usb_result_paths",
        || vec![TraceField::new(
            "result",
            match result {
                Ok(image) => TraceValue::record(&[
                    TraceField::new("image", trace_debug(image)),
                    TraceField::new("root", TraceValue::path(&image.root)),
                    TraceField::new("manifest", TraceValue::path(&image.manifest)),
                ]),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            }
        )],
        TraceValue::Data(
            result
                .as_ref()
                .map(|image| {
                    json!([
                        {"name":"root","path":TraceValue::path(&image.root).to_json()},
                        {"name":"manifest","path":TraceValue::path(&image.manifest).to_json()}
                    ])
                })
                .unwrap_or_else(|error| json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                    "paths":[],
                })),
        ),
        |value: &TraceValue| value.clone()
    )
}

fn trace_path_result(result: &Result<PathBuf, OperationError>) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_path_result",
        || vec![TraceField::new(
            "result",
            match result {
                Ok(path) => TraceValue::path(path),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            }
        )],
        TraceValue::Data(
            result
                .as_ref()
                .map(|path| json!({
                    "state":"complete",
                    "path":TraceValue::path(path).to_json(),
                }))
                .unwrap_or_else(|error| json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                    "path":null,
                })),
        ),
        |value: &TraceValue| value.clone()
    )
}

fn trace_assemble_staging_paths(
    result: &Result<(PathBuf, usize, u64), OperationError>,
) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_assemble_staging_paths",
        || vec![TraceField::new(
            "result",
            match result {
                Ok((manifest, files, bytes)) => TraceValue::Data(json!({
                    "manifest": TraceValue::path(manifest).to_json(), "files": files, "bytes": bytes,
                })),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            }
        )],
        TraceValue::Data(
            result
                .as_ref()
                .map(|(manifest, _, _)| {
                    json!({
                        "manifest_relative_path":TraceValue::path(manifest).to_json()
                    })
                })
                .unwrap_or_else(|error| json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                    "paths":[],
                })),
        ),
        |value: &TraceValue| value.clone()
    )
}

fn trace_path_results(result: &Result<Vec<PathBuf>, OperationError>) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_path_results",
        || vec![TraceField::new(
            "result",
            match result {
                Ok(paths) => TraceValue::Data(Value::Array(
                    paths
                        .iter()
                        .enumerate()
                        .map(|(index, path)| json!({
                            "index": index, "path": TraceValue::path(path).to_json(),
                        }))
                        .collect()
                )),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            }
        )],
        TraceValue::Data(match result {
            Ok(paths) => json!({"state":"complete", "paths":trace_path_slice(paths).to_json()}),
            Err(error) =>
                json!({"state":"error", "paths":null, "code":error.code().as_str(), "message":error.trace_message_projection().to_json()}),
        }),
        |value: &TraceValue| value.clone()
    )
}

fn trace_documents_paths(documents: &[crate::metadata::DocumentRecord]) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_documents_paths",
        || vec![TraceField::new(
            "documents",
            TraceValue::Data(json!({
                "items": documents.iter().enumerate().map(|(index, document)| json!({
                    "index": index,
                    "document": trace_debug(document).to_json(),
                    "path": TraceValue::path(&document.path).to_json(),
                })).collect::<Vec<_>>(),
            }))
        )],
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
        )),
        |value: &TraceValue| value.clone()
    )
}

fn trace_documents_result_projection(
    result: &Result<Vec<crate::metadata::DocumentRecord>, OperationError>,
) -> Value {
    trace_usb_projection!(
        "usb_image::trace_documents_result_projection",
        || vec![TraceField::new(
            "result",
            match result {
                Ok(documents) => TraceValue::Data(Value::Array(
                    documents
                        .iter()
                        .enumerate()
                        .map(|(index, document)| json!({
                            "index": index,
                            "document": trace_debug(document).to_json(),
                            "path": TraceValue::path(&document.path).to_json(),
                        }))
                        .collect()
                )),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            }
        )],
        result
            .as_ref()
            .map(|documents| json!({
                "state":"complete",
                "paths": documents.iter().enumerate().map(|(index, document)| json!({
                    "index": index,
                    "document_id": redact_secret_assignments(&document.document_id),
                    "path": TraceValue::path(&document.path).to_json(),
                })).collect::<Vec<_>>(),
            }))
            .unwrap_or_else(|error| json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
                "paths":[],
            })),
        |value: &Value| TraceValue::Data(value.clone())
    )
}

fn trace_path_slice(paths: &[PathBuf]) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_path_slice",
        || vec![TraceField::new(
            "paths",
            TraceValue::Data(Value::Array(
                paths
                    .iter()
                    .enumerate()
                    .map(|(index, path)| json!({
                        "index": index,
                        "path": TraceValue::path(path).to_json(),
                    }))
                    .collect(),
            )),
        )],
        TraceValue::Data(Value::Array(
            paths
                .iter()
                .enumerate()
                .map(|(index, path)| json!({"index":index,"path":TraceValue::path(path).to_json()}))
                .collect(),
        )),
        |value: &TraceValue| value.clone()
    )
}

fn trace_string_path(value: &str) -> TraceValue {
    trace_usb_projection!(
        "usb_image::trace_string_path",
        || vec![TraceField::new("path", TraceValue::path(Path::new(value)))],
        TraceValue::path(Path::new(value)),
        |value: &TraceValue| value.clone()
    )
}

/// Riepilogo di un'immagine USB completa per le persone abilitate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsbImageResult {
    /// Radice dell'immagine preparata.
    pub root: PathBuf,
    /// Manifest con gli checksum degli artefatti.
    pub manifest: PathBuf,
    /// Numero di persone incluse.
    pub patients: usize,
    /// Numero di file inclusi, manifest compreso.
    pub files: usize,
    /// Dimensione totale in byte.
    pub bytes: u64,
}

/// Assembla un'immagine multi-persona dai risultati build già completati.
///
/// Ogni persona abilitata deve avere un risultato build. I file vengono
/// assemblati in staging, verificati e poi rinominati alla destinazione; una
/// destinazione esistente o sovrapposta agli input viene rifiutata.
///
/// # Errors
///
/// Restituisce un errore se mancano build, gli input non sono leggibili, gli
/// alberi contengono link simbolici o l'immagine non supera la validazione.
pub fn assemble_usb_image(
    config: &AccountsConfig,
    builds: &[PatientBuildResult],
    destination: impl AsRef<Path>,
) -> Result<UsbImageResult, OperationError> {
    assemble_usb_image_impl(config, builds, destination.as_ref(), None)
}

/// Assembla un'immagine e inoltra progresso per persona completata e validazione.
/// Il callback raggiunge 100% solo dopo validazione e pubblicazione dell'immagine.
pub fn assemble_usb_image_with_progress(
    config: &AccountsConfig,
    builds: &[PatientBuildResult],
    destination: impl AsRef<Path>,
    progress: impl Fn(OperationProgress) + Send + Sync + 'static,
) -> Result<UsbImageResult, OperationError> {
    assemble_usb_image_impl(
        config,
        builds,
        destination.as_ref(),
        Some(std::sync::Arc::new(progress)),
    )
}

fn assemble_usb_image_impl(
    config: &AccountsConfig,
    builds: &[PatientBuildResult],
    destination: &Path,
    progress: Option<std::sync::Arc<dyn Fn(OperationProgress) + Send + Sync>>,
) -> Result<UsbImageResult, OperationError> {
    trace_usb_call!(
        "usb_image::assemble_usb_image",
        ["config" => config, "builds" => builds],
        paths ["destination" => destination],
        fields ["config_native_paths" => trace_config_paths(config), "build_native_paths" => trace_builds_paths(builds)],
        result_paths trace_usb_result_paths,
        classified_result,
        || {
    if !destination.is_absolute() {
        return Err(configuration_error_localized(
            "la destinazione USB deve essere assoluta",
            "usb.image.destination_must_be_absolute",
            "la destinazione USB deve essere assoluta",
            "la destination USB doit être absolue",
            &[],
        ));
    }
    if destination.exists() || fs::symlink_metadata(destination).is_ok() {
        let path = destination.display().to_string();
        return Err(configuration_error_localized(
            format!("la destinazione dell'immagine esiste già: {path}"),
            "usb.image.destination_already_exists",
            "la destinazione dell'immagine esiste già: {path}",
            "la destination de l’image existe déjà : {path}",
            &[("path", path)],
        ));
    }
    let people = config.enabled_people().collect::<Vec<_>>();
    if people.is_empty() {
        return Err(configuration_error_localized(
            "nessuna persona abilitata per l'export USB",
            "usb.image.no_enabled_people",
            "nessuna persona abilitata per l'export USB",
            "aucune personne activée pour l’export USB",
            &[],
        ));
    }
    let mut build_by_person = BTreeMap::new();
    for build in builds {
        if build_by_person
            .insert(build.patient_id.as_str(), build)
            .is_some()
        {
            let person = build.patient_id.to_string();
            return Err(configuration_error_localized(
                format!("build duplicata per la persona {person}"),
                "usb.image.duplicate_person_build",
                "build duplicata per la persona {person}",
                "build en double pour la personne {person}",
                &[("person", person)],
            ));
        }
    }
    for person in &people {
        if !build_by_person.contains_key(person.id.as_str()) {
            let id = person.id.to_string();
            return Err(configuration_error_localized(
                format!("build mancante per la persona {id}"),
                "usb.image.person_build_missing",
                "build mancante per la persona {id}",
                "build manquant pour la personne {id}",
                &[("id", id)],
            ));
        }
        for input in [&person.source_documents, &person.local_build] {
            if overlaps(destination, input) {
                let path = destination.display().to_string();
                return Err(configuration_error_localized(
                    format!("destinazione USB sovrapposta agli input: {path}"),
                    "usb.image.destination_overlaps_input",
                    "destinazione USB sovrapposta agli input: {path}",
                    "la destination USB chevauche les entrées : {path}",
                    &[("path", path)],
                ));
            }
        }
    }

    let parent = destination.parent().ok_or_else(|| {
        let path = destination.display().to_string();
        configuration_error_localized(
            format!("destinazione senza directory padre: {path}"),
            "usb.image.destination_parent_missing",
            "destinazione senza directory padre: {path}",
            "la destination n’a pas de répertoire parent : {path}",
            &[("path", path)],
        )
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        filesystem_error("impossibile creare la directory padre", parent, error)
    })?;
    let name = destination
        .file_name()
        .ok_or_else(|| configuration_error_localized(
            "nome destinazione USB mancante",
            "usb.image.destination_name_missing",
            "nome destinazione USB mancante",
            "nom de destination USB manquant",
            &[],
        ))?
        .to_string_lossy();
    let staging = parent.join(format!(
        ".{name}.staging-{}-{}",
        std::process::id(),
        NEXT_STAGING.fetch_add(1, Ordering::Relaxed)
    ));
    if staging.exists() {
        let path = staging.display().to_string();
        return Err(configuration_error_localized(
            format!("directory di staging già esistente: {path}"),
            "usb.image.staging_already_exists",
            "directory di staging già esistente: {path}",
            "le répertoire de préparation existe déjà : {path}",
            &[("path", path)],
        ));
    }
    fs::create_dir(&staging)
        .map_err(|error| filesystem_error("impossibile creare lo staging USB", &staging, error))?;
    let assembled = assemble_staging(config, &people, &build_by_person, &staging, progress.as_ref());
    if assembled.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    let (manifest, files, bytes) = assembled?;
    if let Err(error) = validate_usb_image(&staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    if let Err(error) = fs::rename(&staging, destination) {
        let _ = fs::remove_dir_all(&staging);
        return Err(filesystem_error(
            "impossibile finalizzare l'immagine USB",
            destination,
            error,
        ));
    }
    if let Some(callback) = &progress {
        callback(OperationProgress { phase: OperationPhase::Finalizing, completed: 1, total: Some(1) });
    }
    Ok(UsbImageResult {
        root: destination.to_path_buf(),
        manifest: destination.join(manifest),
        patients: people.len(),
        files,
        bytes,
    })
        }
    )
}

/// Valida manifest, checksum, link, database e frontend di un'immagine USB.
///
/// # Errors
///
/// Restituisce un errore per un manifest invalido, file mancanti o alterati,
/// link assoluti/esterni o artefatti obbligatori assenti.
pub fn validate_usb_image(target: impl AsRef<Path>) -> Result<(), OperationError> {
    validate_usb_image_with_progress(target, |_, _| {})
}

pub(crate) fn validate_usb_image_with_progress(
    target: impl AsRef<Path>,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), OperationError> {
    let target = target.as_ref();
    trace_usb_call!(
        "usb_image::validate_usb_image",
        [],
        paths ["target" => target],
        fields [],
        result_paths trace_no_paths,
        classified_result,
        || {
    let metadata = fs::symlink_metadata(target)
        .map_err(|error| filesystem_error("directory immagine USB non leggibile", target, error))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(configuration_error_localized(
            "la radice dell'immagine USB deve essere una directory reale",
            "usb.image.root_must_be_real_directory",
            "la radice dell'immagine USB deve essere una directory reale",
            "la racine de l’image USB doit être un vrai répertoire",
            &[],
        ));
    }
    let actual_files = collect_files(target)?;
    let manifest_path = target.join("SANIKEY-MANIFEST.json");
    let manifest_bytes = fs::read(&manifest_path)
        .map_err(|error| filesystem_error("manifest USB non leggibile", &manifest_path, error))?;
    let manifest: Value = serde_json::from_slice(&manifest_bytes).map_err(|error| {
        let detail = error.to_string();
        configuration_error_localized(
            format!("manifest USB JSON invalido: {detail}"),
            "usb.image.manifest_json_invalid",
            "manifest USB JSON invalido: {detail}",
            "JSON du manifest USB invalide : {detail}",
            &[("detail", detail)],
        )
    })?;
    if manifest["schema_version"].as_i64() != Some(1) || !target.join("index.html").is_file() {
        return Err(configuration_error_localized(
            "manifest USB o indice principale non valido",
            "usb.image.manifest_or_index_invalid",
            "manifest USB o indice principale non valido",
            "manifest USB ou index principal invalide",
            &[],
        ));
    }
    let patients = manifest["patients"]
        .as_array()
        .filter(|patients| !patients.is_empty())
        .ok_or_else(|| configuration_error_localized(
            "elenco persone mancante nel manifest USB",
            "usb.image.manifest_people_missing",
            "elenco persone mancante nel manifest USB",
            "liste des personnes absente du manifest USB",
            &[],
        ))?;
    let mut ids = BTreeSet::new();
    for patient in patients {
        let id = patient["id"]
            .as_str()
            .ok_or_else(|| configuration_error_localized(
                "id persona mancante nel manifest USB",
                "usb.image.manifest_person_id_missing",
                "id persona mancante nel manifest USB",
                "identifiant de personne absent du manifest USB",
                &[],
            ))?;
        let component = safe_relative_path(id)?;
        if component.components().count() != 1 || !ids.insert(id.to_owned()) {
            return Err(configuration_error_localized(
                "id persona duplicato o non sicuro nel manifest USB",
                "usb.image.manifest_person_id_invalid",
                "id persona duplicato o non sicuro nel manifest USB",
                "identifiant de personne dupliqué ou non sûr dans le manifest USB",
                &[],
            ));
        }
        validate_patient_links(target, id)?;
    }
    validate_root_links(target)?;
    let checksums = manifest["checksums"]
        .as_object()
        .ok_or_else(|| configuration_error_localized(
            "tabella checksum mancante nel manifest USB",
            "usb.image.manifest_checksums_missing",
            "tabella checksum mancante nel manifest USB",
            "table des sommes de contrôle absente du manifest USB",
            &[],
        ))?;
    let listed = checksums.keys().cloned().collect::<BTreeSet<_>>();
    let actual = actual_files
        .into_iter()
        .filter(|path| path != &manifest_path)
        .map(|path| {
            path.strip_prefix(target)
                .map(normalize_relative)
                .map_err(|error| {
                    let detail = error.to_string();
                    configuration_error_localized(
                        format!("file USB fuori radice: {detail}"),
                        "usb.image.file_outside_root",
                        "file USB fuori radice: {detail}",
                        "fichier USB hors de la racine : {detail}",
                        &[("detail", detail)],
                    )
                })
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if listed != actual {
        return Err(configuration_error_localized(
            "elenco file USB non corrispondente agli checksum del manifest",
            "usb.image.manifest_file_list_mismatch",
            "elenco file USB non corrispondente agli checksum del manifest",
            "la liste des fichiers USB ne correspond pas aux sommes de contrôle du manifest",
            &[],
        ));
    }
    progress(0, checksums.len() as u64);
    for (index, (relative, expected)) in checksums.iter().enumerate() {
        let relative = safe_relative_path(relative)?;
        let path = target.join(relative);
        if !path.is_file() || sha256_file(&path)? != expected.as_str().unwrap_or_default() {
            let path_text = path.display().to_string();
            return Err(configuration_error_localized(
                format!("checksum USB mancante o diverso: {path_text}"),
                "usb.image.checksum_missing_or_different",
                "checksum USB mancante o diverso: {path_text}",
                "somme de contrôle USB absente ou différente : {path_text}",
                &[("path", path_text)],
            ));
        }
        progress((index + 1) as u64, checksums.len() as u64);
    }
    Ok(())
        }
    )
}

fn assemble_staging(
    config: &AccountsConfig,
    people: &[&PersonConfig],
    builds: &BTreeMap<&str, &PatientBuildResult>,
    staging: &Path,
    progress: Option<&std::sync::Arc<dyn Fn(OperationProgress) + Send + Sync>>,
) -> Result<(PathBuf, usize, u64), OperationError> {
    trace_usb_call!(
        "usb_image::assemble_staging",
        ["people" => people, "builds" => builds],
        paths ["staging" => staging, "config_path" => &config.path],
        fields ["config_native_paths" => trace_config_paths(config), "build_native_paths" => TraceValue::Data(Value::Array(builds.values().enumerate().map(|(index, build)| json!({"index":index,"paths":trace_build_result_paths(build)})).collect()))],
        result_paths trace_assemble_staging_paths,
        classified_result,
        || {
    let exported_at = Utc::now().to_rfc3339();
    for (index, person) in people.iter().enumerate() {
        let patient_root = staging.join("patients").join(&person.id);
        fs::create_dir_all(&patient_root).map_err(|error| {
            filesystem_error(
                "impossibile creare l'archivio USB della persona",
                &patient_root,
                error,
            )
        })?;
        let build = builds[person.id.as_str()];
        copy_file(&build.database, &patient_root.join("medical_archive.db"))?;
        for directory in [
            "web",
            "medication-leaflets",
            "rendered-documents",
            "technical",
            "dicom-media",
            "dicom-previews",
        ] {
            copy_tree_if_present(
                &build.build_root.join(directory),
                &patient_root.join(directory),
            )?;
        }
        copy_source_documents(person, &patient_root.join("documents"))?;
        copy_dicom_viewers(&build.build_root, &patient_root.join("dicom-viewers"))?;
        write_usb_info(config, person, &patient_root, &exported_at)?;
        if let Some(callback) = progress {
            callback(OperationProgress {
                phase: OperationPhase::Processing,
                completed: (index + 1) as u64,
                total: Some(people.len() as u64 + 1),
            });
        }
    }
    write_root_index(people, staging)?;
    let mut checksums = BTreeMap::new();
    for path in collect_files(staging)? {
        let relative = path.strip_prefix(staging).map_err(|error| {
            let detail = error.to_string();
            configuration_error_localized(
                format!("file USB fuori dalla radice: {detail}"),
                "usb.image.file_outside_root",
                "file USB fuori dalla radice: {detail}",
                "fichier USB hors de la racine : {detail}",
                &[("detail", detail)],
            )
        })?;
        let relative = normalize_relative(relative);
        checksums.insert(relative, sha256_file(&path)?);
    }
    let manifest_path = staging.join("SANIKEY-MANIFEST.json");
    let manifest = json!({
        "schema_version": 1,
        "exported_at": exported_at,
        "sanikey_version": version(),
        "copy_strategy": config.usb.copy_strategy,
        "patients": people.iter().map(|person| json!({
            "id": person.id,
            "display_name": person.display_name,
            "usb_uuid": person.usb_uuid,
        })).collect::<Vec<_>>(),
        "checksums": checksums,
    });
    let mut encoded = serde_json::to_vec_pretty(&manifest).map_err(|error| {
        let detail = error.to_string();
        configuration_error_localized(
            format!("serializzazione manifest USB: {detail}"),
            "usb.image.manifest_serialization_failed",
            "serializzazione manifest USB: {detail}",
            "échec de la sérialisation du manifest USB : {detail}",
            &[("detail", detail)],
        )
    })?;
    encoded.push(b'\n');
    fs::write(&manifest_path, encoded).map_err(|error| {
        filesystem_error(
            "impossibile scrivere il manifest USB",
            &manifest_path,
            error,
        )
    })?;
    let files = collect_files(staging)?;
    let mut bytes = 0_u64;
    for path in &files {
        bytes = bytes.saturating_add(
            fs::metadata(path)
                .map_err(|error| filesystem_error("metadati file USB non leggibili", path, error))?
                .len(),
        );
    }
    Ok((
        PathBuf::from("SANIKEY-MANIFEST.json"),
        files.len() + 1,
        bytes,
    ))
        }
    )
}

fn copy_source_documents(person: &PersonConfig, destination: &Path) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::copy_source_documents",
        ["person" => person],
        paths ["destination" => destination],
        fields ["person_native_paths" => trace_person_paths(person)],
        result_paths trace_no_paths,
        classified_result,
        || {
    let inventory_result = scan_document_inventory(person);
    if let Some(trace) = trace_current(
        LogComponent::Core,
        "usb_image::copy_source_documents_inventory",
        || {
            Vec::from([
                TraceField::new("person_native_paths", trace_person_paths(person)),
                TraceField::new(
                    "document_native_paths",
                    inventory_result
                        .as_ref()
                        .map(|documents| trace_documents_paths(documents))
                        .unwrap_or_else(|_| TraceValue::Data(json!({"state":"error","paths":[]}))),
                ),
            ])
        },
    ) {
        let result = json!({
            "value":match trace_usb_result(&inventory_result) { TraceValue::Data(value) => value, other => other.to_json() },
            "native_paths":trace_documents_result_projection(&inventory_result),
        });
        let _ = trace.finish(TraceValue::Data(result));
    }
    let inventory = inventory_result?;
    for document in inventory {
        let relative = document
            .path
            .strip_prefix(&person.source_documents)
            .map_err(|error| {
                let detail = error.to_string();
                configuration_error_localized(
                    format!("documento fuori dalla sorgente configurata: {detail}"),
                    "usb.image.document_outside_configured_source",
                    "documento fuori dalla sorgente configurata: {detail}",
                    "document hors de la source configurée : {detail}",
                    &[("detail", detail)],
                )
            })?;
        if relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(configuration_error_localized(
                "percorso documento non sicuro nell'export USB",
                "usb.image.document_path_unsafe",
                "percorso documento non sicuro nell'export USB",
                "chemin de document non sûr dans l’export USB",
                &[],
            ));
        }
        copy_file(&document.path, &destination.join(relative))?;
    }
    Ok(())
        }
    )
}

fn copy_dicom_viewers(build_root: &Path, destination: &Path) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::copy_dicom_viewers",
        [],
        paths ["build_root" => build_root, "destination" => destination],
        fields [],
        result_paths trace_no_paths,
        classified_result,
        || {
    let manifest = build_root.join("manifests/dicom_html_viewers.json");
    if !manifest.is_file() {
        return Ok(());
    }
    let bytes = fs::read(&manifest).map_err(|error| {
        filesystem_error("manifest viewer DICOM non leggibile", &manifest, error)
    })?;
    let payload: Value = serde_json::from_slice(&bytes).map_err(|error| {
        let detail = error.to_string();
        configuration_error_localized(
            format!("manifest viewer DICOM invalido: {detail}"),
            "usb.image.dicom_viewer_manifest_invalid",
            "manifest viewer DICOM invalido: {detail}",
            "manifest du visualiseur DICOM invalide : {detail}",
            &[("detail", detail)],
        )
    })?;
    if let Some(trace) = trace_current(
        LogComponent::Core,
        "usb_image::copy_dicom_viewers_manifest_paths",
        || {
            let paths = payload["viewers"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .flat_map(|(index, viewer)| {
                    ["source_root", "relative_root"]
                        .into_iter()
                        .filter_map(move |key| {
                            viewer[key].as_str().map(|path| {
                                json!({"index":index,"name":key,"path":trace_string_path(path).to_json()})
                            })
                        })
                })
                .collect::<Vec<_>>();
            Vec::from([
                TraceField::new("manifest_path", TraceValue::path(&manifest)),
                TraceField::new("viewer_native_paths", TraceValue::Data(Value::Array(paths))),
            ])
        },
    ) {
        let _ = trace.finish(TraceValue::Data(json!({"native_paths":"captured_in_arguments"})));
    }
    if let Some(viewers) = payload["viewers"].as_array() {
        for viewer in viewers {
            let (Some(study_id), Some(source_root), Some(relative_root)) = (
                viewer["study_id"].as_str(),
                viewer["source_root"].as_str(),
                viewer["relative_root"].as_str(),
            ) else {
                continue;
            };
            let study_id = safe_relative_path(study_id)?;
            let relative_root = safe_relative_path(relative_root)?;
            let source_root = Path::new(source_root);
            if source_root.is_dir() {
                copy_tree(source_root, &destination.join(study_id).join(relative_root))?;
            }
        }
    }
    Ok(())
        }
    )
}

fn write_usb_info(
    config: &AccountsConfig,
    person: &PersonConfig,
    patient_root: &Path,
    exported_at: &str,
) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::write_usb_info",
        ["config" => config, "person" => person, "exported_at" => &exported_at],
        paths ["patient_root" => patient_root],
        fields ["config_native_paths" => trace_config_paths(config), "person_native_paths" => trace_person_paths(person)],
        result_paths trace_no_paths,
        classified_result,
        || {
    let path = patient_root.join("web/usb-info.js");
    let payload = json!({
        "schema_version": 1,
        "usb_uuid": person.usb_uuid,
        "exported_at": exported_at,
        "sanikey_version": version(),
        "copy_strategy": config.usb.copy_strategy,
    });
    let serialized = serde_json::to_string(&payload).map_err(|error| {
        let detail = error.to_string();
        configuration_error_localized(
            format!("serializzazione info USB: {detail}"),
            "usb.image.usb_info_serialization_failed",
            "serializzazione info USB: {detail}",
            "échec de la sérialisation des informations USB : {detail}",
            &[("detail", detail)],
        )
    })?;
    let parent = path
        .parent()
        .ok_or_else(|| configuration_error_localized(
            "directory usb-info mancante",
            "usb.image.usb_info_directory_missing",
            "directory usb-info mancante",
            "répertoire usb-info manquant",
            &[],
        ))?;
    fs::create_dir_all(parent)
        .map_err(|error| filesystem_error("directory frontend non creabile", parent, error))?;
    fs::write(&path, format!("window.SANIKEY_USB_INFO = {serialized};\n"))
        .map_err(|error| filesystem_error("impossibile scrivere usb-info.js", &path, error))
        }
    )
}

fn write_root_index(people: &[&PersonConfig], root: &Path) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::write_root_index",
        ["people" => people],
        paths ["root" => root],
        fields ["people_native_paths" => TraceValue::Data(Value::Array(people.iter().enumerate().map(|(index, person)| json!({"index":index,"paths":trace_person_paths(person).to_json()})).collect()))],
        result_paths trace_no_paths,
        classified_result,
        || {
    let asset_dir = root.join("assets");
    fs::create_dir_all(&asset_dir)
        .map_err(|error| filesystem_error("directory asset USB non creabile", &asset_dir, error))?;
    fs::write(
        asset_dir.join("sanikey-logo.svg"),
        include_bytes!("../assets/frontend/assets/sanikey-logo-horizontal-transparent.svg"),
    )
    .map_err(|error| filesystem_error("impossibile scrivere il logo USB", &asset_dir, error))?;
    let links = people
        .iter()
        .map(|person| {
            format!(
                "<li><a href=\"patients/{}/web/index.html\">{}</a></li>",
                escape_html(&person.id),
                escape_html(&person.display_name)
            )
        })
        .collect::<String>();
    let index = root.join("index.html");
    let html = format!(
        "<!doctype html>\n<html lang=\"it\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>SaniKey-ng</title></head><body><main><h1>SaniKey-ng</h1><ul>{links}</ul><a href=\"https://github.com/marco0560/sanikey-ng\">Repository SaniKey-ng</a></main></body></html>\n"
    );
    fs::write(&index, html)
        .map_err(|error| filesystem_error("impossibile scrivere l'indice USB", &index, error))
        }
    )
}

fn validate_patient_links(root: &Path, id: &str) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::validate_patient_links",
        ["id" => &id],
        paths ["root" => root],
        fields [],
        result_paths trace_no_paths,
        classified_result,
        || {
    let patient = root.join("patients").join(id);
    for required in [
        patient.join("medical_archive.db"),
        patient.join("web/index.html"),
        patient.join("web/data.js"),
        patient.join("web/data/documents.json"),
    ] {
        if !required.is_file() {
            let path = required.display().to_string();
            return Err(configuration_error_localized(
                format!("artefatto USB mancante: {path}"),
                "usb.image.required_artifact_missing",
                "artefatto USB mancante: {path}",
                "artefact USB manquant : {path}",
                &[("path", path)],
            ));
        }
    }
    let index = fs::read_to_string(patient.join("web/index.html"))
        .map_err(|error| filesystem_error("frontend USB non leggibile", &patient, error))?;
    if !index.contains("<html") {
        let path = patient.display().to_string();
        return Err(configuration_error_localized(
            format!("indice frontend invalido: {path}"),
            "usb.image.frontend_index_invalid",
            "indice frontend invalido: {path}",
            "index du frontend invalide : {path}",
            &[("path", path)],
        ));
    }
    let data_path = patient.join("web/data.js");
    let payload = fs::read_to_string(&data_path)
        .map_err(|error| filesystem_error("dati frontend non leggibili", &data_path, error))?;
    let json_payload = payload
        .strip_prefix("window.SANIKEY_DATA = ")
        .and_then(|payload| payload.strip_suffix(";\n"))
        .ok_or_else(|| configuration_error_localized(
            "formato data.js frontend non valido",
            "usb.image.frontend_data_format_invalid",
            "formato data.js frontend non valido",
            "format du fichier data.js du frontend invalide",
            &[],
        ))?;
    let data: Value = serde_json::from_str(json_payload).map_err(|error| {
        let detail = error.to_string();
        configuration_error_localized(
            format!("JSON frontend USB invalido: {detail}"),
            "usb.image.frontend_json_invalid",
            "JSON frontend USB invalido: {detail}",
            "JSON du frontend USB invalide : {detail}",
            &[("detail", detail)],
        )
    })?;
    let patient_root = patient.canonicalize().map_err(|error| {
        filesystem_error("directory persona USB non risolvibile", &patient, error)
    })?;
    for href in frontend_hrefs(&data) {
        validate_local_href(&patient.join("web"), &patient_root, href)?;
    }
    if let Some(therapies) = data
        .get("clinical")
        .and_then(|clinical| clinical.get("therapies"))
    {
        let therapies = therapies
            .as_array()
            .ok_or_else(|| configuration_error_localized(
                "elenco terapie frontend USB non valido",
                "usb.image.frontend_therapies_invalid",
                "elenco terapie frontend USB non valido",
                "liste des traitements du frontend USB invalide",
                &[],
            ))?;
        for therapy in therapies {
            if therapy.get("non_aifa").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            for key in ["leaflet_href", "rcp_href"] {
                let href = therapy
                    .get(key)
                    .and_then(Value::as_str)
                    .ok_or_else(|| configuration_error_localized(
                        format!("link locale {key} mancante"),
                        "usb.image.frontend_local_link_missing",
                        "link locale {key} mancante",
                        "lien local {key} manquant",
                        &[("key", key.to_owned())],
                    ))?;
                validate_local_href(&patient.join("web"), &patient_root, href)?;
            }
        }
    }
    Ok(())
        }
    )
}

fn validate_root_links(root: &Path) -> Result<(), OperationError> {
    trace_usb_call!("usb_image::validate_root_links", [], paths ["root" => root], fields [], result_paths trace_no_paths, classified_result, || {
    let index = root.join("index.html");
    let content = fs::read_to_string(&index)
        .map_err(|error| filesystem_error("indice USB non leggibile", &index, error))?;
    for href in quoted_attribute_values(&content, "href=\"") {
        if [
            "https://github.com/marco0560/sanikey",
            "https://github.com/marco0560/sanikey-ng",
        ]
        .contains(&href)
        {
            continue;
        }
        validate_local_href(root, root, href)?;
    }
    for src in quoted_attribute_values(&content, "src=\"") {
        validate_local_href(root, root, src)?;
    }
    Ok(())
    })
}

fn frontend_hrefs(value: &Value) -> Vec<&str> {
    let trace = trace_current(LogComponent::Core, "usb_image::frontend_hrefs", || {
        Vec::from([TraceField::new("value", trace_debug(value))])
    });
    let result = match value {
        Value::Object(object) => object
            .iter()
            .flat_map(|(key, value)| {
                let mut hrefs = Vec::new();
                if key.ends_with("href")
                    && let Some(href) = value.as_str()
                {
                    hrefs.push(href);
                }
                hrefs.extend(frontend_hrefs(value));
                hrefs
            })
            .collect(),
        Value::Array(values) => values.iter().flat_map(frontend_hrefs).collect(),
        _ => Vec::new(),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(trace_debug(&result));
    }
    result
}

fn validate_local_href(base: &Path, allowed_root: &Path, href: &str) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_image::validate_local_href",
        ["href" => &href],
        paths ["base" => base, "allowed_root" => allowed_root],
        fields [],
        result_paths trace_no_paths,
        classified_result,
        || {
    if href.contains(':') || href.starts_with('/') || href.starts_with('\\') {
        return Err(configuration_error_localized(
            format!("link USB assoluto o esterno: {href}"),
            "usb.image.link_absolute_or_external",
            "link USB assoluto o esterno: {href}",
            "lien USB absolu ou externe : {href}",
            &[("href", href.to_owned())],
        ));
    }
    let path_part = href.split(['?', '#']).next().unwrap_or_default();
    let decoded = percent_decode(path_part)?;
    let mut target = base.to_path_buf();
    for component in Path::new(&decoded).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                target.pop();
            }
            Component::Normal(part) => target.push(part),
            _ => {
                return Err(configuration_error_localized(
                    format!("link USB non relativo: {href}"),
                    "usb.image.link_not_relative",
                    "link USB non relativo: {href}",
                    "lien USB non relatif : {href}",
                    &[("href", href.to_owned())],
                ));
            }
        }
    }
    if !target.starts_with(allowed_root) || !target.is_file() {
        return Err(configuration_error_localized(
            format!("link USB mancante o fuori radice: {href}"),
            "usb.image.link_missing_or_outside_root",
            "link USB mancante o fuori radice: {href}",
            "lien USB manquant ou hors de la racine : {href}",
            &[("href", href.to_owned())],
        ));
    }
    Ok(())
        }
    )
}

fn quoted_attribute_values<'a>(html: &'a str, prefix: &str) -> Vec<&'a str> {
    let trace = trace_current(
        LogComponent::Core,
        "usb_image::quoted_attribute_values",
        || {
            Vec::from([
                TraceField::new("html", trace_debug(html)),
                TraceField::new("prefix", trace_debug(&prefix)),
            ])
        },
    );
    let result = html
        .match_indices(prefix)
        .filter_map(|(start, _)| {
            let value = &html[start + prefix.len()..];
            value.find('"').map(|end| &value[..end])
        })
        .collect::<Vec<_>>();
    if let Some(trace) = trace {
        let _ = trace.finish(trace_debug(&result));
    }
    result
}

fn percent_decode(value: &str) -> Result<String, OperationError> {
    trace_usb_call!("usb_image::percent_decode", ["value" => &value], paths [], fields [], result_paths trace_no_paths, classified_result, || {
    let mut bytes = Vec::with_capacity(value.len());
    let input = value.as_bytes();
    let mut offset = 0;
    while offset < input.len() {
        if input[offset] == b'%' {
            let digits = input
                .get(offset + 1..offset + 3)
                .ok_or_else(|| configuration_error_localized(
                    "encoding percent incompleto nel link USB",
                    "usb.image.percent_encoding_incomplete",
                    "encoding percent incompleto nel link USB",
                    "séquence d’encodage pour cent incomplète dans le lien USB",
                    &[],
                ))?;
            let digits = std::str::from_utf8(digits)
                .map_err(|_| configuration_error_localized(
                    "encoding percent invalido nel link USB",
                    "usb.image.percent_encoding_invalid",
                    "encoding percent invalido nel link USB",
                    "encodage pour cent invalide dans le lien USB",
                    &[],
                ))?;
            bytes.push(
                u8::from_str_radix(digits, 16)
                    .map_err(|_| configuration_error_localized(
                        "encoding percent invalido nel link USB",
                        "usb.image.percent_encoding_invalid",
                        "encoding percent invalido nel link USB",
                        "encodage pour cent invalide dans le lien USB",
                        &[],
                    ))?,
            );
            offset += 3;
        } else {
            bytes.push(input[offset]);
            offset += 1;
        }
    }
    String::from_utf8(bytes)
        .map_err(|_| configuration_error_localized(
            "percorso UTF-8 invalido nel link USB",
            "usb.image.link_path_invalid_utf8",
            "percorso UTF-8 invalido nel link USB",
            "chemin du lien USB en UTF-8 invalide",
            &[],
        ))
    })
}

fn copy_tree_if_present(source: &Path, target: &Path) -> Result<(), OperationError> {
    trace_usb_call!("usb_image::copy_tree_if_present", [], paths ["source" => source, "target" => target], fields [], result_paths trace_no_paths, classified_result, || {
    if source.is_dir() {
        copy_tree(source, target)?;
    }
    Ok(())
    })
}

fn copy_tree(source: &Path, target: &Path) -> Result<(), OperationError> {
    trace_usb_call!("usb_image::copy_tree", [], paths ["source" => source, "target" => target], fields [], result_paths trace_no_paths, classified_result, || {
    fs::create_dir_all(target)
        .map_err(|error| filesystem_error("directory export non creabile", target, error))?;
    let mut entries = fs::read_dir(source)
        .map_err(|error| filesystem_error("directory build non leggibile", source, error))?
        .map(|entry| {
            entry.map_err(|error| filesystem_error("elemento build non leggibile", source, error))
        })
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        let kind = entry.file_type().map_err(|error| {
            filesystem_error("tipo elemento build non leggibile", &source_path, error)
        })?;
        if kind.is_symlink() {
            let path = source_path.display().to_string();
            return Err(configuration_error_localized(
                format!("link simbolico non ammesso nell'export USB: {path}"),
                "usb.image.export_symlink_rejected",
                "link simbolico non ammesso nell'export USB: {path}",
                "lien symbolique interdit dans l’export USB : {path}",
                &[("path", path)],
            ));
        } else if kind.is_dir() {
            copy_tree(&source_path, &target_path)?;
        } else if kind.is_file() {
            copy_file(&source_path, &target_path)?;
        }
    }
    Ok(())
    })
}

fn copy_file(source: &Path, target: &Path) -> Result<(), OperationError> {
    trace_usb_call!("usb_image::copy_file", [], paths ["source" => source, "target" => target], fields [], result_paths trace_no_paths, classified_result, || {
    let parent = target
        .parent()
        .ok_or_else(|| configuration_error_localized(
            "file export senza directory padre",
            "usb.image.export_file_parent_missing",
            "file export senza directory padre",
            "fichier d’export sans répertoire parent",
            &[],
        ))?;
    fs::create_dir_all(parent)
        .map_err(|error| filesystem_error("directory export non creabile", parent, error))?;
    fs::copy(source, target)
        .map_err(|error| filesystem_error("copia artefatto USB fallita", target, error))?;
    Ok(())
    })
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>, OperationError> {
    trace_usb_call!("usb_image::collect_files", [], paths ["root" => root], fields [], result_paths trace_path_results, classified_result, || {
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| filesystem_error("directory export non leggibile", &directory, error))?
            .map(|entry| {
                entry.map_err(|error| {
                    filesystem_error("elemento export non leggibile", &directory, error)
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type().map_err(|error| {
                filesystem_error("tipo file export non leggibile", &path, error)
            })?;
            if kind.is_symlink() {
                let path_text = path.display().to_string();
                return Err(configuration_error_localized(
                    format!("link simbolico non ammesso nell'immagine USB: {path_text}"),
                    "usb.image.image_symlink_rejected",
                    "link simbolico non ammesso nell'immagine USB: {path_text}",
                    "lien symbolique interdit dans l’image USB : {path_text}",
                    &[("path", path_text)],
                ));
            } else if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
    })
}

fn sha256_file(path: &Path) -> Result<String, OperationError> {
    trace_usb_call!("usb_image::sha256_file", [], paths ["path" => path], fields [], result_paths trace_no_paths, classified_result, || {
    let mut file = File::open(path)
        .map_err(|error| filesystem_error("file USB non leggibile", path, error))?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let length = file
            .read(&mut buffer)
            .map_err(|error| filesystem_error("lettura file USB fallita", path, error))?;
        if length == 0 {
            break;
        }
        digest.update(&buffer[..length]);
    }
    Ok(format!("{:x}", digest.finalize()))
    })
}

fn safe_relative_path(value: &str) -> Result<PathBuf, OperationError> {
    trace_usb_call!("usb_image::safe_relative_path", ["value" => &value], paths [], fields ["input_native_path" => trace_string_path(value)], result_paths trace_path_result, classified_result, || {
    if value.is_empty() || value.contains('\\') || value.starts_with('/') {
        return Err(configuration_error_localized(
            format!("percorso USB non relativo: {value}"),
            "usb.image.path_not_relative",
            "percorso USB non relativo: {value}",
            "chemin USB non relatif : {value}",
            &[("value", value.to_owned())],
        ));
    }
    let path = Path::new(value);
    if path
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(configuration_error_localized(
            format!("percorso USB non sicuro: {value}"),
            "usb.image.path_unsafe",
            "percorso USB non sicuro: {value}",
            "chemin USB non sûr : {value}",
            &[("value", value.to_owned())],
        ));
    }
    Ok(path.to_path_buf())
    })
}

fn normalize_relative(path: &Path) -> String {
    trace_usb_call!("usb_image::normalize_relative", [], paths ["path" => path], || {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
    })
}

fn overlaps(left: &Path, right: &Path) -> bool {
    trace_usb_call!("usb_image::overlaps", [], paths ["left" => left, "right" => right], || {
        left.starts_with(right) || right.starts_with(left)
    })
}

fn escape_html(value: &str) -> String {
    trace_usb_call!("usb_image::escape_html", ["value" => &value], || {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
    })
}

fn filesystem_error(context: &'static str, path: &Path, error: std::io::Error) -> OperationError {
    trace_usb_call!("usb_image::filesystem_error", ["context" => &context, "error" => &error], paths ["path" => path], || {
    let (id, french_context) = match context {
        "impossibile creare la directory padre" => ("usb.image.fs.parent_create_failed", "impossible de créer le répertoire parent"),
        "impossibile creare lo staging USB" => ("usb.image.fs.staging_create_failed", "impossible de créer la zone de préparation USB"),
        "impossibile finalizzare l'immagine USB" => ("usb.image.fs.image_finalize_failed", "impossible de finaliser l’image USB"),
        "impossibile creare l'archivio USB della persona" => ("usb.image.fs.person_archive_create_failed", "impossible de créer l’archive USB de la personne"),
        "impossibile scrivere il manifest USB" => ("usb.image.fs.manifest_write_failed", "impossible d’écrire le manifest USB"),
        "directory immagine USB non leggibile" => ("usb.image.fs.image_directory_unreadable", "répertoire de l’image USB illisible"),
        "manifest USB non leggibile" => ("usb.image.fs.manifest_unreadable", "manifest USB illisible"),
        "metadati file USB non leggibili" => ("usb.image.fs.file_metadata_unreadable", "métadonnées du fichier USB illisibles"),
        "manifest viewer DICOM non leggibile" => ("usb.image.fs.dicom_viewer_manifest_unreadable", "manifest du visualiseur DICOM illisible"),
        "directory frontend non creabile" => ("usb.image.fs.frontend_directory_create_failed", "impossible de créer le répertoire du frontend"),
        "impossibile scrivere usb-info.js" => ("usb.image.fs.usb_info_write_failed", "impossible d’écrire usb-info.js"),
        "directory asset USB non creabile" => ("usb.image.fs.asset_directory_create_failed", "impossible de créer le répertoire des ressources USB"),
        "impossibile scrivere il logo USB" => ("usb.image.fs.logo_write_failed", "impossible d’écrire le logo USB"),
        "impossibile scrivere l'indice USB" => ("usb.image.fs.index_write_failed", "impossible d’écrire l’index USB"),
        "frontend USB non leggibile" => ("usb.image.fs.frontend_unreadable", "frontend USB illisible"),
        "dati frontend non leggibili" => ("usb.image.fs.frontend_data_unreadable", "données du frontend illisibles"),
        "directory persona USB non risolvibile" => ("usb.image.fs.person_directory_unresolved", "impossible de résoudre le répertoire de la personne sur USB"),
        "indice USB non leggibile" => ("usb.image.fs.index_unreadable", "index USB illisible"),
        "directory export non creabile" => ("usb.image.fs.export_directory_create_failed", "impossible de créer le répertoire d’export"),
        "directory build non leggibile" => ("usb.image.fs.build_directory_unreadable", "répertoire de build illisible"),
        "elemento build non leggibile" => ("usb.image.fs.build_entry_unreadable", "élément du build illisible"),
        "tipo elemento build non leggibile" => ("usb.image.fs.build_entry_type_unreadable", "type de l’élément du build illisible"),
        "copia artefatto USB fallita" => ("usb.image.fs.artifact_copy_failed", "échec de la copie de l’artefact USB"),
        "directory export non leggibile" => ("usb.image.fs.export_directory_unreadable", "répertoire d’export illisible"),
        "elemento export non leggibile" => ("usb.image.fs.export_entry_unreadable", "élément d’export illisible"),
        "tipo file export non leggibile" => ("usb.image.fs.export_file_type_unreadable", "type de fichier d’export illisible"),
        "file USB non leggibile" => ("usb.image.fs.usb_file_unreadable", "fichier USB illisible"),
        "lettura file USB fallita" => ("usb.image.fs.usb_file_read_failed", "échec de la lecture du fichier USB"),
        _ => return OperationError::new(ErrorCode::Configuration, format!("{context} {}: {error}", path.display())),
    };
    let path = path.display().to_string();
    let detail = error.to_string();
    let raw = format!("{context} {path}: {detail}");
    let localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, "{context} {path}: {cause}")
        .with_template(OperationLocale::FRENCH, "{french_context} {path} : {cause}")
        .with_argument("context", context)
        .with_argument("french_context", french_context)
        .with_argument("path", path)
        .with_argument("cause", detail);
    OperationError::new(ErrorCode::Configuration, raw)
        .with_localized_message(localization::translate(id, localized))
    })
}

fn configuration_error(message: impl Into<String>) -> OperationError {
    let trace = trace_current(LogComponent::Core, "usb_image::configuration_error", || {
        vec![TraceField::new(
            "message",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let message = message.into();
    let result = OperationError::new(ErrorCode::Configuration, message);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "state": "error",
            "code": result.code().as_str(),
            "message": result.trace_message_projection().to_json(),
        })));
    }
    result
}

fn configuration_error_localized(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    for (name, value) in arguments {
        localized = localized.with_argument(name, value.clone());
    }
    configuration_error(message).with_localized_message(localization::translate(id, localized))
}
