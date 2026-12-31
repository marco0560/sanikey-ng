//! Copia portabile e aggiornamento di directory immagine USB.

mod localization;

#[cfg(test)]
mod tests;

use crate::logging::{
    Component as LogComponent, TraceField, TraceOmission, TraceValue, trace_current,
    trace_sensitive_text,
};
use crate::operation::{
    CancellationToken, ErrorCode, LocalizedMessage, OperationContext, OperationError,
    OperationLocale, OperationMessageId, OperationOutcome, OperationPhase, OperationProgress,
    OperationRun, run_operation_with_live_progress, run_operation_with_trace_result,
};
use crate::simulated_export::validate_txt_simulation;
use crate::usb_image::validate_usb_image;
#[cfg(target_os = "linux")]
use crate::usb_image::validate_usb_image_with_progress;
#[cfg(target_os = "linux")]
use crate::{config::AccountsConfig, linux_volume::validate_linux_volume};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
#[cfg(target_os = "linux")]
use std::io::BufRead;
use std::io::{self, Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(target_os = "linux")]
use std::time::Duration;

static NEXT_TEMP_FILE: AtomicUsize = AtomicUsize::new(0);

macro_rules! trace_usb_call {
    ($function:literal, [$($field:expr),* $(,)?], $body:expr, $output:expr) => {{
        let trace = trace_current(LogComponent::Core, $function, || vec![$($field),*]);
        let result = run_usb_body(|| $body);
        if let Some(trace) = trace {
            let output = $output(&result);
            let _ = trace.finish(TraceValue::Data(json!({
                "output": output.to_json(),
            })));
        }
        result
    }};
}

fn run_usb_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(LogComponent::Core, "usb_copy::run_usb_body", || {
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

fn trace_paths(paths: &[PathBuf]) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_paths", || {
        vec![TraceField::new(
            "paths",
            TraceValue::Data(Value::Array(
                paths
                    .iter()
                    .map(|path| TraceValue::path(path).to_json())
                    .collect(),
            )),
        )]
    });
    let result = TraceValue::Data(Value::Array(
        paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                json!({
                    "index": index,
                    "path": TraceValue::path(path).to_json(),
                })
            })
            .collect(),
    ));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_source_tree(tree: &SourceTree) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_source_tree", || {
        vec![TraceField::new(
            "tree",
            TraceValue::Data(json!({
                "directories": tree.directories.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                "files": tree.files.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
            })),
        )]
    });
    let result = TraceValue::Data(json!({
        "directories": trace_paths(&tree.directories).to_json(),
        "files": trace_paths(&tree.files).to_json(),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_target_tree(tree: &TargetTree) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_target_tree", || {
        vec![TraceField::new(
            "tree",
            TraceValue::Data(json!({
                "directories": tree.directories.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                "files": tree.files.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
            })),
        )]
    });
    let result = TraceValue::Data(json!({
        "directories": trace_paths(&tree.directories).to_json(),
        "files": trace_paths(&tree.files).to_json(),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_tree_entry_state(
    directories: &[PathBuf],
    files: &[PathBuf],
    root_call: bool,
    directory_count: usize,
    file_count: usize,
) -> TraceValue {
    let trace = trace_current(
        LogComponent::Core,
        "usb_copy::trace_tree_entry_state",
        || {
            let state = if root_call {
                json!({
                    "kind": "root_snapshot",
                    "directories": directories.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                    "files": files.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                })
            } else {
                json!({
                    "kind": "root_snapshot_plus_indexed_deltas",
                    "directories_length_at_entry": directory_count,
                    "files_length_at_entry": file_count,
                })
            };
            vec![TraceField::new("entry_state", TraceValue::Data(state))]
        },
    );
    let result = if root_call {
        TraceValue::Data(json!({
            "kind": "root_snapshot",
            "directories": trace_paths(directories).to_json(),
            "files": trace_paths(files).to_json(),
        }))
    } else {
        TraceValue::Data(json!({
            "kind": "root_snapshot_plus_indexed_deltas",
            "directories_length_at_entry": directory_count,
            "files_length_at_entry": file_count,
        }))
    };
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_copy_result(result: &Result<UsbCopyResult, OperationError>) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_copy_result", || {
        let value = match result {
            Ok(copy) => json!({
                "state": "ok",
                "root": TraceValue::path(&copy.root).to_json(),
                "copied_files": copy.copied_files,
                "reused_files": copy.reused_files,
                "removed_files": copy.removed_files,
                "bytes_copied": copy.bytes_copied,
            }),
            Err(error) => json!({"state":"error","code":error.code().as_str()}),
        };
        vec![TraceField::new("result", TraceValue::Data(value))]
    });
    let value = match result {
        Ok(result) => trace_usb_copy_value(result),
        Err(_) => TraceValue::Data(json!(null)),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_usb_copy_value(result: &UsbCopyResult) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_usb_copy_value", || {
        vec![TraceField::new(
            "value",
            TraceValue::Data(json!({
                "root": TraceValue::path(&result.root).to_json(),
                "copied_files": result.copied_files,
                "reused_files": result.reused_files,
                "removed_files": result.removed_files,
                "bytes_copied": result.bytes_copied,
            })),
        )]
    });
    let value = TraceValue::Data(json!({
        "root": TraceValue::path(&result.root).to_json(),
        "copied_files": result.copied_files,
        "reused_files": result.reused_files,
        "removed_files": result.removed_files,
        "bytes_copied": result.bytes_copied,
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_debug", || {
        vec![TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = trace_sensitive_text(&format!("{value:#?}"));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_result_debug<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_result_debug", || {
        vec![TraceField::new(
            "result",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let value = match result {
        Ok(value) => trace_debug(value),
        Err(error) => trace_error(error),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_error(error: &OperationError) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_error", || {
        vec![TraceField::new(
            "error",
            TraceValue::Data(json!({
                "code": error.code().as_str(),
                "message": error.trace_message_projection().to_json(),
            })),
        )]
    });
    let value = TraceValue::Data(json!({
        "state": "error",
        "code": error.code().as_str(),
        "message": error.trace_message_projection().to_json(),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_run_result(result: &OperationRun<UsbCopyResult>) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_run_result", || {
        vec![TraceField::new(
            "result",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let value = TraceValue::Data(json!({
        "outcome": match &result.outcome {
            crate::operation::OperationOutcome::Succeeded(copy) => json!({
                "state": "succeeded",
                "root": TraceValue::path(&copy.root).to_json(),
                "copied_files": copy.copied_files,
                "reused_files": copy.reused_files,
                "removed_files": copy.removed_files,
                "bytes_copied": copy.bytes_copied,
            }),
            crate::operation::OperationOutcome::Failed(error) => json!({
                "state": "failed",
                "error": trace_error(error).to_json(),
            }),
            crate::operation::OperationOutcome::Cancelled => json!({"state":"cancelled"}),
        },
        "events": result.events.iter().map(|event| match event {
            crate::operation::OperationEvent::Started { operation } => json!({"state":"started","operation":operation}),
            crate::operation::OperationEvent::Progress { phase, completed, total } => json!({
                "state":"progress","phase":format!("{phase:?}"),"completed":completed,"total":total,
            }),
            crate::operation::OperationEvent::Succeeded => json!({"state":"succeeded"}),
            crate::operation::OperationEvent::Failed(error) => json!({"state":"failed","error":trace_error(error).to_json()}),
            crate::operation::OperationEvent::Cancelled => json!({"state":"cancelled"}),
        }).collect::<Vec<_>>(),
        "successful_paths": match &result.outcome {
            crate::operation::OperationOutcome::Succeeded(copy) => json!({
                "root": TraceValue::path(&copy.root).to_json(),
                "copied_files": copy.copied_files,
                "reused_files": copy.reused_files,
                "removed_files": copy.removed_files,
                "bytes_copied": copy.bytes_copied,
            }),
            _ => Value::Null,
        },
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

#[cfg(target_os = "linux")]
fn trace_config_paths(config: &AccountsConfig) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "usb_copy::trace_config_paths", || {
        vec![TraceField::new(
            "config_paths",
            TraceValue::Data(json!({
                "config_path": TraceValue::path(&config.path).to_json(),
                "people": config.people.iter().map(|person| json!({
                    "id": trace_sensitive_text(&person.id).to_json(),
                    "source_documents": TraceValue::path(&person.source_documents).to_json(),
                    "metadata_directory": TraceValue::path(&person.metadata_directory).to_json(),
                    "local_build": TraceValue::path(&person.local_build).to_json(),
                    "background_image": person.ui.background_image.as_deref().map(|path| TraceValue::path(path).to_json()),
                    "search_dictionary": person.search.dictionary.as_deref().map(|path| TraceValue::path(path).to_json()),
                })).collect::<Vec<_>>(),
            })),
        )]
    });
    let value = TraceValue::Data(json!({
        "config_path": TraceValue::path(&config.path).to_json(),
        "people": config.people.iter().map(|person| json!({
            "id": trace_sensitive_text(&person.id).to_json(),
            "source_documents": TraceValue::path(&person.source_documents).to_json(),
            "metadata_directory": TraceValue::path(&person.metadata_directory).to_json(),
            "local_build": TraceValue::path(&person.local_build).to_json(),
            "background_image": person.ui.background_image.as_deref().map(|path| TraceValue::path(path).to_json()),
            "search_dictionary": person.search.dictionary.as_deref().map(|path| TraceValue::path(path).to_json()),
        })).collect::<Vec<_>>(),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

/// Esito della sincronizzazione di una directory immagine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsbCopyResult {
    /// Directory aggiornata.
    pub root: PathBuf,
    /// File copiati o sostituiti.
    pub copied_files: usize,
    /// File identici riutilizzati senza riscriverli.
    pub reused_files: usize,
    /// File obsoleti rimossi dopo le copie riuscite.
    pub removed_files: usize,
    /// Byte scritti nei nuovi file.
    pub bytes_copied: u64,
}

/// Strategia configurabile per aggiornare la destinazione USB.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UsbCopyStrategy {
    /// Riscrive tutti i file usando le primitive portabili del core.
    ///
    /// I file obsoleti vengono eliminati solo dopo le copie verificate.
    Portable,
    /// Preferisce rsync su Linux se è installato, altrimenti usa il core portabile.
    /// La directory dedicata `SaniKey` viene sincronizzata come un unico albero;
    /// la radice del volume non è oggetto della cancellazione degli obsoleti.
    RsyncPreferred,
}

impl UsbCopyStrategy {
    /// Converte il valore validato della configurazione globale.
    #[must_use]
    pub const fn from_config_value(value: &str) -> Option<Self> {
        match value.as_bytes() {
            b"portable" => Some(Self::Portable),
            b"rsync-preferred" => Some(Self::RsyncPreferred),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CopyMode {
    ReuseUnchanged,
    AlwaysCopy,
    RsyncPreferred,
}

/// Traduce la strategia pubblica nel comportamento interno della copia.
impl From<UsbCopyStrategy> for CopyMode {
    fn from(strategy: UsbCopyStrategy) -> Self {
        trace_usb_call!(
            "usb_copy::CopyMode::from",
            [TraceField::new(
                "strategy",
                TraceValue::data(format!("{strategy:?}"))
            )],
            match strategy {
                UsbCopyStrategy::Portable => Self::AlwaysCopy,
                UsbCopyStrategy::RsyncPreferred => Self::RsyncPreferred,
            },
            |result: &Self| TraceValue::data(format!("{result:?}"))
        )
    }
}

#[derive(Default)]
struct SourceTree {
    directories: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

#[derive(Default)]
struct TargetTree {
    directories: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

/// Aggiorna una directory da un'immagine già preparata, senza dipendere da rsync.
///
/// Prima di scrivere verifica che sorgente e destinazione siano directory
/// distinte, che non si sovrappongano e che gli alberi non contengano link
/// simbolici o collisioni tra file e directory. I file con lo stesso SHA-256
/// restano intatti; i file obsoleti vengono rimossi solo dopo il completamento
/// delle copie. In caso di errore una nuova esecuzione può completare
/// l'aggiornamento senza modificare la sorgente.
///
/// L'operazione emette eventi di progresso per ciascun file sorgente e osserva
/// l'annullamento fra i file. Un annullamento può lasciare una destinazione
/// parzialmente aggiornata; rieseguire la stessa operazione la riallinea.
///
/// # Errors
///
/// Restituisce un esito `Failed` con `ErrorCode::Usb` se la validazione, la
/// lettura, la copia o la rimozione degli artefatti fallisce.
pub fn mirror_directory(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_directory",
        [
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy",
            cancellation,
            |context| {
                mirror_directory_inner(
                    source.as_ref(),
                    target.as_ref(),
                    context,
                    CopyMode::ReuseUnchanged,
                    None,
                )
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Aggiorna una directory applicando una strategia USB esplicita.
///
/// # Errors
///
/// Restituisce un esito fallito se la destinazione non è sicura o la copia
/// non supera le verifiche di integrità.
pub fn mirror_directory_with_strategy(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
    strategy: UsbCopyStrategy,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_directory_with_strategy",
        [
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new("strategy", trace_debug(&strategy)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy",
            cancellation,
            |context| {
                mirror_directory_inner(
                    source.as_ref(),
                    target.as_ref(),
                    context,
                    strategy.into(),
                    rsync_executable(),
                )
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Copia un'immagine TXT già costruita, convalida manifest e link prima e dopo.
///
/// La verifica iniziale impedisce di pubblicare un'immagine sorgente corrotta;
/// quella finale garantisce che il target contenga l'immagine verificata.
/// L'annullamento resta distinto dal successo e può lasciare un target parziale
/// da riallineare con una successiva esecuzione.
///
/// # Errors
///
/// Restituisce un esito `Failed` USB se la sorgente non è valida, la copia
/// fallisce o il target non supera la convalida finale.
pub fn mirror_validated_txt_image(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_txt_image",
        [
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate",
            cancellation,
            |context| mirror_validated_txt_image_inner(source.as_ref(), target.as_ref(), context),
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Copia un'immagine USB completa, verificando manifest, checksum e link prima e dopo.
///
/// # Errors
///
/// Restituisce un esito `Failed` USB se la sorgente non è valida, la copia fallisce
/// o il target non supera la convalida finale.
pub fn mirror_validated_usb_image(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_usb_image",
        [
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate_image",
            cancellation,
            |context| {
                if context.is_cancelled() {
                    return Ok(empty_result(target.as_ref().to_path_buf()));
                }
                mirror_validated_usb_image_inner(
                    source.as_ref(),
                    target.as_ref(),
                    context,
                    CopyMode::ReuseUnchanged,
                    None,
                )
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Variante con callback per il progresso live della copia e della verifica.
pub fn mirror_validated_usb_image_with_progress(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
    progress: impl Fn(OperationProgress) + Send + Sync + 'static,
) -> OperationRun<UsbCopyResult> {
    let source = source.as_ref();
    let target = target.as_ref();
    let progress = std::sync::Arc::new(progress);
    let live_progress = progress.clone();
    let forward = std::sync::Arc::new(move |mut item: OperationProgress| {
        // The last unit is reserved for successful post-copy validation.
        if let Some(total) = item.total.filter(|total| *total > 0) {
            item.completed = item.completed.min(total.saturating_sub(1));
        }
        live_progress(item);
    });
    let run = run_operation_with_live_progress(
        "usb.copy.validate_image",
        cancellation,
        |context| {
            mirror_validated_usb_image_inner(
                source,
                target,
                context,
                CopyMode::ReuseUnchanged,
                None,
            )
        },
        trace_usb_copy_value,
        Some(forward),
    );
    if matches!(&run.outcome, OperationOutcome::Succeeded(_)) {
        progress(OperationProgress {
            phase: OperationPhase::Finalizing,
            completed: 1,
            total: Some(1),
        });
    }
    run
}

/// Copia un'immagine USB validata applicando la strategia configurata.
///
/// # Errors
///
/// Restituisce un esito fallito se la sorgente non è valida, la copia fallisce
/// o il target non supera la convalida finale.
pub fn mirror_validated_usb_image_with_strategy(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
    strategy: UsbCopyStrategy,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_usb_image_with_strategy",
        [
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new("strategy", trace_debug(&strategy)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate_image",
            cancellation,
            |context| {
                if context.is_cancelled() {
                    return Ok(empty_result(target.as_ref().to_path_buf()));
                }
                mirror_validated_usb_image_inner(
                    source.as_ref(),
                    target.as_ref(),
                    context,
                    strategy.into(),
                    rsync_executable(),
                )
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Copia un'immagine TXT su un volume Linux già esistente e lo ricontrolla.
///
/// Valida il manifest sorgente, calcola lo spazio richiesto, verifica volume,
/// identità, filesystem e spazio prima della copia, poi valida checksum e link
/// sul target e rilegge il volume. Un cambio di mount o identità durante la
/// copia fallisce l'operazione. Non crea il target.
///
/// # Errors
///
/// Restituisce un esito `Failed` USB quando una verifica o la copia fallisce.
#[cfg(target_os = "linux")]
pub fn mirror_validated_txt_image_on_linux_volume(
    config: &AccountsConfig,
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_txt_image_on_linux_volume",
        [
            TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
            TraceField::new("config_paths", trace_config_paths(config)),
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate_linux_volume",
            cancellation,
            |context| {
                if context.is_cancelled() {
                    return Ok(empty_result(target.as_ref().to_path_buf()));
                }
                let source_input = source.as_ref();
                reject_symlink_image_root(source_input)?;
                let source = fs::canonicalize(source_input).map_err(|cause| {
                    filesystem_error("immagine sorgente non leggibile", source_input, cause)
                })?;
                validate_txt_simulation(&source).map_err(|cause| {
                    wrapped_validation_error("immagine USB sorgente non valida: ", cause)
                })?;
                let image_bytes = source_directory_bytes(&source)?;
                let target = target.as_ref();
                ensure_target_disjoint_from_config(config, &source, target)?;
                let before =
                    validate_linux_volume(config, target, image_bytes).map_err(|error| {
                        wrapped_validation_error("preflight volume Linux fallito: ", error)
                    })?;
                let result = mirror_directory_inner(
                    &source,
                    target,
                    context,
                    CopyMode::ReuseUnchanged,
                    None,
                )?;
                if context.is_cancelled() {
                    return Ok(result);
                }
                context.set_phase(OperationPhase::Finalizing);
                validate_txt_simulation(&result.root)
                    .map_err(|cause| wrapped_validation_error("copia USB non valida: ", cause))?;
                let after = validate_linux_volume(config, target, 0).map_err(|error| {
                    wrapped_validation_error("verifica finale volume Linux fallita: ", error)
                })?;
                if before.mount_target != after.mount_target
                    || before.filesystem != after.filesystem
                    || before.uuid != after.uuid
                {
                    return Err(localized_usb_error(
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "usb.copy.linux_volume_identity_changed",
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "le point de montage ou l’identité du volume Linux a changé pendant la copie USB",
                        &[],
                    ));
                }
                context.report_progress(1, Some(1));
                Ok(result)
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Copia un'immagine USB completa su un volume Linux già esistente e ne ricontrolla l'identità.
///
/// # Errors
///
/// Restituisce un esito `Failed` USB quando una verifica o la copia fallisce.
#[cfg(target_os = "linux")]
pub fn mirror_validated_usb_image_on_linux_volume(
    config: &AccountsConfig,
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_usb_image_on_linux_volume",
        [
            TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
            TraceField::new("config_paths", trace_config_paths(config)),
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled()))
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate_image_linux_volume",
            cancellation,
            |context| {
                if context.is_cancelled() {
                    return Ok(empty_result(target.as_ref().to_path_buf()));
                }
                let source_input = source.as_ref();
                reject_symlink_image_root(source_input)?;
                let source = fs::canonicalize(source_input).map_err(|cause| {
                    filesystem_error("immagine sorgente non leggibile", source_input, cause)
                })?;
                context.set_phase(OperationPhase::Preparing);
                validate_usb_image_with_progress(&source, |done, total| {
                    report_usb_file_progress(context, done, total)
                })
                .map_err(|cause| {
                    wrapped_validation_error("immagine USB sorgente non valida: ", cause)
                })?;
                let volume_root = target.as_ref();
                ensure_target_disjoint_from_config(config, &source, volume_root)?;
                context.report_progress(0, None);
                let image_bytes = managed_usb_required_space(&source, volume_root)?;
                let before =
                    validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                        wrapped_validation_error("preflight volume Linux fallito: ", error)
                    })?;
                let result = mirror_usb_image_at_managed_directory(
                    &source,
                    volume_root,
                    context,
                    CopyMode::ReuseUnchanged,
                    None,
                )?;
                if context.is_cancelled() {
                    return Ok(result);
                }
                context.set_phase(OperationPhase::Finalizing);
                validate_usb_image_with_progress(&result.root, |done, total| {
                    report_usb_file_progress(context, done, total)
                })
                .map_err(|error| wrapped_validation_error("copia USB non valida: ", error))?;
                let after = validate_linux_volume(config, volume_root, 0).map_err(|error| {
                    wrapped_validation_error("verifica finale volume Linux fallita: ", error)
                })?;
                if before.mount_target != after.mount_target
                    || before.filesystem != after.filesystem
                    || before.uuid != after.uuid
                {
                    return Err(localized_usb_error(
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "usb.copy.linux_volume_identity_changed",
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "le point de montage ou l’identité du volume Linux a changé pendant la copie USB",
                        &[],
                    ));
                }
                context.report_progress(1, Some(1));
                Ok(result)
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Copia un'immagine USB validata su un volume Linux usando la strategia configurata.
///
/// # Errors
///
/// Restituisce un esito fallito quando una verifica del volume, la copia o la
/// convalida finale non riescono.
#[cfg(target_os = "linux")]
pub fn mirror_validated_usb_image_on_linux_volume_with_strategy(
    config: &AccountsConfig,
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
    strategy: UsbCopyStrategy,
) -> OperationRun<UsbCopyResult> {
    trace_usb_call!(
        "usb_copy::mirror_validated_usb_image_on_linux_volume_with_strategy",
        [
            TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
            TraceField::new("config_paths", trace_config_paths(config)),
            TraceField::new("source", TraceValue::path(source.as_ref())),
            TraceField::new("target", TraceValue::path(target.as_ref())),
            TraceField::new("strategy", trace_debug(&strategy)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(cancellation.is_cancelled())),
            ),
        ],
        run_operation_with_trace_result(
            "usb.copy.validate_image_linux_volume",
            cancellation,
            |context| {
                if context.is_cancelled() {
                    return Ok(empty_result(target.as_ref().to_path_buf()));
                }
                let source_input = source.as_ref();
                reject_symlink_image_root(source_input)?;
                let source = fs::canonicalize(source_input).map_err(|cause| {
                    filesystem_error("immagine sorgente non leggibile", source_input, cause)
                })?;
                context.set_phase(OperationPhase::Preparing);
                validate_usb_image_with_progress(&source, |done, total| {
                    report_usb_file_progress(context, done, total)
                })
                .map_err(|cause| {
                    wrapped_validation_error("immagine USB sorgente non valida: ", cause)
                })?;
                let volume_root = target.as_ref();
                ensure_target_disjoint_from_config(config, &source, volume_root)?;
                context.report_progress(0, None);
                let image_bytes = managed_usb_required_space(&source, volume_root)?;
                let before =
                    validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                        wrapped_validation_error("preflight volume Linux fallito: ", error)
                    })?;
                let result = mirror_usb_image_at_managed_directory(
                    &source,
                    volume_root,
                    context,
                    strategy.into(),
                    rsync_executable(),
                )?;
                if context.is_cancelled() {
                    return Ok(result);
                }
                context.set_phase(OperationPhase::Finalizing);
                validate_usb_image_with_progress(&result.root, |done, total| {
                    report_usb_file_progress(context, done, total)
                })
                .map_err(|error| wrapped_validation_error("copia USB non valida: ", error))?;
                let after = validate_linux_volume(config, volume_root, 0).map_err(|error| {
                    wrapped_validation_error("verifica finale volume Linux fallita: ", error)
                })?;
                if before.mount_target != after.mount_target
                    || before.filesystem != after.filesystem
                    || before.uuid != after.uuid
                {
                    return Err(localized_usb_error(
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "usb.copy.linux_volume_identity_changed",
                        "mount o identità del volume Linux cambiati durante la copia USB",
                        "le point de montage ou l’identité du volume Linux a changé pendant la copie USB",
                        &[],
                    ));
                }
                context.report_progress(1, Some(1));
                Ok(result)
            },
            trace_usb_copy_value,
        ),
        trace_run_result
    )
}

/// Variante Linux con progresso live; conserva preflight, identità volume e strategia.
#[cfg(target_os = "linux")]
pub fn mirror_validated_usb_image_on_linux_volume_with_strategy_and_progress(
    config: &AccountsConfig,
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    cancellation: &CancellationToken,
    strategy: UsbCopyStrategy,
    progress: impl Fn(OperationProgress) + Send + Sync + 'static,
) -> OperationRun<UsbCopyResult> {
    let source_input = source.as_ref();
    let volume_root = target.as_ref();
    let progress = std::sync::Arc::new(progress);
    let live_progress = progress.clone();
    let forward = std::sync::Arc::new(move |mut item: OperationProgress| {
        if let Some(total) = item.total.filter(|total| *total > 0) {
            item.completed = item.completed.min(total.saturating_sub(1));
        }
        live_progress(item);
    });
    let run = run_operation_with_live_progress(
        "usb.copy.validate_image_linux_volume",
        cancellation,
        |context| {
            if context.is_cancelled() {
                return Ok(empty_result(volume_root.to_path_buf()));
            }
            reject_symlink_image_root(source_input)?;
            let source = fs::canonicalize(source_input).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source_input, cause)
            })?;
            context.set_phase(OperationPhase::Preparing);
            validate_usb_image_with_progress(&source, |done, total| {
                report_usb_file_progress(context, done, total)
            })
            .map_err(|cause| {
                wrapped_validation_error("immagine USB sorgente non valida: ", cause)
            })?;
            ensure_target_disjoint_from_config(config, &source, volume_root)?;
            context.report_progress(0, None);
            let image_bytes = managed_usb_required_space(&source, volume_root)?;
            let before =
                validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                    wrapped_validation_error("preflight volume Linux fallito: ", error)
                })?;
            let result = mirror_usb_image_at_managed_directory(
                &source,
                volume_root,
                context,
                strategy.into(),
                rsync_executable(),
            )?;
            if context.is_cancelled() {
                return Ok(result);
            }
            context.set_phase(OperationPhase::Finalizing);
            validate_usb_image_with_progress(&result.root, |done, total| {
                report_usb_file_progress(context, done, total)
            })
            .map_err(|error| wrapped_validation_error("copia USB non valida: ", error))?;
            let after = validate_linux_volume(config, volume_root, 0).map_err(|error| {
                wrapped_validation_error("verifica finale volume Linux fallita: ", error)
            })?;
            if before.mount_target != after.mount_target
                || before.filesystem != after.filesystem
                || before.uuid != after.uuid
            {
                return Err(localized_usb_error(
                    "mount o identità del volume Linux cambiati durante la copia USB",
                    "usb.copy.linux_volume_identity_changed",
                    "mount o identità del volume Linux cambiati durante la copia USB",
                    "le point de montage ou l’identité du volume Linux a changé pendant la copie USB",
                    &[],
                ));
            }
            context.report_progress(1, Some(1));
            Ok(result)
        },
        trace_usb_copy_value,
        Some(forward),
    );
    if matches!(&run.outcome, OperationOutcome::Succeeded(_)) {
        progress(OperationProgress {
            phase: OperationPhase::Finalizing,
            completed: 1,
            total: Some(1),
        });
    }
    run
}

fn mirror_validated_txt_image_inner(
    source: &Path,
    target: &Path,
    context: &mut OperationContext<'_>,
) -> Result<UsbCopyResult, OperationError> {
    trace_usb_call!(
        "usb_copy::mirror_validated_txt_image_inner",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(context.is_cancelled())),
            ),
        ],
        {
            let source = fs::canonicalize(source).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source, cause)
            })?;
            validate_txt_simulation(&source).map_err(|cause| {
                wrapped_validation_error("immagine USB sorgente non valida: ", cause)
            })?;
            let result =
                mirror_directory_inner(&source, target, context, CopyMode::ReuseUnchanged, None)?;
            if context.is_cancelled() {
                return Ok(result);
            }
            context.set_phase(OperationPhase::Finalizing);
            validate_txt_simulation(&result.root)
                .map_err(|cause| wrapped_validation_error("copia USB non valida: ", cause))?;
            context.report_progress(1, Some(1));
            Ok(result)
        },
        trace_copy_result
    )
}

#[cfg(target_os = "linux")]
fn managed_usb_error(reason: &str) -> OperationError {
    localized_usb_error(
        format!("cartella USB non sicura o non verificabile: {reason}"),
        "usb.copy.managed_directory_invalid",
        "cartella USB non sicura o non verificabile: {reason}",
        "dossier USB non sûr ou invérifiable : {reason}",
        &[("reason", reason.to_owned())],
    )
}

#[cfg(target_os = "linux")]
fn report_usb_file_progress(context: &mut OperationContext<'_>, done: u64, total: u64) {
    if done == 0 || done == total || done.is_multiple_of(128) {
        context.report_progress(done, Some(total));
    }
}

/// Sincronizza solo l'albero dedicato; la radice del volume resta fuori dal --delete.
#[cfg(target_os = "linux")]
fn mirror_usb_image_at_managed_directory(
    source: &Path,
    volume_root: &Path,
    context: &mut OperationContext<'_>,
    copy_mode: CopyMode,
    rsync: Option<PathBuf>,
) -> Result<UsbCopyResult, OperationError> {
    let target = managed_usb_target(volume_root)?;
    context.set_phase(OperationPhase::Preparing);
    context.report_progress(0, None);
    mirror_directory_inner_with_policy(source, &target, context, copy_mode, rsync, true)
}

#[cfg(target_os = "linux")]
fn managed_usb_target(volume_root: &Path) -> Result<PathBuf, OperationError> {
    let root = fs::canonicalize(volume_root)
        .map_err(|error| filesystem_error("volume USB non leggibile", volume_root, error))?;
    let target = root.join("SaniKey");
    if let Ok(metadata) = fs::symlink_metadata(&target)
        && (metadata.file_type().is_symlink() || !metadata.is_dir())
    {
        return Err(managed_usb_error(
            "la cartella SaniKey non è una directory sicura",
        ));
    }
    let mounts = fs::read("/proc/self/mountinfo").map_err(|error| {
        managed_usb_error(&format!("lettura /proc/self/mountinfo fallita: {error}"))
    })?;
    reject_mounts_within(&target, &mounts)?;
    Ok(target)
}

#[cfg(target_os = "linux")]
fn reject_mounts_within(target: &Path, mountinfo: &[u8]) -> Result<(), OperationError> {
    use std::os::unix::ffi::OsStringExt;
    if mountinfo.is_empty() {
        return Err(managed_usb_error("mountinfo della sessione vuoto"));
    }
    let mut root_seen = false;
    for line in mountinfo
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        if !line.windows(3).any(|separator| separator == b" - ") {
            return Err(managed_usb_error("mountinfo della sessione non valido"));
        }
        let encoded = line
            .split(|byte| *byte == b' ')
            .nth(4)
            .ok_or_else(|| managed_usb_error("mountinfo della sessione non valido"))?;
        let mut decoded = Vec::with_capacity(encoded.len());
        let mut index = 0;
        while index < encoded.len() {
            if encoded[index] == b'\\' {
                let digits = encoded
                    .get(index + 1..index + 4)
                    .ok_or_else(|| managed_usb_error("mountinfo della sessione non valido"))?;
                if !digits.iter().all(|byte| (b'0'..=b'7').contains(byte)) {
                    return Err(managed_usb_error("mountinfo della sessione non valido"));
                }
                let value = u16::from(digits[0] - b'0') * 64
                    + u16::from(digits[1] - b'0') * 8
                    + u16::from(digits[2] - b'0');
                decoded.push(
                    u8::try_from(value)
                        .map_err(|_| managed_usb_error("mountinfo della sessione non valido"))?,
                );
                index += 4;
            } else {
                decoded.push(encoded[index]);
                index += 1;
            }
        }
        let mount = PathBuf::from(std::ffi::OsString::from_vec(decoded));
        if mount == Path::new("/") {
            root_seen = true;
        }
        if !mount.is_absolute() {
            return Err(managed_usb_error("mountinfo della sessione non valido"));
        }
        if mount == target || mount.starts_with(target) {
            return Err(managed_usb_error(
                "la cartella SaniKey contiene un mount separato; copia annullata",
            ));
        }
    }
    if !root_seen {
        return Err(managed_usb_error(
            "root assente dal mountinfo della sessione",
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn managed_usb_required_space(source: &Path, volume_root: &Path) -> Result<u64, OperationError> {
    let target = managed_usb_target(volume_root)?;
    let mut source_tree = SourceTree::default();
    collect_source_tree(source, source, &mut source_tree)?;
    if target.is_dir() {
        let mut target_tree = TargetTree::default();
        collect_target_tree(&target, &target, &mut target_tree)?;
        validate_type_collisions(&source_tree, &target_tree)?;
    }
    let mut growth = 0_u64;
    let mut temporary = 0_u64;
    for relative in source_tree.files {
        let source_path = source.join(&relative);
        let size = fs::metadata(&source_path)
            .map_err(|error| filesystem_error("file immagine non leggibile", &source_path, error))?
            .len();
        let old = match fs::symlink_metadata(target.join(&relative)) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                metadata.len()
            }
            Ok(_) => return Err(managed_usb_error("file USB esistente non sicuro")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
            Err(error) => {
                return Err(filesystem_error(
                    "elemento destinazione non leggibile",
                    &target.join(&relative),
                    error,
                ));
            }
        };
        growth = growth
            .checked_add(size.saturating_sub(old))
            .ok_or_else(|| managed_usb_error("spazio USB richiesto fuori intervallo"))?;
        temporary = temporary.max(size.min(old));
    }
    growth
        .checked_add(temporary)
        .ok_or_else(|| managed_usb_error("spazio USB richiesto fuori intervallo"))
}

fn mirror_validated_usb_image_inner(
    source: &Path,
    target: &Path,
    context: &mut OperationContext<'_>,
    copy_mode: CopyMode,
    rsync: Option<PathBuf>,
) -> Result<UsbCopyResult, OperationError> {
    trace_usb_call!(
        "usb_copy::mirror_validated_usb_image_inner",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(context.is_cancelled())),
            ),
        ],
        {
            reject_symlink_image_root(source)?;
            let source = fs::canonicalize(source).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source, cause)
            })?;
            validate_usb_image(&source).map_err(|cause| {
                wrapped_validation_error("immagine USB sorgente non valida: ", cause)
            })?;
            let result = mirror_directory_inner(&source, target, context, copy_mode, rsync)?;
            if context.is_cancelled() {
                return Ok(result);
            }
            context.set_phase(OperationPhase::Finalizing);
            validate_usb_image(&result.root)
                .map_err(|cause| wrapped_validation_error("copia USB non valida: ", cause))?;
            context.report_progress(1, Some(1));
            Ok(result)
        },
        trace_copy_result
    )
}

fn reject_symlink_image_root(source: &Path) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_copy::reject_symlink_image_root",
        [TraceField::new("source", TraceValue::path(source))],
        {
            let metadata = fs::symlink_metadata(source).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source, cause)
            })?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(localized_usb_error(
                    "la radice dell'immagine sorgente deve essere una directory reale",
                    "usb.copy.source_root_must_be_real_directory",
                    "la radice dell'immagine sorgente deve essere una directory reale",
                    "la racine de l’image source doit être un vrai répertoire",
                    &[],
                ));
            }
            Ok(())
        },
        trace_result_debug
    )
}

#[cfg(target_os = "linux")]
fn source_directory_bytes(source: &Path) -> Result<u64, OperationError> {
    trace_usb_call!(
        "usb_copy::source_directory_bytes",
        [TraceField::new("source", TraceValue::path(source))],
        {
            let mut tree = SourceTree::default();
            collect_source_tree(source, source, &mut tree)?;
            tree.files.iter().try_fold(0_u64, |total, relative| {
                let path = source.join(relative);
                let length = fs::metadata(&path)
                    .map_err(|cause| filesystem_error("file immagine non leggibile", &path, cause))?
                    .len();
                total.checked_add(length).ok_or_else(|| {
                    localized_usb_error(
                        "dimensione immagine USB fuori intervallo",
                        "usb.copy.image_size_out_of_range",
                        "dimensione immagine USB fuori intervallo",
                        "taille de l’image USB hors limites",
                        &[],
                    )
                })
            })
        },
        trace_result_debug
    )
}

fn mirror_directory_inner(
    source: &Path,
    target: &Path,
    context: &mut OperationContext<'_>,
    copy_mode: CopyMode,
    rsync: Option<PathBuf>,
) -> Result<UsbCopyResult, OperationError> {
    mirror_directory_inner_with_policy(source, target, context, copy_mode, rsync, false)
}

fn mirror_directory_inner_with_policy(
    source: &Path,
    target: &Path,
    context: &mut OperationContext<'_>,
    copy_mode: CopyMode,
    rsync: Option<PathBuf>,
    manifest_last: bool,
) -> Result<UsbCopyResult, OperationError> {
    trace_usb_call!(
        "usb_copy::mirror_directory_inner",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::Data(json!(context.is_cancelled())),
            ),
        ],
        {
            context.set_phase(OperationPhase::Preparing);
            let source = fs::canonicalize(source).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source, cause)
            })?;
            if !source.is_dir() {
                let path = source.display().to_string();
                return Err(localized_usb_error(
                    format!("l'immagine sorgente non è una directory: {path}"),
                    "usb.copy.source_image_not_directory",
                    "l'immagine sorgente non è una directory: {path}",
                    "l’image source n’est pas un répertoire : {path}",
                    &[("path", path)],
                ));
            }
            let target_input = absolute_path(target)?;
            if let Ok(metadata) = fs::symlink_metadata(&target_input)
                && metadata.file_type().is_symlink()
            {
                let path = target_input.display().to_string();
                return Err(localized_usb_error(
                    format!("la destinazione è un link simbolico: {path}"),
                    "usb.copy.destination_is_symlink",
                    "la destinazione è un link simbolico: {path}",
                    "la destination est un lien symbolique : {path}",
                    &[("path", path)],
                ));
            }
            let target = resolve_path(&target_input)?;
            if source == target || source.starts_with(&target) || target.starts_with(&source) {
                let source_path = source.display().to_string();
                let target_path = target.display().to_string();
                return Err(localized_usb_error(
                    format!(
                        "sorgente e destinazione si sovrappongono: {source_path} e {target_path}"
                    ),
                    "usb.copy.source_destination_overlap",
                    "sorgente e destinazione si sovrappongono: {source_path} e {target_path}",
                    "la source et la destination se chevauchent : {source_path} et {target_path}",
                    &[("source_path", source_path), ("target_path", target_path)],
                ));
            }
            if let Ok(metadata) = fs::symlink_metadata(&target)
                && (metadata.file_type().is_symlink() || !metadata.is_dir())
            {
                let path = target.display().to_string();
                return Err(localized_usb_error(
                    format!("la destinazione esiste e non è una directory sicura: {path}"),
                    "usb.copy.destination_not_safe_directory",
                    "la destinazione esiste e non è una directory sicura: {path}",
                    "la destination existe et n’est pas un répertoire sûr : {path}",
                    &[("path", path)],
                ));
            }

            let mut source_tree = SourceTree::default();
            collect_source_tree(&source, &source, &mut source_tree)?;
            let source_files: HashSet<_> = source_tree.files.iter().cloned().collect();
            let source_directories: HashSet<_> = source_tree.directories.iter().cloned().collect();
            let target_tree = if target.is_dir() {
                let mut tree = TargetTree::default();
                collect_target_tree(&target, &target, &mut tree)?;
                validate_type_collisions(&source_tree, &tree)?;
                tree
            } else {
                TargetTree::default()
            };

            if context.is_cancelled() {
                return Ok(empty_result(target));
            }
            fs::create_dir_all(&target).map_err(|cause| {
                filesystem_error("impossibile creare la destinazione", &target, cause)
            })?;

            if copy_mode == CopyMode::RsyncPreferred
                && let Some(rsync) = rsync.as_deref()
            {
                let attempt = run_rsync_mirror_with_policy(
                    rsync,
                    &source,
                    &target,
                    &source_tree,
                    &target_tree,
                    context,
                    manifest_last,
                );
                return match attempt {
                    Ok(Some(result)) => Ok(result),
                    Ok(None) => Ok(empty_result(target)),
                    Err(_) if manifest_last && !context.is_cancelled() => {
                        context.set_phase(OperationPhase::Preparing);
                        #[cfg(target_os = "linux")]
                        validate_usb_image_with_progress(&source, |done, total| {
                            report_usb_file_progress(context, done, total)
                        })
                        .map_err(|error| {
                            wrapped_validation_error("immagine USB sorgente non valida: ", error)
                        })?;
                        #[cfg(not(target_os = "linux"))]
                        validate_usb_image(&source).map_err(|error| {
                            wrapped_validation_error("immagine USB sorgente non valida: ", error)
                        })?;
                        #[cfg(target_os = "linux")]
                        {
                            let volume = target
                                .parent()
                                .ok_or_else(|| managed_usb_error("volume USB non valido"))?;
                            if managed_usb_target(volume)? != target {
                                return Err(managed_usb_error("destinazione USB cambiata"));
                            }
                        }
                        mirror_directory_inner_with_policy(
                            &source,
                            &target,
                            context,
                            CopyMode::AlwaysCopy,
                            None,
                            true,
                        )
                    }
                    Err(error) => Err(error),
                };
            }

            for relative in &source_tree.directories {
                let directory = target.join(relative);
                fs::create_dir_all(&directory).map_err(|cause| {
                    filesystem_error(
                        "impossibile creare una directory immagine",
                        &directory,
                        cause,
                    )
                })?;
            }

            context.set_phase(OperationPhase::Processing);
            let total = source_tree.files.len() as u64;
            let mut result = empty_result(target.clone());
            for (index, relative) in source_tree
                .files
                .iter()
                .filter(|path| {
                    !manifest_last || path.as_path() != Path::new("SANIKEY-MANIFEST.json")
                })
                .enumerate()
            {
                if context.is_cancelled() {
                    return Ok(result);
                }
                let source_file = source.join(relative);
                let target_file = target.join(relative);
                let source_digest = sha256_file(&source_file)?;
                if copy_mode == CopyMode::ReuseUnchanged
                    && target_file.is_file()
                    && sha256_file(&target_file)? == source_digest
                {
                    result.reused_files += 1;
                } else {
                    let bytes = copy_file_atomically(&source_file, &target_file, &source_digest)?;
                    result.copied_files += 1;
                    result.bytes_copied = result.bytes_copied.saturating_add(bytes);
                }
                context.report_progress((index + 1) as u64, Some(total));
            }

            if context.is_cancelled() {
                return Ok(result);
            }
            context.set_phase(OperationPhase::Finalizing);
            for relative in &target_tree.files {
                if !source_files.contains(relative) {
                    let path = target.join(relative);
                    fs::remove_file(&path).map_err(|cause| {
                        filesystem_error("impossibile rimuovere un file obsoleto", &path, cause)
                    })?;
                    result.removed_files += 1;
                }
            }
            let mut stale_directories: Vec<_> = target_tree
                .directories
                .iter()
                .filter(|relative| !source_directories.contains(*relative))
                .collect();
            stale_directories.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
            for relative in stale_directories {
                let path = target.join(relative);
                fs::remove_dir(&path).map_err(|cause| {
                    filesystem_error("impossibile rimuovere una directory obsoleta", &path, cause)
                })?;
            }
            if manifest_last {
                if context.is_cancelled() {
                    return Ok(result);
                }
                let manifest = Path::new("SANIKEY-MANIFEST.json");
                let source_manifest = source.join(manifest);
                let digest = sha256_file(&source_manifest)?;
                result.bytes_copied = result.bytes_copied.saturating_add(copy_file_atomically(
                    &source_manifest,
                    &target.join(manifest),
                    &digest,
                )?);
                result.copied_files += 1;
            }
            Ok(result)
        },
        trace_copy_result
    )
}

#[cfg(target_os = "linux")]
fn rsync_executable() -> Option<PathBuf> {
    let search_directories = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    trace_usb_call!(
        "usb_copy::rsync_executable",
        [TraceField::new(
            "path_search_directories",
            TraceValue::Data(Value::Array(
                search_directories
                    .iter()
                    .map(|directory| TraceValue::path(directory).to_json())
                    .collect(),
            )),
        )],
        search_directories
            .iter()
            .map(|directory| directory.join("rsync"))
            .find(|candidate| {
                fs::metadata(candidate).is_ok_and(|metadata| {
                    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
                })
            }),
        |result: &Option<PathBuf>| {
            TraceValue::Data(json!({
                "available": result.is_some(),
                "executable": result.as_deref().map(|path| TraceValue::path(path).to_json()),
            }))
        }
    )
}

#[cfg(not(target_os = "linux"))]
fn rsync_executable() -> Option<PathBuf> {
    trace_usb_call!(
        "usb_copy::rsync_executable",
        [],
        None::<PathBuf>,
        |result: &Option<PathBuf>| TraceValue::Data(json!({
            "available": result.is_some(),
            "reason": "unsupported_platform",
        }))
    )
}

#[cfg(target_os = "linux")]
fn trace_exit_status(status: &std::process::ExitStatus) -> Value {
    use std::os::unix::process::ExitStatusExt;

    let trace = trace_current(LogComponent::Core, "usb_copy::trace_exit_status", || {
        vec![TraceField::new(
            "status",
            TraceValue::Data(json!({
                "success": status.success(),
                "code": status.code(),
                "signal": status.signal(),
            })),
        )]
    });
    let value = json!({
        "success": status.success(),
        "code": status.code(),
        "signal": status.signal(),
    });
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(value.clone()));
    }
    value
}

#[cfg(target_os = "linux")]
fn stop_rsync_process_group(child: &mut std::process::Child) -> bool {
    let group_stopped = rustix::process::Pid::from_raw(child.id() as _).is_some_and(|group| {
        rustix::process::kill_process_group(group, rustix::process::Signal::KILL).is_ok()
    });
    group_stopped || child.kill().is_ok()
}

#[cfg(target_os = "linux")]
fn run_rsync_mirror_with_policy(
    executable: &Path,
    source: &Path,
    target: &Path,
    source_tree: &SourceTree,
    target_tree: &TargetTree,
    context: &mut OperationContext<'_>,
    manifest_last: bool,
) -> Result<Option<UsbCopyResult>, OperationError> {
    trace_usb_call!(
        "usb_copy::run_rsync_mirror",
        [
            TraceField::new("executable", TraceValue::path(executable)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("source_tree", trace_source_tree(source_tree)),
            TraceField::new("target_tree", trace_target_tree(target_tree)),
            TraceField::new(
                "operation_context_callbacks",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ],
        {
            let mut source_digests = std::collections::BTreeMap::new();
            let mut source_sizes = std::collections::BTreeMap::new();
            let preparation_total = (source_tree.files.len() + target_tree.files.len()) as u64;
            context.set_phase(OperationPhase::Preparing);
            context.report_progress(0, Some(preparation_total));
            for (index, relative) in source_tree.files.iter().enumerate() {
                if context.is_cancelled() {
                    return Ok(None);
                }
                let path = source.join(relative);
                source_digests.insert(relative.clone(), sha256_file(&path)?);
                let size = fs::metadata(&path)
                    .map_err(|cause| filesystem_error("file immagine non leggibile", &path, cause))?
                    .len();
                source_sizes.insert(relative.clone(), size);
                report_usb_file_progress(context, (index + 1) as u64, preparation_total);
            }
            let mut target_digests = std::collections::BTreeMap::new();
            for (index, relative) in target_tree.files.iter().enumerate() {
                if context.is_cancelled() {
                    return Ok(None);
                }
                if source_digests.contains_key(relative) {
                    let path = target.join(relative);
                    target_digests.insert(relative.clone(), sha256_file(&path)?);
                }
                report_usb_file_progress(
                    context,
                    (source_tree.files.len() + index + 1) as u64,
                    preparation_total,
                );
            }

            let mut source_contents = source.as_os_str().to_os_string();
            source_contents.push("/");
            let mut target_contents = target.as_os_str().to_os_string();
            target_contents.push("/");
            let mut arguments: Vec<std::ffi::OsString> = vec!["-a".into()];
            if manifest_last {
                arguments.push("--delete-after".into());
                arguments.push("--exclude=/SANIKEY-MANIFEST.json".into());
                arguments.push("--out-format=%i".into());
                arguments.push("--one-file-system".into());
            } else {
                arguments.push("--delete".into());
            }
            arguments.extend([
                "--checksum".into(),
                "--".into(),
                source_contents,
                target_contents,
            ]);
            let trace_process = trace_current(
                LogComponent::Core,
                "usb_copy::rsync_process",
                || {
                    vec![
                        TraceField::new("executable", TraceValue::path(executable)),
                        TraceField::new(
                            "argv",
                            TraceValue::Data(Value::Array(
                                arguments
                                    .iter()
                                    .map(|argument| TraceValue::path(Path::new(argument)).to_json())
                                    .collect(),
                            )),
                        ),
                        TraceField::new(
                            "stdin",
                            TraceValue::Data(json!({
                                "destination": "null",
                                "stream": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                            })),
                        ),
                        TraceField::new(
                            "stdout",
                            TraceValue::Data(json!({
                                "destination": if manifest_last { "pipe" } else { "null" },
                                "stream": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                            })),
                        ),
                        TraceField::new(
                            "stderr",
                            TraceValue::Data(json!({
                                "destination": "null",
                                "stream": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                            })),
                        ),
                        TraceField::new(
                            "process_internals",
                            TraceValue::Omitted(TraceOmission::ExternalComponent),
                        ),
                    ]
                },
            );
            context.set_phase(OperationPhase::Processing);
            context.report_progress(0, Some(source_tree.files.len() as u64));
            let mut command = Command::new(executable);
            command.process_group(0);
            let spawn_result = command
                .args(&arguments)
                .stdin(Stdio::null())
                .stdout(if manifest_last {
                    Stdio::piped()
                } else {
                    Stdio::null()
                })
                .stderr(Stdio::null())
                .spawn();
            let mut child = match spawn_result {
                Ok(child) => child,
                Err(cause) => {
                    let error = filesystem_error("avvio di rsync non riuscito", executable, cause);
                    if let Some(trace) = trace_process {
                        let _ = trace.finish(TraceValue::Data(json!({
                            "state": "spawn_failed",
                            "error": trace_error(&error).to_json(),
                        })));
                    }
                    return Err(error);
                }
            };
            let (progress_sender, progress_receiver) = std::sync::mpsc::channel::<()>();
            if let Some(stdout) = child.stdout.take() {
                std::thread::spawn(move || {
                    for line in io::BufReader::new(stdout).lines().map_while(Result::ok) {
                        if line.as_bytes().get(1) == Some(&b'f')
                            && progress_sender.send(()).is_err()
                        {
                            break;
                        }
                    }
                });
            }
            let mut transferred = 0_u64;
            let status = loop {
                let new_files = progress_receiver.try_iter().count() as u64;
                if new_files > 0 {
                    transferred = transferred
                        .saturating_add(new_files)
                        .min(source_tree.files.len() as u64);
                    context.report_progress(transferred, Some(source_tree.files.len() as u64));
                }
                if context.is_cancelled() {
                    let kill_succeeded = stop_rsync_process_group(&mut child);
                    let wait_result = child.wait();
                    if let Some(trace) = trace_process {
                        let _ = trace.finish(TraceValue::Data(json!({
                            "state": "cancelled",
                            "kill_succeeded": kill_succeeded,
                            "wait_status": wait_result.as_ref().ok().map(trace_exit_status),
                            "wait_failed": wait_result.as_ref().err().map(|error| trace_sensitive_text(&error.to_string()).to_json()),
                        })));
                    }
                    return Ok(None);
                }
                match child.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                    Err(cause) => {
                        let _ = stop_rsync_process_group(&mut child);
                        let wait_result = child.wait();
                        let error =
                            filesystem_error("attesa di rsync non riuscita", executable, cause);
                        if let Some(trace) = trace_process {
                            let _ = trace.finish(TraceValue::Data(json!({
                                "state": "wait_failed",
                                "wait_status": wait_result.as_ref().ok().map(trace_exit_status),
                                "wait_failed": wait_result.as_ref().err().map(|error| trace_sensitive_text(&error.to_string()).to_json()),
                                "error": trace_error(&error).to_json(),
                            })));
                        }
                        return Err(error);
                    }
                }
            };
            if let Some(trace) = trace_process {
                let _ = trace.finish(TraceValue::Data(json!({
                    "state": "exited",
                    "status": trace_exit_status(&status),
                })));
            }
            if !status.success() {
                let code = status
                    .code()
                    .map_or_else(|| "segnale".to_owned(), |code| code.to_string());
                return Err(localized_usb_error(
                    format!("rsync non è riuscito (codice {code})"),
                    "usb.copy.rsync_failed",
                    "rsync non è riuscito (codice {code})",
                    "échec de rsync (code {code})",
                    &[("code", code)],
                ));
            }

            let mut actual_target = TargetTree::default();
            collect_target_tree(target, target, &mut actual_target)?;
            validate_type_collisions(source_tree, &actual_target)?;
            let is_manifest = |path: &&PathBuf| {
                manifest_last && path.as_path() == Path::new("SANIKEY-MANIFEST.json")
            };
            let expected_files: HashSet<_> = source_tree
                .files
                .iter()
                .filter(|path| !is_manifest(path))
                .collect();
            let actual_files: HashSet<_> = actual_target
                .files
                .iter()
                .filter(|path| !is_manifest(path))
                .collect();
            let expected_directories: HashSet<_> = source_tree.directories.iter().collect();
            let actual_directories: HashSet<_> = actual_target.directories.iter().collect();
            if expected_files != actual_files || expected_directories != actual_directories {
                return Err(localized_usb_error(
                    "rsync ha completato la copia ma l'albero USB non corrisponde alla sorgente",
                    "usb.copy.rsync_tree_mismatch",
                    "rsync ha completato la copia ma l'albero USB non corrisponde alla sorgente",
                    "rsync a terminé la copie, mais l’arborescence USB ne correspond pas à la source",
                    &[],
                ));
            }

            let mut result = empty_result(target.to_path_buf());
            context.set_phase(OperationPhase::Finalizing);
            context.report_progress(0, Some(source_tree.files.len() as u64));
            for (index, relative) in source_tree
                .files
                .iter()
                .filter(|path| !is_manifest(path))
                .enumerate()
            {
                if context.is_cancelled() {
                    return Ok(None);
                }
                let source_path = source.join(relative);
                let target_path = target.join(relative);
                let expected = &source_digests[relative];
                if sha256_file(&source_path)? != *expected
                    || sha256_file(&target_path)? != *expected
                {
                    let path = relative.display().to_string();
                    return Err(localized_usb_error(
                        format!("verifica SHA-256 post-copia non riuscita: {path}"),
                        "usb.copy.post_copy_checksum_failed",
                        "verifica SHA-256 post-copia non riuscita: {path}",
                        "échec de la vérification SHA-256 après copie : {path}",
                        &[("path", path)],
                    ));
                }
                if target_digests.get(relative) == Some(expected) {
                    result.reused_files += 1;
                } else {
                    result.copied_files += 1;
                    result.bytes_copied =
                        result.bytes_copied.saturating_add(source_sizes[relative]);
                }
                report_usb_file_progress(
                    context,
                    (index + 1) as u64,
                    source_tree.files.len() as u64,
                );
            }
            if manifest_last {
                if context.is_cancelled() {
                    return Ok(None);
                }
                let relative = PathBuf::from("SANIKEY-MANIFEST.json");
                let expected = source_digests.get(&relative).ok_or_else(|| {
                    localized_usb_error(
                        "manifest USB sorgente assente",
                        "usb.copy.root_manifest_unverified",
                        "manifest USB sorgente assente",
                        "manifest USB source absent",
                        &[],
                    )
                })?;
                if sha256_file(&source.join(&relative))? != *expected {
                    return Err(localized_usb_error(
                        "manifest USB sorgente modificato",
                        "usb.copy.root_manifest_unverified",
                        "manifest USB sorgente modificato",
                        "manifest USB source modifié",
                        &[],
                    ));
                }
                result.bytes_copied = result.bytes_copied.saturating_add(copy_file_atomically(
                    &source.join(&relative),
                    &target.join(&relative),
                    expected,
                )?);
                result.copied_files += 1;
            }
            result.removed_files = target_tree
                .files
                .iter()
                .filter(|relative| !is_manifest(relative) && !expected_files.contains(relative))
                .count();
            context.report_progress(1, Some(1));
            Ok(Some(result))
        },
        |result: &Result<Option<UsbCopyResult>, OperationError>| {
            TraceValue::Data(match result {
                Ok(Some(copy)) => json!({
                    "state": "succeeded",
                    "root": TraceValue::path(&copy.root).to_json(),
                    "copied_files": copy.copied_files,
                    "reused_files": copy.reused_files,
                    "removed_files": copy.removed_files,
                    "bytes_copied": copy.bytes_copied,
                }),
                Ok(None) => json!({"state":"cancelled"}),
                Err(error) => json!({
                    "state": "failed",
                    "error": trace_error(error).to_json(),
                }),
            })
        }
    )
}

#[cfg(not(target_os = "linux"))]
fn run_rsync_mirror_with_policy(
    executable: &Path,
    source: &Path,
    target: &Path,
    source_tree: &SourceTree,
    target_tree: &TargetTree,
    context: &mut OperationContext<'_>,
    _manifest_last: bool,
) -> Result<Option<UsbCopyResult>, OperationError> {
    run_rsync_mirror(
        executable,
        source,
        target,
        source_tree,
        target_tree,
        context,
    )
}

#[cfg(not(target_os = "linux"))]
fn run_rsync_mirror(
    executable: &Path,
    source: &Path,
    target: &Path,
    source_tree: &SourceTree,
    target_tree: &TargetTree,
    _context: &mut OperationContext<'_>,
) -> Result<Option<UsbCopyResult>, OperationError> {
    trace_usb_call!(
        "usb_copy::run_rsync_mirror",
        [
            TraceField::new("executable", TraceValue::path(executable)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("source_tree", trace_source_tree(source_tree)),
            TraceField::new("target_tree", trace_target_tree(target_tree)),
            TraceField::new(
                "operation_context_callbacks",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ],
        Ok(None),
        |result: &Result<Option<UsbCopyResult>, OperationError>| {
            TraceValue::Data(match result {
                Ok(None) => json!({
                    "state": "fallback_to_portable_copy",
                    "reason": "unsupported_platform",
                }),
                Ok(Some(copy)) => json!({
                    "state": "succeeded",
                    "root": TraceValue::path(&copy.root).to_json(),
                    "copied_files": copy.copied_files,
                    "reused_files": copy.reused_files,
                    "removed_files": copy.removed_files,
                    "bytes_copied": copy.bytes_copied,
                }),
                Err(error) => json!({
                    "state": "failed",
                    "error": trace_error(error).to_json(),
                }),
            })
        }
    )
}

fn collect_source_tree(
    root: &Path,
    directory: &Path,
    tree: &mut SourceTree,
) -> Result<(), OperationError> {
    let root_call = root == directory;
    let directories_before = tree.directories.len();
    let files_before = tree.files.len();
    let mut directories_added = Vec::new();
    let mut files_added = Vec::new();
    trace_usb_call!(
        "usb_copy::collect_source_tree",
        [
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("directory", TraceValue::path(directory)),
            TraceField::new(
                "tree_before",
                trace_tree_entry_state(
                    &tree.directories,
                    &tree.files,
                    root_call,
                    directories_before,
                    files_before,
                ),
            ),
        ],
        {
            let mut entries = fs::read_dir(directory)
                .map_err(|cause| {
                    filesystem_error("immagine sorgente non leggibile", directory, cause)
                })?
                .map(|entry| {
                    entry.map_err(|cause| {
                        filesystem_error("elemento sorgente non leggibile", directory, cause)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            entries.sort_by_key(std::fs::DirEntry::file_name);
            for entry in entries {
                let path = entry.path();
                let relative = path
                    .strip_prefix(root)
                    .expect("elemento sotto la radice")
                    .to_path_buf();
                let kind = entry.file_type().map_err(|cause| {
                    filesystem_error("tipo elemento sorgente non leggibile", &path, cause)
                })?;
                if kind.is_symlink() {
                    let path_text = path.display().to_string();
                    return Err(localized_usb_error(
                        format!("link simbolico non ammesso nell'immagine: {path_text}"),
                        "usb.copy.image_symlink_rejected",
                        "link simbolico non ammesso nell'immagine: {path_text}",
                        "lien symbolique interdit dans l’image : {path_text}",
                        &[("path", path_text)],
                    ));
                }
                if kind.is_dir() {
                    tree.directories.push(relative);
                    let index = tree.directories.len() - 1;
                    directories_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&tree.directories[index]).to_json(),
                    }));
                    collect_source_tree(root, &path, tree)?;
                } else if kind.is_file() {
                    tree.files.push(relative);
                    let index = tree.files.len() - 1;
                    files_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&tree.files[index]).to_json(),
                    }));
                } else {
                    let path_text = path.display().to_string();
                    return Err(localized_usb_error(
                        format!("tipo file non supportato nell'immagine: {path_text}"),
                        "usb.copy.image_file_type_unsupported",
                        "tipo file non supportato nell'immagine: {path_text}",
                        "type de fichier non pris en charge dans l’image : {path_text}",
                        &[("path", path_text)],
                    ));
                }
            }
            Ok(())
        },
        |result: &Result<(), OperationError>| TraceValue::Data(json!({
            "result": trace_result_debug(result).to_json(),
            "directories_added": directories_added,
            "files_added": files_added,
            "directories_after": if root_call { Some(trace_paths(&tree.directories).to_json()) } else { None },
            "files_after": if root_call { Some(trace_paths(&tree.files).to_json()) } else { None },
        }))
    )
}

fn collect_target_tree(
    root: &Path,
    directory: &Path,
    tree: &mut TargetTree,
) -> Result<(), OperationError> {
    let root_call = root == directory;
    let directories_before = tree.directories.len();
    let files_before = tree.files.len();
    let mut directories_added = Vec::new();
    let mut files_added = Vec::new();
    trace_usb_call!(
        "usb_copy::collect_target_tree",
        [
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("directory", TraceValue::path(directory)),
            TraceField::new(
                "tree_before",
                trace_tree_entry_state(
                    &tree.directories,
                    &tree.files,
                    root_call,
                    directories_before,
                    files_before,
                ),
            ),
        ],
        {
            let mut entries = fs::read_dir(directory)
                .map_err(|cause| filesystem_error("destinazione non leggibile", directory, cause))?
                .map(|entry| {
                    entry.map_err(|cause| {
                        filesystem_error("elemento destinazione non leggibile", directory, cause)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            entries.sort_by_key(std::fs::DirEntry::file_name);
            for entry in entries {
                let path = entry.path();
                let relative = path
                    .strip_prefix(root)
                    .expect("elemento sotto la radice")
                    .to_path_buf();
                let kind = entry.file_type().map_err(|cause| {
                    filesystem_error("tipo elemento destinazione non leggibile", &path, cause)
                })?;
                if kind.is_symlink() {
                    let path_text = path.display().to_string();
                    return Err(localized_usb_error(
                        format!("link simbolico non ammesso nella destinazione: {path_text}"),
                        "usb.copy.destination_symlink_rejected",
                        "link simbolico non ammesso nella destinazione: {path_text}",
                        "lien symbolique interdit dans la destination : {path_text}",
                        &[("path", path_text)],
                    ));
                }
                if kind.is_dir() {
                    tree.directories.push(relative);
                    let index = tree.directories.len() - 1;
                    directories_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&tree.directories[index]).to_json(),
                    }));
                    collect_target_tree(root, &path, tree)?;
                } else if kind.is_file() {
                    tree.files.push(relative);
                    let index = tree.files.len() - 1;
                    files_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&tree.files[index]).to_json(),
                    }));
                } else {
                    let path_text = path.display().to_string();
                    return Err(localized_usb_error(
                        format!("tipo file non supportato nella destinazione: {path_text}"),
                        "usb.copy.destination_file_type_unsupported",
                        "tipo file non supportato nella destinazione: {path_text}",
                        "type de fichier non pris en charge dans la destination : {path_text}",
                        &[("path", path_text)],
                    ));
                }
            }
            Ok(())
        },
        |result: &Result<(), OperationError>| TraceValue::Data(json!({
            "result": trace_result_debug(result).to_json(),
            "directories_added": directories_added,
            "files_added": files_added,
            "directories_after": if root_call { Some(trace_paths(&tree.directories).to_json()) } else { None },
            "files_after": if root_call { Some(trace_paths(&tree.files).to_json()) } else { None },
        }))
    )
}

fn validate_type_collisions(
    source: &SourceTree,
    target: &TargetTree,
) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_copy::validate_type_collisions",
        [
            TraceField::new("source_tree", trace_source_tree(source)),
            TraceField::new("target_tree", trace_target_tree(target)),
        ],
        {
            let source_files: HashSet<_> = source.files.iter().collect();
            let source_directories: HashSet<_> = source.directories.iter().collect();
            for relative in &target.files {
                if source_directories.contains(relative) {
                    let path = relative.display().to_string();
                    return Err(localized_usb_error(
                        format!("file in conflitto con directory sorgente: {path}"),
                        "usb.copy.file_directory_collision",
                        "file in conflitto con directory sorgente: {path}",
                        "un fichier entre en conflit avec un répertoire source : {path}",
                        &[("path", path)],
                    ));
                }
            }
            for relative in &target.directories {
                if source_files.contains(relative) {
                    let path = relative.display().to_string();
                    return Err(localized_usb_error(
                        format!("directory in conflitto con file sorgente: {path}"),
                        "usb.copy.directory_file_collision",
                        "directory in conflitto con file sorgente: {path}",
                        "un répertoire entre en conflit avec un fichier source : {path}",
                        &[("path", path)],
                    ));
                }
            }
            Ok(())
        },
        trace_result_debug
    )
}

fn copy_file_atomically(
    source: &Path,
    target: &Path,
    expected_digest: &str,
) -> Result<u64, OperationError> {
    let mut temporary_path = None;
    let mut verified_digest = None;
    trace_usb_call!(
        "usb_copy::copy_file_atomically",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("expected_sha256", TraceValue::data(expected_digest)),
            TraceField::new(
                "transferred_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
        ],
        {
            let parent = target
                .parent()
                .expect("file destinazione con directory padre");
            fs::create_dir_all(parent).map_err(|cause| {
                filesystem_error(
                    "impossibile creare una directory destinazione",
                    parent,
                    cause,
                )
            })?;
            let filename = target
                .file_name()
                .expect("file destinazione con nome")
                .to_string_lossy();
            let (temporary, mut output) = loop {
                let temporary = parent.join(format!(
                    ".{filename}.sanikey-{}-{}",
                    std::process::id(),
                    NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
                ));
                match OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temporary)
                {
                    Ok(output) => break (temporary, output),
                    Err(cause) if cause.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(cause) => {
                        return Err(filesystem_error(
                            "impossibile creare il file temporaneo di copia",
                            &temporary,
                            cause,
                        ));
                    }
                }
            };
            temporary_path = Some(temporary.clone());
            let copied = (|| {
                let mut input = File::open(source).map_err(|cause| {
                    filesystem_error("file sorgente non leggibile", source, cause)
                })?;
                let bytes = io::copy(&mut input, &mut output)
                    .map_err(|cause| filesystem_error("copia file non riuscita", source, cause))?;
                output.flush().map_err(|cause| {
                    filesystem_error("scrittura file temporaneo non riuscita", &temporary, cause)
                })?;
                Ok::<_, OperationError>(bytes)
            })();
            let bytes = match copied {
                Ok(bytes) => bytes,
                Err(error) => {
                    drop(output);
                    let _ = fs::remove_file(&temporary);
                    return Err(error);
                }
            };
            drop(output);
            let copied_digest = match sha256_file(&temporary) {
                Ok(digest) => digest,
                Err(error) => {
                    let _ = fs::remove_file(&temporary);
                    return Err(error);
                }
            };
            verified_digest = Some(copied_digest.clone());
            if copied_digest != expected_digest {
                let _ = fs::remove_file(&temporary);
                let path = source.display().to_string();
                return Err(localized_usb_error(
                    format!("checksum diverso dopo la copia di {path}"),
                    "usb.copy.checksum_differs_after_copy",
                    "checksum diverso dopo la copia di {path}",
                    "la somme de contrôle diffère après la copie de {path}",
                    &[("path", path)],
                ));
            }
            #[cfg(windows)]
            if target.exists() {
                if let Err(cause) = fs::remove_file(target) {
                    let _ = fs::remove_file(&temporary);
                    return Err(filesystem_error(
                        "impossibile sostituire il file destinazione",
                        target,
                        cause,
                    ));
                }
            }
            match fs::rename(&temporary, target) {
                Ok(()) => Ok(bytes),
                Err(cause) => {
                    let _ = fs::remove_file(&temporary);
                    Err(filesystem_error(
                        "impossibile finalizzare il file copiato",
                        target,
                        cause,
                    ))
                }
            }
        },
        |result: &Result<u64, OperationError>| TraceValue::Data(json!({
            "bytes_copied": result.as_ref().ok(),
            "temporary_path": temporary_path.as_deref().map(|path| TraceValue::path(path).to_json()),
            "verified_sha256": verified_digest,
            "result": trace_result_debug(result).to_json(),
        }))
    )
}

fn sha256_file(path: &Path) -> Result<String, OperationError> {
    let mut bytes_read = 0_u64;
    let trace = trace_current(LogComponent::Core, "usb_copy::sha256_file", || {
        vec![TraceField::new("path", TraceValue::path(path))]
    });
    let mut file_contents_read = trace.as_ref().map(|_| Vec::new());
    let result = (|| {
        let mut file = File::open(path)
            .map_err(|cause| filesystem_error("file non leggibile per il checksum", path, cause))?;
        let mut digest = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|cause| filesystem_error("lettura checksum non riuscita", path, cause))?;
            if count == 0 {
                break;
            }
            bytes_read = bytes_read.saturating_add(count as u64);
            if let Some(contents) = &mut file_contents_read {
                contents.extend_from_slice(&buffer[..count]);
            }
            digest.update(&buffer[..count]);
        }
        Ok(format!("{:x}", digest.finalize()))
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "return": trace_result_debug(&result).to_json(),
            "output": {
                "sha256": result.as_ref().ok(),
                "bytes_read": bytes_read,
                "file_contents_read": file_contents_read,
            },
        })));
    }
    result
}

fn resolve_path(path: &Path) -> Result<PathBuf, OperationError> {
    trace_usb_call!(
        "usb_copy::resolve_path",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let absolute = absolute_path(path)?;
            let mut ancestor = absolute.as_path();
            let mut missing = Vec::new();
            while !ancestor.exists() {
                let Some(name) = ancestor.file_name() else {
                    break;
                };
                missing.push(name.to_os_string());
                let Some(parent) = ancestor.parent() else {
                    break;
                };
                ancestor = parent;
            }
            let mut resolved = fs::canonicalize(ancestor).map_err(|cause| {
                filesystem_error("destinazione non risolvibile", ancestor, cause)
            })?;
            for component in missing.iter().rev() {
                resolved.push(component);
            }
            Ok(normalize(&resolved))
        },
        |result: &Result<PathBuf, OperationError>| TraceValue::Data(json!({
            "path": result.as_ref().ok().map(|path| TraceValue::path(path).to_json()),
            "result": trace_result_debug(result).to_json(),
        }))
    )
}

#[cfg(target_os = "linux")]
fn ensure_target_disjoint_from_config(
    config: &AccountsConfig,
    source: &Path,
    target: &Path,
) -> Result<(), OperationError> {
    trace_usb_call!(
        "usb_copy::ensure_target_disjoint_from_config",
        [
            TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
            TraceField::new("config_paths", trace_config_paths(config)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
        ],
        {
            let target = resolve_path(target)?;
            let source = fs::canonicalize(source).map_err(|cause| {
                filesystem_error("immagine sorgente non leggibile", source, cause)
            })?;
            let mut protected = vec![config.path.clone()];
            if let Some(config_directory) = config.path.parent() {
                protected.push(config_directory.to_path_buf());
            }
            for person in &config.people {
                protected.push(person.source_documents.clone());
                protected.push(person.metadata_directory.clone());
                protected.push(person.local_build.clone());
            }
            for path in protected {
                let resolved = resolve_path(&path)?;
                if paths_overlap(&target, &resolved) {
                    let path_text = path.display().to_string();
                    return Err(localized_usb_error(
                        format!("destinazione USB sovrapposta a un percorso protetto: {path_text}"),
                        "usb.copy.destination_overlaps_protected_path",
                        "destinazione USB sovrapposta a un percorso protetto: {path_text}",
                        "la destination USB chevauche un chemin protégé : {path_text}",
                        &[("path", path_text)],
                    ));
                }
            }
            if paths_overlap(&target, &source) {
                return Err(localized_usb_error(
                    "destinazione USB sovrapposta all'immagine sorgente",
                    "usb.copy.destination_overlaps_source_image",
                    "destinazione USB sovrapposta all'immagine sorgente",
                    "la destination USB chevauche l’image source",
                    &[],
                ));
            }
            Ok(())
        },
        trace_result_debug
    )
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    trace_usb_call!(
        "usb_copy::paths_overlap",
        [
            TraceField::new("left", TraceValue::path(left)),
            TraceField::new("right", TraceValue::path(right)),
        ],
        left.starts_with(right) || right.starts_with(left),
        |result: &bool| TraceValue::data(*result)
    )
}

fn absolute_path(path: &Path) -> Result<PathBuf, OperationError> {
    trace_usb_call!(
        "usb_copy::absolute_path",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let absolute = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map_err(|cause| {
                        filesystem_error("directory corrente non leggibile", path, cause)
                    })?
                    .join(path)
            };
            Ok(normalize(&absolute))
        },
        |result: &Result<PathBuf, OperationError>| TraceValue::Data(json!({
            "path": result.as_ref().ok().map(|path| TraceValue::path(path).to_json()),
            "result": trace_result_debug(result).to_json(),
        }))
    )
}

fn normalize(path: &Path) -> PathBuf {
    trace_usb_call!(
        "usb_copy::normalize",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let mut normalized = PathBuf::new();
            for component in path.components() {
                match component {
                    Component::CurDir => {}
                    Component::ParentDir => {
                        normalized.pop();
                    }
                    other => normalized.push(other.as_os_str()),
                }
            }
            normalized
        },
        |result: &PathBuf| TraceValue::path(result)
    )
}

fn empty_result(root: PathBuf) -> UsbCopyResult {
    trace_usb_call!(
        "usb_copy::empty_result",
        [TraceField::new("root", TraceValue::path(&root))],
        UsbCopyResult {
            root,
            copied_files: 0,
            reused_files: 0,
            removed_files: 0,
            bytes_copied: 0,
        },
        |result: &UsbCopyResult| TraceValue::Data(json!({
            "root": TraceValue::path(&result.root).to_json(),
            "copied_files": result.copied_files,
            "reused_files": result.reused_files,
            "removed_files": result.removed_files,
            "bytes_copied": result.bytes_copied,
        }))
    )
}

fn usb_error(message: impl Into<String>) -> OperationError {
    let message = message.into();
    trace_usb_call!(
        "usb_copy::usb_error",
        [TraceField::new("message", trace_sensitive_text(&message))],
        OperationError::new(ErrorCode::Usb, message),
        trace_error
    )
}

fn localized_usb_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    if let Some([english, german, spanish, chinese, arabic]) =
        localization::copy_templates(id, italian)
    {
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
    usb_error(message).with_localized_message(localized)
}

fn wrapped_validation_error(prefix: &'static str, cause: OperationError) -> OperationError {
    let (id, italian, french) = match prefix {
        "immagine USB sorgente non valida: " => (
            "usb.copy.source_image_invalid",
            "immagine USB sorgente non valida: {cause}",
            "image USB source invalide : {cause}",
        ),
        "copia USB non valida: " => (
            "usb.copy.result_invalid",
            "copia USB non valida: {cause}",
            "copie USB invalide : {cause}",
        ),
        "preflight volume Linux fallito: " => (
            "usb.copy.linux_preflight_failed",
            "preflight volume Linux fallito: {cause}",
            "échec du contrôle préalable du volume Linux : {cause}",
        ),
        "verifica finale volume Linux fallita: " => (
            "usb.copy.linux_final_check_failed",
            "verifica finale volume Linux fallita: {cause}",
            "échec de la vérification finale du volume Linux : {cause}",
        ),
        _ => return usb_error(format!("{prefix}{}", cause.message())),
    };
    let raw = format!("{prefix}{}", cause.message());
    let localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french)
        .with_template(
            OperationLocale::ENGLISH,
            match id {
                "usb.copy.source_image_invalid" => "Invalid source USB image: {cause}",
                "usb.copy.result_invalid" => "Invalid USB copy: {cause}",
                "usb.copy.linux_preflight_failed" => "Linux volume preflight failed: {cause}",
                "usb.copy.linux_final_check_failed" => "Linux volume final check failed: {cause}",
                _ => unreachable!("wrapped USB validation ID is covered"),
            },
        )
        .with_template(
            OperationLocale::GERMAN,
            match id {
                "usb.copy.source_image_invalid" => "Ungültiges USB-Quellabbild: {cause}",
                "usb.copy.result_invalid" => "Ungültige USB-Kopie: {cause}",
                "usb.copy.linux_preflight_failed" => {
                    "Vorprüfung des Linux-Datenträgers fehlgeschlagen: {cause}"
                }
                "usb.copy.linux_final_check_failed" => {
                    "Abschlussprüfung des Linux-Datenträgers fehlgeschlagen: {cause}"
                }
                _ => unreachable!("wrapped USB validation ID is covered"),
            },
        )
        .with_template(
            OperationLocale::SPANISH,
            match id {
                "usb.copy.source_image_invalid" => "Imagen USB de origen no válida: {cause}",
                "usb.copy.result_invalid" => "Copia USB no válida: {cause}",
                "usb.copy.linux_preflight_failed" => {
                    "Falló la comprobación previa del volumen Linux: {cause}"
                }
                "usb.copy.linux_final_check_failed" => {
                    "Falló la comprobación final del volumen Linux: {cause}"
                }
                _ => unreachable!("wrapped USB validation ID is covered"),
            },
        )
        .with_template(
            OperationLocale::CHINESE,
            match id {
                "usb.copy.source_image_invalid" => "USB 源映像无效：{cause}",
                "usb.copy.result_invalid" => "USB 副本无效：{cause}",
                "usb.copy.linux_preflight_failed" => "Linux 卷预检失败：{cause}",
                "usb.copy.linux_final_check_failed" => "Linux 卷最终检查失败：{cause}",
                _ => unreachable!("wrapped USB validation ID is covered"),
            },
        )
        .with_template(
            OperationLocale::ARABIC,
            match id {
                "usb.copy.source_image_invalid" => "صورة USB المصدر غير صالحة: {cause}",
                "usb.copy.result_invalid" => "نسخة USB غير صالحة: {cause}",
                "usb.copy.linux_preflight_failed" => "فشل الفحص الأولي لوحدة تخزين Linux: {cause}",
                "usb.copy.linux_final_check_failed" => {
                    "فشل الفحص النهائي لوحدة تخزين Linux: {cause}"
                }
                _ => unreachable!("wrapped USB validation ID is covered"),
            },
        );
    usb_error(raw)
        .with_localized_message(localized)
        .with_nested_error("cause", cause)
}

fn filesystem_error(context: &'static str, path: &Path, cause: io::Error) -> OperationError {
    let error_data = json!({
        "kind": format!("{:?}", cause.kind()),
        "raw_os_error": cause.raw_os_error(),
        "message": trace_sensitive_text(&cause.to_string()).to_json(),
    });
    trace_usb_call!(
        "usb_copy::filesystem_error",
        [
            TraceField::new("context", TraceValue::data(context)),
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("io_error", TraceValue::Data(error_data)),
        ],
        localized_filesystem_error(context, path, cause),
        trace_error
    )
}

fn localized_filesystem_error(
    context: &'static str,
    path: &Path,
    cause: io::Error,
) -> OperationError {
    let french_context = match context {
        "immagine sorgente non leggibile" => "image source illisible",
        "file immagine non leggibile" => "fichier image illisible",
        "impossibile creare la destinazione" => "impossible de créer la destination",
        "impossibile creare una directory immagine" => {
            "impossible de créer un répertoire de l’image"
        }
        "impossibile creare una directory destinazione" => {
            "impossible de créer un répertoire de destination"
        }
        "impossibile creare il file temporaneo di copia" => {
            "impossible de créer le fichier temporaire de copie"
        }
        "impossibile sostituire il file destinazione" => {
            "impossible de remplacer le fichier de destination"
        }
        "impossibile finalizzare il file copiato" => "impossible de finaliser le fichier copié",
        "impossibile rimuovere un file obsoleto" => "impossible de supprimer un ancien fichier",
        "impossibile rimuovere una directory obsoleta" => {
            "impossible de supprimer un ancien répertoire"
        }
        "avvio di rsync non riuscito" => "échec du démarrage de rsync",
        "attesa di rsync non riuscita" => "échec de l’attente de rsync",
        "elemento sorgente non leggibile" => "élément source illisible",
        "tipo elemento sorgente non leggibile" => "type de l’élément source illisible",
        "destinazione non leggibile" => "destination illisible",
        "elemento destinazione non leggibile" => "élément de destination illisible",
        "tipo elemento destinazione non leggibile" => "type de l’élément de destination illisible",
        "file sorgente non leggibile" => "fichier source illisible",
        "copia file non riuscita" => "échec de la copie du fichier",
        "scrittura file temporaneo non riuscita" => "échec de l’écriture du fichier temporaire",
        "file non leggibile per il checksum" => "fichier illisible pour le calcul de l’empreinte",
        "lettura checksum non riuscita" => "échec de la lecture de l’empreinte",
        "destinazione non risolvibile" => "destination impossible à résoudre",
        "directory corrente non leggibile" => "répertoire courant illisible",
        "artefatto USB root dichiarato nel manifest non leggibile" => {
            "artefact USB racine déclaré dans le manifeste illisible"
        }
        "directory USB non sicura o non leggibile" => "répertoire USB non sûr ou illisible",
        "file temporaneo non leggibile" => "fichier temporaire illisible",
        "file temporaneo non rileggibile" => "impossible de relire le fichier temporaire",
        "file temporaneo non scrivibile" => "fichier temporaire non accessible en écriture",
        "impossibile creare una directory USB" => "impossible de créer un répertoire USB",
        "impossibile rimuovere journal USB completato" => {
            "impossible de supprimer le journal USB terminé"
        }
        "impossibile rimuovere la vecchia immagine SaniKey" => {
            "impossible de supprimer l’ancienne image SaniKey"
        }
        "impossibile rimuovere un artefatto USB obsoleto" => {
            "impossible de supprimer un artefact USB obsolète"
        }
        "journal USB root non leggibile" => "journal USB racine illisible",
        "manifest USB root non leggibile" => "manifeste USB racine illisible",
        "percorso USB dichiarato nel manifest non leggibile" => {
            "chemin USB déclaré dans le manifeste illisible"
        }
        "scrittura journal USB root fallita" => "échec de l’écriture du journal USB racine",
        "serializzazione journal USB root fallita" => {
            "échec de la sérialisation du journal USB racine"
        }
        "volume USB non leggibile" => "volume USB illisible",
        _ => return usb_error(format!("{context} {}: {cause}", path.display())),
    };
    let id = match context {
        "immagine sorgente non leggibile" => "usb.copy.fs.source_image_unreadable",
        "file immagine non leggibile" => "usb.copy.fs.image_file_unreadable",
        "impossibile creare la destinazione" => "usb.copy.fs.destination_create_failed",
        "impossibile creare una directory immagine" => "usb.copy.fs.image_directory_create_failed",
        "impossibile creare una directory destinazione" => {
            "usb.copy.fs.destination_directory_create_failed"
        }
        "impossibile creare il file temporaneo di copia" => {
            "usb.copy.fs.temporary_copy_file_create_failed"
        }
        "impossibile sostituire il file destinazione" => {
            "usb.copy.fs.destination_file_replace_failed"
        }
        "impossibile finalizzare il file copiato" => "usb.copy.fs.copied_file_finalize_failed",
        "impossibile rimuovere un file obsoleto" => "usb.copy.fs.stale_file_remove_failed",
        "impossibile rimuovere una directory obsoleta" => {
            "usb.copy.fs.stale_directory_remove_failed"
        }
        "avvio di rsync non riuscito" => "usb.copy.fs.rsync_start_failed",
        "attesa di rsync non riuscita" => "usb.copy.fs.rsync_wait_failed",
        "elemento sorgente non leggibile" => "usb.copy.fs.source_entry_unreadable",
        "tipo elemento sorgente non leggibile" => "usb.copy.fs.source_entry_type_unreadable",
        "destinazione non leggibile" => "usb.copy.fs.destination_unreadable",
        "elemento destinazione non leggibile" => "usb.copy.fs.destination_entry_unreadable",
        "tipo elemento destinazione non leggibile" => {
            "usb.copy.fs.destination_entry_type_unreadable"
        }
        "file sorgente non leggibile" => "usb.copy.fs.source_file_unreadable",
        "copia file non riuscita" => "usb.copy.fs.file_copy_failed",
        "scrittura file temporaneo non riuscita" => "usb.copy.fs.temporary_file_write_failed",
        "file non leggibile per il checksum" => "usb.copy.fs.checksum_file_unreadable",
        "lettura checksum non riuscita" => "usb.copy.fs.checksum_read_failed",
        "destinazione non risolvibile" => "usb.copy.fs.destination_resolve_failed",
        "directory corrente non leggibile" => "usb.copy.fs.current_directory_unreadable",
        "artefatto USB root dichiarato nel manifest non leggibile" => {
            "usb.copy.fs.root_artifact_unreadable"
        }
        "directory USB non sicura o non leggibile" => "usb.copy.fs.unsafe_directory_unreadable",
        "file temporaneo non leggibile" => "usb.copy.fs.temporary_file_unreadable",
        "file temporaneo non rileggibile" => "usb.copy.fs.temporary_file_reopen_failed",
        "file temporaneo non scrivibile" => "usb.copy.fs.temporary_file_unwritable",
        "impossibile creare una directory USB" => "usb.copy.fs.usb_directory_create_failed",
        "impossibile rimuovere journal USB completato" => {
            "usb.copy.fs.completed_journal_remove_failed"
        }
        "impossibile rimuovere la vecchia immagine SaniKey" => {
            "usb.copy.fs.previous_image_remove_failed"
        }
        "impossibile rimuovere un artefatto USB obsoleto" => {
            "usb.copy.fs.stale_artifact_remove_failed"
        }
        "journal USB root non leggibile" => "usb.copy.fs.root_journal_unreadable",
        "manifest USB root non leggibile" => "usb.copy.fs.root_manifest_unreadable",
        "percorso USB dichiarato nel manifest non leggibile" => {
            "usb.copy.fs.manifest_path_unreadable"
        }
        "scrittura journal USB root fallita" => "usb.copy.fs.root_journal_write_failed",
        "serializzazione journal USB root fallita" => {
            "usb.copy.fs.root_journal_serialization_failed"
        }
        "volume USB non leggibile" => "usb.copy.fs.volume_unreadable",
        _ => unreachable!("contesto già classificato"),
    };
    let path = path.display().to_string();
    let detail = cause.to_string();
    let raw = format!("{context} {path}: {detail}");
    let mut localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, "{context} {path}: {cause}")
        .with_template(OperationLocale::FRENCH, "{french_context} {path} : {cause}")
        .with_argument("context", context)
        .with_argument("french_context", french_context)
        .with_argument("path", path)
        .with_argument("cause", detail);
    if let Some([english, german, spanish, chinese, arabic]) =
        localization::filesystem_templates(id)
    {
        localized = localized
            .with_template(OperationLocale::ENGLISH, english)
            .with_template(OperationLocale::GERMAN, german)
            .with_template(OperationLocale::SPANISH, spanish)
            .with_template(OperationLocale::CHINESE, chinese)
            .with_template(OperationLocale::ARABIC, arabic);
    }
    usb_error(raw).with_localized_message(localized)
}
