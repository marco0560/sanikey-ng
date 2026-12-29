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
use crate::{config::AccountsConfig, linux_volume::validate_linux_volume};
#[cfg(target_os = "linux")]
use rustix::fs::{AtFlags, Mode, OFlags, mkdirat, open, openat, renameat, unlinkat};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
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
    /// Le copie di alberi usano `--delete`; l'export root invoca rsync per file,
    /// senza enumerare o cancellare contenuti estranei.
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
                validate_usb_image(&source).map_err(|cause| {
                    wrapped_validation_error("immagine USB sorgente non valida: ", cause)
                })?;
                let image_bytes = source_directory_bytes(&source)?;
                let volume_root = target.as_ref();
                ensure_target_disjoint_from_config(config, &source, volume_root)?;
                let before =
                    validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                        wrapped_validation_error("preflight volume Linux fallito: ", error)
                    })?;
                let result = mirror_usb_image_at_volume_root(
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
                validate_usb_image_copy_at_root(&source, &result.root)?;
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
                validate_usb_image(&source).map_err(|cause| {
                    wrapped_validation_error("immagine USB sorgente non valida: ", cause)
                })?;
                let image_bytes = source_directory_bytes(&source)?;
                let volume_root = target.as_ref();
                ensure_target_disjoint_from_config(config, &source, volume_root)?;
                let before =
                    validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                        wrapped_validation_error("preflight volume Linux fallito: ", error)
                    })?;
                let result = mirror_usb_image_at_volume_root(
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
                validate_usb_image_copy_at_root(&source, &result.root)?;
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
            validate_usb_image(&source).map_err(|cause| {
                wrapped_validation_error("immagine USB sorgente non valida: ", cause)
            })?;
            let image_bytes = source_directory_bytes(&source)?;
            ensure_target_disjoint_from_config(config, &source, volume_root)?;
            let before =
                validate_linux_volume(config, volume_root, image_bytes).map_err(|error| {
                    wrapped_validation_error("preflight volume Linux fallito: ", error)
                })?;
            let result = mirror_usb_image_at_volume_root(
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
            validate_usb_image_copy_at_root(&source, &result.root)?;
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

/// Sincronizza gli artefatti di un'immagine USB nella radice di un volume,
/// preservando gli elementi non dimostrati dal manifest come SaniKey.
fn mirror_usb_image_at_volume_root(
    source: &Path,
    volume_root: &Path,
    context: &mut OperationContext<'_>,
    copy_mode: CopyMode,
    rsync: Option<PathBuf>,
) -> Result<UsbCopyResult, OperationError> {
    let source = fs::canonicalize(source)
        .map_err(|cause| filesystem_error("immagine sorgente non leggibile", source, cause))?;
    let root = fs::canonicalize(volume_root)
        .map_err(|cause| filesystem_error("volume USB non leggibile", volume_root, cause))?;
    if source == root || source.starts_with(&root) || root.starts_with(&source) {
        return Err(localized_usb_error(
            "sorgente e volume USB si sovrappongono",
            "usb.copy.source_destination_overlap",
            "sorgente e volume USB si sovrappongono",
            "la source et le volume USB se chevauchent",
            &[],
        ));
    }
    validate_usb_image(&source)
        .map_err(|cause| wrapped_validation_error("immagine USB sorgente non valida: ", cause))?;
    let mut source_tree = SourceTree::default();
    collect_source_tree(&source, &source, &mut source_tree)?;
    let source_files: HashSet<_> = source_tree.files.iter().cloned().collect();

    let manifest_name = PathBuf::from("SANIKEY-MANIFEST.json");
    let journal_name = PathBuf::from(".SANIKEY-COPY-JOURNAL.json");
    let old_manifest = root.join(&manifest_name);
    let journal_path = root.join(&journal_name);
    let mut journal = read_root_copy_journal(&journal_path)?;
    let mut owned = HashSet::new();
    let mut changed_owned_files = HashSet::new();
    if old_manifest.exists() {
        let metadata = fs::symlink_metadata(&old_manifest).map_err(|cause| {
            filesystem_error("manifest USB root non leggibile", &old_manifest, cause)
        })?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(localized_usb_error(
                "manifest USB root in collisione o non sicuro",
                "usb.copy.root_manifest_unverified",
                "manifest USB root in collisione o non sicuro",
                "manifest USB racine en collision ou non sûr",
                &[],
            ));
        }
        let bytes = fs::read(&old_manifest).map_err(|cause| {
            filesystem_error("manifest USB root non leggibile", &old_manifest, cause)
        })?;
        let manifest: Value = serde_json::from_slice(&bytes).map_err(|_| {
            localized_usb_error(
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "usb.copy.root_manifest_unverified",
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "manifest USB racine invérifiable ; aucun fichier ne sera supprimé",
                &[],
            )
        })?;
        let checksums = manifest["checksums"].as_object().ok_or_else(|| {
            localized_usb_error(
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "usb.copy.root_manifest_unverified",
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "manifest USB racine invérifiable ; aucun fichier ne sera supprimé",
                &[],
            )
        })?;
        if manifest["schema_version"].as_i64() != Some(1)
            || !manifest["patients"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
            || !manifest["copy_strategy"].is_string()
            || !manifest["exported_at"].is_string()
            || !manifest["sanikey_version"].is_string()
        {
            return Err(localized_usb_error(
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "usb.copy.root_manifest_unverified",
                "manifest USB root non verificabile; nessun file sarà rimosso",
                "manifest USB racine invérifiable ; aucun fichier ne sera supprimé",
                &[],
            ));
        }
        let mut patient_ids = HashSet::new();
        for patient in manifest["patients"].as_array().expect("lista verificata") {
            let id = patient["id"].as_str().ok_or_else(|| {
                localized_usb_error(
                    "manifest USB root contiene una persona non valida",
                    "usb.copy.root_manifest_unverified",
                    "manifest USB root contiene una persona non valida",
                    "le manifest USB racine contient une personne invalide",
                    &[],
                )
            })?;
            let mut components = Path::new(id).components();
            if !matches!(components.next(), Some(Component::Normal(_)))
                || components.next().is_some()
                || !patient_ids.insert(id)
            {
                return Err(localized_usb_error(
                    "manifest USB root contiene una persona non valida",
                    "usb.copy.root_manifest_unverified",
                    "manifest USB root contiene una persona non valida",
                    "le manifest USB racine contient une personne invalide",
                    &[],
                ));
            }
        }
        owned.insert(manifest_name.clone());
        for (relative, expected) in checksums {
            let relative_path = Path::new(relative);
            if relative.is_empty()
                || relative_path.is_absolute()
                || relative_path
                    .components()
                    .any(|component| !matches!(component, Component::Normal(_)))
            {
                return Err(localized_usb_error(
                    "manifest USB root contiene un path non sicuro",
                    "usb.copy.root_manifest_unverified",
                    "manifest USB root contiene un path non sicuro",
                    "le manifest USB racine contient un chemin non sûr",
                    &[],
                ));
            }
            let relative = relative_path.to_path_buf();
            let mut components = relative.components();
            let allowed = match (components.next(), components.next()) {
                (Some(Component::Normal(root)), None) => root == "index.html",
                (Some(Component::Normal(root)), Some(Component::Normal(_))) if root == "assets" => {
                    true
                }
                (Some(Component::Normal(root)), Some(Component::Normal(id)))
                    if root == "patients" =>
                {
                    id.to_str().is_some_and(|id| patient_ids.contains(id))
                        && components.next().is_some()
                }
                _ => false,
            };
            if !allowed {
                return Err(localized_usb_error(
                    "manifest USB root contiene un percorso non attribuibile a SaniKey",
                    "usb.copy.root_manifest_unverified",
                    "manifest USB root contiene un percorso non attribuibile a SaniKey",
                    "le manifest USB racine contient un chemin non attribuable à SaniKey",
                    &[],
                ));
            }
            ensure_no_symlink_components(&root, &relative)?;
            let path = root.join(&relative);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(cause) if cause.kind() == io::ErrorKind::NotFound => {
                    if source_files.contains(&relative) {
                        changed_owned_files.insert(relative.clone());
                    }
                    let mut parent = relative.parent();
                    while let Some(directory) = parent {
                        if directory.as_os_str().is_empty() {
                            break;
                        }
                        parent = directory.parent();
                    }
                    owned.insert(relative);
                    continue;
                }
                Err(cause) => {
                    return Err(filesystem_error(
                        "artefatto USB root dichiarato nel manifest non leggibile",
                        &path,
                        cause,
                    ));
                }
            };
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(localized_usb_error(
                    "manifest USB root non verificabile; nessun file sarà rimosso",
                    "usb.copy.root_manifest_unverified",
                    "manifest USB root non verificabile; nessun file sarà rimosso",
                    "manifest USB racine invérifiable ; aucun fichier ne sera supprimé",
                    &[],
                ));
            }
            let checksum_matches = expected
                .as_str()
                .is_some_and(|digest| sha256_file(&path).is_ok_and(|actual| actual == digest));
            if !checksum_matches {
                changed_owned_files.insert(relative.clone());
            }
            let mut parent = relative.parent();
            while let Some(directory) = parent {
                if directory.as_os_str().is_empty() {
                    break;
                }
                parent = directory.parent();
            }
            owned.insert(relative);
        }
    }

    if changed_owned_files
        .iter()
        .any(|path| !source_files.contains(path))
    {
        return Err(localized_usb_error(
            "un artefatto USB root dichiarato nel manifest è alterato e non esiste nella nuova immagine",
            "usb.copy.root_manifest_unverified",
            "un artefatto USB root dichiarato nel manifest è alterato e non esiste nella nuova immagine",
            "un artefact USB racine déclaré dans le manifest est modifié et absent de la nouvelle image",
            &[],
        ));
    }
    for (relative, expected) in &journal {
        if !source_files.contains(relative) || sha256_file(&source.join(relative))? != *expected {
            return Err(localized_usb_error(
                "journal USB root non corrispondente alla nuova immagine",
                "usb.copy.root_manifest_unverified",
                "journal USB root non corrispondente alla nuova immagine",
                "journal USB racine non correspondant à la nouvelle image",
                &[],
            ));
        }
    }
    for relative in &source_tree.directories {
        ensure_no_symlink_components(&root, relative)?;
        let destination = root.join(relative);
        if let Ok(metadata) = fs::symlink_metadata(&destination)
            && (metadata.file_type().is_symlink() || !metadata.is_dir())
        {
            return Err(localized_usb_error(
                "collisione con un elemento estraneo al manifest USB",
                "usb.copy.root_entry_collision",
                "collisione con un elemento estraneo al manifest USB",
                "collision avec un élément étranger au manifest USB",
                &[],
            ));
        }
    }
    for relative in &source_tree.files {
        ensure_no_symlink_components(&root, relative)?;
        let destination = root.join(relative);
        if let Ok(metadata) = fs::symlink_metadata(&destination) {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(localized_usb_error(
                    "collisione con un elemento estraneo al manifest USB",
                    "usb.copy.root_entry_collision",
                    "collisione con un elemento estraneo al manifest USB",
                    "collision avec un élément étranger au manifest USB",
                    &[],
                ));
            }
            let source_digest = sha256_file(&source.join(relative))?;
            if !owned.contains(relative)
                && (journal.get(relative) != Some(&source_digest)
                    || sha256_file(&destination)? != source_digest)
            {
                return Err(localized_usb_error(
                    "collisione con un elemento estraneo al manifest USB",
                    "usb.copy.root_entry_collision",
                    "collisione con un elemento estraneo al manifest USB",
                    "collision avec un élément étranger au manifest USB",
                    &[],
                ));
            }
        }
    }

    if context.is_cancelled() {
        return Ok(empty_result(root));
    }
    for relative in source_tree
        .files
        .iter()
        .filter(|path| **path != manifest_name)
    {
        if owned.contains(relative) || journal.contains_key(relative) {
            continue;
        }
        let destination = root.join(relative);
        if fs::symlink_metadata(&destination).is_err() {
            journal.insert(relative.clone(), sha256_file(&source.join(relative))?);
        }
    }
    if !journal.is_empty() {
        write_root_copy_journal(&journal_path, &journal)?;
    }
    let mut result = empty_result(root.clone());
    context.set_phase(OperationPhase::Processing);
    let ordered_files = source_tree
        .files
        .iter()
        .filter(|path| **path != manifest_name)
        .collect::<Vec<_>>();
    for (index, relative) in ordered_files.iter().enumerate() {
        if context.is_cancelled() {
            return Ok(result);
        }
        let source_file = source.join(relative);
        let digest = sha256_file(&source_file)?;
        #[cfg(target_os = "linux")]
        {
            let rsync = if copy_mode == CopyMode::RsyncPreferred {
                rsync.as_deref()
            } else {
                None
            };
            result.bytes_copied +=
                copy_file_atomically_at_root(&source_file, &root, relative, &digest, rsync)?;
        }
        #[cfg(not(target_os = "linux"))]
        {
            let target_file = root.join(relative);
            if let Some(parent) = target_file.parent() {
                fs::create_dir_all(parent).map_err(|cause| {
                    filesystem_error("impossibile creare una directory USB", parent, cause)
                })?;
            }
            result.bytes_copied += copy_file_atomically(&source_file, &target_file, &digest)?;
        }
        result.copied_files += 1;
        context.report_progress((index + 1) as u64, Some(source_tree.files.len() as u64));
    }
    if context.is_cancelled() {
        return Ok(result);
    }

    for relative in owned
        .iter()
        .filter(|path| !source_files.contains(*path) && !changed_owned_files.contains(*path))
    {
        ensure_no_symlink_components(&root, relative)?;
        let path = root.join(relative);
        if path.is_file() {
            fs::remove_file(&path).map_err(|cause| {
                filesystem_error(
                    "impossibile rimuovere un artefatto USB obsoleto",
                    &path,
                    cause,
                )
            })?;
            result.removed_files += 1;
        }
    }
    let source_manifest = source.join(&manifest_name);
    let source_manifest_digest = sha256_file(&source_manifest)?;
    result.bytes_copied += copy_file_atomically(
        &source_manifest,
        &root.join(&manifest_name),
        &source_manifest_digest,
    )?;
    result.copied_files += 1;
    if journal_path.exists() {
        fs::remove_file(&journal_path).map_err(|cause| {
            filesystem_error(
                "impossibile rimuovere journal USB completato",
                &journal_path,
                cause,
            )
        })?;
    }
    let legacy = root.join("SaniKey");
    if let Ok(()) = validate_usb_image(&legacy) {
        let mut legacy_tree = SourceTree::default();
        collect_source_tree(&legacy, &legacy, &mut legacy_tree)?;
        let mut expected_directories = HashSet::new();
        for file in &legacy_tree.files {
            let mut parent = file.parent();
            while let Some(directory) = parent {
                if directory.as_os_str().is_empty() {
                    break;
                }
                expected_directories.insert(directory.to_path_buf());
                parent = directory.parent();
            }
        }
        if legacy_tree
            .directories
            .iter()
            .any(|path| !expected_directories.contains(path))
        {
            return Ok(result);
        }
        fs::remove_dir_all(&legacy).map_err(|cause| {
            filesystem_error(
                "impossibile rimuovere la vecchia immagine SaniKey",
                &legacy,
                cause,
            )
        })?;
    }
    Ok(result)
}

fn read_root_copy_journal(path: &Path) -> Result<HashMap<PathBuf, String>, OperationError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => {
            return Err(filesystem_error(
                "journal USB root non leggibile",
                path,
                error,
            ));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(localized_usb_error(
            "journal USB root non sicuro",
            "usb.copy.root_manifest_unverified",
            "journal USB root non sicuro",
            "journal USB racine non sûr",
            &[],
        ));
    }
    let bytes = fs::read(path)
        .map_err(|error| filesystem_error("journal USB root non leggibile", path, error))?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
        localized_usb_error(
            "journal USB root non verificabile",
            "usb.copy.root_manifest_unverified",
            "journal USB root non verificabile",
            "journal USB racine invérifiable",
            &[],
        )
    })?;
    let files = value["files"]
        .as_object()
        .filter(|_| value["schema_version"].as_i64() == Some(1))
        .ok_or_else(|| {
            localized_usb_error(
                "journal USB root non verificabile",
                "usb.copy.root_manifest_unverified",
                "journal USB root non verificabile",
                "journal USB racine invérifiable",
                &[],
            )
        })?;
    let mut journal = HashMap::new();
    for (relative, digest) in files {
        let relative_path = Path::new(relative);
        if relative.is_empty()
            || relative_path.is_absolute()
            || relative_path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(localized_usb_error(
                "journal USB root contiene un path non sicuro",
                "usb.copy.root_manifest_unverified",
                "journal USB root contiene un path non sicuro",
                "journal USB racine contient un chemin non sûr",
                &[],
            ));
        }
        let digest = digest.as_str().ok_or_else(|| {
            localized_usb_error(
                "journal USB root non verificabile",
                "usb.copy.root_manifest_unverified",
                "journal USB root non verificabile",
                "journal USB racine invérifiable",
                &[],
            )
        })?;
        journal.insert(relative_path.to_path_buf(), digest.to_owned());
    }
    Ok(journal)
}

fn write_root_copy_journal(
    path: &Path,
    files: &HashMap<PathBuf, String>,
) -> Result<(), OperationError> {
    let serialized = serde_json::to_vec(&json!({"schema_version": 1, "files": files.iter().map(|(path, digest)| (path.to_string_lossy(), digest)).collect::<HashMap<_, _>>() }))
        .map_err(|error| filesystem_error("serializzazione journal USB root fallita", path, io::Error::other(error)))?;
    let parent = path.parent().expect("journal root ha un parent");
    let temp = parent.join(format!(
        ".sanikey-copy-journal-{}.tmp",
        NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(&serialized)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        Ok::<(), io::Error>(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(filesystem_error(
            "scrittura journal USB root fallita",
            path,
            error,
        ));
    }
    Ok(())
}

fn ensure_no_symlink_components(root: &Path, relative: &Path) -> Result<(), OperationError> {
    let mut current = root.to_path_buf();
    let components = relative.components().collect::<Vec<_>>();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(name) = component else {
            return Err(localized_usb_error(
                "manifest USB root contiene un path non sicuro",
                "usb.copy.root_manifest_unverified",
                "manifest USB root contiene un path non sicuro",
                "le manifest USB racine contient un chemin non sûr",
                &[],
            ));
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(localized_usb_error(
                    "link simbolico in un percorso USB dichiarato dal manifest",
                    "usb.copy.root_manifest_unverified",
                    "link simbolico in un percorso USB dichiarato dal manifest",
                    "lien symbolique dans un chemin USB déclaré par le manifest",
                    &[],
                ));
            }
            Ok(metadata) if index + 1 < components.len() && !metadata.is_dir() => {
                return Err(localized_usb_error(
                    "un componente del percorso USB non è una directory",
                    "usb.copy.root_manifest_unverified",
                    "un componente del percorso USB non è una directory",
                    "un composant du chemin USB n’est pas un répertoire",
                    &[],
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => {
                return Err(filesystem_error(
                    "percorso USB dichiarato nel manifest non leggibile",
                    &current,
                    error,
                ));
            }
        }
    }
    Ok(())
}

fn validate_usb_image_copy_at_root(source: &Path, root: &Path) -> Result<(), OperationError> {
    validate_usb_image(source)
        .map_err(|cause| wrapped_validation_error("immagine USB sorgente non valida: ", cause))?;
    let mut files = SourceTree::default();
    collect_source_tree(source, source, &mut files)?;
    for relative in files.files {
        let expected = sha256_file(&source.join(&relative))?;
        let destination = root.join(&relative);
        if !fs::symlink_metadata(&destination)
            .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
            || !sha256_file(&destination).is_ok_and(|actual| actual == expected)
        {
            return Err(localized_usb_error(
                "la copia USB alla radice non supera la verifica SHA-256",
                "usb.copy.root_post_copy_verification_failed",
                "la copia USB alla radice non supera la verifica SHA-256",
                "la copie USB à la racine échoue à la vérification SHA-256",
                &[],
            ));
        }
    }
    Ok(())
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
                return match run_rsync_mirror(
                    rsync,
                    &source,
                    &target,
                    &source_tree,
                    &target_tree,
                    context,
                )? {
                    Some(result) => Ok(result),
                    None => Ok(empty_result(target)),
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
            for (index, relative) in source_tree.files.iter().enumerate() {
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
fn run_rsync_mirror(
    executable: &Path,
    source: &Path,
    target: &Path,
    source_tree: &SourceTree,
    target_tree: &TargetTree,
    context: &mut OperationContext<'_>,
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
            for relative in &source_tree.files {
                let path = source.join(relative);
                source_digests.insert(relative.clone(), sha256_file(&path)?);
                let size = fs::metadata(&path)
                    .map_err(|cause| filesystem_error("file immagine non leggibile", &path, cause))?
                    .len();
                source_sizes.insert(relative.clone(), size);
            }
            let mut target_digests = std::collections::BTreeMap::new();
            for relative in &target_tree.files {
                let path = target.join(relative);
                target_digests.insert(relative.clone(), sha256_file(&path)?);
            }

            let mut source_contents = source.as_os_str().to_os_string();
            source_contents.push("/");
            let mut target_contents = target.as_os_str().to_os_string();
            target_contents.push("/");
            let arguments = [
                "-a".into(),
                "--delete".into(),
                "--checksum".into(),
                "--".into(),
                source_contents,
                target_contents,
            ];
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
                                "destination": "null",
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
            let spawn_result = Command::new(executable)
                .args(&arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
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
            let status = loop {
                if context.is_cancelled() {
                    let kill_result = child.kill();
                    let wait_result = child.wait();
                    if let Some(trace) = trace_process {
                        let _ = trace.finish(TraceValue::Data(json!({
                            "state": "cancelled",
                            "kill_succeeded": kill_result.is_ok(),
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
                        let _ = child.kill();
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
            let expected_files: HashSet<_> = source_tree.files.iter().collect();
            let actual_files: HashSet<_> = actual_target.files.iter().collect();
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
            for relative in &source_tree.files {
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
            }
            result.removed_files = target_tree
                .files
                .iter()
                .filter(|relative| !expected_files.contains(relative))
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

/// Copia un file relativo alla root usando directory handle che non seguono
/// symlink. Le sostituzioni atomiche restano limitate alla directory aperta,
/// anche se un parent viene rinominato mentre l'operazione è in corso.
/// L'entry finale può ancora essere sostituita da un writer concorrente prima
/// del rename: il chiamante richiede accesso cooperativo al volume.
#[cfg(target_os = "linux")]
fn copy_file_atomically_at_root(
    source: &Path,
    root: &Path,
    relative: &Path,
    expected_digest: &str,
    rsync: Option<&Path>,
) -> Result<u64, OperationError> {
    let trace = trace_current(
        LogComponent::Core,
        "usb_copy::copy_file_atomically_at_root",
        || {
            vec![
                TraceField::new("source", TraceValue::path(source)),
                TraceField::new("root", TraceValue::path(root)),
                TraceField::new("relative", TraceValue::path(relative)),
            ]
        },
    );
    let result = (|| {
        let display_path = root.join(relative);
        let parts = relative.components().collect::<Vec<_>>();
        let Some(Component::Normal(filename)) = parts.last().copied() else {
            return Err(localized_usb_error(
                "percorso file USB non valido",
                "usb.copy.root_entry_collision",
                "percorso file USB non valido",
                "chemin de fichier USB invalide",
                &[],
            ));
        };
        if parts[..parts.len() - 1]
            .iter()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(localized_usb_error(
                "percorso file USB non valido",
                "usb.copy.root_entry_collision",
                "percorso file USB non valido",
                "chemin de fichier USB invalide",
                &[],
            ));
        }
        let root_fd = open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|error| {
            filesystem_error("volume USB non leggibile", root, io::Error::from(error))
        })?;
        let mut parent = root_fd;
        for component in &parts[..parts.len() - 1] {
            let Component::Normal(name) = component else {
                unreachable!()
            };
            let child = match openat(
                &parent,
                *name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            ) {
                Ok(child) => child,
                Err(error) if error == rustix::io::Errno::NOENT => {
                    match mkdirat(&parent, *name, Mode::from_raw_mode(0o755)) {
                        Ok(()) => {}
                        Err(error) if error == rustix::io::Errno::EXIST => {}
                        Err(error) => {
                            return Err(filesystem_error(
                                "impossibile creare una directory USB",
                                &display_path,
                                io::Error::from(error),
                            ));
                        }
                    }
                    openat(
                        &parent,
                        *name,
                        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                        Mode::empty(),
                    )
                    .map_err(|error| {
                        filesystem_error(
                            "directory USB non sicura o non leggibile",
                            &display_path,
                            io::Error::from(error),
                        )
                    })?
                }
                Err(error) => {
                    return Err(filesystem_error(
                        "directory USB non sicura o non leggibile",
                        &display_path,
                        io::Error::from(error),
                    ));
                }
            };
            parent = child;
        }

        let name = filename.to_string_lossy();
        let (temporary, output) = loop {
            let candidate = format!(
                ".{name}.sanikey-{}-{}",
                std::process::id(),
                NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
            );
            match openat(
                &parent,
                candidate.as_str(),
                OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::from_raw_mode(0o666),
            ) {
                Ok(fd) => {
                    break (candidate, File::from(fd));
                }
                Err(error) if error == rustix::io::Errno::EXIST => continue,
                Err(error) => {
                    return Err(filesystem_error(
                        "impossibile creare il file temporaneo di copia",
                        &display_path,
                        io::Error::from(error),
                    ));
                }
            }
        };
        drop(output);
        let temporary_path = root
            .join(relative.parent().unwrap_or_else(|| Path::new("")))
            .join(&temporary);
        let rsync_copied = rsync.is_some_and(|executable| {
            Command::new(executable)
                .arg("--archive")
                .arg("--ignore-times")
                .arg("--")
                .arg(source)
                .arg(&temporary_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
                && sha256_file(&temporary_path).is_ok_and(|actual| actual == expected_digest)
        });
        let copied = if rsync_copied {
            fs::metadata(source)
                .map(|metadata| metadata.len())
                .map_err(|error| filesystem_error("file sorgente non leggibile", source, error))
        } else {
            let fd = openat(
                &parent,
                temporary.as_str(),
                OFlags::RDWR | OFlags::CREATE | OFlags::TRUNC | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::from_raw_mode(0o666),
            )
            .map_err(|error| {
                filesystem_error(
                    "file temporaneo non scrivibile",
                    &display_path,
                    io::Error::from(error),
                )
            })?;
            let mut output = File::from(fd);
            (|| {
                let mut input = File::open(source).map_err(|error| {
                    filesystem_error("file sorgente non leggibile", source, error)
                })?;
                let bytes = io::copy(&mut input, &mut output)
                    .map_err(|error| filesystem_error("copia file non riuscita", source, error))?;
                output.flush().map_err(|error| {
                    filesystem_error(
                        "scrittura file temporaneo non riuscita",
                        &display_path,
                        error,
                    )
                })?;
                output.seek(io::SeekFrom::Start(0)).map_err(|error| {
                    filesystem_error("file temporaneo non rileggibile", &display_path, error)
                })?;
                let mut hasher = Sha256::new();
                let mut buffer = [0_u8; 64 * 1024];
                loop {
                    let count = output.read(&mut buffer).map_err(|error| {
                        filesystem_error("file temporaneo non leggibile", &display_path, error)
                    })?;
                    if count == 0 {
                        break;
                    }
                    hasher.update(&buffer[..count]);
                }
                if format!("{:x}", hasher.finalize()) != expected_digest {
                    return Err(localized_usb_error(
                        "checksum diverso dopo la copia del file USB",
                        "usb.copy.checksum_differs_after_copy",
                        "checksum diverso dopo la copia del file USB",
                        "somme de contrôle différente après copie du fichier USB",
                        &[],
                    ));
                }
                Ok(bytes)
            })()
        };
        let bytes = match copied {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = unlinkat(&parent, temporary.as_str(), AtFlags::empty());
                return Err(error);
            }
        };
        if let Some(trace) = trace_current(
            LogComponent::Core,
            "usb_copy::root_file_copy_strategy",
            || {
                vec![TraceField::new(
                    "requested_strategy",
                    TraceValue::data(if rsync.is_some() {
                        "rsync_preferred"
                    } else {
                        "portable"
                    }),
                )]
            },
        ) {
            let _ = trace.finish(TraceValue::Data(json!({
                "effective_strategy": if rsync_copied {
                    "rsync_staged_atomic"
                } else {
                    "portable_atomic_dirfd"
                },
            })));
        }
        if let Err(error) = renameat(&parent, temporary.as_str(), &parent, filename) {
            let _ = unlinkat(&parent, temporary.as_str(), AtFlags::empty());
            return Err(filesystem_error(
                "impossibile finalizzare il file copiato",
                &display_path,
                io::Error::from(error),
            ));
        }
        Ok(bytes)
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({"result": result.is_ok()})));
    }
    result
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
