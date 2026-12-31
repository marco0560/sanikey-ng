//! Interfaccia desktop SaniKey per importare un profilo e scegliere persone e cartelle.

mod config_editor;
#[cfg(test)]
mod config_editor_ui_tests;
#[cfg(target_os = "linux")]
mod format_dialog;
mod guide;
mod guided_dotted;
mod guided_inline;
mod guided_removal;
mod launch;
mod main_i18n;
mod presentation;
mod session_snapshot;
mod settings;
mod typography;
mod visual_style;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(target_os = "linux")]
static NEXT_USB_IMAGE: AtomicUsize = AtomicUsize::new(0);

use eframe::egui::{self, Key, Modifiers};
use presentation::{Classification, PresentedText};
#[cfg(test)]
use sanikey_core::aifa::LeafletDownloadFailure;
use sanikey_core::aifa::{
    AifaCandidate, AifaCandidateSearch, ConfirmedReferenceDecision,
    LocalizedLeafletDownloadFailure, confirm_aifa_candidate, leaflet_download_dates,
    local_leaflet_documents, lookup_aifa_candidate_search_localized, medication_fingerprint,
    probe_leaflet_documents_localized, update_confirmed_reference,
};
#[cfg(test)]
use sanikey_core::build::build_patient;
use sanikey_core::build::{BuildOptions, PatientBuildResult, build_patient_with_progress};
use sanikey_core::config::{AccountsConfig, AccountsProfile, PersonConfig};
use sanikey_core::inventory::{find_duplicate_documents, scan_document_inventory_with_progress};
#[cfg(target_os = "linux")]
use sanikey_core::linux_volume::{LinuxVolumeInfo, inspect_linux_volume};
use sanikey_core::logging::{
    Activity, Component, DisplayControl, DisplayPart, FailureCategory, Level, NativeDialog,
    Operation, Outcome, ProgressPhase, Session, TraceField, TraceLink, TraceOmission, TraceValue,
    default_log_directory, trace_current, trace_sensitive_text,
};
use sanikey_core::metadata::{
    CuratedMetadata, Medication, MedicationLeaflet, MedicationLeafletExclusion, load_aifa_metadata,
    prepare_people_metadata, prepare_people_metadata_with_observation_exclusions,
};
use sanikey_core::observation_imports::import_observations;
#[cfg(target_os = "linux")]
use sanikey_core::operation::OperationOutcome;
use sanikey_core::operation::{
    CancellationToken, LocalizedMessage, OperationError, OperationEvent, OperationLocale,
    OperationMessageId, OperationPhase, run_operation_with_trace_result,
};
#[cfg(target_os = "linux")]
use sanikey_core::usb_copy::{
    UsbCopyResult, UsbCopyStrategy,
    mirror_validated_usb_image_on_linux_volume_with_strategy_and_progress,
};
use sanikey_core::usb_image::UsbImageResult;
#[cfg(target_os = "linux")]
use sanikey_core::usb_image::assemble_usb_image_with_progress;

// The same classified value is passed to the widget and the capture sink.
macro_rules! presented {
    ($app:ident, $control:expr, $classification:expr, $value:expr) => {{
        let value = ($value).to_string();
        let value = main_i18n::presented_value(&value, $classification == Classification::Public);
        let presented = PresentedText::new(&value, $classification);
        presented
            .capture($app.log_session.as_ref(), &mut $app.log_failure, $control)
            .to_owned()
    }};
}

macro_rules! trace_desktop_call {
    ($function:literal, fields [$($name:literal => $value:expr),* $(,)?], output $output:expr, $body:expr) => {{
        let trace = trace_current(Component::Desktop, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let result = run_desktop_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish(($output)(&result));
        }
        result
    }};
    ($function:literal, fields [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        trace_desktop_call!($function, fields [$($name => $value),*], output trace_desktop_debug, $body)
    };
}

mod observation_review;

fn run_desktop_body<R>(body: impl FnOnce() -> R) -> R {
    let trace = trace_current(Component::Desktop, "desktop::run_desktop_body", || {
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

fn trace_desktop_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_debug", fields [
        "format" => TraceValue::data("rust_debug"),
        "value" => trace_desktop_text(&format!("{value:#?}")),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::record(&[
            TraceField::new("format", TraceValue::data("rust_debug")),
            TraceField::new("value", trace_desktop_text(&format!("{value:#?}"))),
        ])
    })
}

fn trace_desktop_path(path: &Path) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_path", fields [
        "path" => TraceValue::path(path),
    ], output |result: &TraceValue| result.clone(), || TraceValue::path(path))
}

fn trace_desktop_text(value: &str) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_text", fields [
        "text" => trace_sensitive_text(value),
    ], output |result: &TraceValue| result.clone(), || trace_sensitive_text(value))
}

fn trace_egui_boundary() -> TraceValue {
    trace_desktop_call!("desktop::trace_egui_boundary", fields [], output |result: &TraceValue| result.clone(), || {
        TraceValue::Omitted(TraceOmission::ExternalComponent)
    })
}

fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    trace_desktop_call!("desktop::trace_person_paths", fields [
        "person_id" => trace_desktop_text(&person.id),
        "source_documents" => TraceValue::path(&person.source_documents),
        "metadata_directory" => TraceValue::path(&person.metadata_directory),
        "local_build" => TraceValue::path(&person.local_build),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::record(&[
            TraceField::new("id", trace_desktop_text(&person.id)),
            TraceField::new(
                "source_documents",
                trace_desktop_path(&person.source_documents),
            ),
            TraceField::new(
                "metadata_directory",
                trace_desktop_path(&person.metadata_directory),
            ),
            TraceField::new("local_build", trace_desktop_path(&person.local_build)),
        ])
    })
}

fn trace_people(people: &[PersonConfig]) -> TraceValue {
    trace_desktop_call!("desktop::trace_people", fields [
        "count" => TraceValue::data(people.len()),
        "details" => trace_desktop_debug(people),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::record(&[
            TraceField::new("count", TraceValue::data(people.len())),
            TraceField::new(
                "details",
                TraceValue::data(
                    people
                        .iter()
                        .map(|person| {
                            TraceValue::record(&[
                                TraceField::new("person", trace_desktop_debug(person)),
                                TraceField::new("native_paths", trace_person_paths(person)),
                            ])
                            .to_json()
                        })
                        .collect::<Vec<_>>(),
                ),
            ),
        ])
    })
}

fn trace_selections(selections: &[PersonSelection]) -> TraceValue {
    trace_desktop_call!("desktop::trace_selections", fields [
        "selections" => trace_desktop_debug(selections),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::data(
            selections
                .iter()
                .map(|selection| {
                    TraceValue::record(&[
                        TraceField::new("selected", TraceValue::data(selection.selected)),
                        TraceField::new(
                            "source_documents",
                            trace_desktop_path(&selection.source_documents),
                        ),
                        TraceField::new(
                            "metadata_directory",
                            trace_desktop_path(&selection.metadata_directory),
                        ),
                        TraceField::new("local_build", trace_desktop_path(&selection.local_build)),
                    ])
                    .to_json()
                })
                .collect::<Vec<_>>(),
        )
    })
}

fn trace_config_paths(config: &AccountsConfig) -> TraceValue {
    trace_desktop_call!("desktop::trace_config_paths", fields [
        "config_path" => TraceValue::path(&config.path),
        "people" => TraceValue::data(config.people.len()),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::record(&[
            TraceField::new("config_path", trace_desktop_path(&config.path)),
            TraceField::new("people", trace_people(&config.people)),
        ])
    })
}

fn trace_optional_config(config: &Option<AccountsConfig>) -> TraceValue {
    trace_desktop_call!("desktop::trace_optional_config", fields [
        "present" => TraceValue::data(config.is_some()),
        "config" => config.as_ref().map_or(TraceValue::data(()), trace_desktop_debug),
    ], output |result: &TraceValue| result.clone(), || {
        config.as_ref().map_or(TraceValue::data(()), |config| {
            TraceValue::record(&[
                TraceField::new("config", trace_desktop_debug(config)),
                TraceField::new("native_paths", trace_config_paths(config)),
            ])
        })
    })
}

fn trace_path_result(result: &Path) -> TraceValue {
    trace_desktop_call!("desktop::trace_path_result", fields [
        "path" => TraceValue::path(result),
    ], output |value: &TraceValue| value.clone(), || trace_desktop_path(result))
}

fn trace_selection_result(result: &PersonSelection) -> TraceValue {
    trace_desktop_call!("desktop::trace_selection_result", fields [
        "selection" => trace_desktop_debug(result),
    ], output |value: &TraceValue| value.clone(), || {
        TraceValue::record(&[
            TraceField::new("selected", TraceValue::data(result.selected)),
            TraceField::new(
                "source_documents",
                trace_desktop_path(&result.source_documents),
            ),
            TraceField::new(
                "metadata_directory",
                trace_desktop_path(&result.metadata_directory),
            ),
            TraceField::new("local_build", trace_desktop_path(&result.local_build)),
        ])
    })
}

fn trace_review_result(result: &Result<ReviewSummary, OperationError>) -> TraceValue {
    trace_desktop_call!("desktop::trace_review_result", fields [
        "result" => result.as_ref().map_or_else(
            |error| error.trace_message_projection(),
            trace_desktop_debug,
        ),
    ], output |value: &TraceValue| value.clone(), || {
    TraceValue::record(&[
        TraceField::new(
            "state",
            TraceValue::data(if result.is_ok() { "complete" } else { "error" }),
        ),
        TraceField::new(
            "value",
            result.as_ref().map_or_else(
                |error| error.trace_message_projection(),
                trace_desktop_debug,
            ),
        ),
        TraceField::new(
            "error_code",
            result.as_ref().err().map_or(TraceValue::data(()), |error| {
                TraceValue::data(error.code().as_str())
            }),
        ),
        TraceField::new(
            "duplicate_sha256",
            TraceValue::data(result.as_ref().ok().map(|summary| summary.duplicate_groups.iter().map(|(_, digest, _)| digest.clone()).collect::<Vec<_>>()).unwrap_or_default()),
        ),
        TraceField::new(
            "duplicate_paths",
            result
                .as_ref()
                .ok()
                .map_or(TraceValue::data(()), |summary| {
                    TraceValue::data(
                        summary
                            .duplicate_groups
                            .iter()
                            .map(|(_, _, paths)| {
                                TraceValue::data(
                                    paths
                                        .iter()
                                        .map(|path| trace_desktop_path(path).to_json())
                                        .collect::<Vec<_>>(),
                                )
                                .to_json()
                            })
                            .collect::<Vec<_>>(),
                    )
                }),
        ),
    ])
    })
}

fn trace_aifa_people_result(
    result: &Result<Vec<AifaPersonReview>, LocalizedOperationErrors>,
) -> TraceValue {
    let value = result
        .as_ref()
        .map_or_else(|errors| errors.trace_projection(), trace_desktop_debug);
    trace_desktop_call!("desktop::trace_aifa_people_result", fields [
        "result" => value.clone(),
    ], output |value: &TraceValue| value.clone(), || {
    TraceValue::record(&[
        TraceField::new(
            "state",
            TraceValue::data(if result.is_ok() { "complete" } else { "error" }),
        ),
        TraceField::new("value", value),
        TraceField::new(
            "metadata_directories",
            result.as_ref().ok().map_or(TraceValue::data(()), |people| {
                TraceValue::data(
                    people
                        .iter()
                        .map(|person| trace_desktop_path(&person.metadata_directory).to_json())
                        .collect::<Vec<_>>(),
                )
            }),
        ),
    ])
    })
}

fn trace_desktop_texts(values: &[String]) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_texts", fields [
        "values" => TraceValue::data(values.iter().map(|value| trace_sensitive_text(value).to_json()).collect::<Vec<_>>()),
    ], output |result: &TraceValue| result.clone(), || {
    TraceValue::data(
        values
            .iter()
            .map(|value| trace_desktop_text(value).to_json())
            .collect::<Vec<_>>(),
    )
    })
}

fn trace_build_result(result: &PatientBuildResult) -> TraceValue {
    trace_desktop_call!("desktop::trace_build_result", fields [
        "result" => trace_desktop_debug(result),
    ], output |value: &TraceValue| value.clone(), || {
    TraceValue::record(&[
        TraceField::new("patient_id", trace_desktop_text(&result.patient_id)),
        TraceField::new("build_root", trace_desktop_path(&result.build_root)),
        TraceField::new(
            "counts",
            TraceValue::record(&[
                TraceField::new("documents", TraceValue::data(result.counts.documents)),
                TraceField::new(
                    "derived_documents",
                    TraceValue::data(result.counts.derived_documents),
                ),
                TraceField::new(
                    "dicom_instances",
                    TraceValue::data(result.counts.dicom_instances),
                ),
                TraceField::new(
                    "total_records",
                    TraceValue::data(result.counts.total_records),
                ),
                TraceField::new(
                    "extracted_documents",
                    TraceValue::data(result.counts.extracted_documents),
                ),
                TraceField::new(
                    "cached_documents",
                    TraceValue::data(result.counts.cached_documents),
                ),
            ]),
        ),
        TraceField::new("duplicates", TraceValue::data(result.duplicates)),
        TraceField::new("warnings", TraceValue::data(result.warnings)),
        TraceField::new(
            "warning_messages",
            trace_desktop_texts(&result.warning_messages),
        ),
        TraceField::new("database", trace_desktop_path(&result.database)),
        TraceField::new("manifest", trace_desktop_path(&result.manifest)),
        TraceField::new("checksums", trace_desktop_path(&result.checksums)),
        TraceField::new("report", trace_desktop_path(&result.report)),
    ])
    })
}

fn trace_aifa_candidate(candidate: &AifaCandidate) -> TraceValue {
    trace_desktop_call!("desktop::trace_aifa_candidate", fields [
        "candidate" => trace_desktop_debug(candidate),
    ], output |value: &TraceValue| value.clone(), || {
    TraceValue::record(&[
        TraceField::new("title", trace_desktop_text(&candidate.title)),
        TraceField::new("codice_sis", trace_desktop_text(&candidate.codice_sis)),
        TraceField::new("aic6", trace_desktop_text(&candidate.aic6)),
        TraceField::new(
            "active_ingredients",
            TraceValue::data(
                candidate
                    .active_ingredients
                    .iter()
                    .map(|value| trace_desktop_text(value).to_json())
                    .collect::<Vec<_>>(),
            ),
        ),
        TraceField::new(
            "form",
            candidate
                .form
                .as_deref()
                .map_or(TraceValue::data(()), trace_desktop_text),
        ),
        TraceField::new(
            "strength",
            candidate
                .strength
                .as_deref()
                .map_or(TraceValue::data(()), trace_desktop_text),
        ),
        TraceField::new(
            "company",
            candidate
                .company
                .as_deref()
                .map_or(TraceValue::data(()), trace_desktop_text),
        ),
        TraceField::new(
            "atc",
            TraceValue::data(
                candidate
                    .atc
                    .iter()
                    .map(|value| trace_desktop_text(value).to_json())
                    .collect::<Vec<_>>(),
            ),
        ),
        TraceField::new(
            "routes",
            TraceValue::data(
                candidate
                    .routes
                    .iter()
                    .map(|value| trace_desktop_text(value).to_json())
                    .collect::<Vec<_>>(),
            ),
        ),
        TraceField::new(
            "packages",
            TraceValue::data(
                candidate
                    .packages
                    .iter()
                    .map(|value| trace_desktop_text(value).to_json())
                    .collect::<Vec<_>>(),
            ),
        ),
        TraceField::new(
            "mismatches",
            TraceValue::data(
                candidate
                    .mismatches
                    .iter()
                    .map(|value| trace_desktop_text(value).to_json())
                    .collect::<Vec<_>>(),
            ),
        ),
    ])
    })
}

fn trace_aifa_candidates(candidates: &[AifaCandidate]) -> TraceValue {
    trace_desktop_call!("desktop::trace_aifa_candidates", fields [
        "count" => TraceValue::data(candidates.len()),
    ], output |result: &TraceValue| result.clone(), || {
    TraceValue::data(
        candidates
            .iter()
            .map(|candidate| trace_aifa_candidate(candidate).to_json())
            .collect::<Vec<_>>(),
    )
    })
}

fn trace_aifa_search(search: &AifaCandidateSearch) -> TraceValue {
    trace_desktop_call!("desktop::trace_aifa_search", fields [
        "exact_count" => TraceValue::data(search.exact.len()),
        "review_count" => TraceValue::data(search.review.len()),
        "all_candidates_count" => TraceValue::data(search.all_candidates.len()),
    ], output |result: &TraceValue| result.clone(), || {
    TraceValue::record(&[
        TraceField::new("exact", trace_aifa_candidates(&search.exact)),
        TraceField::new("review", trace_aifa_candidates(&search.review)),
        TraceField::new(
            "all_candidates",
            trace_aifa_candidates(&search.all_candidates),
        ),
    ])
    })
}

fn trace_operation_event(event: &OperationEvent) -> TraceValue {
    trace_desktop_call!("desktop::trace_operation_event", fields [
        "kind" => TraceValue::data(match event {
            OperationEvent::Started { .. } => "started",
            OperationEvent::Progress { .. } => "progress",
            OperationEvent::Succeeded => "succeeded",
            OperationEvent::Failed(_) => "failed",
            OperationEvent::Cancelled => "cancelled",
        }),
    ], output |result: &TraceValue| result.clone(), || match event {
        OperationEvent::Started { operation } => TraceValue::record(&[
            TraceField::new("kind", TraceValue::data("started")),
            TraceField::new("operation", trace_desktop_text(operation)),
        ]),
        OperationEvent::Progress {
            phase,
            completed,
            total,
        } => TraceValue::record(&[
            TraceField::new("kind", TraceValue::data("progress")),
            TraceField::new(
                "phase",
                TraceValue::data(match phase {
                    OperationPhase::Preparing => "preparing",
                    OperationPhase::Processing => "processing",
                    OperationPhase::Finalizing => "finalizing",
                }),
            ),
            TraceField::new("completed", TraceValue::data(*completed)),
            TraceField::new(
                "total",
                total.map_or(TraceValue::data(()), TraceValue::data),
            ),
        ]),
        OperationEvent::Succeeded => {
            TraceValue::record(&[TraceField::new("kind", TraceValue::data("succeeded"))])
        }
        OperationEvent::Failed(error) => TraceValue::record(&[
            TraceField::new("kind", TraceValue::data("failed")),
            TraceField::new("error_code", TraceValue::data(error.code().as_str())),
            TraceField::new("error_message", error.trace_message_projection()),
        ]),
        OperationEvent::Cancelled => {
            TraceValue::record(&[TraceField::new("kind", TraceValue::data("cancelled"))])
        }
    })
}

fn trace_desktop_event(event: &DesktopEvent) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_event", fields [
        "kind" => TraceValue::data(match event {
            DesktopEvent::Preflight(_) => "preflight",
            DesktopEvent::ObservationsImported(_) => "observations_imported",
            DesktopEvent::ObservationConflictsDiscovered(_) => "observation_conflicts_discovered",
            DesktopEvent::AifaMetadataLoaded(_) => "aifa_metadata_loaded",
            DesktopEvent::AifaSearchFinished { .. } => "aifa_search_finished",
            DesktopEvent::AifaDecisionSaved { .. } => "aifa_decision_saved",
            DesktopEvent::PatientBuilt(_) => "patient_built",
            DesktopEvent::BuildInputsFingerprinted(_) => "build_inputs_fingerprinted",
            DesktopEvent::ImagePrepared(_) => "image_prepared",
            #[cfg(target_os = "linux")]
            DesktopEvent::TargetInspected(_) => "target_inspected",
            #[cfg(target_os = "linux")]
            DesktopEvent::UsbCopied(_) => "usb_copied",
            #[cfg(target_os = "linux")]
            DesktopEvent::FormatDevices(_) => "format_devices",
            #[cfg(target_os = "linux")]
            DesktopEvent::UsbFormatted(_) => "usb_formatted",
            #[cfg(target_os = "linux")]
            DesktopEvent::UsbProgress(_) => "usb_progress",
            DesktopEvent::Progress(_) => "progress",
            DesktopEvent::Terminal(_) => "terminal",
        }),
    ], output |result: &TraceValue| result.clone(), || {
    let payload = match event {
        DesktopEvent::Preflight(result) => trace_review_result(result),
        #[cfg(target_os = "linux")]
        DesktopEvent::FormatDevices(Ok(devices)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("complete")),
            TraceField::new("count", TraceValue::data(devices.len())),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::FormatDevices(Err(_)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("failed")),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbFormatted(Ok(report)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("succeeded")),
            TraceField::new("stages", TraceValue::data(report.completed.len())),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbFormatted(Err(_)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("failed")),
        ]),
        DesktopEvent::ObservationsImported(Ok(summary)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("complete")),
            TraceField::new("people", TraceValue::data(summary.people)),
            TraceField::new("series", TraceValue::data(summary.series)),
            TraceField::new("points", TraceValue::data(summary.points)),
            TraceField::new("warnings", trace_desktop_texts(&summary.warnings)),
        ]),
        DesktopEvent::ObservationsImported(Err(error)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("error", trace_desktop_projection(&error.trace_projection)),
        ]),
        DesktopEvent::ObservationConflictsDiscovered(result) => match result {
            Ok(people) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("complete")),
                TraceField::new("people", TraceValue::data(people.len())),
                TraceField::new("conflicts", TraceValue::data(people.iter().map(|person| person.conflicts.len()).sum::<usize>())),
            ]),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("person", trace_desktop_text(&error.display_name)),
                TraceField::new("error", error.error.trace_message_projection()),
            ]),
        },
        DesktopEvent::AifaMetadataLoaded(result) => trace_aifa_people_result(result),
        DesktopEvent::AifaSearchFinished {
            person_id,
            medication_id,
            result,
            ..
        } => TraceValue::record(&[
            TraceField::new("person_id", trace_desktop_text(person_id)),
            TraceField::new("medication_id", trace_desktop_text(medication_id)),
            TraceField::new(
                "result",
                result
                    .as_ref()
                    .map_or(TraceValue::data(()), trace_aifa_search),
            ),
        ]),
        DesktopEvent::AifaDecisionSaved {
            person_id,
            medication_id,
            result,
        } => match result.as_ref() {
            Ok(saved) => TraceValue::record(&[
                TraceField::new("person_id", trace_desktop_text(person_id)),
                TraceField::new("medication_id", trace_desktop_text(medication_id)),
                TraceField::new("state", TraceValue::data("saved")),
                TraceField::new("status", trace_desktop_text(&saved.status)),
                TraceField::new("metadata", trace_desktop_debug(&saved.metadata)),
            ]),
            Err(error) => TraceValue::record(&[
                TraceField::new("person_id", trace_desktop_text(person_id)),
                TraceField::new("medication_id", trace_desktop_text(medication_id)),
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error", error.trace_projection()),
            ]),
        },
        DesktopEvent::PatientBuilt(result) => trace_build_result(result),
        DesktopEvent::BuildInputsFingerprinted(fingerprints) => TraceValue::record(&[
            TraceField::new("count", TraceValue::data(fingerprints.len())),
        ]),
        DesktopEvent::ImagePrepared(Ok(image)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("complete")),
            TraceField::new("root", trace_desktop_path(&image.root)),
            TraceField::new("manifest", trace_desktop_path(&image.manifest)),
            TraceField::new("patients", TraceValue::data(image.patients)),
            TraceField::new("files", TraceValue::data(image.files)),
            TraceField::new("bytes", TraceValue::data(image.bytes)),
        ]),
        DesktopEvent::ImagePrepared(Err(error)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("error_code", TraceValue::data(error.code().as_str())),
            TraceField::new("error", error.trace_message_projection()),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::TargetInspected(Ok(volume)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("complete")),
            TraceField::new(
                "mount_target",
                volume
                    .mount_target
                    .as_deref()
                    .map_or(TraceValue::data(()), trace_desktop_path),
            ),
            TraceField::new(
                "filesystem",
                volume
                    .filesystem
                    .as_deref()
                    .map_or(TraceValue::data(()), trace_desktop_text),
            ),
            TraceField::new(
                "uuid",
                volume
                    .uuid
                    .as_deref()
                    .map_or(TraceValue::data(()), trace_desktop_text),
            ),
            TraceField::new("available_bytes", TraceValue::data(volume.available_bytes)),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::TargetInspected(Err(error)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("error_code", TraceValue::data(error.code().as_str())),
            TraceField::new("error", error.trace_message_projection()),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbCopied(OperationOutcome::Succeeded(result)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("succeeded")),
            TraceField::new("root", trace_desktop_path(&result.root)),
            TraceField::new("copied_files", TraceValue::data(result.copied_files)),
            TraceField::new("reused_files", TraceValue::data(result.reused_files)),
            TraceField::new("removed_files", TraceValue::data(result.removed_files)),
            TraceField::new("bytes_copied", TraceValue::data(result.bytes_copied)),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbCopied(OperationOutcome::Cancelled) => {
            TraceValue::record(&[TraceField::new("state", TraceValue::data("cancelled"))])
        }
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbCopied(OperationOutcome::Failed(error)) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("failed")),
            TraceField::new("error_code", TraceValue::data(error.code().as_str())),
            TraceField::new("error_message", error.trace_message_projection()),
        ]),
        #[cfg(target_os = "linux")]
        DesktopEvent::UsbProgress(event) => trace_operation_event(event),
        DesktopEvent::Progress(event) => trace_operation_event(event),
        DesktopEvent::Terminal(event) => trace_operation_event(event),
    };
    TraceValue::record(&[
        TraceField::new(
            "kind",
            TraceValue::data(match event {
                DesktopEvent::Preflight(_) => "preflight",
                DesktopEvent::ObservationsImported(_) => "observations_imported",
                DesktopEvent::ObservationConflictsDiscovered(_) => "observation_conflicts_discovered",
                DesktopEvent::AifaMetadataLoaded(_) => "aifa_metadata_loaded",
                DesktopEvent::AifaSearchFinished { .. } => "aifa_search_finished",
                DesktopEvent::AifaDecisionSaved { .. } => "aifa_decision_saved",
                DesktopEvent::PatientBuilt(_) => "patient_built",
                DesktopEvent::BuildInputsFingerprinted(_) => "build_inputs_fingerprinted",
                DesktopEvent::ImagePrepared(_) => "image_prepared",
                #[cfg(target_os = "linux")]
                DesktopEvent::TargetInspected(_) => "target_inspected",
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbCopied(_) => "usb_copied",
                #[cfg(target_os = "linux")]
                DesktopEvent::FormatDevices(_) => "format_devices",
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbFormatted(_) => "usb_formatted",
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbProgress(_) => "usb_progress",
                DesktopEvent::Progress(_) => "progress",
                DesktopEvent::Terminal(_) => "terminal",
            }),
        ),
        TraceField::new("payload", payload),
    ])
    })
}

fn trace_desktop_events(events: &[DesktopEvent]) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_events", fields [
        "count" => TraceValue::data(events.len()),
    ], output |result: &TraceValue| result.clone(), || {
    TraceValue::record(
        &events
            .iter()
            .map(|event| TraceField::new("event", trace_desktop_event(event)))
            .collect::<Vec<_>>(),
    )
    })
}

fn trace_desktop_projection(projection: &serde_json::Value) -> TraceValue {
    trace_desktop_call!("desktop::trace_desktop_projection", fields [
        "projection" => presentation::classified_projection(projection),
    ], output |result: &TraceValue| result.clone(), || {
        presentation::classified_projection(projection)
    })
}

/// Joins the visible status prefix to the classified error text.
fn status_error_projection(prefix: &str, error: TraceValue) -> TraceValue {
    trace_desktop_call!("desktop::status_error_projection", fields [
        "prefix" => trace_desktop_text(prefix),
        "error" => error.clone(),
    ], output |result: &TraceValue| result.clone(), || {
        TraceValue::data(serde_json::json!({"parts": [
            TraceValue::data(prefix).to_json(),
            error.to_json(),
        ]}))
    })
}

fn localized_operation_status(
    prefix: String,
    context: String,
    error: OperationError,
) -> (LocalizedStatus, TraceValue) {
    let error_projection = error.trace_message_projection();
    let detail_projection = if context.is_empty() {
        error_projection
    } else {
        TraceValue::data(serde_json::json!({"parts": [
            TraceValue::data(context.clone()).to_json(),
            error_projection.to_json(),
        ]}))
    };
    let projection = status_error_projection(&prefix, detail_projection);
    let status = LocalizedStatus::new(
        prefix,
        LocalizedOperationErrors::from_operation(context, error),
    );
    (status, projection)
}

fn contextual_build_error(person_name: &str, error: OperationError) -> OperationError {
    let prefix = format!("{person_name}: ");
    let message = format!("{prefix}{}", error.message());
    let trace_projection = TraceValue::data(serde_json::json!({"parts": [
        trace_sensitive_text(&prefix).to_json(),
        error.trace_message_projection().to_json(),
    ]}));
    let localized = LocalizedMessage::new(OperationMessageId::new("desktop.build.patient_failed"))
        .with_template(OperationLocale::ITALIAN, "{person}: {detail}")
        .with_template(OperationLocale::FRENCH, "{person} : {detail}")
        .with_argument("person", person_name);
    OperationError::new_with_localized_trace_projection(
        error.code(),
        message,
        trace_projection,
        localized,
    )
    .with_nested_error("detail", error)
}

fn trace_observation_import_result(
    result: &Result<ObservationImportSummary, ClassifiedStatus>,
) -> TraceValue {
    trace_desktop_call!("desktop::trace_observation_import_result", fields [
        "state" => TraceValue::data(if result.is_ok() { "complete" } else { "error" }),
        "summary" => result.as_ref().map_or_else(
            |error| trace_desktop_projection(&error.trace_projection),
            |summary| TraceValue::record(&[
                TraceField::new("people", TraceValue::data(summary.people)),
                TraceField::new("series", TraceValue::data(summary.series)),
                TraceField::new("points", TraceValue::data(summary.points)),
                TraceField::new("warnings", trace_desktop_texts(&summary.warnings)),
            ]),
        ),
    ], output |value: &TraceValue| value.clone(), || match result {
        Ok(summary) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("complete")),
            TraceField::new("people", TraceValue::data(summary.people)),
            TraceField::new("series", TraceValue::data(summary.series)),
            TraceField::new("points", TraceValue::data(summary.points)),
            TraceField::new("warnings", trace_desktop_texts(&summary.warnings)),
        ]),
        Err(error) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("error", trace_desktop_projection(&error.trace_projection)),
        ]),
    })
}

fn trace_app_summary(app: &DesktopApp) -> TraceValue {
    trace_desktop_call!("desktop::trace_app_summary", fields [
        "profile_loaded" => TraceValue::data(app.profile.is_some()),
        "selected_people" => TraceValue::data(app.selections.iter().filter(|person| person.selected).count()),
        "review_loaded" => TraceValue::data(app.review.is_some()),
        "worker_active" => TraceValue::data(app.worker_handle.is_some()),
        "log_active" => TraceValue::data(app.log_session.is_some()),
    ], output |result: &TraceValue| result.clone(), || {
    TraceValue::record(&[
        TraceField::new("profile_loaded", TraceValue::data(app.profile.is_some())),
        TraceField::new(
            "selected_people",
            TraceValue::data(
                app.selections
                    .iter()
                    .filter(|person| person.selected)
                    .count(),
            ),
        ),
        TraceField::new("review_loaded", TraceValue::data(app.review.is_some())),
        TraceField::new(
            "worker_active",
            TraceValue::data(app.worker_handle.is_some()),
        ),
        TraceField::new("log_active", TraceValue::data(app.log_session.is_some())),
    ])
    })
}

fn trace_deferred_log_action(action: &Option<DeferredLogSessionAction>) -> TraceValue {
    trace_desktop_call!("desktop::trace_deferred_log_action", fields [
        "action" => TraceValue::data(match action {
            Some(DeferredLogSessionAction::Start { .. }) => "start",
            Some(DeferredLogSessionAction::Stop) => "stop",
            None => "none",
        }),
        "path" => action.as_ref().map_or(TraceValue::data(()), |action| match action {
            DeferredLogSessionAction::Start { path, .. } => TraceValue::path(path),
            DeferredLogSessionAction::Stop => TraceValue::data(()),
        }),
        "level" => action.as_ref().map_or(TraceValue::data(()), |action| match action {
            DeferredLogSessionAction::Start { level, .. } => trace_desktop_debug(level),
            DeferredLogSessionAction::Stop => TraceValue::data(()),
        }),
        "session" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], output |result: &TraceValue| result.clone(), || match action {
        Some(DeferredLogSessionAction::Start { path, level, .. }) => TraceValue::record(&[
            TraceField::new("action", TraceValue::data("start")),
            TraceField::new("path", trace_desktop_path(path)),
            TraceField::new("level", trace_desktop_debug(level)),
        ]),
        Some(DeferredLogSessionAction::Stop) => {
            TraceValue::record(&[TraceField::new("action", TraceValue::data("stop"))])
        }
        None => TraceValue::data("no pending change"),
    })
}

const STRAW_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(255, 248, 214);
const FIELD_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const BLUE_TEXT: egui::Color32 = egui::Color32::from_rgb(0, 51, 204);
const SIDEBAR_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(24, 62, 70);
const SIDEBAR_TEXT: egui::Color32 = egui::Color32::from_rgb(248, 250, 249);
const MIN_PATH_FIELD_WIDTH: f32 = 64.0;
const WINDOW_TITLE: &str = "SaniKey-ng";
const APPLICATION_ID: &str = "org.sanikey.SaniKeyNG";
const DESKTOP_TAB_ID: &str = "sanikey-desktop-active-tab";

fn desktop_viewport() -> egui::ViewportBuilder {
    static ICON: std::sync::OnceLock<egui::IconData> = std::sync::OnceLock::new();
    egui::ViewportBuilder::default()
        .with_app_id(APPLICATION_ID)
        .with_icon(
            ICON.get_or_init(|| {
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/sanikey-icon.png"))
                    .expect("l'icona incorporata deve essere un PNG valido")
            })
            .clone(),
        )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DesktopTab {
    #[default]
    Profile,
    People,
    Configuration,
    Observations,
    Preflight,
    Aifa,
    Build,
    Usb,
    Help,
    Trace,
    Preferences,
    About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PersonSelection {
    selected: bool,
    source_documents: PathBuf,
    metadata_directory: PathBuf,
    local_build: PathBuf,
}

#[derive(Clone, Debug, Default)]
struct ReviewSummary {
    document_count: usize,
    person_document_counts: Vec<(String, usize)>,
    duplicate_groups: Vec<(String, String, Vec<PathBuf>)>,
    duplicate_person_ids: Vec<String>,
    selected_people: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct ObservationImportSummary {
    people: usize,
    series: usize,
    points: usize,
    warnings: Vec<String>,
    warning_details: Vec<ObservationWarningDisplay>,
    conflicts: Option<usize>,
}

#[derive(Clone, Debug, Default)]
struct ObservationWarningDisplay {
    person_name: String,
    legacy_message: String,
    localized_message: Option<LocalizedMessage>,
    trace_projection: serde_json::Value,
}

struct ClassifiedStatus {
    display: String,
    trace_projection: serde_json::Value,
    errors: LocalizedOperationErrors,
}

struct LocalizedBuildFailure {
    status: LocalizedStatus,
    trace_projection: serde_json::Value,
}

#[derive(Clone)]
struct ContextualOperationError {
    context: String,
    error: Option<OperationError>,
    localized: Option<LocalizedMessage>,
    fallback: String,
}

/// Produce una diagnostica che non espone contesto o dettagli potenzialmente privati.
impl std::fmt::Debug for ContextualOperationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ContextualOperationError")
            .field("context", &"[omitted]")
            .field("error_present", &self.error.is_some())
            .field("localized_present", &self.localized.is_some())
            .field("fallback", &"[omitted]")
            .finish()
    }
}

#[derive(Clone, Debug, Default)]
struct LocalizedOperationErrors {
    errors: Vec<ContextualOperationError>,
}

/// Costruisce e rende raccolte di errori con contesto e proiezioni Trace separate.
impl LocalizedOperationErrors {
    fn from_operation(context: String, error: OperationError) -> Self {
        Self {
            errors: vec![ContextualOperationError {
                context,
                fallback: error.message().to_owned(),
                error: Some(error),
                localized: None,
            }],
        }
    }

    #[cfg(test)]
    fn from_plain(message: String) -> Self {
        Self {
            errors: vec![ContextualOperationError {
                context: String::new(),
                fallback: message,
                error: None,
                localized: None,
            }],
        }
    }

    fn from_localized_leaflet_failures(failures: Vec<LocalizedLeafletDownloadFailure>) -> Self {
        Self {
            errors: failures
                .into_iter()
                .map(|failure| ContextualOperationError {
                    context: format!("{}: ", failure.failure.kind),
                    error: None,
                    fallback: failure.failure.reason,
                    localized: Some(failure.reason),
                })
                .collect(),
        }
    }

    fn from_localized_message(message: LocalizedMessage) -> Self {
        let fallback = message
            .render_for(OperationLocale::ITALIAN)
            .unwrap_or_default();
        Self {
            errors: vec![ContextualOperationError {
                context: String::new(),
                error: None,
                localized: Some(message),
                fallback,
            }],
        }
    }

    fn render(&self, locale: OperationLocale) -> String {
        self.errors
            .iter()
            .map(|item| {
                let detail = item
                    .localized
                    .as_ref()
                    .and_then(|message| message.render_for(locale))
                    .or_else(|| {
                        item.error
                            .as_ref()
                            .and_then(|error| error.localized_message(locale))
                    })
                    .unwrap_or_else(|| item.fallback.clone());
                let context = if locale == OperationLocale::FRENCH {
                    item.context
                        .strip_suffix(": ")
                        .map_or_else(|| item.context.clone(), |prefix| format!("{prefix} : "))
                } else {
                    item.context.clone()
                };
                format!("{context}{detail}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn trace_projection(&self) -> TraceValue {
        TraceValue::data(
            self.errors
                .iter()
                .map(|item| {
                    TraceValue::record(&[
                        TraceField::new("context", trace_desktop_text(&item.context)),
                        TraceField::new(
                            "error_code",
                            item.error.as_ref().map_or_else(
                                || TraceValue::data(()),
                                |error| TraceValue::data(error.code().as_str()),
                            ),
                        ),
                        TraceField::new(
                            "message",
                            item.error.as_ref().map_or_else(
                                || trace_desktop_text(&item.fallback),
                                OperationError::trace_message_projection,
                            ),
                        ),
                    ])
                    .to_json()
                })
                .collect::<Vec<_>>(),
        )
    }
}

#[derive(Clone)]
struct LocalizedStatus {
    source: String,
    prefix: String,
    errors: LocalizedOperationErrors,
}

fn operation_locale(language: settings::Language) -> OperationLocale {
    main_i18n::operation_locale(language)
}

fn bounded_live_progress(completed: u64, total: Option<u64>) -> Option<f32> {
    total
        .filter(|total| *total > 0)
        .map(|total| (completed as f32 / total as f32).clamp(0.0, 0.99))
}

/// Conserva lo stato sorgente e ne produce una presentazione nella lingua attiva.
impl LocalizedStatus {
    fn new(prefix: String, errors: LocalizedOperationErrors) -> Self {
        let source = format!("{prefix}{}", errors.render(OperationLocale::ITALIAN));
        Self {
            source,
            prefix,
            errors,
        }
    }

    fn render(&self, locale: OperationLocale) -> String {
        let _language_scope = main_i18n::LanguageScope::set(match locale {
            OperationLocale::FRENCH => settings::Language::French,
            _ => settings::Language::Italian,
        });
        let prefix = match locale {
            OperationLocale::FRENCH => main_i18n::display(&self.prefix).into_owned(),
            _ => self.prefix.clone(),
        };
        format!("{prefix}{}", self.errors.render(locale))
    }
}

enum DesktopEvent {
    Preflight(Result<ReviewSummary, OperationError>),
    ObservationsImported(Result<ObservationImportSummary, ClassifiedStatus>),
    ObservationConflictsDiscovered(
        Result<Vec<observation_review::PersonConflicts>, observation_review::DiscoveryFailure>,
    ),
    AifaMetadataLoaded(Result<Vec<AifaPersonReview>, LocalizedOperationErrors>),
    AifaSearchFinished {
        person_id: String,
        medication_id: String,
        result: Option<AifaCandidateSearch>,
        error: Option<LocalizedMessage>,
    },
    AifaDecisionSaved {
        person_id: String,
        medication_id: String,
        result: Box<Result<AifaDecisionSaved, LocalizedOperationErrors>>,
    },
    PatientBuilt(PatientBuildResult),
    BuildInputsFingerprinted(BTreeMap<String, String>),
    ImagePrepared(Result<UsbImageResult, OperationError>),
    #[cfg(target_os = "linux")]
    TargetInspected(Result<LinuxVolumeInfo, OperationError>),
    #[cfg(target_os = "linux")]
    UsbCopied(OperationOutcome<UsbCopyResult>),
    #[cfg(target_os = "linux")]
    FormatDevices(Result<Vec<sanikey_core::linux_format::LinuxUsbDeviceIdentity>, String>),
    #[cfg(target_os = "linux")]
    UsbFormatted(Result<sanikey_core::linux_format::LinuxUsbFormatReport, String>),
    #[cfg(target_os = "linux")]
    UsbProgress(OperationEvent),
    Progress(OperationEvent),
    Terminal(OperationEvent),
}

#[derive(Clone, Debug)]
struct AifaPersonReview {
    id: String,
    display_name: String,
    metadata_directory: PathBuf,
    metadata: CuratedMetadata,
    medications: Vec<AifaMedicationReview>,
}

#[derive(Clone, Debug)]
struct AifaMedicationReview {
    medication: Medication,
    local_leaflet_available: bool,
    local_rcp_available: bool,
    local_downloaded_at: Option<String>,
    query: String,
    search: Option<AifaCandidateSearch>,
    selected_candidate: Option<usize>,
    status: String,
    localized_status: Option<LocalizedMessage>,
}

#[derive(Clone, Debug)]
struct AifaDecisionSaved {
    metadata: CuratedMetadata,
    status: String,
    localized_status: LocalizedMessage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingLogAction {
    Start(Level),
    Stop,
}

enum DeferredLogSessionAction {
    Start {
        session: Session,
        path: PathBuf,
        level: Level,
    },
    Stop,
}

#[derive(Clone, Debug)]
enum AifaDecision {
    Confirm(Box<AifaCandidate>),
    MarkNotApplicable,
}

enum AifaProbeFailures {
    #[cfg(test)]
    Legacy(Vec<LeafletDownloadFailure>),
    Localized(Vec<LocalizedLeafletDownloadFailure>),
}

enum AifaUiAction {
    Search(usize, usize, bool),
    Confirm(usize, usize, Box<AifaCandidate>),
    MarkNotApplicable(usize, usize),
}

fn aifa_action_button(label: String, enabled: bool, dark: bool) -> egui::Button<'static> {
    if enabled {
        egui::Button::new(label)
    } else {
        let (foreground, background) = if dark {
            (egui::Color32::from_gray(230), egui::Color32::from_gray(80))
        } else {
            (egui::Color32::from_gray(65), egui::Color32::from_gray(220))
        };
        egui::Button::new(egui::RichText::new(label).color(foreground))
            .fill(background)
            .stroke(egui::Stroke::new(1.0, foreground))
    }
}

struct DesktopApp {
    settings: settings::Settings,
    settings_draft: settings::Settings,
    settings_pending_save: bool,
    settings_error: Option<LocalizedMessage>,
    show_settings: bool,
    show_logging: bool,
    show_about: bool,
    show_guide: bool,
    guide: guide::GuideState,
    confirm_new_session: bool,
    confirm_exit: bool,
    exit_authorized: bool,
    confirm_resume: bool,
    snapshot_job: Option<Receiver<SnapshotJob>>,
    resume_snapshot: Option<session_snapshot::RestoreState>,
    new_session_pending: bool,
    log_session: Option<Session>,
    log_failure: bool,
    log_path: Option<PathBuf>,
    log_directory: Option<PathBuf>,
    selected_log_level: Level,
    active_log_level: Option<Level>,
    confirm_sensitive_logging: bool,
    confirm_log_start: bool,
    pending_log_action: Option<PendingLogAction>,
    log_action_error: Option<String>,
    worker_handle: Option<JoinHandle<()>>,
    shutdown_requested_at: Option<std::time::Instant>,
    shutdown_timed_out: bool,
    shutdown_incomplete: bool,
    shutdown_marker_write_failed: bool,
    profile_path: String,
    profile: Option<AccountsProfile>,
    loaded_profile_fingerprint: Option<String>,
    loaded_profile_context_fingerprint: Option<String>,
    config_editor: Option<config_editor::ConfigEditorState>,
    config_editor_person: Option<String>,
    config_editor_all_people: bool,
    config_editor_selected_file: Option<PathBuf>,
    config_editor_options: Option<Vec<config_editor::ConfigDocumentInfo>>,
    show_config_editor: bool,
    selections: Vec<PersonSelection>,
    status: String,
    error_status: Option<String>,
    warning_status: Option<String>,
    result_status: Option<String>,
    status_trace: Option<ClassifiedStatus>,
    status_localization: Option<LocalizedStatus>,
    config_editor_status: Option<String>,
    receiver: Option<Receiver<DesktopEvent>>,
    cancellation: Option<CancellationToken>,
    review: Option<ReviewSummary>,
    editing_selection: bool,
    show_preflight_summary: bool,
    preflight_summary_file: Option<tempfile::NamedTempFile>,
    preflight_summary_text: String,
    excluded_duplicates: HashSet<(String, PathBuf)>,
    observation_import: Option<ObservationImportSummary>,
    observation_review: observation_review::ObservationReview,
    pending_conflict_choices: Vec<session_snapshot::ConflictChoice>,
    observation_review_needs_rediscovery: bool,
    aifa_people: Option<Vec<AifaPersonReview>>,
    pending_aifa_error_scroll: Option<(String, String)>,
    aifa_error_statuses: HashSet<(String, String)>,
    progress: Option<f32>,
    completed_people: Vec<String>,
    completed_builds: Vec<PatientBuildResult>,
    completed_build_input_fingerprints: BTreeMap<String, String>,
    build_failure: Option<LocalizedBuildFailure>,
    usb_image: Option<UsbImageResult>,
    #[cfg(target_os = "linux")]
    usb_target: Option<PathBuf>,
    #[cfg(target_os = "linux")]
    usb_volume: Option<LinuxVolumeInfo>,
    #[cfg(target_os = "linux")]
    confirm_usb_target: bool,
    #[cfg(target_os = "linux")]
    usb_copy: Option<UsbCopyResult>,
    #[cfg(target_os = "linux")]
    usb_copy_strategy: Option<UsbCopyStrategy>,
    #[cfg(target_os = "linux")]
    format_devices: Vec<sanikey_core::linux_format::LinuxUsbDeviceIdentity>,
    #[cfg(target_os = "linux")]
    format_device: Option<sanikey_core::linux_format::LinuxUsbDeviceIdentity>,
    #[cfg(target_os = "linux")]
    format_label: String,
    #[cfg(target_os = "linux")]
    format_acknowledged: bool,
    #[cfg(target_os = "linux")]
    format_typed_device: String,
}

enum SnapshotJob {
    Saved(Box<Result<(), String>>),
    Loaded(Box<Result<session_snapshot::RestoreState, String>>),
}

/// Inizializza la schermata in attesa dell'importazione di un profilo.
impl Default for DesktopApp {
    fn default() -> Self {
        trace_desktop_call!("desktop::DesktopApp::default", fields [], output trace_app_summary, || {
        let (log_directory, log_action_error) = match default_log_directory() {
            Ok(path) => (Some(path), None),
            Err(error) => (
                None,
                Some(format!(
                    "Cartella predefinita dei log non disponibile: {error}"
                )),
            ),
        };
        Self {
            settings: settings::Settings::default(),
            settings_draft: settings::Settings::default(),
            settings_pending_save: false,
            settings_error: None,
            show_settings: false,
            show_logging: false,
            show_about: false,
            show_guide: false,
            guide: guide::GuideState::default(),
            confirm_new_session: false,
            confirm_exit: false,
            exit_authorized: false,
            confirm_resume: false,
            snapshot_job: None,
            resume_snapshot: None,
            new_session_pending: false,
            log_session: None,
            log_failure: false,
            log_path: None,
            log_directory,
            selected_log_level: Level::Events,
            active_log_level: None,
            confirm_sensitive_logging: false,
            confirm_log_start: false,
            pending_log_action: None,
            log_action_error,
            worker_handle: None,
            shutdown_requested_at: None,
            shutdown_timed_out: false,
            shutdown_incomplete: false,
            shutdown_marker_write_failed: false,
            profile_path: String::new(),
            profile: None,
            loaded_profile_fingerprint: None,
            loaded_profile_context_fingerprint: None,
            config_editor: None,
            config_editor_person: None,
            config_editor_all_people: false,
            config_editor_selected_file: None,
            config_editor_options: None,
            show_config_editor: false,
            selections: Vec::new(),
            status: "Aprire un profilo account per iniziare".to_owned(),
            error_status: None,
            warning_status: None,
            result_status: None,
            status_trace: None,
            status_localization: None,
            config_editor_status: None,
            receiver: None,
            cancellation: None,
            review: None,
            editing_selection: false,
            show_preflight_summary: false,
            preflight_summary_file: None,
            preflight_summary_text: String::new(),
            excluded_duplicates: HashSet::new(),
            observation_import: None,
            observation_review: observation_review::ObservationReview::default(),
            pending_conflict_choices: Vec::new(),
            observation_review_needs_rediscovery: false,
            aifa_people: None,
            pending_aifa_error_scroll: None,
            aifa_error_statuses: HashSet::new(),
            progress: None,
            completed_people: Vec::new(),
            completed_builds: Vec::new(),
            completed_build_input_fingerprints: BTreeMap::new(),
            build_failure: None,
            usb_image: None,
            #[cfg(target_os = "linux")]
            usb_target: None,
            #[cfg(target_os = "linux")]
            usb_volume: None,
            #[cfg(target_os = "linux")]
            confirm_usb_target: false,
            #[cfg(target_os = "linux")]
            usb_copy: None,
            #[cfg(target_os = "linux")]
            usb_copy_strategy: None,
            #[cfg(target_os = "linux")]
            format_devices: Vec::new(),
            #[cfg(target_os = "linux")]
            format_device: None,
            #[cfg(target_os = "linux")]
            format_label: String::new(),
            #[cfg(target_os = "linux")]
            format_acknowledged: false,
            #[cfg(target_os = "linux")]
            format_typed_device: String::new(),
        }
        })
    }
}

/// Gestisce il profilo di sessione e gli eventi di preflight e build.
impl DesktopApp {
    fn set_status_with_trace_projection(&mut self, display: String, projection: TraceValue) {
        let trace = trace_current(
            Component::Desktop,
            "desktop::DesktopApp::set_status_with_trace_projection",
            || vec![TraceField::new("display", projection.clone())],
        );
        self.status = display.clone();
        self.error_status = None;
        self.status_localization = None;
        self.status_trace = Some(ClassifiedStatus {
            display,
            trace_projection: projection.to_json(),
            errors: LocalizedOperationErrors::default(),
        });
        self.config_editor_status = None;
        if let Some(trace) = trace {
            let _ = trace.finish(self.trace_status_text());
        }
    }

    fn set_localized_status_with_trace_projection(
        &mut self,
        status: LocalizedStatus,
        projection: TraceValue,
    ) {
        let display = status.source.clone();
        self.config_editor_status = None;
        self.set_status_with_trace_projection(display, projection);
        self.status_localization = Some(status);
        self.mark_status_error();
    }

    fn set_localized_status(&mut self, status: LocalizedStatus) {
        self.status = status.source.clone();
        self.error_status = None;
        self.status_trace = None;
        self.status_localization = Some(status);
        self.config_editor_status = None;
    }

    fn set_config_editor_status(&mut self, status: String) {
        self.status = status.clone();
        self.status_trace = None;
        self.status_localization = None;
        self.config_editor_status = Some(status);
        self.mark_status_error();
    }

    /// Distingue uno stato di errore dal testo informativo, senza analizzarne le parole.
    fn mark_status_error(&mut self) {
        self.error_status = Some(self.status.clone());
    }

    fn rendered_status_text(&self) -> String {
        if self.status.starts_with("Controlli completati per ")
            && let Some(review) = &self.review
        {
            let totals = preflight_document_totals(
                review,
                &self.excluded_duplicates,
                self.settings.language,
            );
            let source = format!(
                "Controlli completati per {} persone. {totals}.",
                review.selected_people.len()
            );
            let _language_scope = main_i18n::LanguageScope::set(self.settings.language);
            return main_i18n::display(&source).into_owned();
        }
        if let Some(localized) = self
            .status_localization
            .as_ref()
            .filter(|localized| localized.source == self.status)
        {
            let _language_scope = main_i18n::LanguageScope::set(self.settings.language);
            localized.render(operation_locale(self.settings.language))
        } else if self.config_editor_status.as_deref() == Some(self.status.as_str()) {
            let language = match self.settings.language {
                settings::Language::Italian => config_editor::editor_i18n::Language::Italian,
                settings::Language::Arabic => config_editor::editor_i18n::Language::Arabic,
                settings::Language::French => config_editor::editor_i18n::Language::French,
                settings::Language::English => config_editor::editor_i18n::Language::English,
                settings::Language::German => config_editor::editor_i18n::Language::German,
                settings::Language::Spanish => config_editor::editor_i18n::Language::Spanish,
                settings::Language::Chinese => config_editor::editor_i18n::Language::Chinese,
            };
            let _language_scope = config_editor::editor_i18n::LanguageScope::set(language);
            config_editor::editor_i18n::display_catalog_message(&self.status).into_owned()
        } else {
            main_i18n::display(&self.status).into_owned()
        }
    }

    fn invalidate_status_trace_if_changed(&mut self) {
        let trace = trace_current(
            Component::Desktop,
            "desktop::DesktopApp::invalidate_status_trace_if_changed",
            || {
                vec![
                    TraceField::new("status", self.trace_status_text()),
                    TraceField::new(
                        "projection_present",
                        TraceValue::data(self.status_trace.is_some()),
                    ),
                ]
            },
        );
        if self
            .status_trace
            .as_ref()
            .is_some_and(|trace| trace.display != self.status)
        {
            self.status_trace = None;
        }
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::data(self.status_trace.is_some()));
        }
    }

    fn trace_status_text(&self) -> TraceValue {
        trace_desktop_call!("desktop::DesktopApp::trace_status_text", fields [
            "status" => self.status_trace.as_ref()
                .filter(|trace| trace.display == self.status)
                .map_or_else(|| trace_sensitive_text(&self.status), |trace| TraceValue::Data(trace.trace_projection.clone())),
            "projection_present" => TraceValue::data(self.status_trace
                .as_ref()
                .is_some_and(|trace| trace.display == self.status)),
        ], output |projection: &TraceValue| projection.clone(), || {
            self.status_trace
                .as_ref()
                .filter(|trace| trace.display == self.status)
                .map_or_else(
                    || trace_desktop_text(&self.status),
                    |trace| trace_desktop_projection(&trace.trace_projection),
                )
        })
    }

    fn launch_operation_worker(
        &mut self,
        activity: Activity,
        worker: impl FnOnce(Option<&Operation>) -> Outcome + Send + 'static,
    ) {
        trace_desktop_call!("desktop::DesktopApp::launch_operation_worker", fields [
            "activity" => trace_desktop_debug(&activity),
            "worker" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        ], || {
        let operation = self.log_session.as_ref().and_then(|session| {
            match session.start_operation(Component::Desktop, activity) {
                Ok(operation) => Some(operation),
                Err(_) => {
                    self.log_failure = true;
                    None
                }
            }
        });
        self.worker_handle = Some(spawn_logged_worker(operation, None, move |operation| {
            Some(worker(operation))
        }));
        })
    }

    fn launch_session_worker(&mut self, worker: impl FnOnce() + Send + 'static) {
        trace_desktop_call!("desktop::DesktopApp::launch_session_worker", fields [
            "trace_link_present" => TraceValue::data(self.log_session.is_some()),
            "worker" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        ], || {
        self.worker_handle = Some(spawn_logged_worker(
            None,
            self.log_session.as_ref().map(Session::trace_link),
            move |_| {
                worker();
                None
            },
        ));
        })
    }

    fn import_profile(&mut self, path: &Path) {
        trace_desktop_call!("desktop::DesktopApp::import_profile", fields ["path" => trace_desktop_path(path)], || {
        if self.config_editor.as_ref().is_some_and(|editor| editor.has_unsaved_drafts()) {
            self.status = "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo.".to_owned();
            return;
        }
        self.observation_review.clear();
        self.config_editor = None;
        self.config_editor_person = None;
        self.config_editor_all_people = false;
        self.config_editor_selected_file = None;
        self.config_editor_options = None;
        self.profile_path = path.display().to_string();
        let operation = self.log_session.as_ref().and_then(|session| {
            match session.start_operation(Component::Desktop, Activity::Profile) {
                Ok(operation) => Some(operation),
                Err(_) => {
                    self.log_failure = true;
                    None
                }
            }
        });
        let imported = operation.as_ref().map_or_else(
            || AccountsProfile::import(path),
            |operation| operation.scoped(|| AccountsProfile::import(path)),
        );
        let outcome = if imported.is_ok() {
            Outcome::Succeeded
        } else {
            Outcome::FailedWith(FailureCategory::Configuration)
        };
        match imported {
            Ok(profile) => {
                self.selections = profile
                    .accounts()
                    .people
                    .iter()
                    .map(selection_from_person)
                    .collect();
                self.profile_path = profile.source_path().display().to_string();
                self.loaded_profile_fingerprint =
                    session_snapshot::profile_fingerprint(profile.source_path()).ok();
                self.loaded_profile_context_fingerprint = Some(
                    session_snapshot::profile_context_fingerprint(profile.accounts()),
                );
                let message = main_i18n::localized_message(
                    "desktop.profile.loaded",
                    "Profilo caricato: {people} persone",
                    "Profil chargé : {people} personnes",
                    [("people", self.selections.len().to_string())],
                );
                self.set_localized_status(LocalizedStatus::new(
                    String::new(),
                    LocalizedOperationErrors::from_localized_message(message),
                ));
                self.profile = Some(profile);
                self.review = None;
                self.observation_import = None;
                self.aifa_people = None;
                self.completed_people.clear();
                self.completed_builds.clear();
                self.completed_build_input_fingerprints.clear();
                self.usb_image = None;
                #[cfg(target_os = "linux")]
                {
                    self.usb_target = None;
                    self.usb_volume = None;
                    self.usb_copy = None;
                    self.confirm_usb_target = false;
                }
                let imported_profile_path = PathBuf::from(&self.profile_path);
                self.start_snapshot_restore(&imported_profile_path);
            }
            Err(error) => {
                self.profile = None;
                self.loaded_profile_fingerprint = None;
                self.loaded_profile_context_fingerprint = None;
                self.selections.clear();
                self.review = None;
                self.observation_import = None;
                self.aifa_people = None;
                self.completed_people.clear();
                self.completed_builds.clear();
                self.completed_build_input_fingerprints.clear();
                self.usb_image = None;
                #[cfg(target_os = "linux")]
                {
                    self.usb_target = None;
                    self.usb_volume = None;
                    self.usb_copy = None;
                    self.confirm_usb_target = false;
                }
                let context = format!("{}: ", error.code().as_str());
                let (status, projection) = localized_operation_status(
                    "Importazione profilo fallita: ".to_owned(),
                    context,
                    error,
                );
                self.set_localized_status_with_trace_projection(status, projection);
            }
        }
        if let Some(operation) = operation
            && operation.finish(outcome).is_err()
        {
            self.log_failure = true;
        }
        })
    }

    fn open_profile_dialog(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::open_profile_dialog", fields ["file_dialog" => trace_egui_boundary()], || {
        record_native_dialog_omission(
            self.log_session.as_ref(),
            &mut self.log_failure,
            NativeDialog::ProfileFile,
        );
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Profili account TOML", &["toml"])
            .pick_file()
        {
            self.import_profile(&path);
        }
        })
    }

    fn start_snapshot_restore(&mut self, profile_path: &Path) {
        let snapshot_path = match session_snapshot::path_for_profile(profile_path) {
            Ok(path) => path,
            Err(_) => return,
        };
        if !snapshot_path.is_file() || self.snapshot_job.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.snapshot_job = Some(receiver);
        self.status = "Verifica del salvataggio della seduta in corso…".to_owned();
        let expected_context = self.loaded_profile_context_fingerprint.clone();
        thread::spawn(move || {
            let result = session_snapshot::restore(snapshot_path, expected_context.as_deref())
                .map_err(|error| error.to_string());
            let _ = sender.send(SnapshotJob::Loaded(Box::new(result)));
        });
    }

    fn start_snapshot_save(&mut self) {
        if self.snapshot_job.is_some() {
            return;
        }
        if self.worker_handle.is_some() {
            self.status =
                "Attendi la conclusione dell’operazione attiva prima di salvare la seduta.".into();
            return;
        }
        if self
            .config_editor
            .as_ref()
            .is_some_and(|editor| editor.has_unsaved_drafts())
        {
            self.status = "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso.".into();
            return;
        }
        let Some(profile) = self.profile.as_ref() else {
            self.status = "Apri un profilo prima di salvare la seduta.".into();
            return;
        };
        let Some(expected_profile_fingerprint) = self.loaded_profile_fingerprint.clone() else {
            self.status = "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche.".into();
            return;
        };
        let Some(profile_context_fingerprint) = self.loaded_profile_context_fingerprint.clone()
        else {
            self.status = "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche.".into();
            return;
        };
        let profile_path = profile.source_path().to_path_buf();
        let people = self
            .profile
            .as_ref()
            .map(|profile| {
                self.selections
                    .iter()
                    .zip(&profile.accounts().people)
                    .map(|(selection, person)| session_snapshot::PersonState {
                        id: person.id.clone(),
                        selected: selection.selected,
                        source_documents: selection.source_documents.clone(),
                        metadata_directory: selection.metadata_directory.clone(),
                        local_build: selection.local_build.clone(),
                        external_inputs: external_config_inputs(person),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let exclusions = self.excluded_duplicates.iter().cloned().collect::<Vec<_>>();
        let builds = self.completed_builds.clone();
        let build_input_fingerprints = self.completed_build_input_fingerprints.clone();
        let image = self.usb_image.clone();
        let mut choices = Vec::new();
        for person in self.observation_review.people() {
            for conflict in &person.conflicts {
                choices.push(session_snapshot::ConflictChoice {
                    person_id: person.person_id.clone(),
                    point_id: conflict.point_id().to_owned(),
                    selected: self
                        .observation_review
                        .is_selected(&person.person_id, conflict),
                });
            }
        }
        #[cfg(target_os = "linux")]
        let usb_copy = self.usb_copy.as_ref().and_then(|copy| {
            self.usb_target
                .as_ref()
                .map(|target| session_snapshot::UsbCopyState {
                    target: target.clone(),
                    strategy: self
                        .usb_copy_strategy
                        .or_else(|| {
                            self.profile.as_ref().and_then(|profile| {
                                UsbCopyStrategy::from_config_value(
                                    &profile.accounts().usb.copy_strategy,
                                )
                            })
                        })
                        .map_or_else(|| "configured".into(), |strategy| format!("{strategy:?}")),
                    previous_outcome: format!(
                        "files:{};removed:{}",
                        copy.copied_files, copy.removed_files
                    ),
                })
        });
        #[cfg(not(target_os = "linux"))]
        let usb_copy = None;
        let (sender, receiver) = mpsc::channel();
        self.snapshot_job = Some(receiver);
        self.status = "Salvataggio privato della seduta in corso…".to_owned();
        thread::spawn(move || {
            let result = session_snapshot::SessionSnapshot::capture(
                profile_path.clone(),
                people,
                exclusions,
                &builds,
                image.as_ref(),
                Some(&expected_profile_fingerprint),
                &profile_context_fingerprint,
                Some(&build_input_fingerprints),
            )
            .map(|snapshot| snapshot.with_resume_details(choices, Vec::new(), usb_copy))
            .and_then(|snapshot| {
                session_snapshot::path_for_profile(&profile_path)
                    .and_then(|path| session_snapshot::save(path, &snapshot))
            })
            .map_err(|error| error.to_string());
            let _ = sender.send(SnapshotJob::Saved(Box::new(result)));
        });
    }

    fn apply_restored_snapshot(&mut self) {
        let Some(restored) = self.resume_snapshot.take() else {
            return;
        };
        if self.profile.is_some() {
            if let Some(profile) = &self.profile {
                for (selection, configured) in
                    self.selections.iter_mut().zip(&profile.accounts().people)
                {
                    if let Some(saved) = restored
                        .snapshot
                        .people
                        .iter()
                        .find(|person| person.id == configured.id)
                        && restored.valid_person_ids.contains(&saved.id)
                    {
                        selection.selected = saved.selected;
                        selection.source_documents = saved.source_documents.clone();
                        selection.metadata_directory = saved.metadata_directory.clone();
                        selection.local_build = saved.local_build.clone();
                    }
                }
            }
            self.excluded_duplicates = restored
                .snapshot
                .exclusions
                .iter()
                .filter(|(id, path)| {
                    restored.valid_person_ids.contains(id) && Path::new(path).exists()
                })
                .cloned()
                .collect();
            self.completed_builds = restored
                .snapshot
                .builds
                .iter()
                .filter(|build| restored.valid_build_ids.contains(&build.patient_id))
                .map(|build| PatientBuildResult {
                    patient_id: build.patient_id.clone(),
                    build_root: build.build_root.clone(),
                    counts: sanikey_core::build::BuildCounts {
                        documents: build.counts[0] as usize,
                        derived_documents: build.counts[1] as usize,
                        dicom_instances: build.counts[2] as usize,
                        total_records: build.counts[3] as usize,
                        extracted_documents: build.counts[4] as usize,
                        cached_documents: build.counts[5] as usize,
                    },
                    duplicates: build.duplicates as usize,
                    warnings: build.warnings as usize,
                    warning_messages: build.warning_messages.clone(),
                    database: build.database.clone(),
                    manifest: build.manifest.clone(),
                    checksums: build.checksums.clone(),
                    report: build.report.clone(),
                })
                .collect();
            self.completed_people = self
                .completed_builds
                .iter()
                .map(|build| build.patient_id.clone())
                .collect();
            self.usb_image = if restored.image_valid {
                restored
                    .snapshot
                    .image
                    .as_ref()
                    .map(|image| UsbImageResult {
                        root: image.root.clone(),
                        manifest: image.manifest.clone(),
                        patients: image.patients as usize,
                        files: image.files as usize,
                        bytes: image.bytes,
                    })
            } else {
                None
            };
            self.observation_review.clear();
            self.pending_conflict_choices = restored.snapshot.conflict_choices.clone();
            self.observation_review_needs_rediscovery = true;
            self.start_observation_conflict_discovery(true);
            self.confirm_resume = false;
            let has_unsaved_drafts = restored.snapshot.drafts.iter().any(|draft| draft.dirty);
            self.status = if has_unsaved_drafts {
                "Seduta ripresa; una bozza non salvata richiede riapertura manuale.".into()
            } else {
                "Seduta ripresa; scelte conflitti osservazioni da ricontrollare.".into()
            };
            self.warning_status = has_unsaved_drafts.then(|| self.status.clone());
        }
    }

    fn receive_snapshot_job(&mut self, context: &egui::Context) {
        let result = match self.snapshot_job.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => result,
            None | Some(Err(mpsc::TryRecvError::Empty)) => return,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.snapshot_job = None;
                self.status = "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato.".into();
                self.mark_status_error();
                return;
            }
        };
        self.snapshot_job = None;
        match result {
            SnapshotJob::Saved(result) => match *result {
                Ok(()) => {
                    self.status =
                        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio."
                            .into();
                    self.exit_authorized = true;
                    context.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(error) => {
                    self.status = format!("Salvataggio seduta fallito: {error}");
                    self.mark_status_error();
                }
            },
            SnapshotJob::Loaded(result) => match *result {
                Ok(snapshot) => {
                    if self.profile.as_ref().is_some_and(|profile| {
                        profile.source_path() == snapshot.snapshot.profile_path
                    }) {
                        self.resume_snapshot = Some(snapshot);
                        self.confirm_resume = true;
                    }
                }
                Err(_) => {
                    self.status = "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati.".into();
                    self.mark_status_error();
                }
            },
        }
    }

    fn effective_config(&self) -> Option<AccountsConfig> {
        trace_desktop_call!("desktop::DesktopApp::effective_config", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selections" => trace_selections(&self.selections),
        ], output trace_optional_config, || {
        let profile = self.profile.as_ref()?;
        let base_directory = profile.base_directory();
        let mut config = profile.accounts().clone();
        for (person, selection) in config.people.iter_mut().zip(&self.selections) {
            person.enabled = selection.selected;
            person.source_documents =
                resolve_session_path(base_directory, &selection.source_documents);
            person.metadata_directory =
                resolve_session_path(base_directory, &selection.metadata_directory);
            person.local_build = resolve_session_path(base_directory, &selection.local_build);
        }
        Some(config)
        })
    }

    fn start_preflight(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::start_preflight", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        if self
            .selections
            .iter()
            .filter(|person| person.selected)
            .any(|person| {
                [
                    &person.source_documents,
                    &person.metadata_directory,
                    &person.local_build,
                ]
                .iter()
                .any(|path| path.as_os_str().is_empty())
            })
        {
            self.status =
                "Completa tutti i percorsi delle persone selezionate prima del preflight."
                    .to_owned();
            return;
        }
        let Some(config) = self.effective_config() else {
            return;
        };
        let Some(profile) = &self.profile else {
            return;
        };
        let root = profile.base_directory().to_path_buf();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = None;
        self.review = None;
        self.observation_import = None;
        self.build_failure = None;
        self.status_trace = None;
        self.completed_people.clear();
        self.completed_builds.clear();
        self.completed_build_input_fingerprints.clear();
        self.usb_image = None;
        #[cfg(target_os = "linux")]
        {
            self.usb_target = None;
            self.usb_volume = None;
            self.usb_copy = None;
            self.confirm_usb_target = false;
        }
        self.status = "Controllo privacy, metadati, documenti e duplicati…".to_owned();
        let observation_exclusions = self.observation_review.exclusions();
        self.launch_operation_worker(Activity::Preflight, move |_| {
            let progress_sender = sender.clone();
            let result = review_profile_with_progress(&config, &root, &observation_exclusions, |completed, total| {
                let _ = progress_sender.send(DesktopEvent::Progress(OperationEvent::Progress {
                    phase: OperationPhase::Preparing,
                    completed,
                    total: Some(total.max(1)),
                }));
            });
            let outcome = outcome_from_operation_result(&result);
            let _ = sender.send(DesktopEvent::Preflight(result));
            outcome
        });
        })
    }

    fn start_build(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::start_build", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        let Some(config) = self.effective_config() else {
            return;
        };
        let selected = config
            .people
            .iter()
            .filter(|person| person.enabled)
            .cloned()
            .collect::<Vec<_>>();
        if selected.is_empty() {
            self.status = "Seleziona almeno una persona prima di avviare la build.".to_owned();
            return;
        }
        let profile_path = config.path.clone();
        let Some(expected_profile_fingerprint) = self.loaded_profile_fingerprint.clone() else {
            self.status = "Ricarica il profilo prima di avviare la build.".to_owned();
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let cancellation = CancellationToken::default();
        self.receiver = Some(receiver);
        self.cancellation = Some(cancellation.clone());
        self.progress = Some(0.0);
        self.completed_people.clear();
        self.completed_builds.clear();
        self.completed_build_input_fingerprints.clear();
        self.build_failure = None;
        self.usb_image = None;
        #[cfg(target_os = "linux")]
        {
            self.usb_target = None;
            self.usb_volume = None;
            self.confirm_usb_target = false;
            self.usb_copy = None;
        }
        self.status =
            "Build in corso; l'annullamento viene applicato al termine della persona corrente."
                .to_owned();
        let excluded = self.excluded_duplicates.clone();
        let observation_exclusions = self.observation_review.exclusions();
        self.launch_session_worker(move || {
            let build_input_fingerprints = fingerprint_selected_inputs(&selected, &cancellation, |person| {
                session_snapshot::input_fingerprint(
                    &person.source_documents,
                    &person.metadata_directory,
                    &external_config_inputs(person),
                )
            });
            let build_input_fingerprints = match build_input_fingerprints {
                Ok(Some(fingerprints)) => fingerprints,
                Ok(None) => {
                    let _ = sender.send(DesktopEvent::Terminal(OperationEvent::Cancelled));
                    return;
                }
                Err(error) => {
                    let _ = sender.send(DesktopEvent::Terminal(OperationEvent::Failed(
                        build_input_fingerprint_error(&error),
                    )));
                    return;
                }
            };
            let _ = sender.send(DesktopEvent::BuildInputsFingerprinted(build_input_fingerprints.clone()));
            build_selected_people_progress(selected, cancellation, sender, |person, progress| {
            let paths = excluded.iter().filter(|(id, _)| id == &person.id).map(|(_, path)| path.clone()).collect::<Vec<_>>();
            let conflicts = observation_exclusions.get(&person.id).map_or(&[][..], Vec::as_slice);
            let expected = build_input_fingerprints.get(&person.id).ok_or_else(|| {
                sanikey_core::operation::OperationError::new(
                    sanikey_core::operation::ErrorCode::Configuration,
                    "Impronta input build mancante; il risultato non è riutilizzabile.",
                )
            })?;
            build_with_stable_inputs(
                person,
                expected,
                &profile_path,
                &expected_profile_fingerprint,
                || {
                build_patient_with_progress(person, BuildOptions::default(), &paths, conflicts, progress)
                },
            )
        })});
        })
    }

    fn start_observation_import(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::start_observation_import", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        let Some(config) = self.effective_config() else {
            return;
        };
        let Some(profile) = &self.profile else { return; };
        let root = profile.base_directory().to_path_buf();
        let selected = config.enabled_people().cloned().collect::<Vec<_>>();
        if selected.is_empty() {
            self.status =
                "Seleziona almeno una persona prima di importare le osservazioni.".to_owned();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = None;
        if !self.observation_review.exclusions().is_empty() { self.invalidate_observation_builds(); }
        self.observation_review.clear();
        self.observation_import = None;
        self.build_failure = None;
        self.status_trace = None;
        self.completed_people.clear();
        self.completed_builds.clear();
        self.completed_build_input_fingerprints.clear();
        self.usb_image = None;
        self.status = "Importazione delle osservazioni e rilevamento dei conflitti…".to_owned();
        self.launch_operation_worker(Activity::Observations, move |_| {
            let imported = sanikey_core::privacy::validate_runtime_privacy(&config, &root)
                .map_err(|error| ClassifiedStatus {
                    display: error.message().to_owned(),
                    trace_projection: error.trace_message_projection().to_json(),
                    errors: LocalizedOperationErrors::from_operation(String::new(), error),
                })
                .and_then(|_| import_selected_observations(&selected));
            let import_outcome = outcome_from_result(&imported, FailureCategory::Other);
            let mut summary = match imported {
                Ok(summary) => summary,
                Err(error) => {
                    let _ = sender.send(DesktopEvent::ObservationsImported(Err(error)));
                    return import_outcome;
                }
            };
            let conflicts = observation_review::discover(&selected);
            summary.conflicts = conflicts
                .as_ref()
                .ok()
                .map(|people| people.iter().map(|person| person.conflicts.len()).sum());
            let _ = sender.send(DesktopEvent::ObservationsImported(Ok(summary)));
            let outcome = outcome_from_result(&conflicts, FailureCategory::Configuration);
            let _ = sender.send(DesktopEvent::ObservationConflictsDiscovered(conflicts));
            outcome
        });
        })
    }

    /// Controlla privacy e rileva i conflitti nel worker senza modificare gli input.
    fn start_observation_conflict_discovery(&mut self, preserve_results: bool) {
        trace_desktop_call!("desktop::DesktopApp::start_observation_conflict_discovery", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        let Some(config) = self.effective_config() else { return; };
        let Some(profile) = &self.profile else { return; };
        let root = profile.base_directory().to_path_buf();
        let people = config.enabled_people().cloned().collect::<Vec<_>>();
        if people.is_empty() { return; }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = None;
        if !preserve_results {
            self.invalidate_observation_builds();
        }
        self.observation_review.clear();
        self.status = "Controllo dei conflitti tra osservazioni…".to_owned();
        self.launch_operation_worker(Activity::Observations, move |_| {
            let result = sanikey_core::privacy::validate_runtime_privacy(&config, &root)
                .map_err(|error| observation_review::DiscoveryFailure { display_name: String::new(), error })
                .and_then(|_| observation_review::discover(&people));
            let outcome = outcome_from_result(&result, FailureCategory::Configuration);
            let _ = sender.send(DesktopEvent::ObservationConflictsDiscovered(result));
            outcome
        });
        })
    }

    /// Una scelta sulle osservazioni invalida preflight e risultati derivati.
    fn invalidate_observation_builds(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::invalidate_observation_builds", fields [], || {
        self.review = None;
        self.completed_people.clear();
        self.completed_builds.clear();
        self.completed_build_input_fingerprints.clear();
        self.build_failure = None;
        self.usb_image = None;
        #[cfg(target_os = "linux")]
        {
            self.usb_target = None;
            self.usb_volume = None;
            self.usb_copy = None;
            self.confirm_usb_target = false;
        }
        })
    }

    fn start_aifa_review(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_review", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        let Some(config) = self.effective_config() else {
            return;
        };
        let people = config.enabled_people().cloned().collect::<Vec<_>>();
        if people.is_empty() {
            self.status =
                "Seleziona almeno una persona prima di rivedere i farmaci AIFA.".to_owned();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = "Caricamento dei farmaci e dei riferimenti AIFA…".to_owned();
        self.launch_operation_worker(Activity::Aifa, move |_| {
            let result = load_aifa_people(&people);
            let outcome = outcome_from_result(&result, FailureCategory::Other);
            let _ = sender.send(DesktopEvent::AifaMetadataLoaded(result));
            outcome
        });
        })
    }

    fn start_aifa_search(&mut self, person_index: usize, medication_index: usize, manual: bool) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_search", fields [
            "person_index" => TraceValue::data(person_index),
            "medication_index" => TraceValue::data(medication_index),
            "manual_query" => TraceValue::data(manual),
            "query_text" => TraceValue::data("captured by PresentedText"),
        ], || {
        let Some(people) = self.aifa_people.as_ref() else {
            return;
        };
        let Some(person) = people.get(person_index) else {
            return;
        };
        let Some(medication) = person.medications.get(medication_index) else {
            return;
        };
        let query = if manual {
            let value = medication.query.trim();
            if value.is_empty() {
                self.status = "Inserisci un testo per la ricerca manuale AIFA.".to_owned();
                return;
            }
            Some(value.to_owned())
        } else {
            None
        };
        let person_id = person.id.clone();
        let medication_id = medication.medication.id.clone();
        let medication = medication.medication.clone();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = format!("Ricerca AIFA in corso per {medication_id}…");
        self.launch_operation_worker(Activity::Aifa, move |_| {
            let search = lookup_aifa_candidate_search_localized(&medication, query.as_deref());
            let error = if search.errors.is_empty() {
                None
            } else {
                let details = |locale| search.errors.iter().filter_map(|error| error.render_for(locale)).collect::<Vec<_>>().join("; ");
                Some(main_i18n::localized_message(
                    "aifa.search.request_errors",
                    "{detail_it}",
                    "{detail_fr}",
                    [("detail_it", details(OperationLocale::ITALIAN)), ("detail_fr", details(OperationLocale::FRENCH))],
                ))
            };
            let result = search.search;
            let outcome = if result.is_some() && error.is_none() {
                Outcome::Succeeded
            } else {
                Outcome::FailedWith(FailureCategory::Other)
            };
            let _ = sender.send(DesktopEvent::AifaSearchFinished {
                person_id,
                medication_id,
                result,
                error,
            });
            outcome
        });
        })
    }

    fn start_aifa_decision(
        &mut self,
        person_index: usize,
        medication_index: usize,
        decision: AifaDecision,
    ) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_decision", fields [
            "person_index" => TraceValue::data(person_index),
            "medication_index" => TraceValue::data(medication_index),
            "decision_kind" => TraceValue::data(match &decision { AifaDecision::Confirm(_) => "confirm", AifaDecision::MarkNotApplicable => "mark_not_applicable" }),
            "candidate" => match &decision {
                AifaDecision::Confirm(candidate) => trace_aifa_candidate(candidate),
                AifaDecision::MarkNotApplicable => TraceValue::data(()),
            },
        ], || {
        self.start_aifa_decision_with_probe_result(
            person_index,
            medication_index,
            decision,
            |reference| {
                AifaProbeFailures::Localized(probe_leaflet_documents_localized(reference))
            },
        )
        })
    }

    fn start_aifa_candidate_confirmation(
        &mut self,
        person_index: usize,
        medication_index: usize,
        candidate: Box<AifaCandidate>,
    ) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_candidate_confirmation", fields [
            "person_index" => TraceValue::data(person_index),
            "medication_index" => TraceValue::data(medication_index),
            "candidate" => trace_aifa_candidate(&candidate),
        ], || {
        self.start_aifa_candidate_confirmation_with_probe_result(
            person_index,
            medication_index,
            candidate,
            |reference| {
                AifaProbeFailures::Localized(probe_leaflet_documents_localized(reference))
            },
        )
        })
    }

    #[cfg(test)]
    fn start_aifa_candidate_confirmation_with_probe(
        &mut self,
        person_index: usize,
        medication_index: usize,
        candidate: Box<AifaCandidate>,
        probe: impl FnOnce(&MedicationLeaflet) -> Vec<LeafletDownloadFailure> + Send + 'static,
    ) {
        self.start_aifa_candidate_confirmation_with_probe_result(
            person_index,
            medication_index,
            candidate,
            move |reference| AifaProbeFailures::Legacy(probe(reference)),
        );
    }

    fn start_aifa_candidate_confirmation_with_probe_result(
        &mut self,
        person_index: usize,
        medication_index: usize,
        candidate: Box<AifaCandidate>,
        probe: impl FnOnce(&MedicationLeaflet) -> AifaProbeFailures + Send + 'static,
    ) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_candidate_confirmation_with_probe", fields [
            "person_index" => TraceValue::data(person_index),
            "medication_index" => TraceValue::data(medication_index),
            "candidate" => trace_aifa_candidate(&candidate),
            "probe_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        ], || {
        record_ui_action(
            self.log_session.as_ref(),
            &mut self.log_failure,
            Activity::GuiAifaCandidateConfirmationRequested,
            DisplayControl::indexed(
                "aifa_confirm_candidate",
                person_index,
                Some(medication_index),
            ),
        );
        self.start_aifa_decision_with_probe_result(
            person_index,
            medication_index,
            AifaDecision::Confirm(candidate),
            probe,
        );
        })
    }

    fn start_aifa_decision_with_probe_result(
        &mut self,
        person_index: usize,
        medication_index: usize,
        decision: AifaDecision,
        probe: impl FnOnce(&MedicationLeaflet) -> AifaProbeFailures + Send + 'static,
    ) {
        trace_desktop_call!("desktop::DesktopApp::start_aifa_decision_with_probe", fields [
            "person_index" => TraceValue::data(person_index),
            "medication_index" => TraceValue::data(medication_index),
            "decision_kind" => TraceValue::data(match &decision { AifaDecision::Confirm(_) => "confirm", AifaDecision::MarkNotApplicable => "mark_not_applicable" }),
            "candidate" => match &decision {
                AifaDecision::Confirm(candidate) => trace_aifa_candidate(candidate),
                AifaDecision::MarkNotApplicable => TraceValue::data(()),
            },
            "probe_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        ], || {
        let Some(people) = self.aifa_people.as_ref() else {
            return;
        };
        let Some(person) = people.get(person_index) else {
            return;
        };
        let Some(medication) = person.medications.get(medication_index) else {
            return;
        };
        let person_id = person.id.clone();
        let medication_id = medication.medication.id.clone();
        let metadata_directory = person.metadata_directory.clone();
        let metadata = person.metadata.clone();
        let medication = medication.medication.clone();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = format!("Verifica e salvataggio AIFA in corso per {medication_id}…");
        self.launch_operation_worker(Activity::Aifa, move |_| {
            let result = save_aifa_decision_with_probe_result(
                &metadata_directory,
                metadata,
                &medication,
                decision,
                probe,
            );
            let outcome = outcome_from_result(&result, FailureCategory::Other);
            let _ = sender.send(DesktopEvent::AifaDecisionSaved {
                person_id,
                medication_id,
                result: Box::new(result),
            });
            outcome
        });
        })
    }

    #[cfg(target_os = "linux")]
    fn prepare_usb_image(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::prepare_usb_image", fields [
            "completed_builds" => TraceValue::data(self.completed_builds.len()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
        ], || {
        let Some(config) = self.effective_config() else {
            return;
        };
        if self.completed_builds.len() != config.enabled_people().count() {
            self.status =
                "Completa tutte le build selezionate prima di preparare l'immagine USB.".to_owned();
            return;
        }
        let builds = self.completed_builds.clone();
        let Some(first) = config.enabled_people().next() else {
            return;
        };
        let parent = first.local_build.parent().unwrap_or(&first.local_build);
        let destination = parent.join(format!(
            ".sanikey-usb-image-{}-{}",
            std::process::id(),
            NEXT_USB_IMAGE.fetch_add(1, Ordering::Relaxed)
        ));
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = Some(0.0);
        self.status = "Preparazione e validazione dell'immagine USB multi-persona…".to_owned();
        let progress_sender = sender.clone();
        self.launch_operation_worker(Activity::Usb, move |_| {
            let result = assemble_usb_image_with_progress(&config, &builds, destination, move |progress| {
                let _ = progress_sender.send(DesktopEvent::Progress(OperationEvent::Progress {
                    phase: progress.phase,
                    completed: progress.completed,
                    total: progress.total,
                }));
            });
            let outcome = outcome_from_result(&result, FailureCategory::Usb);
            let _ = sender.send(DesktopEvent::ImagePrepared(result));
            outcome
        });
        })
    }

    #[cfg(target_os = "linux")]
    fn choose_usb_target(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::choose_usb_target", fields [
            "file_dialog" => trace_egui_boundary(),
        ], || {
        self.choose_usb_target_with_picker(|| rfd::FileDialog::new().pick_folder());
        })
    }

    #[cfg(target_os = "linux")]
    fn invoke_usb_target_picker(picker: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
        trace_desktop_call!(
            "desktop::DesktopApp::invoke_usb_target_picker",
            fields ["dialog" => TraceValue::data("usb_target_folder")],
            output |result: &Option<PathBuf>| {
                TraceValue::record(&[
                    TraceField::new(
                        "state",
                        TraceValue::data(if result.is_some() {
                            "selected"
                        } else {
                            "no_selection"
                        }),
                    ),
                    TraceField::new(
                        "path",
                        result
                            .as_deref()
                            .map(trace_desktop_path)
                            .unwrap_or_else(|| TraceValue::data(())),
                    ),
                ])
            },
            picker
        )
    }

    #[cfg(target_os = "linux")]
    fn choose_usb_target_with_picker(&mut self, picker: impl FnOnce() -> Option<PathBuf>) {
        trace_desktop_call!("desktop::DesktopApp::choose_usb_target_with_picker", fields [
            "target_selected_before_call" => TraceValue::data(self.usb_target.is_some()),
            "picker_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
            "native_dialog" => trace_egui_boundary(),
        ], || {
        record_ui_action(
            self.log_session.as_ref(),
            &mut self.log_failure,
            Activity::GuiUsbTargetSelectionRequested,
            DisplayControl::new("choose_usb"),
        );
        record_native_dialog_omission(
            self.log_session.as_ref(),
            &mut self.log_failure,
            NativeDialog::UsbTargetFolder,
        );
        let Some(target) = Self::invoke_usb_target_picker(picker) else {
            return;
        };
        let worker_target = target.clone();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = None;
        self.status = "Lettura del filesystem e dello spazio libero del volume…".to_owned();
        self.launch_operation_worker(Activity::Usb, move |_| {
            let result = inspect_linux_volume(&worker_target);
            let outcome = outcome_from_result(&result, FailureCategory::Usb);
            let _ = sender.send(DesktopEvent::TargetInspected(result));
            outcome
        });
        self.usb_target = Some(target);
        self.usb_volume = None;
        self.confirm_usb_target = false;
        self.usb_copy = None;
        })
    }

    #[cfg(target_os = "linux")]
    fn copy_usb_image(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::copy_usb_image", fields [
            "image_ready" => TraceValue::data(self.usb_image.is_some()),
            "target_selected" => TraceValue::data(self.usb_target.is_some()),
            "target_confirmed" => TraceValue::data(self.confirm_usb_target),
        ], || {
        let (Some(config), Some(image), Some(target)) = (
            self.effective_config(),
            self.usb_image.clone(),
            self.usb_target.clone(),
        ) else {
            return;
        };
        let Some(strategy) = self.usb_copy_strategy.or_else(|| UsbCopyStrategy::from_config_value(&config.usb.copy_strategy)) else {
            self.status = "La strategia di copia USB configurata non è valida.".to_owned();
            self.mark_status_error();
            return;
        };
        if !self.confirm_usb_target {
            self.status = "Conferma esplicitamente la destinazione prima della copia.".to_owned();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.progress = Some(0.0);
        self.status = "Copia USB in corso; verifica finale in attesa…".to_owned();
        let progress_sender = sender.clone();
        self.launch_session_worker(move || {
            let run = mirror_validated_usb_image_on_linux_volume_with_strategy_and_progress(
                &config,
                &image.root,
                &target,
                &CancellationToken::default(),
                strategy,
                move |progress| {
                    let _ = progress_sender.send(DesktopEvent::UsbProgress(OperationEvent::Progress {
                        phase: progress.phase,
                        completed: progress.completed,
                        total: progress.total,
                    }));
                },
            );
            let _ = sender.send(DesktopEvent::UsbCopied(run.outcome));
        });
        })
    }

    #[cfg(target_os = "linux")]
    fn discover_format_devices(&mut self) {
        if self.worker_handle.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = "Ricerca dei dispositivi USB…".into();
        self.launch_session_worker(move || {
            let _ = sender.send(DesktopEvent::FormatDevices(
                sanikey_core::linux_format::discover_linux_usb_devices(),
            ));
        });
    }

    #[cfg(target_os = "linux")]
    fn format_selected_usb(&mut self) {
        let Some(device) = self.format_device.clone() else {
            return;
        };
        let identifier = format!("/dev/{}", device.kernel_name);
        if !format_dialog::consume_confirmation(
            &mut self.format_acknowledged,
            &mut self.format_typed_device,
            &identifier,
        ) {
            self.status =
                "Conferma l'avviso e digita l'identificatore completo del dispositivo.".into();
            return;
        }
        let request = sanikey_core::linux_format::LinuxUsbFormatRequest {
            device,
            label: self.format_label.trim().to_owned(),
        };
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status =
            "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…"
                .into();
        self.launch_session_worker(move || {
            let _ = sender.send(DesktopEvent::UsbFormatted(
                sanikey_core::linux_format::format_linux_usb(&request),
            ));
        });
    }

    fn receive_worker_events(&mut self) {
        self.invalidate_status_trace_if_changed();
        let trace = trace_current(
            Component::Desktop,
            "desktop::DesktopApp::receive_worker_events",
            || {
                vec![TraceField::new(
                    "receiver_active",
                    TraceValue::data(self.receiver.is_some()),
                )]
            },
        );
        let mut messages = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = &self.receiver {
            loop {
                match receiver.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        let event_count = messages.len();
        let event_payloads = trace.as_ref().map(|_| trace_desktop_events(&messages));
        for message in messages {
            match message {
                DesktopEvent::Preflight(Ok(review)) => {
                    self.excluded_duplicates.clear();
                    self.status = format!(
                        "Controlli completati per {} persone. {}.",
                        review.selected_people.len(),
                        preflight_document_totals(
                            &review,
                            &self.excluded_duplicates,
                            self.settings.language
                        )
                    );
                    self.review = Some(review);
                    self.result_status = Some(self.status.clone());
                    self.progress = Some(1.0);
                    self.receiver = None;
                }
                DesktopEvent::Preflight(Err(error)) => {
                    let (status, projection) = localized_operation_status(
                        "Preflight fallito: ".to_owned(),
                        format!("{}: ", error.code().as_str()),
                        error,
                    );
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.receiver = None;
                    self.review = None;
                }
                DesktopEvent::ObservationsImported(Ok(summary)) => {
                    let has_warnings = !summary.warnings.is_empty() || summary.conflicts.is_none();
                    self.status = format!(
                        "Importazione completata: {} persone, {} serie, {} osservazioni, {} avvisi; conflitti rilevati: {}.",
                        summary.people,
                        summary.series,
                        summary.points,
                        summary.warnings.len(),
                        summary.conflicts.map_or_else(
                            || "non disponibili".to_owned(),
                            |count| count.to_string()
                        )
                    );
                    if has_warnings {
                        self.warning_status = Some(self.status.clone());
                    } else {
                        self.result_status = Some(self.status.clone());
                    }
                    self.observation_import = Some(summary);
                    self.receiver = None;
                }
                DesktopEvent::ObservationsImported(Err(error)) => {
                    let prefix = "Importazione osservazioni fallita: ";
                    let status = LocalizedStatus::new(prefix.to_owned(), error.errors);
                    let projection = status_error_projection(
                        prefix,
                        trace_desktop_projection(&error.trace_projection),
                    );
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.receiver = None;
                }
                DesktopEvent::ObservationConflictsDiscovered(Ok(people)) => {
                    let count = people
                        .iter()
                        .map(|person| person.conflicts.len())
                        .sum::<usize>();
                    self.observation_review.replace(people);
                    if self.observation_review_needs_rediscovery {
                        let choices = self.pending_conflict_choices.clone();
                        for choice in choices.into_iter().filter(|choice| choice.selected) {
                            let matching = self
                                .observation_review
                                .people()
                                .iter()
                                .find(|person| person.person_id == choice.person_id)
                                .map(|person| {
                                    person
                                        .conflicts
                                        .iter()
                                        .filter(|conflict| conflict.point_id() == choice.point_id)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default();
                            if matching.len() == 1 {
                                let _ = self.observation_review.set_selected(
                                    &choice.person_id,
                                    &matching[0],
                                    true,
                                );
                            }
                        }
                        self.pending_conflict_choices.clear();
                        self.observation_review_needs_rediscovery = false;
                    }
                    let message = main_i18n::localized_message(
                        "observations.conflict.discovery_complete",
                        "Conflitti osservazioni rilevati: {count}. Nessun punto è escluso senza scelta esplicita.",
                        "Conflits d’observations détectés : {count}. Aucun point n’est exclu sans choix explicite.",
                        [("count", count.to_string())],
                    );
                    self.set_localized_status(LocalizedStatus::new(
                        String::new(),
                        LocalizedOperationErrors::from_localized_message(message),
                    ));
                    self.receiver = None;
                }
                DesktopEvent::ObservationConflictsDiscovered(Err(failure)) => {
                    let context = if failure.display_name.is_empty() {
                        String::new()
                    } else {
                        format!("{}: ", failure.display_name)
                    };
                    let (status, projection) = localized_operation_status(
                        "Ricerca conflitti osservazioni fallita: ".to_owned(),
                        context,
                        failure.error,
                    );
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.receiver = None;
                }
                DesktopEvent::AifaMetadataLoaded(Ok(people)) => {
                    self.aifa_error_statuses.clear();
                    let medication_count = people
                        .iter()
                        .map(|person| person.medications.len())
                        .sum::<usize>();
                    let message = main_i18n::localized_message(
                        "aifa.metadata.loaded",
                        "Farmaci caricati: {medications} in {people} persone. Cerca e conferma i riferimenti AIFA.",
                        "Médicaments chargés : {medications} pour {people} personnes. Recherchez et confirmez les références AIFA.",
                        [
                            ("medications", medication_count.to_string()),
                            ("people", people.len().to_string()),
                        ],
                    );
                    self.set_localized_status(LocalizedStatus::new(
                        String::new(),
                        LocalizedOperationErrors::from_localized_message(message),
                    ));
                    self.aifa_people = Some(people);
                    self.receiver = None;
                }
                DesktopEvent::AifaMetadataLoaded(Err(error)) => {
                    self.set_localized_status(LocalizedStatus::new(
                        "Caricamento metadati AIFA fallito: ".to_owned(),
                        error,
                    ));
                    self.mark_status_error();
                    self.aifa_people = None;
                    self.receiver = None;
                }
                DesktopEvent::AifaSearchFinished {
                    person_id,
                    medication_id,
                    result,
                    error,
                } => {
                    let search_failed = result.is_none() || error.is_some();
                    if search_failed {
                        self.aifa_error_statuses
                            .insert((person_id.clone(), medication_id.clone()));
                        self.pending_aifa_error_scroll =
                            Some((person_id.clone(), medication_id.clone()));
                    } else {
                        self.aifa_error_statuses
                            .remove(&(person_id.clone(), medication_id.clone()));
                    }
                    if let Some(medication) = self
                        .aifa_people
                        .as_mut()
                        .and_then(|people| people.iter_mut().find(|person| person.id == person_id))
                        .and_then(|person| {
                            person
                                .medications
                                .iter_mut()
                                .find(|item| item.medication.id == medication_id)
                        })
                    {
                        medication.selected_candidate = None;
                        medication.search = result.clone();
                        let localized = match result {
                            None => {
                                let detail_it = error
                                    .as_ref()
                                    .and_then(|message| {
                                        message.render_for(OperationLocale::ITALIAN)
                                    })
                                    .unwrap_or_default();
                                let detail_fr = error
                                    .as_ref()
                                    .and_then(|message| message.render_for(OperationLocale::FRENCH))
                                    .unwrap_or_default();
                                if error.is_some() {
                                    main_i18n::localized_message(
                                        "aifa.search.unavailable_detail",
                                        "Servizio AIFA non disponibile: {detail_it}. Nessun riferimento modificato.",
                                        "Service AIFA indisponible : {detail_fr}. Aucune référence n’a été modifiée.",
                                        [("detail_it", detail_it), ("detail_fr", detail_fr)],
                                    )
                                } else {
                                    main_i18n::localized_message(
                                        "aifa.search.unavailable",
                                        "Servizio AIFA non disponibile; nessun riferimento modificato.",
                                        "Service AIFA indisponible ; aucune référence n’a été modifiée.",
                                        [],
                                    )
                                }
                            }
                            Some(search) if error.is_some() => {
                                let detail_it = error
                                    .as_ref()
                                    .and_then(|message| {
                                        message.render_for(OperationLocale::ITALIAN)
                                    })
                                    .unwrap_or_default();
                                let detail_fr = error
                                    .as_ref()
                                    .and_then(|message| message.render_for(OperationLocale::FRENCH))
                                    .unwrap_or_default();
                                main_i18n::localized_message(
                                    "aifa.search.partial",
                                    "Ricerca AIFA incompleta: {detail_it}. Risultati parziali: {exact} candidati esatti, {review} da rivedere.",
                                    "Recherche AIFA incomplète : {detail_fr}. Résultats partiels : {exact} candidats exacts, {review} à examiner.",
                                    [
                                        ("detail_it", detail_it),
                                        ("detail_fr", detail_fr),
                                        ("exact", search.exact.len().to_string()),
                                        ("review", search.review.len().to_string()),
                                    ],
                                )
                            }
                            Some(search) if search.all_candidates.is_empty() => {
                                main_i18n::localized_message(
                                    "aifa.search.no_candidates",
                                    "Nessun candidato restituito da AIFA.",
                                    "Aucun candidat retourné par l’AIFA.",
                                    [],
                                )
                            }
                            Some(search) => main_i18n::localized_message(
                                "aifa.search.candidate_counts",
                                "{exact} candidati esatti, {review} da rivedere.",
                                "{exact} candidats exacts, {review} à examiner.",
                                [
                                    ("exact", search.exact.len().to_string()),
                                    ("review", search.review.len().to_string()),
                                ],
                            ),
                        };
                        medication.status = localized
                            .render_for(OperationLocale::ITALIAN)
                            .expect("template italiano AIFA presente");
                        medication.localized_status = Some(localized.clone());
                        if search_failed {
                            self.set_localized_status(LocalizedStatus::new(
                                String::new(),
                                LocalizedOperationErrors::from_localized_message(localized),
                            ));
                            self.mark_status_error();
                        } else {
                            self.status = format!("Ricerca AIFA completata per {medication_id}.");
                        }
                    }
                    self.receiver = None;
                }
                DesktopEvent::AifaDecisionSaved {
                    person_id,
                    medication_id,
                    result,
                } => {
                    match *result {
                        Ok(saved) => {
                            self.aifa_error_statuses
                                .remove(&(person_id.clone(), medication_id.clone()));
                            if let Some(person) = self.aifa_people.as_mut().and_then(|people| {
                                people.iter_mut().find(|person| person.id == person_id)
                            }) {
                                person.metadata = saved.metadata;
                                if let Some(medication) = person
                                    .medications
                                    .iter_mut()
                                    .find(|item| item.medication.id == medication_id)
                                {
                                    medication.search = None;
                                    medication.selected_candidate = None;
                                    medication.status = saved.status.clone();
                                    medication.localized_status =
                                        Some(saved.localized_status.clone());
                                }
                            }
                            self.set_localized_status(LocalizedStatus::new(
                                String::new(),
                                LocalizedOperationErrors::from_localized_message(
                                    saved.localized_status,
                                ),
                            ));
                        }
                        Err(error) => {
                            self.aifa_error_statuses
                                .insert((person_id.clone(), medication_id.clone()));
                            self.pending_aifa_error_scroll =
                                Some((person_id.clone(), medication_id.clone()));
                            let message = main_i18n::localized_message(
                                "aifa.decision.not_saved",
                                "Riferimento AIFA non salvato: {detail_it}",
                                "Référence AIFA non enregistrée : {detail_fr}",
                                [
                                    ("detail_it", error.render(OperationLocale::ITALIAN)),
                                    ("detail_fr", error.render(OperationLocale::FRENCH)),
                                ],
                            );
                            if let Some(medication) = self
                                .aifa_people
                                .as_mut()
                                .and_then(|people| {
                                    people.iter_mut().find(|person| person.id == person_id)
                                })
                                .and_then(|person| {
                                    person
                                        .medications
                                        .iter_mut()
                                        .find(|item| item.medication.id == medication_id)
                                })
                            {
                                medication.status = message
                                    .render_for(OperationLocale::ITALIAN)
                                    .unwrap_or_default();
                                medication.localized_status = Some(message);
                            }
                            self.set_localized_status(LocalizedStatus::new(
                                "Riferimento AIFA non salvato: ".to_owned(),
                                error,
                            ));
                            self.mark_status_error();
                        }
                    }
                    self.receiver = None;
                }
                DesktopEvent::PatientBuilt(result) => {
                    self.completed_people.push(result.patient_id.clone());
                    self.completed_builds.push(result);
                }
                DesktopEvent::BuildInputsFingerprinted(fingerprints) => {
                    self.completed_build_input_fingerprints = fingerprints;
                }
                DesktopEvent::ImagePrepared(Ok(image)) => {
                    self.progress = Some(1.0);
                    self.status = format!(
                        "Immagine pronta e validata: {} persone, {} file, {} byte.",
                        image.patients, image.files, image.bytes
                    );
                    self.result_status = Some(self.status.clone());
                    self.usb_image = Some(image);
                    self.receiver = None;
                }
                DesktopEvent::ImagePrepared(Err(error)) => {
                    let context = format!("{}: ", error.code().as_str());
                    let (status, projection) = localized_operation_status(
                        "Preparazione immagine fallita: ".to_owned(),
                        context,
                        error,
                    );
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::TargetInspected(Ok(volume)) => {
                    let message = main_i18n::localized_message(
                        "usb.volume.inspected",
                        "Volume Linux letto. Verifica target e conferma prima della copia.",
                        "Volume Linux lu. Vérifiez la cible et confirmez avant la copie.",
                        [],
                    );
                    self.set_localized_status(LocalizedStatus::new(
                        String::new(),
                        LocalizedOperationErrors::from_localized_message(message),
                    ));
                    self.usb_volume = Some(volume);
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::TargetInspected(Err(error)) => {
                    let context = format!("{}: ", error.code().as_str());
                    let (status, projection) = localized_operation_status(
                        "Target USB non disponibile: ".to_owned(),
                        context,
                        error,
                    );
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.usb_target = None;
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbCopied(OperationOutcome::Succeeded(result)) => {
                    self.progress = Some(1.0);
                    self.status = "Copia completata e immagine USB validata sul volume.".to_owned();
                    self.result_status = Some(self.status.clone());
                    self.usb_copy = Some(result);
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbCopied(OperationOutcome::Cancelled) => {
                    self.status = "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia.".to_owned();
                    self.warning_status = Some(self.status.clone());
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbCopied(OperationOutcome::Failed(error)) => {
                    let prefix = format!("Copia USB fallita ({}): ", error.code().as_str());
                    let (status, projection) =
                        localized_operation_status(prefix, String::new(), error);
                    self.set_localized_status_with_trace_projection(status, projection);
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::FormatDevices(Ok(devices)) => {
                    self.format_devices = devices;
                    self.format_device = None;
                    self.format_typed_device.clear();
                    self.format_acknowledged = false;
                    self.status = if self.format_devices.is_empty() {
                        "Nessun dispositivo USB idoneo trovato.".into()
                    } else {
                        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere."
                            .into()
                    };
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::FormatDevices(Err(error)) => {
                    self.status = format!("Ricerca USB fallita: {error}");
                    self.mark_status_error();
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbFormatted(Ok(report)) => {
                    self.usb_target = None;
                    self.usb_volume = None;
                    self.usb_copy = None;
                    self.status = format!(
                        "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: {:?}.",
                        report.completed
                    );
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbFormatted(Err(error)) => {
                    self.status = format!(
                        "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: {error}"
                    );
                    self.mark_status_error();
                    self.receiver = None;
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbProgress(OperationEvent::Progress {
                    phase,
                    completed,
                    total,
                }) => {
                    self.progress = bounded_live_progress(completed, total);
                    let label = match phase {
                        OperationPhase::Preparing => main_i18n::ProgressLabel::Preparing,
                        OperationPhase::Processing => main_i18n::ProgressLabel::Processing,
                        OperationPhase::Finalizing => main_i18n::ProgressLabel::Finalizing,
                    };
                    self.status = main_i18n::usb_progress_status(
                        self.settings.language,
                        label,
                        completed,
                        total,
                    );
                }
                #[cfg(target_os = "linux")]
                DesktopEvent::UsbProgress(_) => {}
                DesktopEvent::Progress(event) => match event {
                    OperationEvent::Started { .. } => {
                        self.status = main_i18n::progress_status(
                            self.settings.language,
                            main_i18n::ProgressLabel::Started,
                            0,
                            None,
                        );
                    }
                    OperationEvent::Progress {
                        phase,
                        completed,
                        total,
                    } => {
                        if let Some(next) = bounded_live_progress(completed, total) {
                            self.progress =
                                Some(self.progress.map_or(next, |previous| previous.max(next)));
                        }
                        let label = match phase {
                            OperationPhase::Preparing => main_i18n::ProgressLabel::Preparing,
                            OperationPhase::Processing => main_i18n::ProgressLabel::Processing,
                            OperationPhase::Finalizing => main_i18n::ProgressLabel::Finalizing,
                        };
                        self.status = main_i18n::progress_status(
                            self.settings.language,
                            label,
                            completed,
                            total,
                        );
                    }
                    _ => {}
                },
                DesktopEvent::Terminal(event) => {
                    match event {
                        OperationEvent::Succeeded => {
                            self.status = "Build completata.".to_owned();
                            self.result_status = Some(self.status.clone());
                            self.progress = Some(1.0);
                        }
                        OperationEvent::Cancelled => {
                            self.status = "Build annullata al punto sicuro.".to_owned();
                        }
                        OperationEvent::Failed(error) => {
                            let prefix = format!("Build fallita ({}): ", error.code().as_str());
                            let (status, projection) =
                                localized_operation_status(prefix, String::new(), error);
                            self.build_failure = Some(LocalizedBuildFailure {
                                status: status.clone(),
                                trace_projection: projection.to_json(),
                            });
                            self.set_localized_status_with_trace_projection(status, projection);
                        }
                        _ => {
                            self.status = "Evento terminale inatteso.".to_owned();
                            self.mark_status_error();
                        }
                    }
                    self.receiver = None;
                    self.cancellation = None;
                }
            }
        }
        if disconnected && self.receiver.is_some() {
            self.receiver = None;
            self.cancellation = None;
            self.status = "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale.".to_owned();
            self.mark_status_error();
        }
        self.invalidate_status_trace_if_changed();
        if self.receiver.is_none()
            && self
                .worker_handle
                .as_ref()
                .is_some_and(JoinHandle::is_finished)
        {
            self.join_worker();
        }
        if let Some(trace) = trace {
            let event_payloads = event_payloads.expect("payload creato con span Trace");
            let result = TraceValue::record(&[
                TraceField::new("event_count", TraceValue::data(event_count)),
                TraceField::new("event_payloads", event_payloads),
                TraceField::new("disconnected", TraceValue::data(disconnected)),
                TraceField::new("status", self.trace_status_text()),
                TraceField::new(
                    "progress",
                    self.progress
                        .filter(|value| value.is_finite())
                        .map_or(TraceValue::data(()), TraceValue::data),
                ),
                TraceField::new("review_loaded", TraceValue::data(self.review.is_some())),
                TraceField::new(
                    "aifa_people_count",
                    TraceValue::data(self.aifa_people.as_ref().map_or(0, Vec::len)),
                ),
                TraceField::new(
                    "completed_builds",
                    TraceValue::data(self.completed_builds.len()),
                ),
                TraceField::new(
                    "usb_image_ready",
                    TraceValue::data(self.usb_image.is_some()),
                ),
                #[cfg(target_os = "linux")]
                TraceField::new(
                    "usb_volume_ready",
                    TraceValue::data(self.usb_volume.is_some()),
                ),
                #[cfg(target_os = "linux")]
                TraceField::new("usb_copy_ready", TraceValue::data(self.usb_copy.is_some())),
            ]);
            let _ = trace.finish(result);
        }
    }

    fn join_worker(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::join_worker", fields [
            "worker_present" => TraceValue::data(self.worker_handle.is_some()),
            "worker_finished" => TraceValue::data(self.worker_handle.as_ref().is_some_and(JoinHandle::is_finished)),
        ], || {
        if let Some(worker) = self.worker_handle.take()
            && worker.join().is_err()
        {
            self.log_action_error =
                Some("Il worker desktop si è interrotto in modo inatteso.".to_owned());
        }
        })
    }

    fn exit_without_saving(&mut self, context: &egui::Context) {
        self.confirm_exit = false;
        self.exit_authorized = true;
        if self.worker_handle.is_some() {
            self.begin_shutdown();
        } else {
            context.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        }
    }

    fn begin_shutdown(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::begin_shutdown", fields [
            "already_requested" => TraceValue::data(self.shutdown_requested_at.is_some()),
            "worker_active" => TraceValue::data(self.worker_handle.is_some()),
            "cancellation_available" => TraceValue::data(self.cancellation.is_some()),
            "log_active" => TraceValue::data(self.log_session.is_some()),
        ], || {
        if self.shutdown_requested_at.is_some() {
            return;
        }
        self.shutdown_requested_at = Some(std::time::Instant::now());
        if let Some(cancellation) = &self.cancellation {
            cancellation.cancel();
        }
        if let Some(session) = &self.log_session
            && session.shutdown_pending(Component::Desktop).is_err()
        {
            self.log_failure = true;
        }
        self.status =
            "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento."
                .to_owned();
        })
    }

    fn force_incomplete_shutdown(&mut self, context: &egui::Context) {
        trace_desktop_call!("desktop::DesktopApp::force_incomplete_shutdown", fields [
            "native_window" => trace_egui_boundary(),
            "marker_write_failed" => TraceValue::data(self.shutdown_marker_write_failed),
            "worker_active" => TraceValue::data(self.worker_handle.is_some()),
            "log_active" => TraceValue::data(self.log_session.is_some()),
        ], || {
        if self.shutdown_marker_write_failed {
            self.shutdown_incomplete = true;
            self.status = "Chiusura autorizzata senza aggiornamento completo del log.".to_owned();
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self
            .log_session
            .as_ref()
            .is_some_and(|session| session.shutdown_incomplete(Component::Desktop).is_err())
        {
            self.log_failure = true;
            self.shutdown_marker_write_failed = true;
            self.log_action_error = Some(
                "Impossibile scrivere nel log l'esito di chiusura. La registrazione resta incompleta; conferma di nuovo per chiudere senza aggiornare il file.".into(),
            );
            return;
        }
        self.shutdown_incomplete = true;
        self.log_action_error = self.log_session.as_ref().map(|_| {
            "Chiusura forzata con worker attivo: la sessione di registrazione è incompleta.".into()
        });
        self.status = "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti.".to_owned();
        context.send_viewport_cmd(egui::ViewportCommand::Close);
        })
    }
}

fn resolve_session_path(base_directory: &Path, path: &Path) -> PathBuf {
    trace_desktop_call!("desktop::resolve_session_path", fields ["base_directory" => trace_desktop_path(base_directory), "path" => trace_desktop_path(path)], output trace_path_result, || {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_directory.join(path)
    }
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProfilePathIssue {
    EmptyFolderPath,
    NotDirectory,
    FolderNotWritable,
    FolderMissing,
    DestinationAncestorIsFile,
    AncestorNotWritable,
    AncestorCannotBeChecked,
    PathCannotBeAccessed,
    ProfileNotRegularFile,
    ProfileMissing,
    ProfileCannotBeAccessed,
}

/// Fornisce messaggi distinti per gli esiti di controllo dei percorsi del profilo.
impl ProfilePathIssue {
    fn text(self, language: settings::Language) -> &'static str {
        let index = match self {
            Self::EmptyFolderPath => 0,
            Self::NotDirectory => 1,
            Self::FolderNotWritable => 2,
            Self::FolderMissing => 3,
            Self::DestinationAncestorIsFile => 4,
            Self::AncestorNotWritable => 5,
            Self::AncestorCannotBeChecked => 6,
            Self::PathCannotBeAccessed => 7,
            Self::ProfileNotRegularFile => 8,
            Self::ProfileMissing => 9,
            Self::ProfileCannotBeAccessed => 10,
        };
        let translations = match language {
            settings::Language::German => Some([
                "Geben Sie den Ordnerpfad an.",
                "Der angegebene Pfad ist kein Ordner.",
                "Der vorhandene Ordner ist nicht beschreibbar.",
                "Der angegebene Ordner existiert nicht.",
                "Das Ziel kann nicht erstellt werden: Ein übergeordneter Pfad ist eine Datei.",
                "Der übergeordnete Ordner ist nicht beschreibbar; das Ziel kann möglicherweise nicht erstellt werden.",
                "Der übergeordnete Zielordner kann nicht geprüft werden.",
                "Auf den angegebenen Pfad kann nicht zugegriffen werden.",
                "Die konfigurierte Datei fehlt oder ist keine reguläre Datei.",
                "Die konfigurierte Datei wurde nicht gefunden.",
                "Auf die konfigurierte Datei kann nicht zugegriffen werden.",
            ]),
            settings::Language::Spanish => Some([
                "Indica la ruta de la carpeta.",
                "La ruta indicada no es una carpeta.",
                "No se puede escribir en la carpeta existente.",
                "La carpeta indicada no existe.",
                "No se puede crear el destino: una ruta superior es un archivo.",
                "No se puede escribir en la carpeta superior; quizá no se pueda crear el destino.",
                "No se puede comprobar la carpeta superior del destino.",
                "No se puede acceder a la ruta indicada.",
                "El archivo configurado no existe o no es un archivo normal.",
                "No se encontró el archivo configurado.",
                "No se puede acceder al archivo configurado.",
            ]),
            settings::Language::Chinese => Some([
                "请输入文件夹路径。",
                "指定路径不是文件夹。",
                "现有文件夹不可写。",
                "指定的文件夹不存在。",
                "无法创建目标：上级路径是文件。",
                "上级文件夹不可写，可能无法创建目标。",
                "无法检查目标的上级文件夹。",
                "无法访问指定路径。",
                "配置的文件不存在或不是普通文件。",
                "未找到配置的文件。",
                "无法访问配置的文件。",
            ]),
            settings::Language::Arabic => Some([
                "أدخل مسار المجلد.",
                "المسار المحدد ليس مجلدًا.",
                "لا يمكن الكتابة في المجلد الموجود.",
                "المجلد المحدد غير موجود.",
                "لا يمكن إنشاء الوجهة لأن مسارًا أصلًا هو ملف.",
                "لا يمكن الكتابة في المجلد الأصل؛ قد يتعذر إنشاء الوجهة.",
                "لا يمكن التحقق من المجلد الأصل للوجهة.",
                "لا يمكن الوصول إلى المسار المحدد.",
                "الملف المضبوط غير موجود أو ليس ملفًا عاديًا.",
                "لم يُعثر على الملف المضبوط.",
                "لا يمكن الوصول إلى الملف المضبوط.",
            ]),
            _ => None,
        };
        if let Some(translations) = translations {
            return translations[index];
        }
        match (language, self) {
            (settings::Language::Italian, Self::EmptyFolderPath) => {
                "Indica il percorso della cartella."
            }
            (settings::Language::French, Self::EmptyFolderPath) => "Indiquez le chemin du dossier.",
            (settings::Language::Italian, Self::NotDirectory) => {
                "Il percorso indicato non è una cartella."
            }
            (settings::Language::French, Self::NotDirectory) => {
                "Le chemin indiqué n’est pas un dossier."
            }
            (settings::Language::Italian, Self::FolderNotWritable) => {
                "La cartella esistente risulta non scrivibile."
            }
            (settings::Language::French, Self::FolderNotWritable) => {
                "Le dossier existant n’est pas accessible en écriture."
            }
            (settings::Language::Italian, Self::FolderMissing) => {
                "La cartella indicata non esiste."
            }
            (settings::Language::French, Self::FolderMissing) => "Le dossier indiqué n’existe pas.",
            (settings::Language::Italian, Self::DestinationAncestorIsFile) => {
                "La destinazione non è creabile: un percorso antenato è un file."
            }
            (settings::Language::French, Self::DestinationAncestorIsFile) => {
                "La destination ne peut pas être créée : un chemin parent est un fichier."
            }
            (settings::Language::Italian, Self::AncestorNotWritable) => {
                "La cartella antenata risulta non scrivibile: la destinazione potrebbe non essere creabile."
            }
            (settings::Language::French, Self::AncestorNotWritable) => {
                "Le dossier parent n’est pas accessible en écriture : la destination risque de ne pas pouvoir être créée."
            }
            (settings::Language::Italian, Self::AncestorCannotBeChecked) => {
                "Non è possibile verificare la cartella antenata della destinazione."
            }
            (settings::Language::French, Self::AncestorCannotBeChecked) => {
                "Impossible de vérifier le dossier parent de la destination."
            }
            (settings::Language::Italian, Self::PathCannotBeAccessed) => {
                "Non è possibile accedere al percorso indicato."
            }
            (settings::Language::French, Self::PathCannotBeAccessed) => {
                "Impossible d’accéder au chemin indiqué."
            }
            (settings::Language::Italian, Self::ProfileNotRegularFile) => {
                "Il file configurato non esiste oppure non è un file regolare."
            }
            (settings::Language::French, Self::ProfileNotRegularFile) => {
                "Le fichier configuré n’existe pas ou n’est pas un fichier ordinaire."
            }
            (settings::Language::Italian, Self::ProfileMissing) => {
                "Il file configurato non è stato trovato."
            }
            (settings::Language::French, Self::ProfileMissing) => {
                "Le fichier configuré est introuvable."
            }
            (settings::Language::Italian, Self::ProfileCannotBeAccessed) => {
                "Non è possibile accedere al file configurato."
            }
            (settings::Language::French, Self::ProfileCannotBeAccessed) => {
                "Impossible d’accéder au fichier configuré."
            }
            (_, Self::EmptyFolderPath) => "Enter the folder path.",
            (_, Self::NotDirectory) => "The specified path is not a folder.",
            (_, Self::FolderNotWritable) => "The existing folder is not writable.",
            (_, Self::FolderMissing) => "The specified folder does not exist.",
            (_, Self::DestinationAncestorIsFile) => {
                "The destination cannot be created because an ancestor path is a file."
            }
            (_, Self::AncestorNotWritable) => {
                "The parent folder is not writable; the destination may not be creatable."
            }
            (_, Self::AncestorCannotBeChecked) => {
                "The destination parent folder cannot be checked."
            }
            (_, Self::PathCannotBeAccessed) => "The specified path cannot be accessed.",
            (_, Self::ProfileNotRegularFile) => {
                "The configured profile is missing or is not a regular file."
            }
            (_, Self::ProfileMissing) => "The configured file was not found.",
            (_, Self::ProfileCannotBeAccessed) => "The configured file cannot be accessed.",
        }
    }
}

fn usb_image_summary(
    language: settings::Language,
    people: usize,
    files: usize,
    bytes: u64,
) -> String {
    match language {
        settings::Language::Italian => {
            format!("Immagine verificata: {people} persone · {files} file · {bytes} byte")
        }
        settings::Language::French => {
            format!("Image vérifiée : {people} personnes · {files} fichiers · {bytes} octets")
        }
        settings::Language::English => {
            format!("Verified image: {people} people · {files} files · {bytes} bytes")
        }
        settings::Language::German => {
            format!("Verifiziertes Image: {people} Personen · {files} Dateien · {bytes} Byte")
        }
        settings::Language::Spanish => {
            format!("Imagen verificada: {people} personas · {files} archivos · {bytes} bytes")
        }
        settings::Language::Chinese => {
            format!("已验证的映像：{people} 人 · {files} 个文件 · {bytes} 字节")
        }
        settings::Language::Arabic => {
            format!("صورة متحقق منها: {people} شخص · {files} ملف · {bytes} بايت")
        }
    }
}

fn usb_volume_summary(
    language: settings::Language,
    filesystem: Option<&str>,
    uuid: Option<&str>,
    available_bytes: u64,
) -> String {
    let filesystem = filesystem.unwrap_or(match language {
        settings::Language::Italian => "sconosciuto",
        settings::Language::French => "inconnu",
        settings::Language::English => "unknown",
        settings::Language::German => "unbekannt",
        settings::Language::Spanish => "desconocido",
        settings::Language::Chinese => "未知",
        settings::Language::Arabic => "غير معروف",
    });
    let uuid = uuid.unwrap_or(match language {
        settings::Language::Italian => "sconosciuto",
        settings::Language::French => "inconnu",
        settings::Language::English => "unknown",
        settings::Language::German => "unbekannt",
        settings::Language::Spanish => "desconocido",
        settings::Language::Chinese => "未知",
        settings::Language::Arabic => "غير معروف",
    });
    match language {
        settings::Language::Italian => {
            format!("Filesystem: {filesystem} · UUID: {uuid} · liberi: {available_bytes} byte")
        }
        settings::Language::French => format!(
            "Système de fichiers : {filesystem} · UUID : {uuid} · espace libre : {available_bytes} octets"
        ),
        settings::Language::English => {
            format!("Filesystem: {filesystem} · UUID: {uuid} · {available_bytes} bytes available")
        }
        settings::Language::German => {
            format!("Dateisystem: {filesystem} · UUID: {uuid} · {available_bytes} Byte verfügbar")
        }
        settings::Language::Spanish => format!(
            "Sistema de archivos: {filesystem} · UUID: {uuid} · {available_bytes} bytes disponibles"
        ),
        settings::Language::Chinese => {
            format!("文件系统：{filesystem} · UUID：{uuid} · 可用空间 {available_bytes} 字节")
        }
        settings::Language::Arabic => format!(
            "نظام الملفات: {filesystem} · UUID: {uuid} · المساحة المتاحة {available_bytes} بايت"
        ),
    }
}

fn usb_copy_report(
    language: settings::Language,
    copied: usize,
    reused: usize,
    removed: usize,
    bytes: u64,
) -> String {
    match language {
        settings::Language::Italian => format!(
            "Report copia: {copied} copiati · {reused} riutilizzati · {removed} rimossi · {bytes} byte scritti · target validato."
        ),
        settings::Language::French => format!(
            "Rapport de copie : {copied} copiés · {reused} réutilisés · {removed} supprimés · {bytes} octets écrits · destination validée."
        ),
        settings::Language::English => format!(
            "Copy report: {copied} copied · {reused} reused · {removed} removed · {bytes} bytes written · destination validated."
        ),
        settings::Language::German => format!(
            "Kopierbericht: {copied} kopiert · {reused} wiederverwendet · {removed} entfernt · {bytes} Byte geschrieben · Ziel validiert."
        ),
        settings::Language::Spanish => format!(
            "Informe de copia: {copied} copiados · {reused} reutilizados · {removed} eliminados · {bytes} bytes escritos · destino validado."
        ),
        settings::Language::Chinese => format!(
            "复制报告：已复制 {copied} 个 · 复用 {reused} 个 · 移除 {removed} 个 · 写入 {bytes} 字节 · 目标已验证。"
        ),
        settings::Language::Arabic => format!(
            "تقرير النسخ: نُسخ {copied} · أُعيد استخدام {reused} · أُزيل {removed} · كُتب {bytes} بايت · تم التحقق من الوجهة."
        ),
    }
}

fn logging_level_label(level: Level, language: settings::Language) -> &'static str {
    match (language, level) {
        (settings::Language::Italian, Level::Events) => "Eventi",
        (settings::Language::French, Level::Events) => "Événements",
        (settings::Language::Italian, Level::Diagnostic) => "Diagnostica",
        (settings::Language::French, Level::Diagnostic) => "Diagnostic",
        (settings::Language::Italian, Level::Trace) => "Traccia completa",
        (settings::Language::French, Level::Trace) => "Trace complète",
        (_, Level::Events) => "Events",
        (_, Level::Diagnostic) => "Diagnostics",
        (_, Level::Trace) => "Full trace",
    }
}

fn help_tab_label(_language: settings::Language) -> &'static str {
    "Guida"
}

fn diagnose_person_folder(
    base_directory: &Path,
    path: &Path,
    must_exist: bool,
) -> Option<ProfilePathIssue> {
    trace_desktop_call!("desktop::diagnose_person_folder", fields [
        "base_directory" => trace_desktop_path(base_directory),
        "path" => trace_desktop_path(path),
        "path_is_required_to_exist" => TraceValue::data(must_exist),
    ], output |result: &Option<ProfilePathIssue>| TraceValue::data(result.is_some()), || {
    if path.as_os_str().is_empty() {
        return Some(ProfilePathIssue::EmptyFolderPath);
    }
    let resolved = resolve_session_path(base_directory, path);
    match std::fs::metadata(&resolved) {
        Ok(metadata) => {
            if !metadata.is_dir() {
                return Some(ProfilePathIssue::NotDirectory);
            }
            if must_exist {
                return None;
            }
            if folder_is_read_only(&metadata.permissions()) {
                return Some(ProfilePathIssue::FolderNotWritable);
            }
            None
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && must_exist => {
            Some(ProfilePathIssue::FolderMissing)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut ancestor = resolved.as_path();
            loop {
                ancestor = ancestor.parent()?;
                match std::fs::metadata(ancestor) {
                    Ok(metadata) if !metadata.is_dir() => {
                        return Some(ProfilePathIssue::DestinationAncestorIsFile);
                    }
                    Ok(metadata) if folder_is_read_only(&metadata.permissions()) => {
                        return Some(ProfilePathIssue::AncestorNotWritable);
                    }
                    Ok(_) => return None,
                    Err(parent_error) if parent_error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => return Some(ProfilePathIssue::AncestorCannotBeChecked),
                }
            }
        }
        Err(_) => Some(ProfilePathIssue::PathCannotBeAccessed),
    }
    })
}

fn folder_is_read_only(permissions: &std::fs::Permissions) -> bool {
    trace_desktop_call!("desktop::folder_is_read_only", fields [
        "permissions" => TraceValue::Secret,
    ], || {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.mode() & 0o222 == 0
    }
    #[cfg(not(unix))]
    {
        permissions.readonly()
    }
    })
}

fn diagnose_profile_file(base_directory: &Path, path: Option<&Path>) -> Option<ProfilePathIssue> {
    trace_desktop_call!("desktop::diagnose_profile_file", fields [
        "base_directory" => trace_desktop_path(base_directory),
        "configured_path" => path.map_or(TraceValue::data("not configured"), trace_desktop_path),
    ], output |result: &Option<ProfilePathIssue>| TraceValue::data(result.is_some()), || {
        let path = path?;
        let resolved = resolve_session_path(base_directory, path);
        match std::fs::metadata(resolved) {
            Ok(metadata) if metadata.is_file() => None,
            Ok(_) => Some(ProfilePathIssue::ProfileNotRegularFile),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Some(ProfilePathIssue::ProfileMissing)
            }
            Err(_) => Some(ProfilePathIssue::ProfileCannotBeAccessed),
        }
    })
}

#[cfg(test)]
fn review_profile(config: &AccountsConfig, root: &Path) -> Result<ReviewSummary, OperationError> {
    review_profile_with_progress(config, root, &HashMap::new(), |_, _| {})
}

fn create_preflight_summary_file(
    review: &ReviewSummary,
    excluded: &HashSet<(String, PathBuf)>,
) -> std::io::Result<(tempfile::NamedTempFile, String)> {
    trace_desktop_call!("desktop::create_preflight_summary_file", fields [
        "review" => TraceValue::Secret,
        "excluded" => TraceValue::Secret,
    ], output |result: &std::io::Result<(tempfile::NamedTempFile, String)>| TraceValue::data(if result.is_ok() { "created" } else { "error" }), || {
        let mut text = String::from("Riepilogo preflight\n\n");
        text.push_str(&format!("{}\n", preflight_document_totals(review, excluded, settings::Language::Italian)));
        for (name, count) in &review.person_document_counts {
            text.push_str(&format!("{}\n", preflight_person_documents(settings::Language::Italian, name, *count)));
        }
        for (index, (name, _, paths)) in review.duplicate_groups.iter().enumerate() {
            text.push_str(&format!("\n{name} · gruppo duplicati {}\n", index + 1));
            for path in paths {
                let is_excluded = review.duplicate_person_ids.get(index).is_some_and(|id| excluded.contains(&(id.clone(), path.clone())));
                text.push_str(&format!("{} · {}\n", if is_excluded { "Escluso" } else { "Incluso" }, path.display()));
            }
        }
        let mut file = tempfile::Builder::new().prefix("sanikey-preflight-").suffix(".txt").tempfile()?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
        let mut contents = String::new();
        file.reopen()?.read_to_string(&mut contents)?;
        Ok((file, contents))
    })
}

fn render_preflight_summary(
    review: &ReviewSummary,
    excluded: &HashSet<(String, PathBuf)>,
    language: settings::Language,
) -> String {
    let (heading, group_heading, included, excluded_label) = match language {
        settings::Language::Italian => (
            "Riepilogo preflight",
            "gruppo duplicati",
            "Incluso",
            "Escluso",
        ),
        settings::Language::French => (
            "Résumé du contrôle préalable",
            "groupe de doublons",
            "Inclus",
            "Exclu",
        ),
        settings::Language::English => (
            "Preflight summary",
            "duplicate group",
            "Included",
            "Excluded",
        ),
        settings::Language::German => (
            "Zusammenfassung der Vorprüfung",
            "Duplikatgruppe",
            "Einbezogen",
            "Ausgeschlossen",
        ),
        settings::Language::Spanish => (
            "Resumen de comprobación previa",
            "grupo de duplicados",
            "Incluido",
            "Excluido",
        ),
        settings::Language::Chinese => ("预检摘要", "重复组", "已包含", "已排除"),
        settings::Language::Arabic => ("ملخص الفحص الأولي", "مجموعة التكرار", "مُدرج", "مستبعد"),
    };
    let mut text = format!("{heading}\n\n");
    text.push_str(&preflight_document_totals(review, excluded, language));
    text.push('\n');
    for (name, count) in &review.person_document_counts {
        text.push_str(&format!(
            "{}\n",
            preflight_person_documents(language, name, *count)
        ));
    }
    for (index, (name, _, paths)) in review.duplicate_groups.iter().enumerate() {
        text.push_str(&format!("\n{name} · {group_heading} {}\n", index + 1));
        for path in paths {
            let is_excluded = review
                .duplicate_person_ids
                .get(index)
                .is_some_and(|id| excluded.contains(&(id.clone(), path.clone())));
            let disposition = if is_excluded {
                excluded_label
            } else {
                included
            };
            text.push_str(&format!("{disposition} · {}\n", path.display()));
        }
    }
    text
}

fn preflight_document_totals(
    review: &ReviewSummary,
    excluded: &HashSet<(String, PathBuf)>,
    language: settings::Language,
) -> String {
    match language {
        settings::Language::Italian => format!(
            "Documenti sorgente rilevati: {} (prima di esclusioni e deduplicazione) · Gruppi duplicati: {} · Esclusi dalla build: {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::French => format!(
            "Documents source détectés : {} (avant exclusions et déduplication) · Groupes de doublons : {} · Exclus de la compilation : {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::English => format!(
            "Source documents found: {} (before exclusions and deduplication) · Duplicate groups: {} · Excluded from build: {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::German => format!(
            "Quelldokumente gefunden: {} (vor Ausschlüssen und Deduplizierung) · Duplikatgruppen: {} · Vom Build ausgeschlossen: {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::Spanish => format!(
            "Documentos de origen detectados: {} (antes de exclusiones y deduplicación) · Grupos duplicados: {} · Excluidos de la compilación: {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::Chinese => format!(
            "检测到源文档：{}（排除和去重前）· 重复组：{} · 构建中排除：{}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
        settings::Language::Arabic => format!(
            "المستندات المصدر المكتشفة: {} (قبل الاستبعاد وإزالة التكرار) · مجموعات التكرار: {} · المستبعد من الإنشاء: {}",
            review.document_count,
            review.duplicate_groups.len(),
            excluded.len(),
        ),
    }
}

fn preflight_person_documents(language: settings::Language, name: &str, count: usize) -> String {
    match language {
        settings::Language::Italian => format!("{name}: {count} documenti sorgente rilevati"),
        settings::Language::French => format!("{name} : {count} documents source détectés"),
        settings::Language::English => format!("{name}: {count} source documents found"),
        settings::Language::German => format!("{name}: {count} Quelldokumente gefunden"),
        settings::Language::Spanish => format!("{name}: {count} documentos de origen detectados"),
        settings::Language::Chinese => format!("{name}：检测到 {count} 个源文档"),
        settings::Language::Arabic => format!("{name}: تم اكتشاف {count} مستند مصدر"),
    }
}

fn build_document_counts(result: &PatientBuildResult, language: settings::Language) -> String {
    match language {
        settings::Language::Italian => format!(
            "{}: {} documenti sorgente unici · {} documenti derivati dallo staging · {} estratti · {} riutilizzati dalla cache",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::French => format!(
            "{} : {} documents source uniques · {} documents dérivés du staging · {} extraits · {} réutilisés depuis le cache",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::English => format!(
            "{}: {} unique source documents · {} staged derived documents · {} extracted · {} reused from cache",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::German => format!(
            "{}: {} eindeutige Quelldokumente · {} abgeleitete Staging-Dokumente · {} extrahiert · {} aus dem Cache wiederverwendet",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::Spanish => format!(
            "{}: {} documentos de origen únicos · {} documentos derivados del área temporal · {} extraídos · {} reutilizados de la caché",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::Chinese => format!(
            "{}：{} 个唯一源文档 · {} 个暂存派生文档 · 已提取 {} 个 · 从缓存复用 {} 个",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
        settings::Language::Arabic => format!(
            "{}: {} مستند مصدر فريد · {} مستند مشتق في منطقة التجهيز · {} مستخرج · {} معاد استخدامه من الذاكرة المؤقتة",
            result.patient_id,
            result.counts.documents,
            result.counts.derived_documents,
            result.counts.extracted_documents,
            result.counts.cached_documents,
        ),
    }
}

fn review_profile_with_progress(
    config: &AccountsConfig,
    root: &Path,
    observation_exclusions: &HashMap<String, Vec<sanikey_core::metadata::ObservationConflict>>,
    mut progress: impl FnMut(u64, u64),
) -> Result<ReviewSummary, OperationError> {
    trace_desktop_call!("desktop::review_profile", fields ["config" => trace_desktop_debug(config), "native_paths" => trace_config_paths(config), "root" => trace_desktop_path(root)], output trace_review_result, || {
    if observation_exclusions.is_empty() {
        prepare_people_metadata(config, root)?;
    } else {
        prepare_people_metadata_with_observation_exclusions(config, root, observation_exclusions)?;
    }
    let mut summary = ReviewSummary::default();
    let mut previous_weight = 0;
    for person in config.enabled_people() {
        summary.selected_people.push(person.display_name.clone());
        let mut current_weight = 0;
        let inventory = scan_document_inventory_with_progress(person, |state| {
            current_weight = state.total_weight;
            progress(previous_weight + state.completed_weight, previous_weight + state.total_weight);
        })?;
        previous_weight += current_weight;
        summary.document_count += inventory.len();
        summary.person_document_counts.push((person.display_name.clone(), inventory.len()));
        for (digest, documents) in find_duplicate_documents(&inventory) {
            summary.duplicate_person_ids.push(person.id.clone());
            summary.duplicate_groups.push((
                person.display_name.clone(),
                digest,
                documents
                    .into_iter()
                    .map(|document| document.path)
                    .collect(),
            ));
        }
    }
    Ok(summary)
    })
}

fn import_selected_observations(
    people: &[PersonConfig],
) -> Result<ObservationImportSummary, ClassifiedStatus> {
    trace_desktop_call!("desktop::import_selected_observations", fields ["people" => trace_people(people)], output trace_observation_import_result, || {
    let mut summary = ObservationImportSummary::default();
    for person in people {
        let imported = import_observations(&person.metadata_directory, &person.source_documents)
            .map_err(|error| {
                let context = format!(
                    "{} ({}): ",
                    person.display_name,
                    error.code().as_str()
                );
                let display = format!(
                    "{} ({}): {}",
                    person.display_name,
                    error.code().as_str(),
                    error.message()
                );
                let trace_projection = TraceValue::data(serde_json::json!({"parts": [
                    trace_desktop_text(&person.display_name).to_json(),
                    TraceValue::data(format!(" ({}): ", error.code().as_str())).to_json(),
                    error.trace_message_projection().to_json(),
                ]})).to_json();
                ClassifiedStatus {
                    display,
                    trace_projection,
                    errors: LocalizedOperationErrors::from_operation(context, error),
                }
            })?;
        summary.people += 1;
        summary.series += imported.series.len();
        summary.points += imported.points.len();
        for (warning_index, warning) in imported.warnings.into_iter().enumerate() {
            let legacy_message = format!("{}: {warning}", person.display_name);
            let warning_trace = imported
                .warning_trace_projections
                .get(warning_index)
                .map(|projection| trace_desktop_projection(projection).to_json())
                .unwrap_or_else(|| trace_desktop_text(&warning).to_json());
            let trace_projection = TraceValue::data(serde_json::json!({"parts": [
                trace_desktop_text(&person.display_name).to_json(),
                TraceValue::data(": ").to_json(),
                warning_trace,
            ]}))
            .to_json();
            summary.warnings.push(legacy_message.clone());
            summary.warning_details.push(ObservationWarningDisplay {
                person_name: person.display_name.clone(),
                legacy_message,
                localized_message: imported.localized_warnings.get(warning_index).cloned(),
                trace_projection,
            });
        }
    }
    Ok(summary)
    })
}

fn render_observation_warning(
    warning: &ObservationWarningDisplay,
    locale: OperationLocale,
) -> String {
    warning
        .localized_message
        .as_ref()
        .and_then(|message| message.render_for(locale))
        .map_or_else(
            || warning.legacy_message.clone(),
            |message| {
                let separator = if locale == OperationLocale::FRENCH {
                    " : "
                } else {
                    ": "
                };
                format!("{}{separator}{message}", warning.person_name)
            },
        )
}

fn load_aifa_people(
    people: &[PersonConfig],
) -> Result<Vec<AifaPersonReview>, LocalizedOperationErrors> {
    trace_desktop_call!("desktop::load_aifa_people", fields ["people" => trace_people(people)], output trace_aifa_people_result, || {
    let mut reviews = Vec::with_capacity(people.len());
    let mut errors = Vec::new();
    for person in people {
        let metadata = match load_aifa_metadata(&person.metadata_directory) {
            Ok(metadata) => metadata,
            Err(error) => {
                errors.push(ContextualOperationError {
                    context: format!("{} ({}): ", person.display_name, error.code().as_str()),
                    fallback: error.message().to_owned(),
                    error: Some(error),
                    localized: None,
                });
                continue;
            }
        };
        let download_dates = leaflet_download_dates(&person.local_build);
        let medications = metadata
            .medications
            .iter()
            .cloned()
            .map(|medication| {
                let local_documents = local_leaflet_documents(&person.local_build, &medication.id);
                let metadata_downloaded_at = metadata.medication_leaflets.iter()
                    .find(|reference| reference.medication_id == medication.id)
                    .and_then(|reference| reference.downloaded_at.clone());
                let local_downloaded_at = main_i18n::aifa_download_date(
                    download_dates.get(&medication.id).map(String::as_str),
                    metadata_downloaded_at.as_deref(),
                );
                AifaMedicationReview {
                medication,
                local_leaflet_available: local_documents.leaflet_pdf.is_some(),
                local_rcp_available: local_documents.rcp_pdf.is_some(),
                local_downloaded_at,
                query: String::new(),
                search: None,
                selected_candidate: None,
                status: String::new(),
                localized_status: None,
            }})
            .collect();
        reviews.push(AifaPersonReview {
            id: person.id.clone(),
            display_name: person.display_name.clone(),
            metadata_directory: person.metadata_directory.clone(),
            metadata,
            medications,
        });
    }
    if errors.is_empty() { Ok(reviews) } else { Err(LocalizedOperationErrors { errors }) }
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AifaCandidateCategory {
    Exact,
    Review,
}

/// Etichette delle categorie mostrate nella revisione AIFA.
impl AifaCandidateCategory {
    fn label(self) -> String {
        trace_desktop_call!("desktop::AifaCandidateCategory::label", fields [
            "category" => TraceValue::data(match self { Self::Exact => "exact", Self::Review => "review" }),
        ], output |label: &String| TraceValue::data(label.as_str()), || {
            main_i18n::aifa_category_label(self == Self::Exact).into_owned()
        })
    }
}

fn candidates_for_review(
    search: &AifaCandidateSearch,
) -> impl Iterator<Item = (AifaCandidateCategory, usize, &AifaCandidate)> {
    trace_desktop_call!("desktop::candidates_for_review", fields ["search" => trace_aifa_search(search)], || {
        search
            .exact
            .iter()
            .enumerate()
            .map(|(index, candidate)| (AifaCandidateCategory::Exact, index, candidate))
            .chain(search.review.iter().enumerate().map(|(index, candidate)| {
                (
                    AifaCandidateCategory::Review,
                    search.exact.len() + index,
                    candidate,
                )
            }))
    })
}

fn selected_aifa_candidate(
    search: &AifaCandidateSearch,
    selected_index: usize,
) -> Option<&AifaCandidate> {
    trace_desktop_call!("desktop::selected_aifa_candidate", fields [
        "search" => trace_aifa_search(search),
        "selected_index" => TraceValue::data(selected_index),
        "exact_count" => TraceValue::data(search.exact.len()),
        "review_count" => TraceValue::data(search.review.len()),
    ], output |result: &Option<&AifaCandidate>| TraceValue::record(&[
        TraceField::new("selected", TraceValue::data(result.is_some())),
        TraceField::new("candidate", result.map_or_else(
            || TraceValue::data(()),
            trace_aifa_candidate,
        )),
    ]), || {
    if selected_index < search.exact.len() {
        search.exact.get(selected_index)
    } else {
        search
            .review
            .get(selected_index.saturating_sub(search.exact.len()))
    }
    })
}

fn show_aifa_candidate(
    ui: &mut egui::Ui,
    candidate: &AifaCandidate,
    session: Option<&Session>,
    log_failure: &mut bool,
    person_index: usize,
    medication_index: usize,
) {
    trace_desktop_call!("desktop::show_aifa_candidate", fields [
        "ui" => trace_egui_boundary(),
        "candidate_fields" => TraceValue::data("captured by PresentedText"),
        "person_index" => TraceValue::data(person_index),
        "medication_index" => TraceValue::data(medication_index),
        "presentation_values" => TraceValue::data("captured by PresentedText"),
    ], || {
    let fields = [
        (
            "aifa_ingredients",
            main_i18n::aifa_labeled_value(
                "Principi attivi",
                &candidate.active_ingredients.join(", "),
            ),
        ),
        (
            "aifa_form",
            main_i18n::aifa_optional_value(
                "Forma",
                candidate.form.as_deref(),
                "non indicata",
            ),
        ),
        (
            "aifa_strength",
            main_i18n::aifa_optional_value(
                "Dosaggio",
                candidate.strength.as_deref(),
                "non indicato",
            ),
        ),
        (
            "aifa_company",
            main_i18n::aifa_optional_value(
                "Titolare",
                candidate.company.as_deref(),
                "non indicato",
            ),
        ),
        (
            "aifa_atc",
            main_i18n::aifa_labeled_value("ATC", &candidate.atc.join(", ")),
        ),
        (
            "aifa_routes",
            main_i18n::aifa_labeled_value("Vie", &candidate.routes.join(", ")),
        ),
        (
            "aifa_packages",
            main_i18n::aifa_labeled_value("Confezioni", &candidate.packages.join("; ")),
        ),
        (
            "aifa_identifier",
            main_i18n::aifa_labeled_value(
                "Identificativo AIFA",
                &format!("{}/{}", candidate.codice_sis, candidate.aic6),
            ),
        ),
    ];
    for (name, text) in &fields {
        let text = PresentedText::new(text, Classification::Private);
        ui.label(text.capture(
            session,
            log_failure,
            DisplayControl::indexed(name, person_index, Some(medication_index)),
        ));
    }
    if !candidate.mismatches.is_empty() {
        let hint = main_i18n::text("Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare.");
        ui.label(PresentedText::new(&hint, Classification::Public).capture(session, log_failure, DisplayControl::indexed("aifa_mismatch_hint", person_index, Some(medication_index))));
        let mismatch_summary = main_i18n::aifa_mismatch_summary(&candidate.mismatches);
        let text = main_i18n::aifa_labeled_value(
            "Campi da verificare",
            &mismatch_summary,
        );
        let text = PresentedText::new(&text, Classification::Private);
        ui.colored_label(
            warning_text_color(ui.visuals().panel_fill),
            text.capture(
                session,
                log_failure,
                DisplayControl::indexed("aifa_mismatches", person_index, Some(medication_index)),
            ),
        );
    }
    })
}

#[cfg(test)]
fn save_aifa_decision_with(
    metadata_directory: &Path,
    metadata: CuratedMetadata,
    medication: &Medication,
    decision: AifaDecision,
    probe: impl FnOnce(&MedicationLeaflet) -> Vec<LeafletDownloadFailure>,
) -> Result<AifaDecisionSaved, LocalizedOperationErrors> {
    save_aifa_decision_with_probe_result(
        metadata_directory,
        metadata,
        medication,
        decision,
        move |reference| AifaProbeFailures::Legacy(probe(reference)),
    )
}

fn save_aifa_decision_with_probe_result(
    metadata_directory: &Path,
    metadata: CuratedMetadata,
    medication: &Medication,
    decision: AifaDecision,
    probe: impl FnOnce(&MedicationLeaflet) -> AifaProbeFailures,
) -> Result<AifaDecisionSaved, LocalizedOperationErrors> {
    trace_desktop_call!("desktop::save_aifa_decision_with", fields [
        "metadata_directory" => trace_desktop_path(metadata_directory),
        "metadata" => trace_desktop_debug(&metadata),
        "medication" => trace_desktop_debug(medication),
        "decision_kind" => TraceValue::data(match &decision { AifaDecision::Confirm(_) => "confirm", AifaDecision::MarkNotApplicable => "mark_not_applicable" }),
        "probe" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], || {
    let expected_reference = metadata
        .medication_leaflets
        .iter()
        .find(|item| item.medication_id == medication.id)
        .cloned();
    let expected_exclusion = metadata
        .medication_leaflet_exclusions
        .iter()
        .find(|item| item.medication_id == medication.id)
        .cloned();
    let expected_fingerprint = medication_fingerprint(medication);
    let (decision, localized_status) = match decision {
        AifaDecision::Confirm(candidate) => {
            let reference = confirm_aifa_candidate(medication, &candidate);
            let failures = probe(&reference);
            let errors = match failures {
                #[cfg(test)]
                #[cfg(test)]
                AifaProbeFailures::Legacy(failures) => {
                    if failures.is_empty() {
                        None
                    } else {
                        Some(LocalizedOperationErrors::from_plain(
                            failures
                                .iter()
                                .map(|failure| format!("{} {}", failure.kind, failure.reason))
                                .collect::<Vec<_>>()
                                .join("; "),
                        ))
                    }
                }
                AifaProbeFailures::Localized(failures) => {
                    if failures.is_empty() {
                        None
                    } else {
                        Some(LocalizedOperationErrors::from_localized_leaflet_failures(failures))
                    }
                }
            };
            if let Some(errors) = errors {
                return Err(errors);
            }
            (
                ConfirmedReferenceDecision::Confirm(reference),
                main_i18n::localized_message(
                    "aifa.reference.saved",
                    "Riferimento AIFA {sis}/{aic6} salvato dopo verifica FI/RCP.",
                    "Référence AIFA {sis}/{aic6} enregistrée après vérification de la notice/RCP.",
                    [
                        ("sis", candidate.codice_sis.clone()),
                        ("aic6", candidate.aic6.clone()),
                    ],
                ),
            )
        }
        AifaDecision::MarkNotApplicable => (
            ConfirmedReferenceDecision::MarkNotApplicable(MedicationLeafletExclusion {
                medication_id: medication.id.clone(),
                reason: "non_aifa".to_owned(),
            }),
            main_i18n::localized_message(
                "aifa.status.non_applicable_saved",
                "Stato non AIFA salvato per {medication}.",
                "Statut non référencé par l’AIFA enregistré pour {medication}.",
                [("medication", medication.name.clone())],
            ),
        ),
    };
    let metadata = update_confirmed_reference(
        metadata_directory,
        &medication.id,
        &expected_fingerprint,
        expected_reference.as_ref(),
        expected_exclusion.as_ref(),
        decision,
    )
    .map_err(|error| {
        LocalizedOperationErrors::from_operation(format!("{}: ", error.code().as_str()), error)
    })?;
    let status = localized_status
        .render_for(OperationLocale::ITALIAN)
        .expect("template italiano AIFA presente");
    Ok(AifaDecisionSaved {
        metadata,
        status,
        localized_status,
    })
    })
}

fn fingerprint_selected_inputs<E>(
    people: &[PersonConfig],
    cancellation: &CancellationToken,
    mut fingerprint: impl FnMut(&PersonConfig) -> Result<String, E>,
) -> Result<Option<BTreeMap<String, String>>, E> {
    let mut fingerprints = BTreeMap::new();
    for person in people {
        if cancellation.is_cancelled() {
            return Ok(None);
        }
        let value = fingerprint(person)?;
        if cancellation.is_cancelled() {
            return Ok(None);
        }
        fingerprints.insert(person.id.clone(), value);
    }
    Ok(Some(fingerprints))
}

fn build_input_fingerprint_error(error: &session_snapshot::SnapshotError) -> OperationError {
    let detail = error.to_string();
    let message = format!("Impossibile verificare gli input della build: {detail}");
    let localized =
        LocalizedMessage::new(OperationMessageId::new("build.input_fingerprint_failed"))
            .with_template(
                OperationLocale::ITALIAN,
                "Impossibile verificare gli input della build: {detail}",
            )
            .with_template(
                OperationLocale::FRENCH,
                "Impossible de vérifier les données de la génération : {detail}",
            )
            .with_template(
                OperationLocale::ENGLISH,
                "Unable to verify build inputs: {detail}",
            )
            .with_template(
                OperationLocale::GERMAN,
                "Build-Eingaben können nicht geprüft werden: {detail}",
            )
            .with_template(
                OperationLocale::SPANISH,
                "No se pueden verificar los datos de entrada de la compilación: {detail}",
            )
            .with_template(OperationLocale::CHINESE, "无法验证构建输入：{detail}")
            .with_template(
                OperationLocale::ARABIC,
                "تعذر التحقق من مدخلات البناء: {detail}",
            )
            .with_argument("detail", detail);
    OperationError::new_with_localized_trace_projection(
        sanikey_core::operation::ErrorCode::Configuration,
        message,
        TraceValue::Secret,
        localized,
    )
}

#[cfg(test)]
fn build_selected_people(
    people: Vec<PersonConfig>,
    cancellation: CancellationToken,
    sender: Sender<DesktopEvent>,
) {
    trace_desktop_call!("desktop::build_selected_people", fields [
        "people" => trace_desktop_debug(&people),
        "cancellation_requested" => TraceValue::data(cancellation.is_cancelled()),
        "event_sender" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], || {
    build_selected_people_with(people, cancellation, sender, |person| {
        build_patient(person, BuildOptions::default())
    });
    })
}

#[cfg(test)]
fn build_selected_people_with(
    people: Vec<PersonConfig>,
    cancellation: CancellationToken,
    sender: Sender<DesktopEvent>,
    mut build: impl FnMut(
        &PersonConfig,
    ) -> Result<PatientBuildResult, sanikey_core::operation::OperationError>,
) {
    build_selected_people_progress(people, cancellation, sender, |person, _| build(person));
}

fn build_selected_people_progress(
    people: Vec<PersonConfig>,
    cancellation: CancellationToken,
    sender: Sender<DesktopEvent>,
    mut build: impl FnMut(
        &PersonConfig,
        &mut dyn FnMut(u8),
    ) -> Result<PatientBuildResult, sanikey_core::operation::OperationError>,
) {
    trace_desktop_call!("desktop::build_selected_people_with", fields [
        "people" => trace_desktop_debug(&people),
        "cancellation_requested" => TraceValue::data(cancellation.is_cancelled()),
        "event_sender" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        "build_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], || {
    let total = people.len() as u64;
    let _ = sender.send(DesktopEvent::Progress(OperationEvent::Started {
        operation: "build.generate",
    }));
    let run = run_operation_with_trace_result(
        "build.generate",
        &cancellation,
        |context| {
            context.set_phase(OperationPhase::Processing);
            for (index, person) in people.into_iter().enumerate() {
                if context.is_cancelled() {
                    break;
                }
                context.report_progress(index as u64, None);
                let _ = sender.send(DesktopEvent::Progress(OperationEvent::Progress {
                    phase: OperationPhase::Processing,
                    completed: index as u64 * 100,
                    total: Some(total * 100),
                }));
                let result = build(&person, &mut |percent| {
                    let _ = sender.send(DesktopEvent::Progress(OperationEvent::Progress {
                        phase: OperationPhase::Processing,
                        completed: (index as u64 * 100 + u64::from(percent)).min(total * 100 - 1),
                        total: Some(total * 100),
                    }));
                })
                    .map_err(|error| contextual_build_error(&person.display_name, error))?;
                let _ = sender.send(DesktopEvent::PatientBuilt(result));
                let completed = index as u64 + 1;
                context.report_progress(completed, Some(total));
                let _ = sender.send(DesktopEvent::Progress(OperationEvent::Progress {
                    phase: OperationPhase::Processing,
                    completed: (completed * 100).min(total * 100 - 1),
                    total: Some(total * 100),
                }));
            }
            Ok(())
        },
        |_: &()| TraceValue::data(()),
    );
    if matches!(run.outcome, OperationOutcome::Succeeded(())) && total > 0 {
        let _ = sender.send(DesktopEvent::Progress(OperationEvent::Progress {
            phase: OperationPhase::Processing, completed: total * 100, total: Some(total * 100),
        }));
    }
    if let Some(event) = run.events.last() {
        let _ = sender.send(DesktopEvent::Terminal(event.clone()));
    }
    let _outcome = run.outcome;
    })
}

fn build_with_stable_inputs(
    person: &PersonConfig,
    expected_input_fingerprint: &str,
    profile_path: &Path,
    expected_profile_fingerprint: &str,
    build: impl FnOnce() -> Result<PatientBuildResult, sanikey_core::operation::OperationError>,
) -> Result<PatientBuildResult, sanikey_core::operation::OperationError> {
    // Il controllo pre/post non rileva una mutazione ABA ripristinata prima del controllo finale.
    let profile_matches = || {
        session_snapshot::profile_fingerprint(profile_path)
            .is_ok_and(|fingerprint| fingerprint == expected_profile_fingerprint)
    };
    if !profile_matches() {
        return Err(sanikey_core::operation::OperationError::new(
            sanikey_core::operation::ErrorCode::Configuration,
            "Il profilo è cambiato prima della build; il risultato non è riutilizzabile.",
        ));
    }
    let result = build()?;
    let current = session_snapshot::input_fingerprint(
        &person.source_documents,
        &person.metadata_directory,
        &external_config_inputs(person),
    );
    match current {
        Ok(current) if current == expected_input_fingerprint && profile_matches() => Ok(result),
        _ => Err(sanikey_core::operation::OperationError::new(
            sanikey_core::operation::ErrorCode::Configuration,
            "Gli input sono cambiati durante la build; il risultato è stato scartato.",
        )),
    }
}

fn selection_from_person(person: &PersonConfig) -> PersonSelection {
    trace_desktop_call!("desktop::selection_from_person", fields [
        "person" => trace_desktop_debug(person),
        "paths" => TraceValue::record(&[
            TraceField::new("source_documents", trace_desktop_path(&person.source_documents)),
            TraceField::new("metadata_directory", trace_desktop_path(&person.metadata_directory)),
            TraceField::new("local_build", trace_desktop_path(&person.local_build)),
        ]),
    ], output trace_selection_result, || {
    PersonSelection {
        selected: person.enabled,
        source_documents: person.source_documents.clone(),
        metadata_directory: person.metadata_directory.clone(),
        local_build: person.local_build.clone(),
    }
    })
}

fn external_config_inputs(person: &PersonConfig) -> Vec<PathBuf> {
    let common = person
        .search
        .dictionary
        .as_ref()
        .and_then(|path| path.parent())
        .map_or_else(
            || person.metadata_directory.join("parameters.common.toml"),
            |directory| directory.join("parameters.toml"),
        );
    let mut inputs = vec![
        person
            .search
            .dictionary
            .clone()
            .unwrap_or_else(|| person.metadata_directory.join("dictionary.toml")),
        common,
        person.metadata_directory.join("parameters.toml"),
    ];
    inputs.extend(person.ui.background_image.iter().cloned());
    inputs
}

fn spawn_logged_worker(
    operation: Option<Operation>,
    log_link: Option<TraceLink>,
    worker: impl FnOnce(Option<&Operation>) -> Option<Outcome> + Send + 'static,
) -> JoinHandle<()> {
    trace_desktop_call!("desktop::spawn_logged_worker", fields [
        "operation_present" => TraceValue::data(operation.is_some()),
        "trace_link_present" => TraceValue::data(log_link.is_some()),
        "worker_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], output |_| TraceValue::data("worker thread spawned"), || {
    thread::spawn(move || {
        let mut worker = Some(worker);
        if let Some(operation) = operation {
            let outcome = operation.scoped(|| {
                let trace = trace_current(Component::Desktop, "desktop::spawn_logged_worker::run", || {
                    Vec::from([
                        TraceField::new("operation_present", TraceValue::data(true)),
                        TraceField::new("worker_callback", TraceValue::Omitted(TraceOmission::UnsupportedType)),
                    ])
                });
                let _ = operation.phase(ProgressPhase::Processing);
                let outcome = worker
                    .take()
                    .expect("worker callback used exactly once")(Some(&operation))
                    .unwrap_or(Outcome::Failed);
                if let Some(trace) = trace {
                    let _ = trace.finish(trace_desktop_debug(&outcome));
                }
                outcome
            });
            let _ = operation.finish(outcome);
        } else if let Some(link) = log_link {
            link.scoped(|| {
                let trace = trace_current(Component::Desktop, "desktop::spawn_logged_worker::run", || {
                    Vec::from([
                        TraceField::new("trace_link_present", TraceValue::data(true)),
                        TraceField::new("worker_callback", TraceValue::Omitted(TraceOmission::UnsupportedType)),
                    ])
                });
                let result = worker.take().expect("worker callback used exactly once")(None);
                if let Some(trace) = trace {
                    let _ = trace.finish(trace_desktop_debug(&result));
                }
                result
            });
        } else {
            worker.take().expect("worker callback used exactly once")(None);
        }
    })
    })
}

fn outcome_from_result<T, E>(result: &Result<T, E>, category: FailureCategory) -> Outcome {
    trace_desktop_call!("desktop::outcome_from_result", fields [
        "success" => TraceValue::data(result.is_ok()),
        "failure_category" => trace_desktop_debug(&category),
    ], || {
    match result {
        Ok(_) => Outcome::Succeeded,
        Err(_) => Outcome::FailedWith(category),
    }
    })
}

fn outcome_from_operation_result<T>(result: &Result<T, OperationError>) -> Outcome {
    match result {
        Ok(_) => Outcome::Succeeded,
        Err(error) => Outcome::FailedWith(match error.code() {
            sanikey_core::operation::ErrorCode::Configuration => FailureCategory::Configuration,
            sanikey_core::operation::ErrorCode::Privacy => FailureCategory::Privacy,
            sanikey_core::operation::ErrorCode::Usb => FailureCategory::Usb,
        }),
    }
}

fn record_ui_action(
    session: Option<&Session>,
    log_failure: &mut bool,
    activity: Activity,
    target: DisplayControl,
) {
    trace_desktop_call!("desktop::record_ui_action", fields [
        "session_active" => TraceValue::data(session.is_some()),
        "activity" => trace_desktop_debug(&activity),
        "target" => trace_desktop_debug(&target),
    ], || {
    let Some(session) = session else {
        return;
    };
    match session.start_control_action(activity, target) {
        Ok(operation) => {
            if operation.finish(Outcome::Succeeded).is_err() {
                *log_failure = true;
            }
        }
        Err(_) => *log_failure = true,
    }
    })
}

fn record_native_dialog_omission(
    session: Option<&Session>,
    log_failure: &mut bool,
    dialog: NativeDialog,
) {
    trace_desktop_call!("desktop::record_native_dialog_omission", fields [
        "session_available" => TraceValue::data(session.is_some()),
        "dialog" => TraceValue::data(format!("{dialog:?}")),
        "log_failure_before" => TraceValue::data(*log_failure),
    ], output |_: &()| TraceValue::data(*log_failure), || {
    let Some(session) = session else {
        return;
    };
    if session.record_native_dialog_omission(dialog).is_err() {
        *log_failure = true;
    }
    })
}

fn choose_folder(
    ui: &mut egui::Ui,
    label_text: &str,
    path: &mut PathBuf,
    session: Option<&Session>,
    log_failure: &mut bool,
    control: DisplayControl,
) {
    trace_desktop_call!("desktop::choose_folder", fields [
        "ui" => trace_egui_boundary(),
        "control" => trace_desktop_debug(&control),
        "label_text" => TraceValue::data("captured by PresentedText"),
        "path_text" => TraceValue::data("captured by PresentedText"),
    ], || {
    let mut picker = || rfd::FileDialog::new().pick_folder();
    choose_folder_with_picker(ui, label_text, path, session, log_failure, control, &mut picker)
    })
}

fn choose_folder_with_picker(
    ui: &mut egui::Ui,
    label_text: &str,
    path: &mut PathBuf,
    session: Option<&Session>,
    log_failure: &mut bool,
    control: DisplayControl,
    picker: &mut impl FnMut() -> Option<PathBuf>,
) {
    trace_desktop_call!("desktop::choose_folder_with_picker", fields [
        "ui" => trace_egui_boundary(),
        "control" => trace_desktop_debug(&control),
        "label_text" => TraceValue::data("captured by PresentedText"),
        "private_path" => trace_desktop_path(path),
        "native_dialog" => trace_egui_boundary(),
        "picker_callback" => TraceValue::Omitted(TraceOmission::UnsupportedType),
    ], || {
    let help = match label_text {
        "Documenti" => "Cartella contenente i documenti originali della persona. Gli originali non vengono modificati dalla build.",
        "Metadati" => "Cartella privata con i metadati e le osservazioni della persona.",
        "Destinazione build" => "Cartella in cui SaniKey scrive i risultati della build della persona.",
        _ => "Scegli una cartella oppure inseriscine il percorso.",
    };
    let translated_label = main_i18n::display(label_text);
    let label_text = PresentedText::new(&translated_label, Classification::Public);
    let label = ui.label(egui::RichText::new(label_text.capture(session, log_failure, control.with_part(DisplayPart::Label))).italics());
    let mut text = path.display().to_string();
    ui.horizontal_wrapped(|ui| {
        let response = add_responsive_path_edit(ui, label.id, &mut text, 100.0);
        if response.changed() {
            *path = PathBuf::from(&text);
            record_ui_action(session, log_failure, Activity::GuiFolderEdited, control);
        }
        let icon_text = main_i18n::text("i");
        let icon = PresentedText::new(icon_text.as_ref(), Classification::Public).capture(session, log_failure, control.with_part(DisplayPart::Action));
        let icon_color = ui.visuals().text_color();
        let translated_help = main_i18n::presented_value(help, true);
        ui.menu_button(egui::RichText::new(icon).color(icon_color).strong(), |ui| { ui.label(PresentedText::new(&translated_help, Classification::Public).capture(session, log_failure, control.with_part(DisplayPart::Label))); }).response.on_hover_text(translated_help.as_ref());
        let button_text = main_i18n::text("Scegli…");
        let button = PresentedText::new(button_text.as_ref(), Classification::Public);
        if ui
            .button(button.capture(session, log_failure, control.with_part(DisplayPart::Action)))
            .clicked()
        {
            record_ui_action(
                session,
                log_failure,
                Activity::GuiFolderPickerRequested,
                control.with_part(DisplayPart::Action),
            );
            record_native_dialog_omission(session, log_failure, NativeDialog::PathFolder);
            if let Some(chosen) = picker() {
                *path = chosen;
                record_ui_action(
                    session,
                    log_failure,
                    Activity::GuiFolderChosen,
                    control.with_part(DisplayPart::Action),
                );
            }
        }
    });
    PresentedText::new(&text, Classification::Private).capture(session, log_failure, control);
    })
}

fn add_responsive_path_edit(
    ui: &mut egui::Ui,
    label_id: egui::Id,
    text: &mut String,
    trailing_controls_width: f32,
) -> egui::Response {
    trace_desktop_call!("desktop::add_responsive_path_edit", fields [
        "ui" => trace_egui_boundary(),
        "label_id" => trace_egui_boundary(),
        "text" => TraceValue::data("captured by caller presentation"),
        "trailing_controls_width" => trace_desktop_debug(&trailing_controls_width),
    ], output |_| trace_egui_boundary(), || {
    let width = (ui.available_width() - trailing_controls_width).max(MIN_PATH_FIELD_WIDTH);
    let input_size = visual_style::minimum_size(
        visual_style::ControlClass::Input,
        ui.style().text_styles[&egui::TextStyle::Body].size,
    );
    ui.add_sized(
        egui::vec2(width, input_size.y.max(ui.spacing().interact_size.y)),
        egui::TextEdit::singleline(text),
    )
    .labelled_by(label_id)
    })
}

fn desktop_visuals() -> egui::Visuals {
    trace_desktop_call!("desktop::desktop_visuals", fields [], || {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = STRAW_BACKGROUND;
    visuals.window_fill = STRAW_BACKGROUND;
    visuals.faint_bg_color = egui::Color32::from_rgb(230, 237, 235);
    visuals.extreme_bg_color = FIELD_BACKGROUND;
    visuals.text_edit_bg_color = Some(FIELD_BACKGROUND);
    visuals.code_bg_color = FIELD_BACKGROUND;
    visuals.override_text_color = Some(BLUE_TEXT);
    visuals.weak_text_color = Some(BLUE_TEXT);
    visuals.disabled_alpha = 0.9;
    visuals.hyperlink_color = BLUE_TEXT;
    visuals.selection.bg_fill = egui::Color32::from_rgb(190, 211, 239);
    visuals.selection.stroke.color = BLUE_TEXT;
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(224, 234, 255);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(191, 212, 255);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(160, 192, 248);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke.color = BLUE_TEXT;
    }
    visuals
    })
}

fn configure_desktop_theme(context: &egui::Context) {
    trace_desktop_call!("desktop::configure_desktop_theme", fields ["context" => trace_egui_boundary()], || {
    context.set_theme(egui::ThemePreference::System);
    context.all_styles_mut(|style| style.visuals = desktop_visuals());
    })
}

fn configured_color(text: &str, fallback: egui::Color32) -> egui::Color32 {
    trace_desktop_call!("desktop::configured_color", fields ["value" => TraceValue::data(text)], || {
        let Some(hex) = text.strip_prefix('#') else { return fallback; };
        if hex.len() != 6 || !hex.is_ascii() { return fallback; }
        match (u8::from_str_radix(&hex[0..2], 16), u8::from_str_radix(&hex[2..4], 16), u8::from_str_radix(&hex[4..6], 16)) {
            (Ok(r), Ok(g), Ok(b)) => egui::Color32::from_rgb(r, g, b),
            _ => fallback,
        }
    })
}

fn font_face_label(font: &settings::InstalledFontFace) -> String {
    let filename = font
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    format!("{} · {} · #{}", font.family, filename, font.index)
}

fn desktop_visuals_for_settings(settings: &settings::Settings) -> egui::Visuals {
    let mut visuals = desktop_visuals();
    let background = configured_color(&settings.background_color, STRAW_BACKGROUND);
    let text = configured_color(&settings.text_color, BLUE_TEXT);
    let accent = configured_color(&settings.accent_color, BLUE_TEXT);
    visuals.dark_mode = color_contrast(background, egui::Color32::WHITE)
        > color_contrast(background, egui::Color32::BLACK);
    visuals.panel_fill = background;
    visuals.window_fill = background;
    visuals.override_text_color = Some(text);
    visuals.weak_text_color = Some(text);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke.color = text;
    }
    visuals.hyperlink_color = accent;
    visuals.selection.stroke.color = accent;
    let neutral = if color_contrast(text, egui::Color32::WHITE)
        >= color_contrast(text, egui::Color32::BLACK)
    {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    let field_background = configured_color(&settings.field_background_color, FIELD_BACKGROUND);
    visuals.extreme_bg_color = field_background;
    visuals.text_edit_bg_color = Some(field_background);
    visuals.code_bg_color = field_background;
    let tint = |weight: u8| blend_color(accent, neutral, f32::from(weight) / 100.0);
    visuals.widgets.noninteractive.bg_fill = background;
    visuals.widgets.inactive.bg_fill = tint(10);
    visuals.widgets.hovered.bg_fill = tint(20);
    visuals.widgets.active.bg_fill = tint(30);
    visuals.widgets.open.bg_fill = tint(10);
    visuals.selection.bg_fill = tint(24);
    visuals
}

fn blend_color(foreground: egui::Color32, background: egui::Color32, alpha: f32) -> egui::Color32 {
    let blend = |front: u8, back: u8| {
        (f32::from(front) * alpha + f32::from(back) * (1.0 - alpha)).round() as u8
    };
    egui::Color32::from_rgb(
        blend(foreground.r(), background.r()),
        blend(foreground.g(), background.g()),
        blend(foreground.b(), background.b()),
    )
}

fn apply_desktop_settings(
    context: &egui::Context,
    settings: &settings::Settings,
) -> Result<(), std::io::Error> {
    trace_desktop_call!("desktop::apply_desktop_settings", fields [
        "ui_font_size" => TraceValue::data(settings.ui_font_size),
        "editor_font_size" => TraceValue::data(settings.editor_font_size),
    ], output |result: &Result<(), std::io::Error>| TraceValue::data(result.is_ok()), || {
        let font_key = egui::Id::unique("desktop_font_path");
        let selected_font = settings
            .font_path
            .clone()
            .map(|path| (path, settings.font_index));
        let loaded_font = context.data(|data| data.get_temp::<Option<(PathBuf, u32)>>(font_key));
        let mut font_error = None;
        if loaded_font.as_ref() != Some(&selected_font) {
            match selected_font
                .as_ref()
                .map(|(path, index)| std::fs::read(path).map(|bytes| (bytes, *index)))
                .transpose()
            {
                Ok(font_bytes) => {
                    let mut fonts = egui::FontDefinitions::default();
                    if let Some((bytes, index)) = font_bytes {
                        match settings::validate_font_face(&bytes, index) {
                            Ok(()) => {
                                fonts.font_data.insert(
                                    "selected".into(),
                                    std::sync::Arc::new(egui::FontData::from_blob(
                                        std::sync::Arc::new(bytes),
                                        index,
                                    )),
                                );
                            }
                            Err(error) => {
                                font_error = Some(error);
                            }
                        }
                    }
                    if font_error.is_none() {
                        if selected_font.is_some() {
                            if let Some(family) =
                                fonts.families.get_mut(&egui::FontFamily::Proportional)
                            {
                                family.insert(0, "selected".into());
                            }
                            if let Some(family) =
                                fonts.families.get_mut(&egui::FontFamily::Monospace)
                            {
                                family.insert(0, "selected".into());
                            }
                        }
                        typography::register_bold_font(&mut fonts);
                        context.set_fonts(fonts);
                        context.data_mut(|data| data.insert_temp(font_key, selected_font));
                    }
                }
                Err(error) => font_error = Some(error),
            }
        }
        // Anche un font selezionato non leggibile deve lasciare la guida utilizzabile.
        if font_error.is_some() && loaded_font.is_none() {
            let fallback_key = egui::Id::unique("desktop_fallback_fonts_initialized");
            if !context.data(|data| data.get_temp::<bool>(fallback_key).unwrap_or(false)) {
                let mut fallback = egui::FontDefinitions::default();
                typography::register_bold_font(&mut fallback);
                context.set_fonts(fallback);
                context.data_mut(|data| data.insert_temp(fallback_key, true));
            }
        }
        let visuals = desktop_visuals_for_settings(settings);
        context.set_theme(egui::ThemePreference::System);
        context.all_styles_mut(|style| {
            style.visuals = visuals.clone();
            let size = f32::from(settings.ui_font_size);
            visual_style::configure_text_styles(style, size, f32::from(settings.editor_font_size));
        });
        font_error.map_or(Ok(()), Err)
    })
}

fn settings_palette_is_legible(settings: &settings::Settings) -> bool {
    let visuals = desktop_visuals_for_settings(settings);
    let background = visuals.panel_fill;
    let text = visuals.text_color();
    let accent = visuals.hyperlink_color;
    let field_background = visuals.extreme_bg_color;
    let widget_backgrounds = [
        visuals.widgets.noninteractive.bg_fill,
        visuals.widgets.inactive.bg_fill,
        visuals.widgets.hovered.bg_fill,
        visuals.widgets.active.bg_fill,
        visuals.widgets.open.bg_fill,
        visuals.selection.bg_fill,
    ];
    if color_contrast(text, field_background) < 4.5
        || widget_backgrounds
            .iter()
            .any(|fill| color_contrast(text, *fill) < 4.5)
        || color_contrast(accent, background) < 4.5
        || color_contrast(visuals.selection.stroke.color, visuals.selection.bg_fill) < 3.0
    {
        return false;
    }

    let disabled_alpha = visuals.disabled_alpha();
    let disabled_accent = blend_color(accent, background, disabled_alpha);
    if color_contrast(disabled_accent, background) < 4.5 {
        return false;
    }
    let disabled_backgrounds = widget_backgrounds.into_iter().chain([field_background]);
    disabled_backgrounds.into_iter().all(|fill| {
        let surface = blend_color(fill, background, disabled_alpha);
        let disabled_text = blend_color(text, surface, disabled_alpha);
        color_contrast(disabled_text, surface) >= 4.5
    }) && {
        let selection_surface = blend_color(visuals.selection.bg_fill, background, disabled_alpha);
        let disabled_selection_stroke = blend_color(
            visuals.selection.stroke.color,
            selection_surface,
            disabled_alpha,
        );
        color_contrast(disabled_selection_stroke, selection_surface) >= 3.0
    }
}

fn gui_settings_can_save(
    settings: &settings::Settings,
    editor_configured: bool,
    font_readable: bool,
) -> bool {
    editor_configured && font_readable && settings_palette_is_legible(settings)
}

fn color_contrast(first: egui::Color32, second: egui::Color32) -> f64 {
    trace_desktop_call!("desktop::color_contrast", fields [], || {
        let luminance = |color: egui::Color32| {
            let channel = |value: u8| {
                let value = f64::from(value) / 255.0;
                if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        };
        let a = luminance(first);
        let b = luminance(second);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    })
}

#[cfg(test)]
fn show_path(ui: &mut egui::Ui, label_text: &str, path: &Path) {
    render_path(ui, label_text, &path.display().to_string());
}

fn render_path(ui: &mut egui::Ui, label_text: &str, text: &str) {
    trace_desktop_call!("desktop::render_path", fields [
        "ui" => trace_egui_boundary(),
        "label_text" => TraceValue::data("captured by caller presentation"),
        "path_text" => TraceValue::data("captured by caller presentation"),
    ], || {
    ui.label(styled_text(ui, label_text, visual_style::TextRole::Explanation));
    ui.add(
        egui::Label::new(egui::RichText::new(text).monospace()).wrap_mode(egui::TextWrapMode::Wrap),
    );
    })
}

fn show_captured_path(
    ui: &mut egui::Ui,
    label_text: &str,
    path: &Path,
    session: Option<&Session>,
    log_failure: &mut bool,
    control: DisplayControl,
) {
    trace_desktop_call!("desktop::show_captured_path", fields [
        "ui" => trace_egui_boundary(),
        "session_active" => TraceValue::data(session.is_some()),
        "control" => trace_desktop_debug(&control),
        "label_and_path" => TraceValue::data("captured by PresentedText"),
    ], || {
    let path_text = path.display().to_string();
    let presented = PresentedText::new(&path_text, Classification::Private);
    let translated_label = main_i18n::display(label_text);
    let label = PresentedText::new(&translated_label, Classification::Public);
    let label = label.capture(session, log_failure, control.with_part(DisplayPart::Label));
    render_path(ui, label, presented.capture(session, log_failure, control));
    })
}

/// Sceglie un colore di avviso leggibile sul fondo corrente.
fn warning_text_color(background: egui::Color32) -> egui::Color32 {
    trace_desktop_call!("desktop::warning_text_color", fields [], || {
        let warning_candidates = [egui::Color32::from_rgb(153, 55, 0), egui::Color32::from_rgb(255, 160, 64)];
        let warning = warning_candidates.into_iter().max_by(|left, right| {
            color_contrast(*left, background).total_cmp(&color_contrast(*right, background))
        }).unwrap_or(egui::Color32::BLACK);
        if color_contrast(warning, background) >= 4.5 {
            warning
        } else if color_contrast(egui::Color32::BLACK, background)
            >= color_contrast(egui::Color32::WHITE, background)
        {
            egui::Color32::BLACK
        } else {
            egui::Color32::WHITE
        }
    })
}

/// Evidenzia gli errori con un colore leggibile e un carattere più grande.
pub(crate) fn error_text(ui: &egui::Ui, text: impl Into<String>) -> egui::RichText {
    styled_text(ui, text, visual_style::TextRole::Error).background_color(egui::Color32::WHITE)
}

fn styled_text(
    ui: &egui::Ui,
    text: impl Into<String>,
    role: visual_style::TextRole,
) -> egui::RichText {
    visual_style::text(
        text,
        role,
        egui::TextStyle::Body.resolve(ui.style()).size,
        ui.visuals().text_color(),
        warning_text_color(ui.visuals().panel_fill),
        egui::Color32::DARK_RED,
    )
}

/// Gestisce i controlli di registrazione e le viste operative della GUI.
impl DesktopApp {
    fn can_start_logging(&self) -> bool {
        trace_desktop_call!("desktop::DesktopApp::can_start_logging", fields [
            "receiver_active" => TraceValue::data(self.receiver.is_some()),
            "worker_active" => TraceValue::data(self.worker_handle.is_some()),
            "active_level" => trace_desktop_debug(&self.active_log_level),
            "selected_level" => trace_desktop_debug(&self.selected_log_level),
            "log_directory_configured" => TraceValue::data(self.log_directory.is_some()),
            "sensitive_logging_confirmed" => TraceValue::data(self.confirm_sensitive_logging),
        ], || {
        self.receiver.is_none()
            && self.worker_handle.is_none()
            && self.active_log_level != Some(self.selected_log_level)
            && self.log_directory.is_some()
            && self.confirm_log_start
            && (self.selected_log_level < Level::Diagnostic || self.confirm_sensitive_logging)
        })
    }

    fn show_logging_controls(&mut self, ui: &mut egui::Ui) {
        trace_desktop_call!("desktop::DesktopApp::show_logging_controls", fields [
            "ui" => trace_egui_boundary(),
            "selected_level" => trace_desktop_debug(&self.selected_log_level),
            "active_level" => trace_desktop_debug(&self.active_log_level),
            "presentation_values" => TraceValue::data("captured by PresentedText"),
        ], || {
        ui.group(|ui| {
            ui.label(presented!(
                self,
                DisplayControl::new("logging_heading"),
                Classification::Public,
                "Registrazione log per questa sessione"
            ));
            let active_label = if self.log_session.is_some() {
                main_i18n::text("Stato: attiva")
            } else {
                main_i18n::text("Stato: non attiva")
            };
            ui.label(PresentedText::new(active_label.as_ref(), Classification::Public).capture(
                self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("logging_state")));
            let levels = [Level::Events, Level::Diagnostic, Level::Trace];
            let worker_idle = self.receiver.is_none() && self.worker_handle.is_none();
            ui.add_enabled_ui(worker_idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for level in levels {
                        let label = logging_level_label(level, self.settings.language);
                        let control = DisplayControl::new(match level {
                            Level::Events => "logging_level_events",
                            Level::Diagnostic => "logging_level_diagnostic",
                            Level::Trace => "logging_level_trace",
                        });
                        let label = PresentedText::new(label, Classification::Public).capture(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            control,
                        );
                        if ui
                            .radio_value(
                                &mut self.selected_log_level,
                                level,
                                label,
                            )
                            .changed()
                        {
                            record_ui_action(
                                self.log_session.as_ref(),
                                &mut self.log_failure,
                                Activity::GuiLogLevelSelected,
                                DisplayControl::new("logging_level"),
                            );
                            self.confirm_sensitive_logging = false;
                            self.confirm_log_start = false;
                        }
                    }
                });
            });
            let directory_text = self
                .log_directory
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| main_i18n::text("cartella utente non disponibile").into_owned());
            let directory_label = main_i18n::logging_directory(&directory_text);
            ui.label(presented!(
                self,
                DisplayControl::new("logging_directory"),
                Classification::Private,
                directory_label
            ));
            if let Some(path) = &self.log_path {
                let session_file_label = main_i18n::logging_session_file(&path.display().to_string());
                ui.label(presented!(
                    self,
                    DisplayControl::new("logging_active_path"),
                    Classification::Private,
                    session_file_label
                ));
            }
            let sensitive = self.selected_log_level >= Level::Diagnostic;
            match self.selected_log_level {
                Level::Events => {
                    ui.label(presented!(
                        self,
                        DisplayControl::new("logging_events_description"),
                        Classification::Public,
                        "Registra eventi operativi senza testo privato della GUI."
                    ));
                }
                Level::Diagnostic => {
                    ui.label(presented!(
                        self,
                        DisplayControl::new("logging_diagnostic_warning"),
                        Classification::Public,
                        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI."
                    ));
                }
                Level::Trace => {
                    ui.label(presented!(
                        self,
                        DisplayControl::new("logging_trace_warning"),
                        Classification::Public,
                        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni."
                    ));
                }
            }
            ui.label(presented!(
                self,
                DisplayControl::new("logging_permissions_limit"),
                Classification::Public,
                "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI."
            ));
            if sensitive {
                ui.add_enabled_ui(worker_idle, |ui| {
                    if ui
                        .checkbox(
                            &mut self.confirm_sensitive_logging,
                            presented!(
                                self,
                                DisplayControl::new("logging_sensitive_confirmation"),
                                Classification::Public,
                                "Confermo di voler registrare contenuti privati per questa sessione."
                            ),
                        )
                        .changed()
                    {
                        record_ui_action(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            Activity::GuiConsentChanged,
                            DisplayControl::new("logging_sensitive_confirmation"),
                        );
                    }
                });
            }

            if ui.checkbox(&mut self.confirm_log_start, presented!(
                self,
                DisplayControl::new("logging_start_confirmation"),
                Classification::Public,
                "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file."
            )).changed() {
                record_ui_action(self.log_session.as_ref(), &mut self.log_failure,
                    Activity::GuiConsentChanged, DisplayControl::new("logging_start_confirmation"));
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.can_start_logging(),
                        egui::Button::new(presented!(
                            self,
                            DisplayControl::new("logging_start"),
                            Classification::Public,
                            "Avvia una nuova registrazione"
                        )),
                    )
                    .clicked()
                {
                    self.pending_log_action = Some(PendingLogAction::Start(self.selected_log_level));
                    ui.ctx().request_repaint();
                }
                if self.log_session.is_some()
                    && self.receiver.is_none()
                    && self.worker_handle.is_none()
                    && ui
                        .button(presented!(
                            self,
                            DisplayControl::new("logging_stop"),
                            Classification::Public,
                            "Disattiva"
                        ))
                        .clicked()
                {
                    record_ui_action(
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        Activity::GuiLoggingStop,
                        DisplayControl::new("logging_stop"),
                    );
                    self.pending_log_action = Some(PendingLogAction::Stop);
                    ui.ctx().request_repaint();
                }
            });
            if let Some(error) = &self.log_action_error {
                let localized_error =
                    main_i18n::log_action_error_text(error, self.settings.language);
                ui.label(error_text(ui,
                    presented!(
                        self,
                        DisplayControl::new("logging_action_error"),
                        Classification::Unclassified,
                        localized_error
                    )
                ));
            }
        });
        })
    }

    fn apply_pending_log_action(&mut self) {
        let trace_session = self.log_session.clone();
        let mut apply = || {
            let action = trace_desktop_call!(
                "desktop::DesktopApp::apply_pending_log_action",
                fields [
                    "pending_action" => trace_desktop_debug(&self.pending_log_action),
                    "log_directory" => self.log_directory.as_deref().map_or(TraceValue::data(()), trace_desktop_path),
                    "active_level" => trace_desktop_debug(&self.active_log_level),
                ],
                output trace_deferred_log_action,
                || {
                    let action = self.pending_log_action.take()?;
                    self.log_action_error = None;
                    match action {
                        PendingLogAction::Start(level) => {
                            let Some(directory) = self.log_directory.as_deref() else {
                                self.log_action_error = Some(
                                    "Cartella predefinita dei log non disponibile su questo sistema.".into(),
                                );
                                return None;
                            };
                            match Session::create_in_directory_with_level(
                                directory,
                                Component::Desktop,
                                level,
                            ) {
                                Ok((session, path)) => Some(DeferredLogSessionAction::Start {
                                    session,
                                    path,
                                    level,
                                }),
                                Err(error) => {
                                    self.log_action_error = Some(format!(
                                        "Impossibile avviare il log nella cartella selezionata: {error}"
                                    ));
                                    None
                                }
                            }
                        }
                        PendingLogAction::Stop => Some(DeferredLogSessionAction::Stop),
                    }
                }
            );

            match action {
                Some(DeferredLogSessionAction::Start {
                    session,
                    path,
                    level,
                }) => {
                    self.log_failure = false;
                    self.finish_log_session();
                    record_ui_action(
                        Some(&session),
                        &mut self.log_failure,
                        Activity::GuiLoggingStartRequested,
                        DisplayControl::new("logging_start"),
                    );
                    self.log_session = Some(session);
                    self.log_path = Some(path);
                    self.active_log_level = Some(level);
                    self.selected_log_level = level;
                    self.confirm_log_start = false;
                }
                Some(DeferredLogSessionAction::Stop) => {
                    self.finish_log_session();
                    self.log_path = None;
                    self.active_log_level = None;
                    self.confirm_sensitive_logging = false;
                    self.confirm_log_start = false;
                }
                None => {}
            }
        };
        if let Some(session) = trace_session {
            session.scoped(apply);
        } else {
            apply();
        }
    }

    fn finish_log_session(&mut self) {
        let session = trace_desktop_call!(
            "desktop::DesktopApp::finish_log_session",
            fields [
                "session_active" => TraceValue::data(self.log_session.is_some()),
                "active_level" => trace_desktop_debug(&self.active_log_level),
            ],
            output |session: &Option<Session>| TraceValue::data(session.is_some()),
            || self.log_session.take()
        );
        if let Some(session) = session {
            let incomplete_before_finish = session.has_failed();
            let finish_result = session.finish(Component::Desktop);
            if finish_result.is_err() {
                self.log_failure = true;
                self.log_action_error = Some(
                    "Impossibile completare il file di log; la registrazione potrebbe essere incompleta."
                        .into(),
                );
            } else if incomplete_before_finish {
                self.log_failure = true;
                self.log_action_error =
                    Some("Registrazione interrotta o incompleta; verifica il file di log.".into());
            }
        }
    }
}

fn configuration_file_choice(document: &config_editor::ConfigDocumentInfo) -> String {
    let localized = config_editor::editor_i18n::display_label(&document.label);
    let description = if document.label.starts_with("Metadati · ") {
        localized
            .split_once(" · ")
            .map_or(localized.as_ref(), |(_, suffix)| suffix)
    } else if document.label.starts_with("Punti osservazioni · ") {
        localized
            .split_once(" · ")
            .map_or(localized.as_ref(), |(prefix, _)| prefix)
    } else {
        localized.as_ref()
    };
    let filename = document
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    format!("{filename} · {}", description.replace(" · ", " "))
}

/// Collega gli eventi del core ai controlli e allo stato visuale.
impl eframe::App for DesktopApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.receive_snapshot_job(ui.ctx());
        if self.snapshot_job.is_some() {
            if ui.ctx().input(|input| input.viewport().close_requested()) {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            let viewport_id = egui::ViewportId::from_hash_of("sanikey-snapshot-check-window");
            ui.ctx().show_viewport_immediate(
                viewport_id,
                desktop_viewport()
                    .with_decorations(true)
                    .with_titlebar_buttons_shown(true)
                    .with_title(main_i18n::text("Seduta in verifica"))
                    .with_inner_size([520.0, 180.0]),
                |viewport_ui, _class| {
                    if viewport_ui.input(|input| input.viewport().close_requested()) {
                        viewport_ui
                            .ctx()
                            .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                    egui::CentralPanel::default().show(viewport_ui, |ui| {
                        ui.spinner();
                        ui.label(self.status.clone());
                        ui.label(main_i18n::text("Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti."));
                    });
                },
            );
            return;
        }
        self.invalidate_status_trace_if_changed();
        let _language_scope = main_i18n::LanguageScope::set(self.settings.language);
        let trace_session = self.log_session.clone();
        let mut render = || {
            trace_desktop_call!("desktop::eframe::App::ui", fields [
                "ui" => trace_egui_boundary(),
                "frame" => trace_egui_boundary(),
                "app_state" => TraceValue::Omitted(TraceOmission::UnsupportedType),
                "presentation_values" => TraceValue::data("captured by PresentedText"),
            ], || {
            let capture_session = self.log_session.clone();
            if ui.ctx().input(|input| input.viewport().close_requested())
                && self.config_editor.as_ref().is_some_and(|editor| editor.has_unsaved_drafts())
            {
                self.status = "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere.".to_owned();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if ui.ctx().input(|input| input.viewport().close_requested())
                && !self.exit_authorized
                && self.worker_handle.is_none()
            {
                self.confirm_exit = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if ui.ctx().input(|input| input.viewport().close_requested())
                && self.worker_handle.is_some()
                && !self.shutdown_incomplete
            {
                self.begin_shutdown();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if let Some(session) = &capture_session {
                if session.has_failed() {
                    self.log_failure = true;
                }
                if session.begin_display_frame().is_err() {
                    self.log_failure = true;
                }
            }
            let preferences_selected = ui.ctx().data(|data| data.get_temp::<DesktopTab>(egui::Id::unique(DESKTOP_TAB_ID))) == Some(DesktopTab::Preferences);
            let displayed_settings = if self.show_settings || preferences_selected { &self.settings_draft } else { &self.settings };
            let font_error = apply_desktop_settings(ui.ctx(), displayed_settings).err();
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, configured_color(&displayed_settings.background_color, STRAW_BACKGROUND));
            let tabs = [
                (DesktopTab::Profile, "Profilo", "tab_profile"),
                (DesktopTab::People, "Persone", "tab_people"),
                (
                    DesktopTab::Configuration,
                    "Configurazione",
                    "tab_configuration",
                ),
                (DesktopTab::Observations, "Osservazioni", "tab_observations"),
                (DesktopTab::Preflight, "Preflight", "tab_preflight"),
                (DesktopTab::Aifa, "AIFA", "tab_aifa"),
                (DesktopTab::Build, "Build", "tab_build"),
                (DesktopTab::Usb, "USB", "tab_usb"),
                (
                    DesktopTab::Help,
                    help_tab_label(self.settings.language),
                    "tab_help",
                ),
                (DesktopTab::Trace, "Traccia", "tab_trace"),
                (DesktopTab::Preferences, "Preferenze", "tab_preferences"),
                (DesktopTab::About, "Informazioni", "tab_about"),
            ];
            let tab_id = egui::Id::unique(DESKTOP_TAB_ID);
            let mut active_tab = ui
                .ctx()
                .data(|data| data.get_temp::<DesktopTab>(tab_id))
                .unwrap_or_default();
            let sidebar_font_size = f32::from(displayed_settings.ui_font_size) + 3.0;
            let sidebar_font = egui::FontId::proportional(sidebar_font_size);
            let sidebar_width = ui.fonts_mut(|fonts| {
                let initial = fonts.layout_no_wrap(main_i18n::presented_value("Nuova sessione", true).into_owned(), sidebar_font.clone(), SIDEBAR_TEXT).size().x;
                let tab_width = tabs.iter().map(|(_, label, _)| fonts.layout_no_wrap(main_i18n::presented_value(label, true).into_owned(), sidebar_font.clone(), SIDEBAR_TEXT).size().x)
                    .fold(initial, f32::max);
                ["Configurazione", "Elaborazione", "Chiavetta", "Aiuto"].into_iter()
                    .map(|label| fonts.layout_no_wrap(main_i18n::presented_value(label, true).into_owned(), egui::FontId::proportional(sidebar_font_size + 2.0), SIDEBAR_TEXT).size().x)
                    .fold(tab_width, f32::max)
            }) + 48.0;
            egui::Panel::bottom("desktop_status")
                .show(ui, |status| self.show_status(status));
            egui::Panel::left("sanikey_desktop_navigation")
                .resizable(false)
                .exact_size(sidebar_width)
                .frame(egui::Frame::NONE.fill(SIDEBAR_BACKGROUND))
                .show(ui, |navigation| {
                    egui::Frame::NONE
                        .fill(SIDEBAR_BACKGROUND)
                        .inner_margin(egui::Margin::same(8))
                        .show(navigation, |navigation| {
                            navigation.spacing_mut().interact_size.y = (sidebar_font_size + 3.0).max(22.0);
                            navigation.spacing_mut().item_spacing.y = 2.0;
                            navigation.spacing_mut().button_padding.y = 2.0;
                            let visuals = navigation.visuals_mut();
                            visuals.override_text_color = Some(SIDEBAR_TEXT);
                            visuals.weak_text_color = Some(SIDEBAR_TEXT);
                            visuals.widgets.noninteractive.fg_stroke.color = SIDEBAR_TEXT;
                            visuals.widgets.inactive.fg_stroke.color = SIDEBAR_TEXT;
                            visuals.widgets.hovered.fg_stroke.color = SIDEBAR_TEXT;
                            visuals.widgets.active.fg_stroke.color = SIDEBAR_TEXT;
                            visuals.widgets.open.fg_stroke.color = SIDEBAR_TEXT;
                            visuals.selection.bg_fill = egui::Color32::from_rgb(53, 105, 112);
                            visuals.selection.stroke.color = SIDEBAR_TEXT;
                            navigation.heading(PresentedText::new("SaniKey-ng", Classification::Public).capture(
                                self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("navigation_heading")
                            ));
                            navigation.separator();
                            let footer_height = 2.0 * navigation.spacing().interact_size.y.max(sidebar_font_size + 8.0) + 20.0;
                            egui::Panel::bottom("navigation_footer").exact_size(footer_height).frame(egui::Frame::NONE.fill(SIDEBAR_BACKGROUND)).show(navigation, |navigation| {
                                navigation.separator();
                                let new_session_response = navigation.add(egui::Button::new(egui::RichText::new(presented!(self, DisplayControl::new("new_session"), Classification::Public, "Nuova sessione")).color(SIDEBAR_TEXT).strong()).fill(egui::Color32::from_rgb(39, 91, 104)));
                                if new_session_response.clicked() {
                                    self.confirm_new_session = true;
                                }
                                if navigation.add(egui::Button::new(egui::RichText::new(presented!(self, DisplayControl::new("exit_session"), Classification::Public, "Esci")).color(SIDEBAR_TEXT)).fill(egui::Color32::from_rgb(39, 91, 104))).clicked() {
                                    self.confirm_exit = true;
                                }
                            });
                            egui::ScrollArea::vertical().show(navigation, |navigation| {
                            for (tab, label, control) in tabs {
                                let group = match tab {
                                    DesktopTab::Profile => Some(("Configurazione", "navigation_configuration")),
                                    DesktopTab::Observations => Some(("Elaborazione", "navigation_processing")),
                                    DesktopTab::Usb => Some(("Chiavetta", "navigation_usb")),
                                    DesktopTab::Help => Some(("Aiuto", "navigation_help")),
                                    _ => None,
                                };
                                if let Some((group, control)) = group {
                                    navigation.label(visual_style::text(presented!(self, DisplayControl::new(control), Classification::Public, group), visual_style::TextRole::NavigationGroup, sidebar_font_size, SIDEBAR_TEXT, SIDEBAR_TEXT, SIDEBAR_TEXT));
                                }
                                let response = navigation.selectable_value(
                                    &mut active_tab,
                                    tab,
                                    egui::RichText::new(presented!(
                                        self,
                                        DisplayControl::new(control),
                                        Classification::Public,
                                        label
                                    )).size(sidebar_font_size).color(SIDEBAR_TEXT),
                                );
                                if response.changed() {
                                    record_ui_action(
                                        self.log_session.as_ref(),
                                        &mut self.log_failure,
                                        Activity::GuiPanelToggled,
                                        DisplayControl::new(control),
                                    );
                                }
                            }
                            });
                        });
                });
            ui.ctx().data_mut(|data| data.insert_temp(tab_id, active_tab));
            if self.confirm_new_session {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-new-session-window");
                let title = presented!(self, DisplayControl::new("new_session_heading"), Classification::Public, "Nuova sessione");
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(title)
                        .with_inner_size([560.0, 220.0]),
                    |viewport_ui, _class| {
                        if viewport_ui.input(|input| input.viewport().close_requested()) {
                            self.confirm_new_session = false;
                            return;
                        }
                        egui::CentralPanel::default().show(viewport_ui, |ui| {
                            ui.label(presented!(self, DisplayControl::new("new_session_warning"), Classification::Public, "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse."));
                            if ui.button(presented!(self, DisplayControl::new("new_session_confirm"), Classification::Public, "Conferma nuova sessione")).clicked() {
                                self.confirm_new_session = false;
                                self.new_session_pending = true;
                                if let Some(cancellation) = &self.cancellation { cancellation.cancel(); }
                            }
                            if ui.button(presented!(self, DisplayControl::new("new_session_cancel"), Classification::Public, "Annulla")).clicked() { self.confirm_new_session = false; }
                        });
                    },
                );
            }
            if self.confirm_exit {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-exit-session-window");
                let title = presented!(self, DisplayControl::new("exit_session_heading"), Classification::Public, "Esci da SaniKey");
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(title)
                        .with_inner_size([620.0, 300.0]),
                    |viewport_ui, _class| {
                        if viewport_ui.input(|input| input.viewport().close_requested()) {
                            self.confirm_exit = false;
                            return;
                        }
                        egui::CentralPanel::default().show(viewport_ui, |ui| {
                            ui.label(main_i18n::text("La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata."));
                            ui.label(main_i18n::text("Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso."));
                            ui.label(presented!(self, DisplayControl::new("resume_private_state_explanation"), Classification::Public, "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng."));
                            ui.label(presented!(self, DisplayControl::new("windows_snapshot_disabled_acl"), Classification::Public, "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey."));
                            if self.snapshot_job.is_some() {
                                ui.spinner();
                                ui.label(main_i18n::text("Verifica o salvataggio in corso; attendi il completamento."));
                            } else {
                                if ui.add_enabled(!cfg!(target_os = "windows"), egui::Button::new(presented!(self, DisplayControl::new("save_session_and_close"), Classification::Public, "Salva seduta e chiudi"))).clicked() { self.start_snapshot_save(); }
                                if ui.button(main_i18n::text("Esci senza salvare")).clicked() {
                                    self.exit_without_saving(ui.ctx());
                                }
                            }
                            if ui.button(main_i18n::text("Annulla")).clicked() { self.confirm_exit = false; }
                        });
                    },
                );
            }
            if self.confirm_resume {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-resume-session-window");
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(main_i18n::text("Riprendere la seduta salvata?"))
                        .with_inner_size([620.0, 240.0]),
                    |viewport_ui, _class| {
                        if viewport_ui.input(|input| input.viewport().close_requested()) {
                            self.resume_snapshot = None;
                            self.confirm_resume = false;
                            return;
                        }
                        egui::CentralPanel::default().show(viewport_ui, |ui| {
                            if let Some(snapshot) = &self.resume_snapshot {
                                let valid_builds = snapshot.valid_build_ids.len();
                                ui.label(format!("{} persone; {valid_builds} build ancora valide; immagine USB {}.", snapshot.snapshot.people.len(), if snapshot.image_valid { "verificata" } else { "da rifare" }));
                                ui.label(main_i18n::text("Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino."));
                            }
                            if ui.button(main_i18n::text("Riprendi stato valido")).clicked() { self.apply_restored_snapshot(); }
                            if ui.button(main_i18n::text("Inizia senza riprendere")).clicked() { self.resume_snapshot = None; self.confirm_resume = false; }
                        });
                    },
                );
            }
            if self.show_preflight_summary {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-preflight-summary-window");
                let title = presented!(self, DisplayControl::new("summary_window"), Classification::Public, "Riepilogo preflight");
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(title)
                        .with_inner_size([820.0, 620.0]),
                    |viewport_ui, _class| {
                        if viewport_ui.input(|input| input.viewport().close_requested()) {
                            self.show_preflight_summary = false;
                            self.preflight_summary_file = None;
                            self.preflight_summary_text.clear();
                            return;
                        }
                        egui::CentralPanel::default().show(viewport_ui, |ui| {
                            ui.label(presented!(self, DisplayControl::new("summary_intro"), Classification::Public, "File temporaneo della sessione, visualizzato in sola lettura."));
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                let display = self.review.as_ref().map_or_else(
                                    || self.preflight_summary_text.clone(),
                                    |review| render_preflight_summary(review, &self.excluded_duplicates, self.settings.language),
                                );
                                ui.label(presented!(self, DisplayControl::new("summary_file_contents"), Classification::Private, display));
                            });
                        });
                    },
                );
            }
            if self.show_settings {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-gui-settings-window");
                let title = main_i18n::text("Configurazione della GUI");
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(title)
                        .with_inner_size([820.0, 720.0]),
                    |viewport_ui, _class| {
                        if viewport_ui.input(|input| input.viewport().close_requested()) {
                            self.show_settings = false;
                            return;
                        }
                        egui::CentralPanel::default().show(viewport_ui, |ui| {
                            egui::ScrollArea::vertical().show(ui, |ui| self.show_gui_settings(ui, font_error.is_some()));
                        });
                    },
                );
            }
            if self.show_logging {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-logging-window");
                let background = configured_color(&self.settings.background_color, STRAW_BACKGROUND);
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(main_i18n::text("Registrazione"))
                        .with_inner_size([680.0, 610.0]),
                    |ui, _class| {
                        if ui.input(|input| input.viewport().close_requested()) {
                            self.show_logging = false;
                            return;
                        }
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE.fill(background).inner_margin(egui::Margin::symmetric(16, 16)))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical().show(ui, |ui| self.show_logging_controls(ui));
                            });
                    },
                );
            }
            if self.show_about {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-about-window");
                let background = configured_color(&self.settings.background_color, STRAW_BACKGROUND);
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(main_i18n::text("Informazioni"))
                        .with_inner_size([700.0, 500.0]),
                    |ui, _class| {
                        if ui.input(|input| input.viewport().close_requested()) {
                            self.show_about = false;
                            return;
                        }
                        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(background).inner_margin(egui::Margin::symmetric(16, 12))).show(ui, |ui| {
                            ui.label(main_i18n::about(env!("CARGO_PKG_VERSION")));
                            ui.collapsing(main_i18n::text("Licenza del programma"), |ui| {
                                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| { ui.label(include_str!("../../../LICENSE")); });
                            });
                            ui.collapsing(main_i18n::text("Licenza del carattere incorporato"), |ui| {
                                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| { ui.label(typography::license()); });
                            });
                        });
                    },
                );
            }
            if self.show_guide {
                let viewport_id = egui::ViewportId::from_hash_of("sanikey-guide-window");
                let title = presented!(self, DisplayControl::new("guide_window"), Classification::Public, "Guida all'uso");
                let guide_background = configured_color(&self.settings.background_color, STRAW_BACKGROUND);
                let guide = &mut self.guide;
                let guide_language = match self.settings.language {
                    settings::Language::Italian => guide::GuideLanguage::Italian,
                    settings::Language::Arabic => guide::GuideLanguage::Arabic,
                    settings::Language::French => guide::GuideLanguage::French,
                    settings::Language::English => guide::GuideLanguage::English,
                    settings::Language::German => guide::GuideLanguage::German,
                    settings::Language::Spanish => guide::GuideLanguage::Spanish,
                    settings::Language::Chinese => guide::GuideLanguage::Chinese,
                };
                let session = self.log_session.as_ref();
                let log_failure = &mut self.log_failure;
                ui.ctx().show_viewport_immediate(
                    viewport_id,
                    desktop_viewport()
                        .with_decorations(true)
                        .with_titlebar_buttons_shown(true)
                        .with_title(title)
                        .with_inner_size([1000.0, 700.0])
                        .with_min_inner_size([700.0, 480.0]),
                    |ui, _class| {
                        if ui.input(|input| input.viewport().close_requested()) {
                            self.show_guide = false;
                            return;
                        }
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE.fill(guide_background).inner_margin(egui::Margin::symmetric(16, 12)))
                            .show(ui, |ui| guide.ui_in_language(ui, guide_language, session, log_failure));
                    },
                );
            }
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(configured_color(if self.show_settings || preferences_selected { &self.settings_draft.background_color } else { &self.settings.background_color }, STRAW_BACKGROUND))
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 16,
                            ..egui::Margin::ZERO
                        }),
                )
                .show(ui, |content| {
                    if active_tab != DesktopTab::Observations && self.error_status.as_deref() == Some(self.status.as_str()) {
                        let display = self.rendered_status_text();
                        let status = self.status_trace.as_ref().filter(|trace| trace.display == self.status).map_or_else(
                            || PresentedText::new(&display, Classification::Unclassified),
                            |trace| PresentedText::with_trace_projection(&display, &trace_desktop_projection(&trace.trace_projection)),
                        );
                        let captured = status.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("status_error_banner"));
                        content.add(egui::Label::new(error_text(content, captured)).wrap_mode(egui::TextWrapMode::Wrap));
                        content.separator();
                    }
                    egui::ScrollArea::vertical().show(content, |content| {
                        if let Some(error) = &self.log_action_error {
                            content.label(error_text(content, presented!(self, DisplayControl::new("logging_global_error"), Classification::Unclassified, error)));
                        }
                        self.show_contents(content);
                    });
                });
            if let Some(session) = &capture_session
                && session.end_display_frame().is_err()
            {
                self.log_failure = true;
            }
            if capture_session.as_ref().is_some_and(Session::has_failed) {
                self.log_failure = true;
            }
            })
        };
        if let Some(session) = trace_session {
            session.scoped(render);
        } else {
            render();
        }
        self.apply_pending_log_action();
    }

    fn on_exit(&mut self) {
        let trace_session = self.log_session.clone();
        let mut exit = || {
            let finalize_session = trace_desktop_call!(
                "desktop::eframe::App::on_exit",
                fields [
                    "cancellation_active" => TraceValue::data(self.cancellation.is_some()),
                    "worker_active" => TraceValue::data(self.worker_handle.is_some()),
                    "session_active" => TraceValue::data(self.log_session.is_some()),
                ],
                || {
                    if let Some(cancellation) = &self.cancellation {
                        cancellation.cancel();
                    }
                    if self
                        .worker_handle
                        .as_ref()
                        .is_some_and(|worker| !worker.is_finished())
                    {
                        if !self.shutdown_incomplete {
                            if let Some(session) = &self.log_session
                                && session.shutdown_pending(Component::Desktop).is_err()
                            {
                                self.log_failure = true;
                            }
                            if let Some(session) = &self.log_session
                                && session.shutdown_incomplete(Component::Desktop).is_err()
                            {
                                self.log_failure = true;
                            }
                        }
                        self.shutdown_incomplete = true;
                        self.log_action_error = Some(
                            "Chiusura con worker attivo: la sessione di registrazione è incompleta.".into(),
                        );
                        self.worker_handle.take();
                        self.log_session.take();
                        false
                    } else {
                        self.join_worker();
                        if self.shutdown_incomplete {
                            self.log_session.take();
                            false
                        } else {
                            true
                        }
                    }
                }
            );
            if finalize_session {
                self.finish_log_session();
            }
        };
        if let Some(session) = trace_session {
            session.scoped(exit);
        } else {
            exit();
        }
    }
}

/// Rende l'intera vista desktop scorrevole sui viewport ridotti.
impl DesktopApp {
    fn apply_gui_settings_preview(&mut self) {
        self.settings = self.settings_draft.clone();
        self.settings_pending_save = true;
        self.settings_error = None;
    }

    fn reset_gui_settings_preview(&mut self) {
        self.settings_draft.reset_to_defaults();
        self.apply_gui_settings_preview();
    }

    fn show_gui_settings(&mut self, ui: &mut egui::Ui, font_error: bool) {
        trace_desktop_call!("desktop::DesktopApp::show_gui_settings", fields [
            "ui" => trace_egui_boundary(),
            "settings" => TraceValue::Secret,
        ], || {
            if self.settings_draft != self.settings {
                self.settings_pending_save = true;
            }
            let accent = ui.visuals().hyperlink_color;
            ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("settings_heading"), Classification::Public, "Configurazione della GUI")).color(accent).strong());
            ui.label(presented!(self, DisplayControl::new("settings_scope"), Classification::Public, "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche."));
            if let Some(error) = &self.settings_error {
                let display = main_i18n::render_message(error, self.settings.language);
                ui.label(error_text(ui, presented!(self, DisplayControl::new("settings_error"), Classification::Secret, display)));
            }
            egui::ComboBox::from_label(egui::RichText::new(main_i18n::text("Lingua dell'interfaccia")).italics())
                .selected_text(match self.settings_draft.language { settings::Language::Italian => "Italiano", settings::Language::Arabic => "العربية", settings::Language::French => "Français", settings::Language::English => "English", settings::Language::German => "Deutsch", settings::Language::Spanish => "Español", settings::Language::Chinese => "简体中文" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::Italian, "Italiano");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::Arabic, "العربية");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::French, "Français");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::English, "English");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::German, "Deutsch");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::Spanish, "Español");
                    ui.selectable_value(&mut self.settings_draft.language, settings::Language::Chinese, "简体中文");
                });
            for (index, label) in ["Sfondo schermate", "Sfondo campi", "Testo", "Colore principale"].into_iter().enumerate() {
                let source = match index {
                    0 => &self.settings_draft.background_color,
                    1 => &self.settings_draft.field_background_color,
                    2 => &self.settings_draft.text_color,
                    _ => &self.settings_draft.accent_color,
                };
                let color = configured_color(source, BLUE_TEXT);
                let mut rgb = [color.r(), color.g(), color.b()];
                ui.horizontal(|ui| {
                    let label_response = ui.label(egui::RichText::new(presented!(self, DisplayControl::indexed("settings_color_label", index, None), Classification::Public, label)).italics());
                    let response = ui.push_id(("settings_color_picker", index), |ui| ui.color_edit_button_srgb(&mut rgb)).inner.labelled_by(label_response.id);
                    if response.changed() {
                        let value = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                        match index {
                            0 => self.settings_draft.background_color = value,
                            1 => self.settings_draft.field_background_color = value,
                            2 => self.settings_draft.text_color = value,
                            _ => self.settings_draft.accent_color = value,
                        }
                    }
                });
            }
            let background = configured_color(&self.settings_draft.background_color, STRAW_BACKGROUND);
            let foreground = configured_color(&self.settings_draft.text_color, BLUE_TEXT);
            let screen_text_contrast_ok = color_contrast(background, foreground) >= 4.5;
            let field_text_contrast_ok = color_contrast(
                configured_color(&self.settings_draft.field_background_color, FIELD_BACKGROUND),
                foreground,
            ) >= 4.5;
            if !screen_text_contrast_ok {
                ui.colored_label(warning_text_color(ui.visuals().panel_fill), presented!(self, DisplayControl::new("settings_contrast_warning"), Classification::Public, "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere."));
            }
            if !field_text_contrast_ok {
                ui.colored_label(warning_text_color(ui.visuals().panel_fill), main_i18n::text("Il contrasto fra testo e sfondo dei campi è basso."));
            }
            let accent = configured_color(&self.settings_draft.accent_color, BLUE_TEXT);
            let accent_contrast_ok = color_contrast(background, accent) >= 4.5;
            if !accent_contrast_ok {
                ui.colored_label(warning_text_color(ui.visuals().panel_fill), presented!(self, DisplayControl::new("settings_accent_contrast_warning"), Classification::Public, "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili."));
            }
            if font_error {
                let message = main_i18n::localized_message(
                    "desktop.settings.font_unreadable",
                    "Il carattere selezionato non è leggibile. Scegline un altro o ripristina quello predefinito.",
                    "La police sélectionnée est illisible. Choisissez-en une autre ou rétablissez la police par défaut.",
                    [],
                );
                ui.label(error_text(ui, main_i18n::render_message(&message, self.settings.language)));
            }
            let ui_size_label = presented!(self, DisplayControl::new("settings_ui_font"), Classification::Public, "Dimensione carattere interfaccia");
            let editor_size_label = presented!(self, DisplayControl::new("settings_editor_font"), Classification::Public, "Dimensione carattere editor");
            let selected_font = settings::installed_fonts().iter().find(|font| {
                Some(&font.path) == self.settings_draft.font_path.as_ref()
                    && font.index == self.settings_draft.font_index
            });
            let font_label = selected_font.map_or_else(
                || {
                    self.settings_draft.font_path.as_ref().map_or_else(
                        || main_i18n::text("Predefinito").into_owned(),
                        |path| {
                            let filename = path
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default();
                            format!("{filename} · #{}", self.settings_draft.font_index)
                        },
                    )
                },
                font_face_label,
            );
            egui::ComboBox::from_label(egui::RichText::new(main_i18n::text("Carattere interfaccia")).italics()).selected_text(font_label).show_ui(ui, |ui| {
                if ui.selectable_label(self.settings_draft.font_path.is_none(), main_i18n::text("Predefinito")).clicked() {
                    self.settings_draft.font_path = None;
                    self.settings_draft.font_index = 0;
                }
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for font in settings::installed_fonts() {
                        let label = font_face_label(font);
                        let selected = self.settings_draft.font_path.as_ref() == Some(&font.path)
                            && self.settings_draft.font_index == font.index;
                        if ui.selectable_label(selected, label).clicked() {
                            self.settings_draft.font_path = Some(font.path.clone());
                            self.settings_draft.font_index = font.index;
                        }
                    }
                });
            });
            ui.add(egui::Slider::new(&mut self.settings_draft.ui_font_size, 10..=30).text(egui::RichText::new(ui_size_label).italics()));
            ui.add(egui::Slider::new(&mut self.settings_draft.editor_font_size, 10..=30).text(egui::RichText::new(editor_size_label).italics()));
            ui.label(egui::RichText::new(presented!(self, DisplayControl::new("settings_editor_label"), Classification::Public, "Editor iniziale")).italics());
            let guided = presented!(self, DisplayControl::new("settings_editor_guided"), Classification::Public, "Guidato");
            let advanced = presented!(self, DisplayControl::new("settings_editor_advanced"), Classification::Public, "TOML avanzato");
            let external = presented!(self, DisplayControl::new("settings_editor_external"), Classification::Public, "Esterno");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.settings_draft.editor_mode, settings::EditorMode::Guided, guided);
                ui.selectable_value(&mut self.settings_draft.editor_mode, settings::EditorMode::AdvancedToml, advanced);
                ui.selectable_value(&mut self.settings_draft.editor_mode, settings::EditorMode::External, external);
            });
            if self.settings_draft.editor_mode == settings::EditorMode::External {
                let program_label = ui.label(egui::RichText::new(presented!(self, DisplayControl::new("settings_external_label"), Classification::Public, "Programma editor esterno (senza argomenti)")).italics());
                let mut program = self.settings_draft.external_editor.as_ref().map_or_else(String::new, |path| path.display().to_string());
                let program_edit = ui.horizontal(|ui| {
                    let program_edit = ui.text_edit_singleline(&mut program).labelled_by(program_label.id);
                    if ui.button(main_i18n::text("Scegli programma…")).clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_file()
                    {
                        self.settings_draft.external_editor = Some(path);
                    }
                    program_edit
                }).inner;
                PresentedText::new(&program, Classification::Secret).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("settings_external_program"));
                if program_edit.changed() {
                    self.settings_draft.external_editor = (!program.trim().is_empty()).then(|| PathBuf::from(program));
                }
                egui::ComboBox::from_label(egui::RichText::new(main_i18n::text("Programmi installati")).italics())
                    .selected_text(main_i18n::text("Scegli un programma"))
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            for path in settings::installed_programs() {
                                if ui.selectable_label(self.settings_draft.external_editor.as_ref() == Some(path), path.display().to_string()).clicked() {
                                    self.settings_draft.external_editor = Some(path.clone());
                                }
                            }
                        });
                    });
            }
            let editor_configured = self.settings_draft.editor_mode != settings::EditorMode::External
                || self.settings_draft.external_editor.as_ref().is_some_and(|path| !path.as_os_str().is_empty());
            if !editor_configured {
                ui.label(error_text(ui, presented!(self, DisplayControl::new("settings_editor_required"), Classification::Public, "Indica il programma per usare l'editor esterno.")));
            }
            let can_save = gui_settings_can_save(
                &self.settings_draft,
                editor_configured,
                !font_error,
            );
            ui.separator();
            ui.label(styled_text(ui, main_i18n::text(if self.settings_pending_save { "Modifiche non salvate" } else { "Impostazioni salvate" }), visual_style::TextRole::Result));
            if ui.add_enabled(can_save, egui::Button::new(presented!(self, DisplayControl::new("apply_gui_settings"), Classification::Public, "Applica")).min_size(visual_style::minimum_size(visual_style::ControlClass::Button, ui.style().text_styles[&egui::TextStyle::Button].size))).clicked() {
                self.apply_gui_settings_preview();
            }
            if ui.add_enabled(can_save, egui::Button::new(presented!(self, DisplayControl::new("save_gui_settings"), Classification::Public, "Salva impostazioni GUI")).min_size(visual_style::minimum_size(visual_style::ControlClass::Button, ui.style().text_styles[&egui::TextStyle::Button].size).max(egui::vec2(220.0, 0.0)))).clicked() {
                match self.settings_draft.save_current() {
                    Ok(()) => { self.settings = self.settings_draft.clone(); self.settings_pending_save = false; self.settings_error = None; }
                    Err(error) => self.settings_error = Some(settings::localized_error(
                        &error,
                        "desktop.settings.save_failed",
                        "Impossibile salvare le impostazioni personali: {detail_it}",
                        "Impossible d’enregistrer les paramètres personnels : {detail_fr}",
                    )),
                }
            }
            if ui.add(egui::Button::new(presented!(self, DisplayControl::new("reset_gui_settings"), Classification::Public, "Ripristino default")).min_size(egui::vec2(220.0, 32.0))).clicked() {
                self.reset_gui_settings_preview();
            }
            let reload_hint = presented!(self, DisplayControl::new("reload_gui_settings_hint"), Classification::Public, "Scarta le modifiche non salvate alle impostazioni GUI.");
            if ui.add(egui::Button::new(presented!(self, DisplayControl::new("reload_gui_settings"), Classification::Public, "Ricarica impostazioni salvate")).min_size(egui::vec2(220.0, 32.0))).on_hover_text(reload_hint).clicked() {
                match settings::Settings::load_current() {
                    Ok(settings) => { self.settings_draft = settings.clone(); self.settings = settings; self.settings_pending_save = false; self.settings_error = None; }
                    Err(error) => self.settings_error = Some(settings::localized_error(
                        &error,
                        "desktop.settings.reload_failed",
                        "Impossibile ricaricare le impostazioni personali: {detail_it}",
                        "Impossible de recharger les paramètres personnels : {detail_fr}",
                    )),
                }
            }

        })
    }

    fn show_configuration_editor(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.heading(main_i18n::text("Configurazione account"));
        ui.label(main_i18n::text(
            "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti.",
        ));
        let people = self
            .profile
            .as_ref()
            .map(|profile| {
                profile
                    .accounts()
                    .people
                    .iter()
                    .map(|person| (person.id.clone(), person.display_name.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let selection_locked = busy
            || self.show_config_editor
            || self
                .config_editor
                .as_ref()
                .is_some_and(|editor| editor.has_unsaved_drafts());
        if !people.is_empty() && self.config_editor_person.is_none() {
            self.config_editor_person = people.first().map(|(id, _)| id.clone());
        }
        let mut selected_person = if self.config_editor_all_people {
            None
        } else {
            self.config_editor_person.clone()
        };
        if self.profile.is_some() {
            ui.add_enabled_ui(!selection_locked, |ui| {
                egui::ComboBox::from_label(main_i18n::text("Persona"))
                    .selected_text(if selected_person.is_none() {
                        main_i18n::text("Tutti").into_owned()
                    } else {
                        people
                            .iter()
                            .find(|(id, _)| self.config_editor_person.as_deref() == Some(id))
                            .map_or_else(
                                || main_i18n::text("Seleziona una persona").into_owned(),
                                |(_, name)| name.clone(),
                            )
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut selected_person, None, main_i18n::text("Tutti"));
                        for (id, name) in &people {
                            ui.selectable_value(&mut selected_person, Some(id.clone()), name);
                        }
                    });
            });
        }
        let all_people = self.profile.is_some() && selected_person.is_none();
        if all_people != self.config_editor_all_people
            || selected_person
                .as_deref()
                .is_some_and(|id| self.config_editor_person.as_deref() != Some(id))
        {
            self.config_editor_all_people = all_people;
            if let Some(person_id) = selected_person {
                self.config_editor_person = Some(person_id);
            }
            self.config_editor_selected_file = None;
            self.config_editor_options = None;
        }

        if self.config_editor_options.is_none() {
            let options = if all_people {
                self.effective_config()
                    .and_then(|config| {
                        config_editor::ConfigEditorState::document_options_for_all(&config).ok()
                    })
                    .unwrap_or_default()
            } else if let Some(person_id) = self
                .config_editor_person
                .as_deref()
                .filter(|_| self.profile.is_some())
            {
                self.effective_config()
                    .and_then(|config| {
                        config_editor::ConfigEditorState::document_options(&config, person_id).ok()
                    })
                    .unwrap_or_default()
            } else if !self.profile_path.trim().is_empty() {
                vec![config_editor::ConfigDocumentInfo {
                    kind: config_editor::ConfigDocumentKind::Accounts,
                    scope: config_editor::ConfigDocumentScope::Shared,
                    path: PathBuf::from(&self.profile_path),
                    label: "Account globali e override persona".to_owned(),
                }]
            } else {
                Vec::new()
            };
            self.config_editor_options = Some(options);
        }
        let mut file_options = self.config_editor_options.clone().unwrap_or_default();
        if all_people {
            file_options
                .retain(|document| document.scope != config_editor::ConfigDocumentScope::Person);
        }
        if self
            .config_editor_selected_file
            .as_ref()
            .is_none_or(|selected| {
                !file_options
                    .iter()
                    .any(|document| &document.path == selected)
            })
        {
            self.config_editor_selected_file =
                file_options.first().map(|document| document.path.clone());
        }
        let selected_file_label = self
            .config_editor_selected_file
            .as_ref()
            .and_then(|selected| {
                file_options
                    .iter()
                    .find(|document| &document.path == selected)
            })
            .map_or_else(
                || main_i18n::text("Seleziona un file").into_owned(),
                configuration_file_choice,
            );
        ui.add_enabled_ui(!selection_locked, |ui| {
            egui::ComboBox::from_label(main_i18n::text("File da modificare"))
                .selected_text(selected_file_label)
                .show_ui(ui, |ui| {
                    for document in &file_options {
                        let row = configuration_file_choice(document);
                        ui.selectable_value(
                            &mut self.config_editor_selected_file,
                            Some(document.path.clone()),
                            row,
                        );
                    }
                });
        });
        if self
            .config_editor
            .as_ref()
            .is_some_and(|editor| editor.has_unsaved_drafts())
        {
            ui.label(main_i18n::text("Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor."));
        }
        let mut external_launch_requested = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !selection_locked && self.config_editor_selected_file.is_some(),
                    egui::Button::new(main_i18n::text("Apri file selezionato")),
                )
                .clicked()
            {
                self.show_config_editor = true;
            }
            let external_configured = self
                .settings
                .external_editor
                .as_ref()
                .is_some_and(|path| !path.as_os_str().is_empty());
            if ui
                .add_enabled(
                    !selection_locked
                        && external_configured
                        && self.config_editor_selected_file.is_some(),
                    egui::Button::new(main_i18n::text("Apri file con editor esterno")),
                )
                .on_disabled_hover_text(if external_configured {
                    main_i18n::text("Seleziona un file disponibile.")
                } else {
                    main_i18n::text("Configura prima un editor esterno nelle preferenze.")
                })
                .clicked()
            {
                self.show_config_editor = true;
                external_launch_requested = true;
            }
        });
        if file_options.is_empty() {
            ui.label(main_i18n::text(
                "Nessun file modificabile disponibile per questa selezione.",
            ));
        }
        if !self.show_config_editor {
            return;
        }
        let viewport_id = egui::ViewportId::from_hash_of("sanikey-configuration-editor");
        let background = configured_color(&self.settings.background_color, STRAW_BACKGROUND);
        ui.ctx().show_viewport_immediate(
            viewport_id,
            desktop_viewport()
                .with_decorations(true)
                .with_titlebar_buttons_shown(true)
                .with_title(main_i18n::text("Configurazione"))
                .with_inner_size([1080.0, 780.0]),
            |viewport_ui, _class| {
                if viewport_ui.input(|input| input.viewport().close_requested()) {
                    if self
                        .config_editor
                        .as_ref()
                        .is_some_and(|editor| editor.has_unsaved_drafts())
                    {
                        viewport_ui
                            .ctx()
                            .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                        self.status =
                            "Salva o scarta le bozze prima di chiudere l'editor di configurazione."
                                .into();
                    } else {
                        self.show_config_editor = false;
                        self.config_editor = None;
                        self.config_editor_options = None;
                    }
                    return;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(background)
                            .inner_margin(egui::Margin::symmetric(16, 12)),
                    )
                    .show(viewport_ui, |ui| {
                        egui::ScrollArea::vertical()
                            .show(ui, |ui| self.show_configuration_editor_contents(ui, busy));
                    });
            },
        );
        if external_launch_requested && let Some(editor) = self.config_editor.as_mut() {
            if let Some(path) = self.config_editor_selected_file.as_deref() {
                editor.select_document_path(path);
            }
            if let Err(error) = editor.start_external_editor(&self.settings) {
                self.set_config_editor_status(error);
            }
        }
    }

    fn show_configuration_editor_contents(&mut self, ui: &mut egui::Ui, busy: bool) {
        trace_desktop_call!("desktop::DesktopApp::show_configuration_editor", fields [
            "ui" => trace_egui_boundary(),
            "operation_active" => TraceValue::data(busy),
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
        ], || {
            if self.config_editor.is_none() {
                let effective = self.effective_config();
                let opened = if let (Some(config), Some(profile)) = (&effective, &self.profile) {
                    let person_id = if self.config_editor_all_people {
                        self.config_editor_selected_file.as_deref().and_then(|path| {
                            config_editor::ConfigEditorState::document_person_for_path(config, path)
                        })
                    } else {
                        self.config_editor_person.clone().or_else(|| config.people.first().map(|person| person.id.clone()))
                    };
                    person_id.map(|person_id| {
                        self.config_editor_person = Some(person_id.clone());
                        config_editor::ConfigEditorState::open_with_context(profile.accounts(), config, &person_id)
                    })
                } else if !self.profile_path.trim().is_empty() {
                    Some(config_editor::ConfigEditorState::open_accounts_path(&self.profile_path))
                } else {
                    None
                };
                match opened {
                    Some(Ok(mut editor)) => {
                        if let Some(path) = self.config_editor_selected_file.as_deref()
                            && !editor.select_document_path(path)
                        {
                            ui.label(error_text(ui, main_i18n::text("Seleziona un file disponibile.")));
                            return;
                        }
                        self.config_editor = Some(editor);
                    }
                    Some(Err(error)) => {
                        let language = match self.settings.language {
                            settings::Language::Italian => config_editor::editor_i18n::Language::Italian,
                            settings::Language::Arabic => config_editor::editor_i18n::Language::Arabic,
                            settings::Language::French => config_editor::editor_i18n::Language::French,
                            settings::Language::English => config_editor::editor_i18n::Language::English,
                            settings::Language::German => config_editor::editor_i18n::Language::German,
                            settings::Language::Spanish => config_editor::editor_i18n::Language::Spanish,
                            settings::Language::Chinese => config_editor::editor_i18n::Language::Chinese,
                        };
                        let display = error.render(language);
                        let trace = trace_desktop_text(&error.render(config_editor::editor_i18n::Language::Italian));
                        let presented = PresentedText::with_trace_projection(&display, &trace);
                        ui.label(error_text(ui, presented.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("configuration_open_error"))));
                        return;
                    }
                    None => {
                        ui.label(presented!(self, DisplayControl::new("configuration_profile_prerequisite"), Classification::Public, "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione."));
                        return;
                    }
                }
            }

            let people = self.profile.as_ref().map(|profile| {
                profile.accounts().people.iter().map(|person| (person.id.clone(), person.display_name.clone())).collect::<Vec<_>>()
            }).unwrap_or_default();
            if !people.is_empty() {
                ui.label(egui::RichText::new(presented!(self, DisplayControl::new("configuration_person_heading"), Classification::Public, "Persona per dizionari e regole")).italics());
                let mut selected = self.config_editor_person.clone().unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    for (index, (id, name)) in people.iter().enumerate() {
                        let label = PresentedText::new(name, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("configuration_person", index, None));
                        ui.selectable_value(&mut selected, id.clone(), label);
                    }
                });
                let effective = self.effective_config();
                if self.config_editor_person.as_deref() != Some(selected.as_str())
                    && let (Some(editor), Some(config), Some(profile)) = (&mut self.config_editor, &effective, &self.profile)
                {
                    match editor.refresh_linked_documents_with_context(profile.accounts(), config, &selected) {
                        Ok(()) => {
                            self.config_editor_person = Some(selected);
                            self.config_editor_all_people = false;
                        }
                        Err(error) => self.set_config_editor_status(error),
                    }
                }
            }
            let mut context_stale = false;
            let effective = self.effective_config();
            if let (Some(editor), Some(config), Some(person_id), Some(profile)) = (&mut self.config_editor, &effective, &self.config_editor_person, &self.profile)
                && !editor.matches_context_with_context(profile.accounts(), config, person_id)
            {
                if editor.has_unsaved_drafts() {
                    context_stale = true;
                } else if let Err(error) = editor.refresh_linked_documents_with_context(profile.accounts(), config, person_id) {
                    self.set_config_editor_status(error);
                    context_stale = true;
                }
            }
            if context_stale {
                ui.label(presented!(self, DisplayControl::new("configuration_context_stale"), Classification::Public, "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto."));
            }
            let needs_reload = self.config_editor.as_ref().is_some_and(|editor| editor.requires_context_reload());
            let unsaved = self.config_editor.as_ref().is_some_and(|editor| editor.has_unsaved_drafts());
            let mut reload_requested = false;
            if needs_reload {
                ui.label(presented!(self, DisplayControl::new("configuration_reload_reason"), Classification::Public, "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche."));
                reload_requested = ui.add_enabled(!busy && !unsaved, egui::Button::new(presented!(self, DisplayControl::new("configuration_reload"), Classification::Public, "Ricarica profilo e contesto"))).clicked();
            }
            let outcome = self.config_editor.as_mut().map(|editor| {
                editor.set_language(match self.settings.language {
                    settings::Language::Italian => config_editor::editor_i18n::Language::Italian,
                    settings::Language::Arabic => config_editor::editor_i18n::Language::Arabic,
                    settings::Language::French => config_editor::editor_i18n::Language::French,
                    settings::Language::English => config_editor::editor_i18n::Language::English,
                    settings::Language::German => config_editor::editor_i18n::Language::German,
                    settings::Language::Spanish => config_editor::editor_i18n::Language::Spanish,
                    settings::Language::Chinese => config_editor::editor_i18n::Language::Chinese,
                });
                editor.show(ui, &self.settings, busy, context_stale || needs_reload, self.log_session.as_ref(), &mut self.log_failure)
            });
            if let Some(editor) = self.config_editor.as_ref() {
                let options = editor.document_infos();
                let selected = editor.selected_document_path().map(Path::to_path_buf);
                if options.iter().any(|document| {
                    selected.as_deref() == Some(document.path.as_path())
                        && document.scope == config_editor::ConfigDocumentScope::Person
                }) {
                    self.config_editor_all_people = false;
                }
                self.config_editor_options = Some(options);
                self.config_editor_selected_file = selected;
            }
            if reload_requested || outcome == Some(config_editor::ConfigEditorOutcome::ReloadRequired) {
                if self.config_editor.as_ref().is_some_and(|editor| editor.has_unsaved_drafts()) {
                    self.status = "Salva le altre bozze prima di ricaricare il profilo.".to_owned();
                } else {
                    self.reload_configuration_profile();
                }
            }
        })
    }

    fn reload_configuration_profile(&mut self) {
        trace_desktop_call!("desktop::DesktopApp::reload_configuration_profile", fields [
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "profile_path" => trace_desktop_text(&self.profile_path),
        ], || {
            let path = self.profile.as_ref().map(|profile| profile.source_path().to_path_buf()).unwrap_or_else(|| PathBuf::from(&self.profile_path));
            let previous = self.profile.as_ref().map(|profile| (profile.accounts().clone(), self.selections.clone()));
            let selected_person = self.config_editor_person.clone();
            self.config_editor = None;
            self.import_profile(&path);
            if let (Some((old_accounts, old_selections)), Some(profile)) = (previous, &self.profile) {
                self.selections = reconcile_session_selections(&old_accounts, &old_selections, profile.accounts());
                self.config_editor_person = selected_person.filter(|id| profile.accounts().people.iter().any(|person| &person.id == id));
            }
        })
    }

    fn show_contents(&mut self, ui: &mut egui::Ui) {
        trace_desktop_call!("desktop::DesktopApp::show_contents", fields [
            "ui" => trace_egui_boundary(),
            "app_state" => TraceValue::Omitted(TraceOmission::UnsupportedType),
            "profile_loaded" => TraceValue::data(self.profile.is_some()),
            "selected_people" => TraceValue::data(self.selections.iter().filter(|person| person.selected).count()),
            "active_tab" => TraceValue::data(match ui.ctx().data(|data| data.get_temp::<DesktopTab>(egui::Id::unique(DESKTOP_TAB_ID))).unwrap_or_default() {
                DesktopTab::Profile => "profile",
                DesktopTab::People => "people",
                DesktopTab::Configuration => "configuration",
                DesktopTab::Observations => "observations",
                DesktopTab::Preflight => "preflight",
                DesktopTab::Aifa => "aifa",
                DesktopTab::Build => "build",
                DesktopTab::Usb => "usb",
                DesktopTab::Help => "help",
                DesktopTab::Trace => "trace",
                DesktopTab::Preferences => "preferences",
                DesktopTab::About => "about",
            }),
            "presentation_values" => TraceValue::data("captured by PresentedText"),
        ], || {
        self.receive_worker_events();
        if self.new_session_pending {
            if self.worker_handle.is_none() && self.receiver.is_none() {
                let log_session = self.log_session.take();
                let log_path = self.log_path.take();
                let active_log_level = self.active_log_level;
                let selected_log_level = self.selected_log_level;
                let log_failure = self.log_failure;
                let settings = self.settings.clone();
                let settings_draft = self.settings_draft.clone();
                *self = Self::default();
                self.settings = settings;
                self.settings_draft = settings_draft;
                self.log_session = log_session;
                self.log_path = log_path;
                self.active_log_level = active_log_level;
                self.selected_log_level = selected_log_level;
                self.log_failure = log_failure;
                ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(DESKTOP_TAB_ID), DesktopTab::Profile));
            } else {
                self.status = "Attendo la fine dell'operazione prima di iniziare una nuova sessione.".to_owned();
            }
        }
        if let Some(requested_at) = self.shutdown_requested_at {
            if self.worker_handle.is_none() {
                self.shutdown_requested_at = None;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else if requested_at.elapsed() >= std::time::Duration::from_secs(10) {
                self.shutdown_timed_out = true;
            }
        }
        let busy = self.receiver.is_some() || self.worker_handle.is_some();
        let active_tab = ui
            .ctx()
            .data(|data| data.get_temp::<DesktopTab>(egui::Id::unique(DESKTOP_TAB_ID)))
            .unwrap_or_default();
        let accent = ui.visuals().hyperlink_color;
        if self.worker_handle.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
        if !busy
            && ui
                .ctx()
                .input_mut(|input| input.consume_key(Modifiers::CTRL, Key::O))
        {
            record_ui_action(
                self.log_session.as_ref(),
                &mut self.log_failure,
                Activity::GuiProfileDialogOpened,
                DisplayControl::new("open_profile_keyboard"),
            );
            self.open_profile_dialog();
        }

        let title = PresentedText::new(WINDOW_TITLE, Classification::Public);
        title.capture(
            self.log_session.as_ref(),
            &mut self.log_failure,
            DisplayControl::new("window_title"),
        );
        if active_tab == DesktopTab::Help {
            ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("help_guide_heading"), Classification::Public, "Guida all'uso")).color(accent).strong());
            if ui.button(presented!(self, DisplayControl::new("open_guide"), Classification::Public, "Apri la guida completa")).clicked() { self.show_guide = true; }
        }
        if active_tab == DesktopTab::Trace {
            ui.label(styled_text(ui, main_i18n::text("Traccia"), visual_style::TextRole::Heading));
            self.show_logging_controls(ui);
        }
        if active_tab == DesktopTab::Preferences {
            self.show_gui_settings(ui, false);
        }
        if active_tab == DesktopTab::About {
            ui.heading(main_i18n::text("Informazioni"));
            ui.label(main_i18n::about(env!("CARGO_PKG_VERSION")));
            ui.collapsing(main_i18n::text("Licenza del programma"), |ui| { ui.label(include_str!("../../../LICENSE")); });
            ui.collapsing(main_i18n::text("Licenza del carattere incorporato"), |ui| { ui.label(typography::license()); });
        }
        if active_tab == DesktopTab::Configuration {
            ui.heading(egui::RichText::new(presented!(
                self,
                DisplayControl::new("configuration_heading"),
                Classification::Public,
                "Configurazione"
            )).color(accent).strong());
            ui.separator();
            self.show_configuration_editor(ui, busy);
        }

        let can_edit = !busy && (self.review.is_none() || self.editing_selection);
        if active_tab == DesktopTab::Profile {
        ui.heading(egui::RichText::new(presented!(
            self,
            DisplayControl::new("profile_tab_heading"),
            Classification::Public,
            "Profilo"
        )).color(accent).strong());
        ui.separator();
        ui.label(presented!(self, DisplayControl::new("profile_configuration_hint"), Classification::Public, "Per creare o modificare il file dei profili usa la scheda Configurazione."));
        if self.profile.is_none() {
            ui.label(presented!(
                self,
                DisplayControl::new("profile_load_prerequisite"),
                Classification::Public,
                "Carica un profilo per scegliere le cartelle e avviare i flussi."
            ));
        }
        let mut open_profile = false;
        ui.add_enabled_ui(can_edit, |ui| {
            let label = ui.label(egui::RichText::new(presented!(
                self,
                DisplayControl::new("profile_label"),
                Classification::Public,
                "Profilo account"
            )).italics());
            ui.horizontal_wrapped(|ui| {
                let path_edit =
                    add_responsive_path_edit(ui, label.id, &mut self.profile_path, 180.0);
                let icon_color = ui.visuals().text_color();
                ui.menu_button(egui::RichText::new(presented!(self, DisplayControl::new("profile_help_button"), Classification::Public, "i")).color(icon_color).strong(), |ui| { ui.label(presented!(self, DisplayControl::new("profile_help"), Classification::Public, "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo.")); }).response.on_hover_text(main_i18n::text("File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo."));
                if path_edit.changed() {
                    record_ui_action(
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        Activity::GuiProfilePathEdited,
                        DisplayControl::new("profile_path"),
                    );
                }
                open_profile = ui
                    .button(presented!(
                        self,
                        DisplayControl::new("open_profile"),
                        Classification::Public,
                        "Apri profilo… (Ctrl+O)"
                    ))
                    .clicked();
            });
        });
        let profile_text = PresentedText::new(&self.profile_path, Classification::Private);
        profile_text.capture(
            self.log_session.as_ref(),
            &mut self.log_failure,
            DisplayControl::new("profile_path"),
        );
        if open_profile {
            record_ui_action(
                self.log_session.as_ref(),
                &mut self.log_failure,
                Activity::GuiProfileDialogOpened,
                DisplayControl::new("open_profile"),
            );
            self.open_profile_dialog();
        }
        ui.label(presented!(
            self,
            DisplayControl::new("profile_unchanged"),
            Classification::Public,
            "Le scelte di questa schermata non modificano il file del profilo."
        ));
        ui.label(presented!(
            self,
            DisplayControl::new("profile_relative_paths"),
            Classification::Public,
            "I percorsi relativi digitati sono risolti rispetto alla base del profilo."
        ));
        }

        let selected = self.selections.iter().any(|person| person.selected);
        let selected_paths_complete = self.selections.iter().filter(|person| person.selected).all(|person| {
            [&person.source_documents, &person.metadata_directory, &person.local_build]
                .iter()
                .all(|path| !path.as_os_str().is_empty())
        });
        if active_tab == DesktopTab::Preflight {
                ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("preflight_tab_heading"), Classification::Public, "Preflight obbligatorio")).color(accent).strong());
                ui.label(presented!(self, DisplayControl::new("preflight_sequence_hint"), Classification::Public, "Completa questo controllo prima di avviare AIFA o Build."));
                ui.separator();
                if ui
                    .add_enabled(
                        !busy && self.profile.is_some() && selected && selected_paths_complete && self.review.is_none(),
                        egui::Button::new(presented!(
                            self,
                            DisplayControl::new("start_preflight"),
                            Classification::Public,
                            "Controlla preflight e anomalie"
                        )),
                    )
                    .clicked()
                {
                    record_ui_action(
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        Activity::GuiPreflightRequested,
                        DisplayControl::new("start_preflight"),
                    );
                    self.start_preflight();
                }
                if busy {
                    ui.label(presented!(self, DisplayControl::new("preflight_busy_prerequisite"), Classification::Public, "Attendi la fine dell'operazione in corso."));
                } else if self.profile.is_none() {
                    ui.label(presented!(self, DisplayControl::new("preflight_profile_prerequisite"), Classification::Public, "Per avviare il preflight, carica prima un profilo nella scheda Profilo."));
                } else if !selected {
                    ui.label(presented!(self, DisplayControl::new("preflight_people_prerequisite"), Classification::Public, "Seleziona almeno una persona per avviare il preflight."));
                } else if !selected_paths_complete {
                    ui.label(presented!(self, DisplayControl::new("preflight_paths_prerequisite"), Classification::Public, "Completa tutti i percorsi delle persone selezionate prima del preflight."));
                } else if self.review.is_some() {
                    ui.label(presented!(self, DisplayControl::new("preflight_review_prerequisite"), Classification::Public, "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo."));
                }
                if self.review.is_some() && !busy {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(presented!(self, DisplayControl::new("edit_selection"), Classification::Public, "Modifica selezione")).clicked() {
                            record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiReviewEdit, DisplayControl::new("edit_selection"));
                            self.editing_selection = !self.editing_selection;
                        }
                        if ui.button(presented!(self, DisplayControl::new("repeat_preflight"), Classification::Public, "Rifai preflight")).clicked() {
                            record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiPreflightRepeatRequested, DisplayControl::new("repeat_preflight"));
                            self.review = None;
                            self.aifa_people = None;
                            self.start_preflight();
                        }
                    });
                }
        }

        if active_tab == DesktopTab::People {
        let previous_selections = self.selections.clone();
        ui.heading(egui::RichText::new(presented!(
            self,
            DisplayControl::new("people_tab_heading"),
            Classification::Public,
            "Persone"
        )).color(accent).strong());
        if let Some(profile) = &self.profile {
            ui.separator();
            show_captured_path(
                ui,
                "Base percorsi:",
                profile.base_directory(),
                self.log_session.as_ref(),
                &mut self.log_failure,
                DisplayControl::new("profile_base"),
            );
            if !self.selections.iter().any(|person| person.selected) {
                ui.colored_label(
                    warning_text_color(ui.visuals().panel_fill),
                    presented!(
                        self,
                        DisplayControl::new("no_person_selected"),
                        Classification::Public,
                        "Nessuna persona selezionata: selezionane almeno una."
                    ),
                );
            }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (person_index, (person, selection)) in profile
                        .accounts()
                        .people
                        .iter()
                        .zip(&mut self.selections)
                        .enumerate()
                    {
                        let (source_issue, metadata_issue, build_issue, dictionary_issue) =
                            if busy {
                                (None, None, None, None)
                            } else {
                                let dictionary_path = person
                                    .search
                                    .dictionary
                                    .as_deref()
                                    .or(profile.accounts().search.dictionary.as_deref());
                                (
                                    diagnose_person_folder(
                                        profile.base_directory(),
                                        &selection.source_documents,
                                        true,
                                    ),
                                    diagnose_person_folder(
                                        profile.base_directory(),
                                        &selection.metadata_directory,
                                        false,
                                    ),
                                    diagnose_person_folder(
                                        profile.base_directory(),
                                        &selection.local_build,
                                        false,
                                    ),
                                    diagnose_profile_file(
                                        profile.base_directory(),
                                        dictionary_path,
                                    ),
                                )
                            };
                        let label = format!("{} ({})", person.display_name, person.id);
                        let presented = PresentedText::new(&label, Classification::Private);
                        let label = presented.capture(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            DisplayControl::indexed("person_heading", person_index, None),
                        );
                        let person_title = if selection.selected {
                            egui::RichText::new(label.to_owned())
                                .color(egui::Color32::from_rgb(25, 35, 90))
                                .background_color(egui::Color32::from_rgb(255, 226, 130))
                                .strong()
                        } else {
                            egui::RichText::new(label.to_owned())
                        };
                        let header = egui::CollapsingHeader::new(person_title)
                            .default_open(source_issue.is_some() || metadata_issue.is_some() || build_issue.is_some() || dictionary_issue.is_some())
                            .show(ui, |ui| {
                                ui.add_enabled_ui(can_edit, |ui| {
                                let label = presented!(
                                    self,
                                    DisplayControl::indexed("include_person", person_index, None),
                                    Classification::Public,
                                    "Includi questa persona"
                                );
                                if ui.checkbox(&mut selection.selected, label).changed() {
                                    record_ui_action(
                                        self.log_session.as_ref(),
                                        &mut self.log_failure,
                                        Activity::GuiPersonSelection,
                                        DisplayControl::indexed(
                                            "include_person",
                                            person_index,
                                            None,
                                        ),
                                    );
                                }
                                choose_folder(
                                    ui,
                                    "Documenti",
                                    &mut selection.source_documents,
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed("source_documents", person_index, None),
                                );
                                choose_folder(
                                    ui,
                                    "Metadati",
                                    &mut selection.metadata_directory,
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed(
                                        "metadata_directory",
                                        person_index,
                                        None,
                                    ),
                                );
                                choose_folder(
                                    ui,
                                    "Destinazione build",
                                    &mut selection.local_build,
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed("local_build", person_index, None),
                                );
                                });
                                for (control, issue) in [
                                    ("source_documents_issue", source_issue.map(|issue| issue.text(self.settings.language))),
                                    ("metadata_directory_issue", metadata_issue.map(|issue| issue.text(self.settings.language))),
                                    ("local_build_issue", build_issue.map(|issue| issue.text(self.settings.language))),
                                    ("search_dictionary_issue", dictionary_issue.map(|issue| issue.text(self.settings.language))),
                                ] {
                                    if let Some(issue) = issue {
                                        ui.label(error_text(ui, presented!(self, DisplayControl::indexed(control, person_index, None), Classification::Public, issue)));
                                    }
                                }
                            });
                        if header.header_response.clicked() {
                            record_ui_action(
                                self.log_session.as_ref(),
                                &mut self.log_failure,
                                Activity::GuiPanelToggled,
                                DisplayControl::indexed("person_panel", person_index, None),
                            );
                        }
                    }
                });
        } else {
            ui.colored_label(
                warning_text_color(ui.visuals().panel_fill),
                presented!(
                    self,
                    DisplayControl::new("profile_not_loaded"),
                    Classification::Public,
                    "Profilo non caricato."
                ),
            );
        }
        if self.selections != previous_selections {
            self.invalidate_observation_builds();
            self.observation_review.clear();
            self.aifa_people = None;
            self.editing_selection = false;
        }
        }

        match active_tab {
            DesktopTab::Observations => {
                ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("observations_heading"), Classification::Public, "Osservazioni")).color(accent).strong());
                ui.separator();
                if ui.add_enabled(self.profile.is_some() && selected && !busy, egui::Button::new(presented!(self, DisplayControl::new("import_observations"), Classification::Public, "Importa/aggiorna osservazioni e rileva conflitti"))).clicked() {
                    record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiObservationImportRequested, DisplayControl::new("import_observations"));
                    self.start_observation_import();
                }
                if self.observation_review.discovered() {
                    ui.label(presented!(self, DisplayControl::new("observation_conflict_exclusion_explanation"), Classification::Public, "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione."));
                    if self.observation_review.people().iter().any(|person| !person.conflicts.is_empty()) {
                        ui.small(main_i18n::text("Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto."));
                    }
                    let mut toggles = Vec::new();
                    for (person_index, person) in self.observation_review.people().iter().enumerate() {
                        if person.conflicts.is_empty() { continue; }
                        let name = PresentedText::new(&person.display_name, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("observation_conflict_person", person_index, None));
                        ui.label(egui::RichText::new(name).strong());
                        for (conflict_index, conflict) in person.conflicts.iter().enumerate() {
                            let mut excluded = self.observation_review.is_selected(&person.person_id, conflict);
                            let label = main_i18n::text("Escludi il punto {id}").replace("{id}", conflict.point_id());
                            let label = PresentedText::new(&label, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("observation_conflict_choice", person_index, Some(conflict_index)));
                            if let Some(note) = conflict.imported().note.as_deref().filter(|note| !note.trim().is_empty()) {
                                let presented_note = PresentedText::new(note, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("observation_conflict_imported_note", person_index, Some(conflict_index)));
                                ui.label(presented_note);
                            }
                            if ui.add_enabled(!busy, egui::Checkbox::new(&mut excluded, label)).changed() {
                                record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiObservationExclusionChanged, DisplayControl::indexed("observation_conflict_choice", person_index, Some(conflict_index)));
                                toggles.push((person.person_id.clone(), conflict.clone(), excluded));
                            }
                        }
                    }
                    for (person_id, conflict, excluded) in toggles {
                        if self.observation_review.set_selected(&person_id, &conflict, excluded) {
                            self.invalidate_observation_builds();
                            let message = main_i18n::localized_message(
                                "observations.conflict.selection_changed",
                                "Scelta aggiornata. Ripeti il preflight prima della build.",
                                "Choix mis à jour. Relancez le contrôle préalable avant la génération.",
                                [],
                            );
                            self.set_localized_status(LocalizedStatus::new(String::new(), LocalizedOperationErrors::from_localized_message(message)));
                        }
                    }
                }
                if self.observation_import.is_some() && self.build_failure.is_some() {
                    ui.label(presented!(self, DisplayControl::new("observations_build_error_hint"), Classification::Public, "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build."));
                }
                let ready = self.profile.is_some() && selected && !busy;
                if !ready {
                    let reason = if busy {
                        "Attendi la fine dell'operazione in corso."
                    } else if self.profile.is_none() {
                        "Seleziona un profilo prima di importare le osservazioni."
                    } else if !selected {
                        "Seleziona almeno una persona prima di importare."
                    } else {
                        "Importazione non disponibile."
                    };
                    ui.label(presented!(self, DisplayControl::new("observations_prerequisite"), Classification::Public, reason));
                }
            }
            DesktopTab::Preflight => {}
            DesktopTab::Aifa => {
                ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("aifa_heading"), Classification::Public, "AIFA")).color(accent).strong());
                ui.separator();
                let ready = self.review.is_some() && selected && !busy;
                let button = aifa_action_button(presented!(self, DisplayControl::new("review_aifa"), Classification::Public, "Rivedi riferimenti AIFA"), ready, ui.visuals().dark_mode);
                if ui.add_enabled(ready, button).clicked() {
                    record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiAifaReviewRequested, DisplayControl::new("review_aifa"));
                    self.start_aifa_review();
                }
                if !ready {
                    let reason = if busy {
                        "Attendi la fine dell'operazione in corso."
                    } else if self.review.is_none() {
                        "Completa un preflight prima della revisione AIFA."
                    } else if !selected {
                        "Seleziona almeno una persona prima della revisione AIFA."
                    } else {
                        "Revisione AIFA già disponibile."
                    };
                    ui.label(presented!(self, DisplayControl::new("aifa_prerequisite"), Classification::Public, reason));
                }
            }
            DesktopTab::Build => {
                ui.heading(egui::RichText::new(presented!(self, DisplayControl::new("build_heading"), Classification::Public, "Build")).color(accent).strong());
                ui.separator();
                ui.colored_label(
                    warning_text_color(ui.visuals().panel_fill),
                    presented!(self, DisplayControl::new("build_cooperative_access_warning"), Classification::Public, "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato."),
                );
                let excluded_count = self.observation_review.exclusions().values().map(Vec::len).sum::<usize>();
                if excluded_count > 0 {
                    let text = main_i18n::text("Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione.").replace("{count}", &excluded_count.to_string());
                    let text = PresentedText::new(&text, Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("observation_exclusion_build_warning"));
                    ui.colored_label(warning_text_color(ui.visuals().panel_fill), text);
                }
                if let Some(error) = &self.build_failure {
                    let projection = trace_desktop_projection(&error.trace_projection);
                    let display = error.status.render(operation_locale(self.settings.language));
                    let text = PresentedText::with_trace_projection(&display, &projection).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("build_failure"));
                    ui.label(error_text(ui, text));
                }
                let ready = self.review.is_some() && selected && !busy;
                if ui.add_enabled(ready, egui::Button::new(presented!(self, DisplayControl::new("start_build"), Classification::Public, "Avvia build incrementale"))).clicked() {
                    record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiBuildRequested, DisplayControl::new("start_build"));
                    self.start_build();
                }
                if !ready {
                    let reason = if busy {
                        "Attendi la fine dell'operazione in corso."
                    } else if self.review.is_none() {
                        "Completa un preflight prima della build."
                    } else if !selected {
                        "Seleziona almeno una persona prima della build."
                    } else {
                        "Build non disponibile."
                    };
                    ui.label(presented!(self, DisplayControl::new("build_prerequisite"), Classification::Public, reason));
                }
                if let Some(cancellation) = &self.cancellation
                    && ui.button(presented!(self, DisplayControl::new("cancel_build"), Classification::Public, "Annulla dopo la persona corrente")).clicked()
                {
                    record_ui_action(self.log_session.as_ref(), &mut self.log_failure, Activity::GuiBuildCancelRequested, DisplayControl::new("cancel_build"));
                    cancellation.cancel();
                    self.status = "Annullamento richiesto; attendo il punto sicuro.".to_owned();
                }
            }
            _ => {}
        }

        #[cfg(target_os = "linux")]
        if active_tab == DesktopTab::Usb {
            ui.separator();
            ui.heading(presented!(
                self,
                DisplayControl::new("usb_heading"),
                Classification::Public,
                "Export USB Linux"
            ));
            ui.separator();
            ui.heading(PresentedText::new("Formatta l'intero supporto USB", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_heading")));
            ui.label(PresentedText::new("La formattazione elimina tutte le partizioni e tutti i dati presenti sul dispositivo selezionato.", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_warning")));
            if ui.add_enabled(!busy, egui::Button::new(PresentedText::new("Rileva dispositivi USB formattabili", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_discover")))).clicked() {
                self.discover_format_devices();
            }
            if !self.format_devices.is_empty() {
                let selected = self.format_device.as_ref().map(|device| device.kernel_name.clone());
                let mut next = selected.clone();
                egui::ComboBox::from_id_salt("linux_usb_format_device")
                    .selected_text(selected.clone().unwrap_or_else(|| "Seleziona dispositivo".into()))
                    .show_ui(ui, |ui| {
                        for device in &self.format_devices {
                            let id = device.kernel_name.clone();
                            let label = format!("/dev/{} · {} · {} byte · {}", device.kernel_name, device.serial_number, device.size_bytes, device.sysfs_path.display());
                            ui.selectable_value(&mut next, Some(id), label);
                        }
                    });
                if next != selected {
                    self.format_device = next.and_then(|id| self.format_devices.iter().find(|device| device.kernel_name == id).cloned());
                    self.format_typed_device.clear();
                    self.format_acknowledged = false;
                }
                ui.horizontal(|ui| {
                    ui.label(PresentedText::new("Etichetta exFAT:", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_label")));
                    ui.text_edit_singleline(&mut self.format_label);
                });
                if let Some(device) = &self.format_device {
                    let identifier = format!("/dev/{}", device.kernel_name);
                    let device_summary = format!("Supporto: {identifier} · seriale {} · capacità {} byte", device.serial_number, device.size_bytes);
                    ui.label(PresentedText::new(&device_summary, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_device_summary")));
                    let confirmation = format!("Confermo la cancellazione dell'intero supporto {identifier}");
                    ui.checkbox(&mut self.format_acknowledged, PresentedText::new(&confirmation, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_confirmation")));
                    ui.horizontal(|ui| {
                        let identifier_prompt = format!("Digita {identifier} per autorizzare:");
                        ui.label(PresentedText::new(&identifier_prompt, Classification::Private).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_identifier_prompt")));
                        ui.text_edit_singleline(&mut self.format_typed_device);
                    });
                    let authorized = format_dialog::authorized(self.format_acknowledged, &self.format_typed_device, &identifier);
                    if ui.add_enabled(!busy && authorized, egui::Button::new(PresentedText::new("Formatta GPT + exFAT", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_format_start")))).clicked() {
                        self.format_selected_usb();
                    }
                }
            }
            let selected_count = self.selections.iter().filter(|person| person.selected).count();
            let usb_ready = !busy && selected_count > 0 && self.completed_builds.len() == selected_count;
            if self.usb_image.is_none()
                && ui.add_enabled(usb_ready, egui::Button::new(presented!(self, DisplayControl::new("prepare_usb"), Classification::Public, "Prepara e valida immagine USB"))).clicked()
            {
                self.prepare_usb_image();
            }
            if busy {
                ui.label(presented!(
                    self,
                    DisplayControl::new("usb_worker_prerequisite"),
                    Classification::Public,
                    "Attendi la fine dell'operazione in corso per continuare con USB."
                ));
            } else if !usb_ready && self.usb_image.is_none() {
                ui.label(presented!(
                    self,
                    DisplayControl::new("usb_build_prerequisite"),
                    Classification::Public,
                    "Completa le build selezionate prima di preparare un'immagine USB."
                ));
            }
            if let Some(image) = &self.usb_image {
                ui.label(presented!(
                    self,
                    DisplayControl::new("usb_image_summary"),
                    Classification::Private,
                    usb_image_summary(
                        self.settings.language,
                        image.patients,
                        image.files,
                        image.bytes,
                    )
                ));
                show_captured_path(
                    ui,
                    "Percorso immagine:",
                    &image.root,
                    self.log_session.as_ref(),
                    &mut self.log_failure,
                    DisplayControl::new("usb_image"),
                );
            }
            if self.usb_image.is_some() {
                let configured_strategy = self.effective_config().and_then(|config| UsbCopyStrategy::from_config_value(&config.usb.copy_strategy));
                let mut strategy = self.usb_copy_strategy.or(configured_strategy);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.label(presented!(self, DisplayControl::new("usb_strategy_label"), Classification::Public, "Strategia di copia USB"));
                    ui.radio_value(&mut strategy, Some(UsbCopyStrategy::Portable), PresentedText::new("portable", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_strategy_portable")));
                    ui.radio_value(&mut strategy, Some(UsbCopyStrategy::RsyncPreferred), PresentedText::new("rsync-preferred", Classification::Public).capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::new("usb_strategy_rsync")));
                });
                ui.label(presented!(self, DisplayControl::new("usb_root_copy_strategy_note"), Classification::Public, "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile."));
                if strategy != self.usb_copy_strategy.or(configured_strategy) {
                    self.usb_copy_strategy = strategy;
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(presented!(
                        self,
                        DisplayControl::new("choose_usb"),
                        Classification::Public,
                        "Scegli volume Linux…"
                    )))
                    .clicked()
                {
                    self.choose_usb_target();
                }
                if let Some(target) = &self.usb_target {
                    show_captured_path(
                        ui,
                        "Volume selezionato:",
                        target,
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        DisplayControl::new("usb_target"),
                    );
                    show_captured_path(
                        ui,
                        "Radice di export:",
                        &target.join("SaniKey"),
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        DisplayControl::new("usb_export"),
                    );
                } else {
                    ui.label(presented!(
                        self,
                        DisplayControl::new("usb_target_prerequisite"),
                        Classification::Public,
                        "Scegli e conferma un volume Linux per poter copiare l'immagine."
                    ));
                }
                if let Some(volume) = &self.usb_volume {
                    show_captured_path(
                        ui,
                        "Mount del volume:",
                        volume
                            .mount_target
                            .as_deref()
                            .unwrap_or(Path::new("sconosciuto")),
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        DisplayControl::new("usb_mount"),
                    );
                    ui.label(presented!(
                        self,
                        DisplayControl::new("usb_volume_summary"),
                        Classification::Private,
                        usb_volume_summary(
                            self.settings.language,
                            volume.filesystem.as_deref(),
                            volume.uuid.as_deref(),
                            volume.available_bytes,
                        )
                    ));
                    ui.colored_label(warning_text_color(ui.visuals().panel_fill),
                        presented!(self, DisplayControl::new("usb_warning"), Classification::Public, "La copia aggiorna la cartella SaniKey del volume: i file al suo interno possono essere sostituiti o rimossi. Gli altri file del volume restano intatti."));
                    ui.label(presented!(self, DisplayControl::new("usb_cooperative_access_warning"), Classification::Public, "Durante la copia, nessun altro processo deve modificare il volume."));
                    let confirmation = presented!(
                        self,
                        DisplayControl::new("usb_confirmation"),
                        Classification::Public,
                        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento della sua cartella SaniKey."
                    );
                    if ui
                        .add_enabled(!busy, egui::Checkbox::new(&mut self.confirm_usb_target, confirmation))
                        .changed()
                    {
                        record_ui_action(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            Activity::GuiUsbConfirmation,
                            DisplayControl::new("usb_confirmation"),
                        );
                    }
                    if ui
                        .add_enabled(
                            self.confirm_usb_target && !busy,
                            egui::Button::new(presented!(
                                self,
                                DisplayControl::new("copy_usb"),
                                Classification::Public,
                                "Copia, verifica e mostra il risultato"
                            )),
                        )
                        .clicked()
                    {
                        self.copy_usb_image();
                    }
                    if !self.confirm_usb_target {
                        ui.label(presented!(self, DisplayControl::new("usb_confirmation_prerequisite"), Classification::Public, "Conferma il volume selezionato prima di avviare la copia."));
                    }
                }
                if let Some(copy) = &self.usb_copy {
                    let report = usb_copy_report(
                        self.settings.language,
                        copy.copied_files,
                        copy.reused_files,
                        copy.removed_files,
                        copy.bytes_copied,
                    );
                    ui.label(presented!(self, DisplayControl::new("usb_copy_report"), Classification::Private, report));
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        if active_tab == DesktopTab::Usb {
            ui.heading(presented!(
                self,
                DisplayControl::new("usb_heading"),
                Classification::Public,
                "USB"
            ));
            ui.label(presented!(
                self,
                DisplayControl::new("usb_platform_prerequisite"),
                Classification::Public,
                "La preparazione e la copia USB del desktop sono disponibili su Linux."
            ));
        }

        if active_tab == DesktopTab::Preflight
            && let Some(review) = &self.review
        {
            ui.separator();
            if ui.button(presented!(self, DisplayControl::new("show_preflight_summary"), Classification::Public, "Visualizza riepilogo in sola lettura")).clicked() {
                match create_preflight_summary_file(review, &self.excluded_duplicates) {
                    Ok((file, contents)) => {
                        self.preflight_summary_file = Some(file);
                        self.preflight_summary_text = contents;
                        self.show_preflight_summary = true;
                    }
                    Err(error) => {
                        self.status = format!("Impossibile creare il riepilogo temporaneo: {error}");
                        self.error_status = Some(self.status.clone());
                    }
                }
            }
            ui.heading(presented!(
                self,
                DisplayControl::new("preflight_heading"),
                Classification::Public,
                "Riepilogo preflight"
            ));
            ui.label(presented!(
                self,
                DisplayControl::new("preflight_summary"),
                Classification::Private,
                preflight_document_totals(review, &self.excluded_duplicates, self.settings.language)
            ));
            for (index, (name, count)) in review.person_document_counts.iter().enumerate() {
                let count_text = preflight_person_documents(self.settings.language, name, *count);
                ui.label(presented!(self, DisplayControl::indexed("person_document_count", index, None), Classification::Private, count_text));
            }
            let duplicate_header = egui::CollapsingHeader::new(presented!(
                self,
                DisplayControl::new("duplicate_heading"),
                Classification::Public,
                "Rivedi i documenti duplicati"
            ))
            .default_open(!review.duplicate_groups.is_empty())
            .show(ui, |ui| {
                if review.duplicate_groups.is_empty() {
                    ui.label(presented!(
                        self,
                        DisplayControl::new("no_duplicates"),
                        Classification::Public,
                        "Nessun duplicato rilevato."
                    ));
                }
                for (group_index, (person, _digest, paths)) in
                    review.duplicate_groups.iter().enumerate()
                {
                    ui.label(presented!(
                        self,
                        DisplayControl::indexed("duplicate_group", group_index, None),
                        Classification::Private,
                        main_i18n::duplicate_group_label(
                            self.settings.language,
                            person,
                            group_index + 1,
                        )
                    ));
                    for (path_index, path) in paths.iter().enumerate() {
                        let path_text = path.display().to_string();
                        let label = PresentedText::new(&path_text, Classification::Private)
                            .capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("duplicate_document", group_index, Some(path_index)));
                        if let Some(person_id) = review.duplicate_person_ids.get(group_index) {
                            let key = (person_id.clone(), path.clone());
                            let mut included = !self.excluded_duplicates.contains(&key);
                            if ui.add_enabled(!busy, egui::Checkbox::new(&mut included, label)).changed() {
                                if included { self.excluded_duplicates.remove(&key); } else { self.excluded_duplicates.insert(key); }
                                self.completed_people.clear();
                                self.completed_builds.clear();
                                self.completed_build_input_fingerprints.clear();
                                self.usb_image = None;
                            }
                        } else {
                            ui.label(label);
                        }
                    }
                }
            });
            if duplicate_header.header_response.clicked() {
                record_ui_action(
                    self.log_session.as_ref(),
                    &mut self.log_failure,
                    Activity::GuiPanelToggled,
                    DisplayControl::new("duplicate_panel"),
                );
            }
            ui.label(presented!(self, DisplayControl::new("observations_hint"), Classification::Public, "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati."));
        }
        if active_tab == DesktopTab::Aifa
            && let Some(people) = &mut self.aifa_people
        {
            ui.separator();
            ui.heading(presented!(
                self,
                DisplayControl::new("aifa_heading"),
                Classification::Public,
                "Riferimenti farmaceutici AIFA"
            ));
            ui.label(presented!(self, DisplayControl::new("aifa_intro"), Classification::Public, "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP."));
            let mut action = None;
            for (person_index, person) in people.iter_mut().enumerate() {
                let heading = main_i18n::aifa_person_heading(
                    &person.display_name,
                    &person.id,
                    person.medications.len(),
                );
                let heading = PresentedText::new(&heading, Classification::Private);
                let heading = heading.capture(
                    self.log_session.as_ref(),
                    &mut self.log_failure,
                    DisplayControl::indexed("aifa_person_heading", person_index, None),
                );
                let header = egui::CollapsingHeader::new(heading.to_owned())
                    .default_open(true)
                    .show(ui, |ui| {
                        for (medication_index, item) in person.medications.iter_mut().enumerate() {
                            ui.group(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                let name = PresentedText::new(
                                    &item.medication.name,
                                    Classification::Private,
                                );
                                ui.heading(name.capture(
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed(
                                        "aifa_medication_name",
                                        person_index,
                                        Some(medication_index),
                                    ),
                                ));
                                    let candidate = item.search.as_ref().and_then(|search| item.selected_candidate.and_then(|index| selected_aifa_candidate(search, index)));
                                    let confirm_enabled = !busy && candidate.is_some();
                                    let confirm_button = aifa_action_button(presented!(
                                        self,
                                        DisplayControl::indexed("aifa_confirm_candidate", person_index, Some(medication_index)),
                                        Classification::Public,
                                        "Conferma candidato e verifica FI/RCP"
                                    ), confirm_enabled, ui.visuals().dark_mode);
                                    if ui
                                            .add_enabled(confirm_enabled, confirm_button)
                                            .clicked()
                                        && let Some(candidate) = candidate
                                    {
                                            action = Some(AifaUiAction::Confirm(
                                                person_index,
                                                medication_index,
                                                Box::new(candidate.clone()),
                                            ));
                                    }
                                let exclusion_button = aifa_action_button(presented!(
                                    self,
                                    DisplayControl::indexed("aifa_confirm_exclusion", person_index, Some(medication_index)),
                                    Classification::Public,
                                    "Conferma stato non AIFA"
                                ), !busy, ui.visuals().dark_mode);
                                if ui
                                    .add_enabled(
                                        !busy,
                                        exclusion_button,
                                    )
                                    .clicked()
                                {
                                    record_ui_action(
                                        self.log_session.as_ref(),
                                        &mut self.log_failure,
                                        Activity::GuiAifaNotApplicableRequested,
                                        DisplayControl::indexed(
                                            "aifa_confirm_exclusion",
                                            person_index,
                                            Some(medication_index),
                                        ),
                                    );
                                    action = Some(AifaUiAction::MarkNotApplicable(
                                        person_index,
                                        medication_index,
                                    ));
                                }
                                });
                                ui.label(presented!(self, DisplayControl::indexed("aifa_local_heading", person_index, Some(medication_index)), Classification::Public, "Dati locali del medicinale"));
                                let saved_reference = person.metadata.medication_leaflets.iter()
                                    .find(|reference| reference.medication_id == item.medication.id);
                                let reference_text = saved_reference.map_or_else(
                                    || "Riferimento confermato: assente".to_owned(),
                                    |reference| format!("Riferimento confermato: AIFA {}/{}", reference.codice_sis, reference.aic6),
                                );
                                let reference_text = PresentedText::new(&reference_text, Classification::Private);
                                ui.label(reference_text.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("aifa_saved_reference", person_index, Some(medication_index))));
                                let downloaded_at = item.local_downloaded_at.as_deref()
                                    .or_else(|| saved_reference.and_then(|reference| reference.downloaded_at.as_deref()));
                                let [documents_text, date_text] = main_i18n::aifa_local_documents(
                                    item.local_leaflet_available,
                                    item.local_rcp_available,
                                    downloaded_at,
                                );
                                let documents_text = PresentedText::new(&documents_text, Classification::Public);
                                ui.label(documents_text.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("aifa_local_documents", person_index, Some(medication_index))));
                                let date_text = PresentedText::new(&date_text, Classification::Private);
                                ui.label(date_text.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::indexed("aifa_download_date", person_index, Some(medication_index))));
                                for (index, (label, value)) in [
                                    ("Principio attivo", item.medication.active_ingredient.as_deref()),
                                    ("Forma", item.medication.form.as_deref()),
                                    ("Dosaggio", item.medication.strength_per_unit.as_deref()),
                                ].into_iter().enumerate() {
                                    let text = main_i18n::aifa_optional_value(label, value, "non indicato");
                                    let text = PresentedText::new(&text, Classification::Private);
                                    ui.label(text.capture(self.log_session.as_ref(), &mut self.log_failure, DisplayControl::nested("aifa_local_field", person_index, medication_index, index)));
                                }
                                let medication_id = main_i18n::aifa_labeled_value(
                                    "Identificativo locale",
                                    &item.medication.id,
                                );
                                let medication_id =
                                    PresentedText::new(&medication_id, Classification::Private);
                                ui.label(medication_id.capture(
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed(
                                        "aifa_medication_id",
                                        person_index,
                                        Some(medication_index),
                                    ),
                                ));
                                for (therapy_index, therapy) in person
                                    .metadata
                                    .therapies
                                    .iter()
                                    .filter(|therapy| therapy.medication_id == item.medication.id)
                                    .enumerate()
                                {
                                    let text = main_i18n::aifa_therapy(
                                        therapy.role.as_deref(),
                                        therapy.dosage.as_deref(),
                                        &therapy.schedule,
                                    );
                                    let text = PresentedText::new(&text, Classification::Private);
                                    ui.label(text.capture(
                                        self.log_session.as_ref(),
                                        &mut self.log_failure,
                                        DisplayControl::nested(
                                            "aifa_therapy",
                                            person_index,
                                            medication_index,
                                            therapy_index,
                                        ),
                                    ));
                                    if let Some(instructions) = &therapy.instructions {
                                        let text = main_i18n::aifa_labeled_value(
                                            "Istruzioni",
                                            instructions,
                                        );
                                        let text =
                                            PresentedText::new(&text, Classification::Unclassified);
                                        ui.label(text.capture(
                                            self.log_session.as_ref(),
                                            &mut self.log_failure,
                                            DisplayControl::nested(
                                                "aifa_instructions",
                                                person_index,
                                                medication_index,
                                                therapy_index,
                                            ),
                                        ));
                                    }
                                }
                                if person
                                    .metadata
                                    .medication_leaflet_exclusions
                                    .iter()
                                    .any(|exclusion| exclusion.medication_id == item.medication.id)
                                {
                                    ui.label(presented!(
                                        self,
                                        DisplayControl::indexed(
                                            "aifa_not_applicable",
                                            person_index,
                                            Some(medication_index)
                                        ),
                                        Classification::Public,
                                        "Stato registrato: non applicabile ad AIFA."
                                    ));
                                }
                                ui.horizontal_wrapped(|ui| {
                                    let label = ui.label(egui::RichText::new(presented!(
                                        self,
                                        DisplayControl::indexed(
                                            "aifa_query_label",
                                            person_index,
                                            Some(medication_index)
                                        ),
                                        Classification::Public,
                                        "Ricerca manuale"
                                    )).italics());
                                    if ui
                                        .text_edit_singleline(&mut item.query)
                                        .labelled_by(label.id)
                                        .changed()
                                    {
                                        record_ui_action(
                                            self.log_session.as_ref(),
                                            &mut self.log_failure,
                                            Activity::GuiAifaQueryEdited,
                                            DisplayControl::indexed(
                                                "aifa_manual_query",
                                                person_index,
                                                Some(medication_index),
                                            ),
                                        );
                                    }
                                    PresentedText::new(&item.query, Classification::Unclassified)
                                        .capture(
                                            self.log_session.as_ref(),
                                            &mut self.log_failure,
                                            DisplayControl::indexed(
                                                "aifa_manual_query",
                                                person_index,
                                                Some(medication_index),
                                            ),
                                        );
                                    let auto_button = aifa_action_button(presented!(
                                        self,
                                        DisplayControl::indexed("aifa_search_auto", person_index, Some(medication_index)),
                                        Classification::Public,
                                        "Cerca nome e principio attivo"
                                    ), !busy, ui.visuals().dark_mode);
                                    if ui
                                        .add_enabled(
                                            !busy,
                                            auto_button,
                                        )
                                        .clicked()
                                    {
                                        action = Some(AifaUiAction::Search(
                                            person_index,
                                            medication_index,
                                            false,
                                        ));
                                    }
                                    let manual_enabled = !busy && !item.query.trim().is_empty();
                                    let manual_button = aifa_action_button(presented!(
                                        self,
                                        DisplayControl::indexed("aifa_search_manual", person_index, Some(medication_index)),
                                        Classification::Public,
                                        "Cerca testo"
                                    ), manual_enabled, ui.visuals().dark_mode);
                                    if ui
                                        .add_enabled(
                                            manual_enabled,
                                            manual_button,
                                        )
                                        .clicked()
                                    {
                                        action = Some(AifaUiAction::Search(
                                            person_index,
                                            medication_index,
                                            true,
                                        ));
                                    }
                                });
                                if item.query.trim().is_empty() {
                                    ui.label(presented!(self, DisplayControl::indexed("aifa_query_prerequisite", person_index, Some(medication_index)), Classification::Public, "Inserisci il testo per la ricerca manuale."));
                                }
                                if let Some(search) = &item.search {
                                    let candidates = candidates_for_review(search).collect::<Vec<_>>();
                                    if candidates.is_empty() {
                                        ui.label(presented!(
                                            self,
                                            DisplayControl::indexed(
                                                "aifa_no_candidates",
                                                person_index,
                                                Some(medication_index)
                                            ),
                                            Classification::Public,
                                            "Nessun candidato da confermare."
                                        ));
                                    }
                                    let mut visible_category = None;
                                    for (category, candidate_index, candidate) in &candidates {
                                        if visible_category != Some(*category) {
                                            let control_name = match category {
                                                AifaCandidateCategory::Exact => "aifa_exact_candidates",
                                                AifaCandidateCategory::Review => "aifa_review_candidates",
                                            };
                                            let category_label = category.label();
                                            ui.label(presented!(
                                                self,
                                                DisplayControl::nested(
                                                    control_name,
                                                    person_index,
                                                    medication_index,
                                                    0,
                                                ),
                                                Classification::Public,
                                                category_label
                                            ));
                                            visible_category = Some(*category);
                                        }
                                        let label = main_i18n::aifa_candidate_label(
                                            &candidate.title,
                                            candidate.strength.as_deref(),
                                            candidate.form.as_deref(),
                                        );
                                        let label =
                                            PresentedText::new(&label, Classification::Private);
                                        let label = label.capture(
                                            self.log_session.as_ref(),
                                            &mut self.log_failure,
                                            DisplayControl::nested(
                                                "aifa_candidate",
                                                person_index,
                                                medication_index,
                                                *candidate_index,
                                            ),
                                        );
                                        if ui
                                            .selectable_value(
                                                &mut item.selected_candidate,
                                                Some(*candidate_index),
                                                label.to_owned(),
                                            )
                                            .changed()
                                        {
                                            record_ui_action(
                                                self.log_session.as_ref(),
                                                &mut self.log_failure,
                                                Activity::GuiAifaCandidate,
                                                DisplayControl::nested(
                                                    "aifa_candidate",
                                                    person_index,
                                                    medication_index,
                                                    *candidate_index,
                                                ),
                                            );
                                        }
                                    }
                                    if let Some(candidate) = item
                                        .selected_candidate
                                        .and_then(|index| selected_aifa_candidate(search, index))
                                    {
                                        show_aifa_candidate(
                                            ui,
                                            candidate,
                                            self.log_session.as_ref(),
                                            &mut self.log_failure,
                                            person_index,
                                            medication_index,
                                        );

                                    }
                                }
                                let localized_status = item.localized_status.as_ref().map(|message| {
                                    main_i18n::render_message(message, self.settings.language)
                                });
                                let status_text = localized_status.as_deref().unwrap_or(&item.status);
                                let status = PresentedText::new(
                                    status_text,
                                    Classification::Unclassified,
                                );
                                let status_text = status.capture(
                                    self.log_session.as_ref(),
                                    &mut self.log_failure,
                                    DisplayControl::indexed(
                                        "aifa_medication_status",
                                        person_index,
                                        Some(medication_index),
                                    ),
                                );
                                if self.aifa_error_statuses.contains(&(person.id.clone(), item.medication.id.clone())) {
                                    let response = ui.label(error_text(ui, status_text));
                                    if item.status.starts_with("Riferimento AIFA non salvato:") {
                                        ui.label(presented!(self, DisplayControl::indexed("aifa_retry_hint", person_index, Some(medication_index)), Classification::Public, "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato."));
                                    }
                                    if self.pending_aifa_error_scroll.as_ref().is_some_and(|(person_id, medication_id)| person_id == &person.id && medication_id == &item.medication.id) {
                                        response.scroll_to_me(Some(egui::Align::Center));
                                        self.pending_aifa_error_scroll = None;
                                    }
                                } else {
                                    ui.label(styled_text(ui, status_text, visual_style::TextRole::Result));
                                }
                            });
                        }
                    });
                if header.header_response.clicked() {
                    record_ui_action(
                        self.log_session.as_ref(),
                        &mut self.log_failure,
                        Activity::GuiPanelToggled,
                        DisplayControl::indexed("aifa_person_panel", person_index, None),
                    );
                }
            }
            match action {
                Some(AifaUiAction::Search(person, medication, manual)) => {
                    self.start_aifa_search(person, medication, manual);
                }
                Some(AifaUiAction::Confirm(person, medication, candidate)) => {
                    self.start_aifa_candidate_confirmation(person, medication, candidate);
                }
                Some(AifaUiAction::MarkNotApplicable(person, medication)) => {
                    self.start_aifa_decision(person, medication, AifaDecision::MarkNotApplicable);
                }
                None => {}
            }
        }
        if active_tab == DesktopTab::Observations
            && let Some(summary) = &self.observation_import
        {
            let summary_source = format!(
                "Ultima importazione riuscita: {} persone · {} serie · {} osservazioni · {} avvisi",
                summary.people,
                summary.series,
                summary.points,
                summary.warnings.len()
            );
            let summary_text = main_i18n::display(&summary_source);
            let result_panel = ui.collapsing(
                presented!(
                    self,
                    DisplayControl::new("observation_result_heading"),
                    Classification::Public,
                    "Risultato importazione osservazioni"
                ),
                |ui| {
                    ui.label(styled_text(ui, presented!(
                        self,
                        DisplayControl::new("observation_result_summary"),
                        Classification::Private,
                        summary_text
                    ), visual_style::TextRole::Result));
                    let conflicts = summary
                        .conflicts
                        .map_or_else(|| "non disponibili".to_owned(), |count| count.to_string());
                    ui.label(presented!(
                        self,
                        DisplayControl::new("observation_conflict_summary"),
                        Classification::Public,
                        format!("Conflitti rilevati: {conflicts}")
                    ));
                    for (warning_index, legacy_warning) in summary.warnings.iter().enumerate() {
                        let warning_detail = summary.warning_details.get(warning_index);
                        let localized = warning_detail.map_or_else(
                            || main_i18n::display(legacy_warning).into_owned(),
                            |warning| {
                                render_observation_warning(
                                    warning,
                                    operation_locale(self.settings.language),
                                )
                            },
                        );
                        let trace_projection = warning_detail.map_or_else(
                            || trace_desktop_text(legacy_warning).to_json(),
                            |warning| warning.trace_projection.clone(),
                        );
                        let warning = PresentedText::with_trace_projection(
                            &localized,
                            &trace_desktop_projection(&trace_projection),
                        )
                        .capture(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            DisplayControl::indexed("observation_warning", warning_index, None),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(warning)
                                    .color(warning_text_color(ui.visuals().panel_fill)),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    }
                },
            );
            if result_panel.header_response.clicked() {
                record_ui_action(
                    self.log_session.as_ref(),
                    &mut self.log_failure,
                    Activity::GuiPanelToggled,
                    DisplayControl::new("observation_result_panel"),
                );
            }
        }
        if active_tab == DesktopTab::Build && !self.completed_people.is_empty() {
            let completed_summary = main_i18n::completed_builds_summary(
                self.settings.language,
                &self.completed_people.join(", "),
            );
            ui.label(styled_text(ui, presented!(
                self,
                DisplayControl::new("completed_people"),
                Classification::Private,
                completed_summary
            ), visual_style::TextRole::Result));
            for (index, build) in self.completed_builds.iter().enumerate() {
                let counts = build_document_counts(build, self.settings.language);
                ui.label(presented!(
                    self,
                    DisplayControl::indexed("completed_build_document_counts", index, None),
                    Classification::Private,
                    counts
                ));
            }
        }
        if self.shutdown_timed_out {
            ui.group(|ui| {
                ui.colored_label(
                    warning_text_color(ui.visuals().panel_fill),
                    presented!(
                        self,
                        DisplayControl::new("shutdown_timeout_title"),
                        Classification::Public,
                        "Worker ancora attivo"
                    ),
                );
                let shutdown_message = if self.log_session.is_some() {
                    "Il worker non ha terminato entro 10 secondi. Se chiudi ora, la sessione di log sarà marcata come incompleta."
                } else {
                    "Il worker non ha terminato entro 10 secondi. La registrazione log non è attiva; puoi attendere o chiudere comunque."
                };
                ui.label(presented!(
                    self,
                    DisplayControl::new("shutdown_timeout_message"),
                    Classification::Public,
                    shutdown_message
                ));
                if self.shutdown_marker_write_failed {
                    let error = self.log_action_error.as_deref().unwrap_or(
                        "Scrittura del log fallita; conferma per chiudere senza aggiornare il file.",
                    );
                    let localized_error =
                        main_i18n::log_action_error_text(error, self.settings.language);
                    ui.label(error_text(ui,
                        presented!(
                            self,
                            DisplayControl::new("shutdown_log_write_error"),
                            Classification::Unclassified,
                            localized_error
                        )
                    ));
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(presented!(
                            self,
                            DisplayControl::new("shutdown_force_close"),
                            Classification::Public,
                            if self.shutdown_marker_write_failed {
                                "Chiudi senza aggiornare il log"
                            } else {
                                "Chiudi comunque"
                            }
                        ))
                        .clicked()
                    {
                        record_ui_action(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            Activity::GuiShutdownForceClose,
                            DisplayControl::new("shutdown_force_close"),
                        );
                        let context = ui.ctx().clone();
                        self.force_incomplete_shutdown(&context);
                    }
                    if ui
                        .button(presented!(
                            self,
                            DisplayControl::new("shutdown_keep_waiting"),
                            Classification::Public,
                            "Continua ad attendere"
                        ))
                        .clicked()
                    {
                        record_ui_action(
                            self.log_session.as_ref(),
                            &mut self.log_failure,
                            Activity::GuiShutdownKeepWaiting,
                            DisplayControl::new("shutdown_keep_waiting"),
                        );
                        self.shutdown_timed_out = false;
                        self.shutdown_requested_at = Some(std::time::Instant::now());
                    }
                });
            });
            ui.scroll_to_cursor(Some(egui::Align::Center));
        }
        })
    }

    fn show_status(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if self.receiver.is_none() && self.cancellation.is_none() {
            self.progress = None;
        }
        if let Some(progress) = self.progress {
            let percentage = format!("{}%", (progress.clamp(0.0, 1.0) * 100.0) as usize);
            let displayed_percentage = PresentedText::new(&percentage, Classification::Public)
                .capture(
                    self.log_session.as_ref(),
                    &mut self.log_failure,
                    DisplayControl::new("build_progress"),
                );
            let font_size = ui.style().text_styles[&egui::TextStyle::Body].size;
            ui.add(visual_style::progress_bar(progress, font_size).text(displayed_percentage));
        } else if self.receiver.is_some() || self.cancellation.is_some() {
            ui.spinner();
        }
        if self.receiver.is_some() || self.cancellation.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
        let localized_status = self.rendered_status_text();
        let status = self
            .status_trace
            .as_ref()
            .filter(|trace| trace.display == self.status)
            .map_or_else(
                || PresentedText::new(&localized_status, Classification::Unclassified),
                |trace| {
                    PresentedText::with_trace_projection(
                        &localized_status,
                        &trace_desktop_projection(&trace.trace_projection),
                    )
                },
            );
        let displayed = status.capture(
            self.log_session.as_ref(),
            &mut self.log_failure,
            DisplayControl::new("status"),
        );
        let status_style = if self.error_status.as_deref() == Some(self.status.as_str()) {
            error_text(ui, displayed)
        } else if self.warning_status.as_deref() == Some(self.status.as_str()) {
            styled_text(ui, displayed, visual_style::TextRole::Warning)
        } else if self.result_status.as_deref() == Some(self.status.as_str()) {
            styled_text(ui, displayed, visual_style::TextRole::Result)
        } else {
            styled_text(ui, displayed, visual_style::TextRole::Body)
        };
        ui.add(egui::Label::new(status_style).wrap_mode(egui::TextWrapMode::Wrap));
        if self.log_failure {
            ui.label(error_text(
                ui,
                presented!(
                    self,
                    DisplayControl::new("log_failure_warning"),
                    Classification::Public,
                    "Registrazione interrotta o incompleta; verifica il file di log."
                ),
            ));
        }
    }
}

fn reconcile_session_selections(
    old: &AccountsConfig,
    selections: &[PersonSelection],
    new: &AccountsConfig,
) -> Vec<PersonSelection> {
    trace_desktop_call!("desktop::reconcile_session_selections", fields [
        "old_people" => TraceValue::data(old.people.len()),
        "new_people" => TraceValue::data(new.people.len()),
        "old_selections" => trace_selections(selections),
    ], output trace_selections, || {
        new.people.iter().map(|person| {
            let mut result = selection_from_person(person);
            if let Some((old_person, previous)) = old.people.iter().zip(selections).find(|(old_person, _)| old_person.id == person.id) {
                if old_person.enabled == person.enabled { result.selected = previous.selected; }
                if old_person.source_documents == person.source_documents { result.source_documents = previous.source_documents.clone(); }
                if old_person.metadata_directory == person.metadata_directory { result.metadata_directory = previous.metadata_directory.clone(); }
                if old_person.local_build == person.local_build { result.local_build = previous.local_build.clone(); }
            }
            result
        }).collect::<Vec<_>>()
    })
}

fn desktop_from_startup(startup: Option<launch::StartupLogSession>) -> DesktopApp {
    trace_desktop_call!("desktop::desktop_from_startup", fields [
        "logging_requested" => TraceValue::data(startup.is_some()),
    ], output trace_app_summary, || {
        let mut app = DesktopApp::default();
        if let Some(startup) = startup {
            app.log_directory = Some(startup.directory);
            app.log_session = Some(startup.session);
            app.log_path = Some(startup.path);
            app.active_log_level = Some(startup.level);
            app.selected_log_level = startup.level;
            app.log_action_error = None;
        }
        app
    })
}

fn main() -> eframe::Result {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let options = match launch::LaunchOptions::parse(&arguments) {
        Ok(launch::LaunchRequest::Help) => {
            print!("{}", launch::LaunchRequest::help_text());
            return Ok(());
        }
        Ok(launch::LaunchRequest::Run(options)) => options,
        Err(error) => {
            eprintln!("{error}\n\n{}", launch::LaunchRequest::help_text());
            std::process::exit(2);
        }
    };
    let startup = options.start_log_session().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let startup_session = startup.as_ref().map(|logging| logging.session.clone());
    let app_created = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let created_by_factory = app_created.clone();
    let result = trace_desktop_call!("desktop::main", fields [
        "window_title" => trace_desktop_text(WINDOW_TITLE),
        "native_options" => TraceValue::Omitted(TraceOmission::ExternalComponent),
    ], output |result: &eframe::Result| match result {
        Ok(()) => TraceValue::data("success"),
        Err(error) => trace_desktop_text(&error.to_string()),
    }, || {
        eframe::run_native(
            WINDOW_TITLE,
            eframe::NativeOptions {
                viewport: desktop_viewport(),
                ..eframe::NativeOptions::default()
            },
            Box::new(move |creation_context| {
                configure_desktop_theme(&creation_context.egui_ctx);
                created_by_factory.store(true, std::sync::atomic::Ordering::Relaxed);
                let mut app = desktop_from_startup(startup);
                match settings::Settings::load_current() {
                    Ok(settings) => { app.settings_draft = settings.clone(); app.settings = settings; }
                    Err(error) => app.settings_error = Some(settings::localized_error(
                        &error,
                        "desktop.settings.load_failed",
                        "Impossibile caricare le impostazioni personali: {detail_it}",
                        "Impossible de charger les paramètres personnels : {detail_fr}",
                    )),
                }
                Ok(Box::new(app))
            }),
        )
    });
    if result.is_err()
        && !app_created.load(std::sync::atomic::Ordering::Relaxed)
        && let Some(session) = startup_session
    {
        let _ = session.finish(Component::Desktop);
    }
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktop_window_identity_matches_the_packaged_icon() {
        let viewport = super::desktop_viewport();
        assert_eq!(viewport.app_id.as_deref(), Some("org.sanikey.SaniKeyNG"));
        let icon = viewport.icon.expect("icona incorporata");
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        let entry = include_str!("../../../packaging/linux/org.sanikey.SaniKeyNG.desktop");
        assert!(
            entry
                .lines()
                .any(|line| line == "Icon=org.sanikey.SaniKeyNG")
        );
    }

    #[test]
    fn live_progress_never_claims_completion_before_success_event() {
        assert_eq!(super::bounded_live_progress(0, Some(100)), Some(0.0));
        assert_eq!(super::bounded_live_progress(100, Some(100)), Some(0.99));
        assert_eq!(super::bounded_live_progress(1, Some(0)), None);
    }

    #[test]
    fn preflight_failure_category_preserves_the_operation_error_code() {
        use sanikey_core::logging::{FailureCategory, Outcome};
        use sanikey_core::operation::{ErrorCode, OperationError};
        for (code, category) in [
            (ErrorCode::Configuration, FailureCategory::Configuration),
            (ErrorCode::Privacy, FailureCategory::Privacy),
            (ErrorCode::Usb, FailureCategory::Usb),
        ] {
            let result: Result<(), _> = Err(OperationError::new(code, "errore sintetico"));
            assert!(
                matches!(super::outcome_from_operation_result(&result), Outcome::FailedWith(actual) if actual == category)
            );
        }
    }

    #[test]
    fn profile_path_diagnostics_use_the_selected_language() {
        use super::{ProfilePathIssue, settings::Language};
        let issues = [
            ProfilePathIssue::EmptyFolderPath,
            ProfilePathIssue::NotDirectory,
            ProfilePathIssue::FolderNotWritable,
            ProfilePathIssue::FolderMissing,
            ProfilePathIssue::DestinationAncestorIsFile,
            ProfilePathIssue::AncestorNotWritable,
            ProfilePathIssue::AncestorCannotBeChecked,
            ProfilePathIssue::PathCannotBeAccessed,
            ProfilePathIssue::ProfileNotRegularFile,
            ProfilePathIssue::ProfileMissing,
            ProfilePathIssue::ProfileCannotBeAccessed,
        ];
        for issue in issues {
            let english = issue.text(Language::English);
            for language in [
                Language::German,
                Language::Spanish,
                Language::Chinese,
                Language::Arabic,
            ] {
                assert_ne!(issue.text(language), english, "{issue:?} / {language:?}");
                assert!(!issue.text(language).contains("missing translation"));
            }
        }
    }

    #[test]
    fn growing_progress_total_does_not_move_display_backwards() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut app = DesktopApp {
            receiver: Some(receiver),
            ..DesktopApp::default()
        };
        for (completed, total) in [(40, 100), (40, 200)] {
            sender
                .send(DesktopEvent::Progress(OperationEvent::Progress {
                    phase: OperationPhase::Preparing,
                    completed,
                    total: Some(total),
                }))
                .unwrap();
        }
        app.receive_worker_events();
        assert_eq!(app.progress, Some(0.4));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn usb_progress_tracks_the_current_phase_instead_of_sticking_at_99_percent() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut app = DesktopApp {
            receiver: Some(receiver),
            ..DesktopApp::default()
        };
        for (phase, completed, total) in [
            (OperationPhase::Preparing, 99, 100),
            (OperationPhase::Processing, 1, 100),
        ] {
            sender
                .send(DesktopEvent::UsbProgress(OperationEvent::Progress {
                    phase,
                    completed,
                    total: Some(total),
                }))
                .unwrap();
        }
        app.receive_worker_events();
        assert_eq!(app.progress, Some(0.01));
        assert_eq!(app.status, "Copia USB: 1/100");
        sender
            .send(DesktopEvent::UsbProgress(OperationEvent::Progress {
                phase: OperationPhase::Finalizing,
                completed: 5,
                total: Some(10),
            }))
            .unwrap();
        app.receive_worker_events();
        assert_eq!(app.progress, Some(0.5));
        assert_eq!(app.status, "Verifica USB: 5/10");
    }

    // Test di stato, accessibilità e flussi sintetici della finestra desktop.

    use super::main_i18n;
    use super::{
        AifaCandidate, AifaCandidateSearch, AifaDecision, AifaDecisionSaved, AifaMedicationReview,
        AifaPersonReview, BLUE_TEXT, DesktopApp, DesktopEvent, DisplayControl, FIELD_BACKGROUND,
        LeafletDownloadFailure, ObservationImportSummary, ObservationWarningDisplay, ReviewSummary,
        STRAW_BACKGROUND, TraceValue, add_responsive_path_edit, build_selected_people,
        build_selected_people_with, choose_folder_with_picker, configure_desktop_theme,
        desktop_visuals, import_selected_observations, load_aifa_people,
        record_native_dialog_omission, record_ui_action, review_profile, save_aifa_decision_with,
        selected_aifa_candidate, selection_from_person, show_path, spawn_logged_worker,
        trace_desktop_path, warning_text_color,
    };
    use eframe::egui;
    use sanikey_core::build::{BuildCounts, BuildOptions, PatientBuildResult, build_patient};
    use sanikey_core::config::AccountsProfile;
    use sanikey_core::metadata::{
        CuratedMetadata, Medication, MedicationLeafletExclusion, load_curated_metadata,
    };
    use sanikey_core::operation::{CancellationToken, OperationEvent, OperationPhase};
    use std::{
        collections::HashSet,
        fs,
        path::{Path, PathBuf},
        sync::mpsc,
        thread,
        time::SystemTime,
    };

    #[path = "aifa_review_regression.rs"]
    mod aifa_review_regression;

    #[test]
    fn command_line_trace_session_is_installed_and_closed_by_desktop() {
        use super::launch::{LaunchOptions, LaunchRequest};
        use sanikey_core::logging::Level;

        let directory = TestDirectory::new();
        let arguments = vec![
            "--log-level".to_owned(),
            "trace".to_owned(),
            "--confirm-sensitive-logging".to_owned(),
            "--log-dir".to_owned(),
            directory.0.to_string_lossy().into_owned(),
        ];
        let LaunchRequest::Run(options) = LaunchOptions::parse(&arguments).unwrap() else {
            panic!("opzioni di avvio richieste");
        };
        let startup = options.start_log_session().unwrap();
        let mut app = super::desktop_from_startup(startup);
        assert_eq!(app.active_log_level, Some(Level::Trace));
        assert_eq!(app.log_directory.as_deref(), Some(directory.0.as_path()));
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let path = app.log_path.clone().expect("percorso della sessione");
        eframe::App::on_exit(&mut app);
        let log = fs::read_to_string(path).unwrap();
        assert!(log.contains("\"type\":\"function_enter\""));
        assert!(log.contains("desktop::eframe::App::ui"));
        assert!(log.contains("\"event\":\"finished\""));
    }

    struct TestDirectory(PathBuf);

    /// Gestisce la directory temporanea usata dai test desktop.
    impl TestDirectory {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("orologio successivo all'epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!("sanikey-desktop-{nonce}"));
            fs::create_dir_all(&path).expect("directory temporanea");
            Self(path)
        }
    }

    /// Elimina gli artefatti temporanei del test desktop.
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn read_log_after_flush(path: &Path) -> String {
        // Session event records are flushed by a dedicated writer thread.
        thread::sleep(std::time::Duration::from_millis(40));
        fs::read_to_string(path).expect("log sintetico dopo flush")
    }

    #[test]
    fn person_folder_diagnostics_resolve_relative_paths_without_creating_destinations() {
        let directory = TestDirectory::new();
        fs::create_dir(directory.0.join("docs")).unwrap();
        fs::write(directory.0.join("not-a-folder"), "synthetic").unwrap();
        fs::write(directory.0.join("file-ancestor"), "synthetic").unwrap();

        assert_eq!(
            super::diagnose_person_folder(&directory.0, PathBuf::from("docs").as_path(), true),
            None,
        );
        assert_eq!(
            super::diagnose_person_folder(&directory.0, PathBuf::from("missing").as_path(), true)
                .map(|issue| issue.text(super::settings::Language::Italian)),
            Some("La cartella indicata non esiste."),
        );
        assert_eq!(
            super::diagnose_person_folder(
                &directory.0,
                PathBuf::from("not-a-folder").as_path(),
                true,
            )
            .map(|issue| issue.text(super::settings::Language::Italian)),
            Some("Il percorso indicato non è una cartella."),
        );
        assert!(
            super::diagnose_person_folder(
                &directory.0,
                PathBuf::from("file-ancestor/output").as_path(),
                false,
            )
            .is_some()
        );
        assert_eq!(super::diagnose_profile_file(&directory.0, None), None);
        let missing_dictionary = PathBuf::from("missing-dictionary.toml");
        assert_eq!(
            super::diagnose_profile_file(&directory.0, Some(missing_dictionary.as_path()))
                .map(|issue| issue.text(super::settings::Language::Italian)),
            Some("Il file configurato non è stato trovato."),
        );
        assert!(!directory.0.join("missing").exists());
        assert!(!directory.0.join("file-ancestor/output").exists());
    }

    #[test]
    fn french_profile_and_usb_summaries_localize_templates_and_keep_private_values() {
        use super::Level;
        use super::settings::Language;

        let directory = TestDirectory::new();
        let issue = super::diagnose_person_folder(
            &directory.0,
            PathBuf::from("PRIVATE-PATH-123").as_path(),
            true,
        )
        .expect("diagnostica sintetica cartella mancante");
        let issue_text = issue.text(Language::French);
        assert_eq!(issue_text, "Le dossier indiqué n’existe pas.");
        assert!(!issue_text.contains("PRIVATE-PATH-123"));

        assert_eq!(
            super::diagnose_profile_file(
                &directory.0,
                Some(PathBuf::from("PRIVATE-DICTIONARY-123").as_path()),
            )
            .expect("diagnostica sintetica profilo mancante")
            .text(Language::French),
            "Le fichier configuré est introuvable."
        );

        let image = super::usb_image_summary(Language::French, 7, 11, 4096);
        assert_eq!(
            image,
            "Image vérifiée : 7 personnes · 11 fichiers · 4096 octets"
        );
        let volume = super::usb_volume_summary(
            Language::French,
            Some("FILESYSTEM-PRIVATE"),
            Some("UUID-PRIVATE"),
            8192,
        );
        assert_eq!(
            volume,
            "Système de fichiers : FILESYSTEM-PRIVATE · UUID : UUID-PRIVATE · espace libre : 8192 octets"
        );
        assert_eq!(
            super::usb_volume_summary(Language::French, None, None, 0),
            "Système de fichiers : inconnu · UUID : inconnu · espace libre : 0 octets"
        );
        assert_eq!(
            super::main_i18n::presented_value(&volume, false),
            volume.as_str()
        );
        assert_eq!(
            [Level::Events, Level::Diagnostic, Level::Trace]
                .map(|level| { super::logging_level_label(level, Language::French) }),
            ["Événements", "Diagnostic", "Trace complète"]
        );
        assert_eq!(
            [Level::Events, Level::Diagnostic, Level::Trace]
                .map(|level| { super::logging_level_label(level, Language::Italian) }),
            ["Eventi", "Diagnostica", "Traccia completa"]
        );
        assert_eq!(super::help_tab_label(Language::French), "Guida");
        assert_eq!(super::help_tab_label(Language::Italian), "Guida");
    }

    #[test]
    fn preflight_summary_temp_file_matches_review_and_is_removed_on_drop() {
        let included = PathBuf::from("documents/included.txt");
        let excluded = PathBuf::from("documents/excluded.txt");
        let review = ReviewSummary {
            document_count: 2,
            person_document_counts: vec![("Persona sintetica".into(), 2)],
            duplicate_groups: vec![(
                "Persona sintetica".into(),
                "checksum-sintetico".into(),
                vec![included.clone(), excluded.clone()],
            )],
            duplicate_person_ids: vec!["persona-sintetica".into()],
            selected_people: vec!["persona-sintetica".into()],
        };
        let exclusions = HashSet::from([("persona-sintetica".into(), excluded.clone())]);

        let (file, contents) = super::create_preflight_summary_file(&review, &exclusions).unwrap();
        let path = file.path().to_path_buf();
        assert!(path.exists());
        assert!(
            contents
                .contains("Documenti sorgente rilevati: 2 (prima di esclusioni e deduplicazione)")
        );
        assert!(contents.contains("Esclusi dalla build: 1"));
        assert!(contents.contains("Persona sintetica: 2 documenti sorgente rilevati"));
        assert!(contents.contains(&format!("Incluso · {}", included.display())));
        assert!(contents.contains(&format!("Escluso · {}", excluded.display())));
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        let french = super::render_preflight_summary(
            &review,
            &exclusions,
            super::settings::Language::French,
        );
        assert!(french.starts_with("Résumé du contrôle préalable\n"));
        assert!(
            french.contains("Documents source détectés : 2 (avant exclusions et déduplication)")
        );
        assert!(french.contains("Persona sintetica : 2 documents source détectés"));
        assert!(french.contains(&format!("Exclu · {}", excluded.display())));
        for (language, heading, excluded_label) in [
            (
                super::settings::Language::German,
                "Zusammenfassung der Vorprüfung",
                "Ausgeschlossen",
            ),
            (
                super::settings::Language::Spanish,
                "Resumen de comprobación previa",
                "Excluido",
            ),
            (super::settings::Language::Chinese, "预检摘要", "已排除"),
            (
                super::settings::Language::Arabic,
                "ملخص الفحص الأولي",
                "مستبعد",
            ),
        ] {
            let translated = super::render_preflight_summary(&review, &exclusions, language);
            assert!(translated.starts_with(heading));
            assert!(translated.contains(&format!("{excluded_label} · {}", excluded.display())));
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        let italian = super::render_preflight_summary(
            &review,
            &exclusions,
            super::settings::Language::Italian,
        );
        assert!(italian.starts_with("Riepilogo preflight\n"));
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn document_count_labels_keep_preflight_sources_and_staged_build_counts_distinct() {
        let review = ReviewSummary {
            document_count: 7,
            person_document_counts: vec![("Persona sintetica".into(), 7)],
            duplicate_groups: vec![],
            duplicate_person_ids: vec![],
            selected_people: vec!["persona-sintetica".into()],
        };
        assert!(
            super::preflight_document_totals(
                &review,
                &HashSet::new(),
                super::settings::Language::Italian,
            )
            .contains("7 (prima di esclusioni e deduplicazione)")
        );

        let mut build = synthetic_result("persona-sintetica");
        build.counts.documents = 3;
        build.counts.derived_documents = 2;
        build.counts.extracted_documents = 4;
        build.counts.cached_documents = 1;
        let summary = super::build_document_counts(&build, super::settings::Language::Italian);
        assert!(summary.contains("3 documenti sorgente unici"));
        assert!(summary.contains("2 documenti derivati dallo staging"));
        assert!(summary.contains("4 estratti"));
        assert!(summary.contains("1 riutilizzati dalla cache"));
        assert!(!summary.contains("Totale"));
    }

    #[test]
    fn completed_preflight_status_follows_a_later_language_change() {
        let review = ReviewSummary {
            document_count: 7,
            selected_people: vec!["persona-sintetica".into()],
            ..ReviewSummary::default()
        };
        let mut app = DesktopApp {
            review: Some(review),
            status: "Controlli completati per 1 persone. testo precedente.".into(),
            ..DesktopApp::default()
        };
        app.settings.language = super::settings::Language::German;
        let status = app.rendered_status_text();
        assert!(status.contains("Prüfungen abgeschlossen"));
        assert!(status.contains("Quelldokumente"));
        assert!(!status.contains("testo precedente"));
    }

    #[test]
    fn dynamic_summary_helpers_cover_every_gui_language_and_keep_values() {
        use super::settings::Language;

        let review = ReviewSummary {
            document_count: 7,
            person_document_counts: vec![("Persona-sintetica".into(), 7)],
            duplicate_groups: vec![],
            duplicate_person_ids: vec![],
            selected_people: vec!["persona-sintetica".into()],
        };
        let mut build = synthetic_result("persona-sintetica");
        build.counts.documents = 3;
        build.counts.derived_documents = 2;
        build.counts.extracted_documents = 4;
        build.counts.cached_documents = 1;

        for (
            language,
            image_marker,
            volume_marker,
            documents_marker,
            build_marker,
            report_marker,
        ) in [
            (
                Language::Italian,
                "Immagine verificata",
                "liberi:",
                "Documenti sorgente rilevati",
                "documenti sorgente unici",
                "Report copia",
            ),
            (
                Language::French,
                "Image vérifiée",
                "espace libre",
                "Documents source détectés",
                "documents source uniques",
                "Rapport de copie",
            ),
            (
                Language::English,
                "Verified image",
                "bytes available",
                "Source documents found",
                "unique source documents",
                "Copy report",
            ),
            (
                Language::German,
                "Verifiziertes Image",
                "Byte verfügbar",
                "Quelldokumente gefunden",
                "eindeutige Quelldokumente",
                "Kopierbericht",
            ),
            (
                Language::Spanish,
                "Imagen verificada",
                "bytes disponibles",
                "Documentos de origen detectados",
                "documentos de origen únicos",
                "Informe de copia",
            ),
            (
                Language::Chinese,
                "已验证的映像",
                "可用空间",
                "检测到源文档",
                "个唯一源文档",
                "复制报告",
            ),
            (
                Language::Arabic,
                "صورة متحقق منها",
                "المساحة المتاحة",
                "المستندات المصدر المكتشفة",
                "مستند مصدر فريد",
                "تقرير النسخ",
            ),
        ] {
            let image = super::usb_image_summary(language, 2, 5, 4096);
            let volume = super::usb_volume_summary(
                language,
                Some("FS-SYNTHETIC"),
                Some("UUID-SYNTHETIC"),
                8192,
            );
            let totals = super::preflight_document_totals(&review, &HashSet::new(), language);
            let person = super::preflight_person_documents(language, "PATIENT-SYNTHETIC", 7);
            let counts = super::build_document_counts(&build, language);
            let report = super::usb_copy_report(language, 3, 2, 1, 4096);

            assert!(image.contains(image_marker), "{language:?}: {image}");
            assert!(image.contains("4096"));
            assert!(volume.contains(volume_marker), "{language:?}: {volume}");
            assert!(volume.contains("FS-SYNTHETIC") && volume.contains("UUID-SYNTHETIC"));
            assert!(totals.contains(documents_marker), "{language:?}: {totals}");
            assert!(totals.contains("7") && totals.contains("0"));
            assert!(person.contains("PATIENT-SYNTHETIC") && person.contains("7"));
            assert!(counts.contains(build_marker), "{language:?}: {counts}");
            assert!(counts.contains("persona-sintetica") && counts.contains("4"));
            assert!(report.contains(report_marker), "{language:?}: {report}");
            assert!(report.contains("4096"));
        }
    }

    fn profile_with_document(directory: &TestDirectory) -> AccountsProfile {
        let source = directory.0.join("patients/patient-a/documents");
        let metadata = directory.0.join("patients/patient-a/metadata");
        let output = directory.0.join("generated/patient-a");
        fs::create_dir_all(&source).expect("documenti sintetici");
        fs::create_dir_all(&metadata).expect("metadati sintetici");
        fs::write(source.join("one.txt"), "documento sintetico").expect("primo documento");
        fs::write(source.join("two.txt"), "documento sintetico").expect("duplicato sintetico");
        let config_directory = directory.0.join("config");
        fs::create_dir_all(&config_directory).expect("config sintetica");
        let profile_path = config_directory.join("accounts.toml");
        let contents = format!(
            "[global]\nconfig_version = 1\n[[person]]\nid = \"patient-a\"\ndisplay_name = \"Persona A\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"1A2B-3C4D\"\nenabled = true\n",
            source.display(),
            metadata.display(),
            output.display(),
        );
        fs::write(&profile_path, contents).expect("profilo sintetico");
        AccountsProfile::import(profile_path).expect("profilo valido")
    }

    fn collect_events(receiver: std::sync::mpsc::Receiver<DesktopEvent>) -> Vec<DesktopEvent> {
        receiver.into_iter().collect()
    }

    fn run_app_frame(
        app: &mut DesktopApp,
        context: &egui::Context,
        frame: &mut eframe::Frame,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ui| eframe::App::ui(app, ui, frame),
        )
    }

    fn tab_for_button(label: &str) -> Option<&'static str> {
        match label {
            "Controlla preflight e anomalie" | "Modifica selezione" | "Rifai preflight" => {
                Some("Preflight")
            }
            "Importa/aggiorna osservazioni"
            | "Importa/aggiorna osservazioni e rileva conflitti" => Some("Osservazioni"),
            "Rivedi riferimenti AIFA"
            | "Conferma candidato e verifica FI/RCP"
            | "Conferma stato non AIFA" => Some("AIFA"),
            "Avvia build incrementale" | "Annulla dopo la persona corrente" => Some("Build"),
            "Prepara e valida immagine USB"
            | "Scegli volume Linux…"
            | "Copia, verifica e mostra il risultato" => Some("USB"),
            _ => None,
        }
    }

    fn click_button(
        app: &mut DesktopApp,
        context: &egui::Context,
        frame: &mut eframe::Frame,
        label: &str,
    ) {
        let label = match label {
            "Importa/aggiorna osservazioni" => "Importa/aggiorna osservazioni e rileva conflitti",
            other => other,
        };
        if label == "Attiva / applica livello" {
            let current = run_app_frame(app, context, frame, Vec::new());
            let visible = current.shapes.iter().any(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => text.galley.text() == "Attiva / applica livello",
                _ => false,
            });
            current.drop_without_applying_deltas();
            if !visible {
                click_text(app, context, frame, "Traccia");
            }
        }
        if let Some(tab) = tab_for_button(label) {
            click_text(app, context, frame, tab);
        }
        if label == "Nuova sessione" {
            for _ in 0..3 {
                run_app_frame(app, context, frame, Vec::new()).drop_without_applying_deltas();
            }
        }
        let initial = run_app_frame(app, context, frame, Vec::new());
        let position = initial
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.text() == label
                        && clipped
                            .clip_rect
                            .contains(text.visual_bounding_rect().center()) =>
                {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| {
                let visible = initial
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                panic!("pulsante sintetico non renderizzato: {label}; visibili: {visible:?}")
            });
        initial.drop_without_applying_deltas();

        for event in [
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            run_app_frame(app, context, frame, vec![event]).drop_without_applying_deltas();
        }
    }

    fn click_text(
        app: &mut DesktopApp,
        context: &egui::Context,
        frame: &mut eframe::Frame,
        text: &str,
    ) {
        let text = if text == "Help" {
            match app.settings.language {
                super::settings::Language::Italian => "Guida",
                super::settings::Language::Arabic => "الدليل",
                super::settings::Language::French | super::settings::Language::English => "Guide",
                super::settings::Language::German => "Anleitung",
                super::settings::Language::Spanish => "Guía",
                super::settings::Language::Chinese => "指南",
            }
        } else {
            text
        };
        let text = match text {
            "Importa/aggiorna osservazioni" => "Importa/aggiorna osservazioni e rileva conflitti",
            "Attiva / applica livello" => "Avvia una nuova registrazione",
            other => other,
        };
        if matches!(
            text,
            "Avvia una nuova registrazione"
                | "Diagnostica"
                | "Traccia completa"
                | "Confermo di voler registrare contenuti privati per questa sessione."
                | "Disattiva"
        ) {
            if text == "Avvia una nuova registrazione" && !app.confirm_log_start {
                click_ui_button(
                    context,
                    "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file.",
                    &mut |ui| app.show_logging_controls(ui),
                );
            }
            click_ui_button(context, text, &mut |ui| app.show_logging_controls(ui));
            app.apply_pending_log_action();
            return;
        }
        if matches!(
            text,
            "Traccia"
                | "Attiva / applica livello"
                | "Diagnostica"
                | "Traccia completa"
                | "Confermo di voler registrare contenuti privati per questa sessione."
                | "Disattiva"
        ) {
            click_text(app, context, frame, "Help");
        }
        let mut run = |events| {
            context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 3000.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| eframe::App::ui(app, ui, frame),
            )
        };
        let initial = run(Vec::new());
        let position = initial
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(galley) if galley.galley.text() == text => {
                    Some(galley.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("testo sintetico non renderizzato: {text}"));
        initial.drop_without_applying_deltas();

        for event in [
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            run(vec![event]).drop_without_applying_deltas();
        }
    }

    fn click_ui_button(
        context: &egui::Context,
        label: &str,
        render: &mut impl FnMut(&mut egui::Ui),
    ) {
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let initial = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            },
            |ui| render(ui),
        );
        let position = initial
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("pulsante sintetico non renderizzato: {label}"));
        initial.drop_without_applying_deltas();

        for event in [
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            context
                .run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen_rect),
                        events: vec![event],
                        ..Default::default()
                    },
                    |ui| render(ui),
                )
                .drop_without_applying_deltas();
        }
    }

    #[test]
    fn workflow_tabs_are_reachable_and_prerequisites_fit_narrow_viewports() {
        let mut app = DesktopApp::default();
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let initial = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let labels = initial
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        for label in [
            "Profilo",
            "Persone",
            "Configurazione",
            "Osservazioni",
            "Preflight",
            "AIFA",
            "Build",
            "USB",
        ] {
            assert!(
                labels.iter().any(|visible| visible == label),
                "scheda assente: {label}"
            );
        }
        initial.drop_without_applying_deltas();

        for (tab, heading) in [
            ("Profilo", "Profilo"),
            ("Persone", "Persone"),
            ("Configurazione", "Configurazione"),
            ("Osservazioni", "Osservazioni"),
            ("Preflight", "Preflight obbligatorio"),
            ("AIFA", "AIFA"),
            ("Build", "Build"),
            (
                "USB",
                if cfg!(target_os = "linux") {
                    "Export USB Linux"
                } else {
                    "USB"
                },
            ),
        ] {
            click_text(&mut app, &context, &mut frame, tab);
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            let visible = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => text.galley.text() == heading,
                _ => false,
            });
            assert!(visible, "contenuto non raggiungibile nella scheda {tab}");
            output.drop_without_applying_deltas();
        }

        let narrow = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(460.0, 360.0),
                )),
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        for label in ["Profilo", "Persone", "Configurazione"] {
            let position = narrow
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                });
            let position = position.unwrap_or_else(|| panic!("scheda tagliata: {label}"));
            assert!(position.x < 160.0, "navigazione fuori sidebar: {label}");
            assert!(position.y < 360.0, "scheda fuori viewport: {label}");
        }
        let usb_message = if cfg!(target_os = "linux") {
            "Completa le build selezionate"
        } else {
            "sono disponibili su Linux"
        };
        assert!(narrow.shapes.iter().any(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => text.galley.text().contains(usb_message),
            _ => false,
        }));
        narrow.drop_without_applying_deltas();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(460.0, 360.0));
        let scrolled = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(egui::pos2(70.0, 150.0)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -600.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        scrolled.drop_without_applying_deltas();
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        assert!(
            output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == "USB" => clipped
                    .clip_rect
                    .contains(text.visual_bounding_rect().center()),
                _ => false,
            }),
            "USB deve essere raggiungibile scorrendo la navigazione"
        );
        output.drop_without_applying_deltas();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn usb_preparation_stays_disabled_until_all_selected_builds_finish() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.selections.push(app.selections[0].clone());
        app.completed_builds.push(synthetic_result("patient-a"));
        let status = app.status.clone();
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(
            &mut app,
            &context,
            &mut frame,
            "Prepara e valida immagine USB",
        );
        assert_eq!(app.status, status);
        assert!(app.usb_image.is_none());
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        assert!(output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) =>
                text.galley.text().contains("Completa le build selezionate"),
            _ => false,
        }));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn diagnostic_session_captures_changed_status_and_profile_field() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            status: "primo messaggio sintetico".to_owned(),
            profile_path: "/profilo/sintetico".to_owned(),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        let first = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let first_text = first
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        first.drop_without_applying_deltas();
        let first_log = read_log_after_flush(&log_path);
        for text in first_text {
            assert!(
                first_log.contains(&text),
                "testo visibile non acquisito: {text:?}"
            );
        }

        app.status = "secondo messaggio sintetico".to_owned();
        app.profile_path = "/profilo/sintetico/secondo".to_owned();
        app.log_failure = true;
        let second = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let second_text = second
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        second.drop_without_applying_deltas();
        let second_log = read_log_after_flush(&log_path);
        for text in second_text {
            assert!(
                second_log.contains(&text),
                "testo visibile non acquisito: {text:?}"
            );
        }
        assert_eq!(second_log.matches("primo messaggio sintetico").count(), 1);
        assert_eq!(second_log.matches("secondo messaggio sintetico").count(), 1);
        assert!(second_log.contains("/profilo/sintetico/secondo"));
        assert!(second_log.contains("log_failure_warning"));

        app.log_failure = false;
        let third = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let third_text = third
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        third.drop_without_applying_deltas();
        let (_sender, receiver) = std::sync::mpsc::channel();
        app.receiver = Some(receiver);
        app.progress = Some(0.42);
        let progress_text = [0.42, 0.84]
            .into_iter()
            .flat_map(|progress| {
                app.progress = Some(progress);
                let rendered = run_app_frame(&mut app, &context, &mut frame, Vec::new());
                let texts = rendered
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                rendered.drop_without_applying_deltas();
                texts
            })
            .collect::<Vec<_>>();
        let output = read_log_after_flush(&log_path);
        for text in third_text.into_iter().chain(progress_text) {
            assert!(
                output.contains(&text),
                "testo visibile non acquisito: {text:?}"
            );
        }
        assert!(output.contains("\"control\":\"build_progress\""));
        assert!(output.contains("\"text\":\"42%\""));
        assert!(output.contains("\"control\":\"log_failure_warning\""));
        let records = output
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        assert!(records.iter().any(|record| {
            record["type"] == "displayed_text_removed" && record["control"] == "log_failure_warning"
        }));
        assert!(
            records
                .iter()
                .any(|record| { record["type"] == "displayed_text" && record["text"] == "84%" })
        );
        assert!(!app.log_failure);
    }

    #[test]
    fn diagnostic_batch_captures_conditional_review_aifa_errors_and_usb_text() {
        use sanikey_core::logging::{Component, Level, Session};
        use sanikey_core::metadata::{MedicationLeaflet, TherapyEpisode};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione diagnostica sintetica");
        let mut metadata = CuratedMetadata::default();
        metadata.therapies.push(TherapyEpisode {
            id: "therapy-synthetic".into(),
            medication_id: "drug-synthetic".into(),
            start_date: Some("2026-01-01".into()),
            end_date: None,
            dosage: Some("una dose sintetica".into()),
            role: Some("supporto sintetico".into()),
            schedule: vec!["mattina".into()],
            instructions: Some("istruzione sintetica uno".into()),
        });
        metadata.medication_leaflets.push(MedicationLeaflet {
            medication_id: "drug-synthetic".into(),
            codice_sis: "SIS-SYNTHETIC".into(),
            aic6: "123456".into(),
            downloaded_at: Some("2026-11-01".into()),
            source_fingerprint: None,
        });
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            status: "Stato iniziale sintetico".into(),
            review: Some(ReviewSummary {
                document_count: 2,
                duplicate_groups: vec![(
                    "Persona sintetica".into(),
                    "digest-sintetico".into(),
                    vec![PathBuf::from("/sintetico/documento-a.pdf")],
                )],
                selected_people: vec!["persona-sintetica".into()],
                person_document_counts: Vec::new(),
                duplicate_person_ids: Vec::new(),
            }),
            aifa_people: Some(vec![AifaPersonReview {
                id: "person-synthetic".into(),
                display_name: "Persona A sintetica".into(),
                metadata_directory: PathBuf::from("/sintetico/metadati"),
                metadata,
                medications: vec![AifaMedicationReview {
                    medication: Medication {
                        id: "drug-synthetic".into(),
                        name: "Farmaco sintetico".into(),
                        active_ingredient: Some("principio sintetico".into()),
                        form: Some("compresse".into()),
                        strength_per_unit: Some("10 mg".into()),
                    },
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: "ricerca sintetica uno".into(),
                    search: Some(AifaCandidateSearch {
                        exact: vec![AifaCandidate {
                            title: "Candidato esatto sintetico".into(),
                            codice_sis: "SIS-EXACT".into(),
                            aic6: "111111".into(),
                            active_ingredients: vec!["principio esatto".into()],
                            form: Some("compresse".into()),
                            strength: Some("10 mg".into()),
                            company: Some("Azienda esatta sintetica".into()),
                            atc: Vec::new(),
                            routes: Vec::new(),
                            packages: Vec::new(),
                            mismatches: Vec::new(),
                        }],
                        review: vec![AifaCandidate {
                            title: "Candidato da rivedere sintetico".into(),
                            codice_sis: "SIS-REVIEW".into(),
                            aic6: "222222".into(),
                            active_ingredients: vec!["principio alternativo".into()],
                            form: Some("capsule".into()),
                            strength: Some("20 mg".into()),
                            company: Some("Altra azienda sintetica".into()),
                            atc: Vec::new(),
                            routes: Vec::new(),
                            packages: Vec::new(),
                            mismatches: vec!["principio attivo".into()],
                        }],
                        ..AifaCandidateSearch::default()
                    }),
                    selected_candidate: Some(0),
                    status: "Ricerca AIFA sintetica completata".into(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };
        #[cfg(target_os = "linux")]
        {
            let image_root = directory.0.join("immagine-sintetica");
            let volume_root = directory.0.join("volume-sintetico");
            app.completed_builds = vec![synthetic_result("person-synthetic")];
            app.usb_image = Some(super::UsbImageResult {
                root: image_root.clone(),
                manifest: image_root.join("manifest.json"),
                patients: 1,
                files: 4,
                bytes: 256,
            });
            app.usb_target = Some(volume_root.clone());
            app.usb_volume = Some(super::LinuxVolumeInfo {
                mount_target: Some(volume_root.clone()),
                filesystem: Some("exfat-synthetic".into()),
                uuid: Some("UUID-SYNTHETIC".into()),
                available_bytes: 4096,
            });
            app.confirm_usb_target = true;
            app.usb_copy = Some(super::UsbCopyResult {
                root: volume_root.join("SaniKey"),
                copied_files: 3,
                reused_files: 1,
                removed_files: 2,
                bytes_copied: 256,
            });
        }

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let render_and_check = |app: &mut DesktopApp, frame: &mut eframe::Frame| {
            let rendered = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 6000.0),
                    )),
                    ..Default::default()
                },
                |ui| eframe::App::ui(app, ui, frame),
            );
            let text = rendered
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            rendered.drop_without_applying_deltas();
            let log = read_log_after_flush(&log_path);
            for visible in text {
                assert!(
                    log.contains(&visible),
                    "testo renderizzato non acquisito: {visible:?}"
                );
            }
            log
        };

        click_text(&mut app, &context, &mut frame, "Preflight");
        render_and_check(&mut app, &mut frame);
        click_text(&mut app, &context, &mut frame, "AIFA");
        render_and_check(&mut app, &mut frame);
        #[cfg(target_os = "linux")]
        click_text(&mut app, &context, &mut frame, "USB");
        click_text(&mut app, &context, &mut frame, "Preflight");
        let first_log = render_and_check(&mut app, &mut frame);
        assert!(first_log.contains("Candidato esatto sintetico"));
        assert!(first_log.contains("istruzione sintetica uno"));
        assert!(first_log.contains("Rivedi i documenti duplicati"));
        #[cfg(target_os = "linux")]
        {
            assert!(first_log.contains("Immagine verificata: 1 persone · 4 file · 256 byte"));
            assert!(first_log.contains(
                "Filesystem: exfat-synthetic · UUID: UUID-SYNTHETIC · liberi: 4096 byte"
            ));
            assert!(first_log.contains("Report copia: 3 copiati · 1 riutilizzati · 2 rimossi · 256 byte scritti · target validato."));
        }

        app.status = "Errore sintetico durante la revisione AIFA".into();
        app.review
            .as_mut()
            .expect("riepilogo")
            .duplicate_groups
            .clear();
        let medication = &mut app.aifa_people.as_mut().expect("revisione AIFA")[0].medications[0];
        medication.query = "ricerca sintetica due".into();
        medication.selected_candidate = Some(1);
        medication.status = "Errore sintetico: risposta AIFA non disponibile".into();
        click_text(&mut app, &context, &mut frame, "AIFA");
        render_and_check(&mut app, &mut frame);
        click_text(&mut app, &context, &mut frame, "Preflight");
        let second_log = render_and_check(&mut app, &mut frame);
        assert!(second_log.contains("principio alternativo"));
        assert!(second_log.contains("Errore sintetico: risposta AIFA non disponibile"));
        assert!(second_log.contains("Nessun duplicato rilevato."));
        assert!(second_log.contains("ricerca sintetica due"));
        app.log_failure = true;

        let medication = &mut app.aifa_people.as_mut().expect("revisione AIFA")[0].medications[0];
        medication.search = Some(AifaCandidateSearch::default());
        medication.selected_candidate = None;
        medication.status = "Errore sintetico: nessun candidato disponibile".into();
        let metadata = &mut app.aifa_people.as_mut().expect("revisione AIFA")[0].metadata;
        metadata.medication_leaflets.clear();
        metadata
            .medication_leaflet_exclusions
            .push(MedicationLeafletExclusion {
                medication_id: "drug-synthetic".into(),
                reason: "non_aifa".into(),
            });
        click_text(&mut app, &context, &mut frame, "AIFA");
        let third_log = render_and_check(&mut app, &mut frame);
        assert!(third_log.contains("Nessun candidato da confermare."));
        assert!(third_log.contains("Stato registrato: non applicabile ad AIFA."));
        assert!(
            third_log.contains("Registrazione interrotta o incompleta; verifica il file di log.")
        );

        app.review = None;
        app.aifa_people = None;
        app.log_failure = false;
        #[cfg(target_os = "linux")]
        {
            app.completed_builds.clear();
            app.usb_image = None;
            app.usb_target = None;
            app.usb_volume = None;
            app.usb_copy = None;
        }
        click_text(&mut app, &context, &mut frame, "Persone");
        render_and_check(&mut app, &mut frame);
        click_text(&mut app, &context, &mut frame, "AIFA");
        render_and_check(&mut app, &mut frame);
        #[cfg(target_os = "linux")]
        {
            click_text(&mut app, &context, &mut frame, "USB");
            render_and_check(&mut app, &mut frame);
        }

        session
            .finish(Component::Desktop)
            .expect("chiusura sessione");
        let records = fs::read_to_string(log_path)
            .expect("log completo")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let removed = |control: &str| {
            records.iter().any(|record| {
                record["type"] == "displayed_text_removed" && record["control"] == control
            })
        };
        assert!(removed("duplicate_group"));
        assert!(removed("duplicate_document"));
        assert!(removed("aifa_candidate"));
        assert!(removed("aifa_saved_reference"));
        assert!(removed("aifa_no_candidates"));
        assert!(removed("aifa_heading"));
        assert!(removed("aifa_medication_status"));
        assert!(removed("preflight_heading"));
        assert!(removed("no_duplicates"));
        assert!(removed("log_failure_warning"));
        #[cfg(target_os = "linux")]
        assert!(removed("usb_copy_report"));
    }

    #[test]
    fn logging_is_off_by_default_and_private_levels_require_confirmation() {
        use sanikey_core::logging::Level;

        let mut app = DesktopApp::default();
        assert!(app.log_session.is_none());
        assert!(app.active_log_level.is_none());
        assert_eq!(app.selected_log_level, Level::Events);
        assert!(!app.can_start_logging());
        app.confirm_log_start = true;
        assert!(app.can_start_logging());

        app.selected_log_level = Level::Diagnostic;
        assert!(!app.can_start_logging());
        app.confirm_sensitive_logging = true;
        assert!(app.can_start_logging());

        app.selected_log_level = Level::Trace;
        app.confirm_sensitive_logging = false;
        assert!(!app.can_start_logging());
    }

    #[test]
    fn logging_controls_show_levels_path_and_sensitive_confirmation() {
        use sanikey_core::logging::Level;

        let directory = TestDirectory::new();
        let mut app = DesktopApp {
            log_directory: Some(directory.0.clone()),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Traccia");

        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let first = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let first_tree = first
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit iniziale");
        let first_text = first_tree
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .collect::<Vec<_>>();
        let first_text = first_text
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        first.drop_without_applying_deltas();
        assert!(first_text.iter().any(|text| text == "Eventi"));
        assert!(first_text.iter().any(|text| text == "Diagnostica"));
        assert!(first_text.iter().any(|text| text == "Traccia completa"));
        assert!(
            first_text
                .iter()
                .any(|text| text.contains(directory.0.to_string_lossy().as_ref()))
        );
        assert!(app.log_session.is_none());

        app.selected_log_level = Level::Diagnostic;
        let second = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let second_tree = second
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit diagnostica");
        assert!(second_tree.nodes.iter().any(|(_, node)| {
            node.label().is_some_and(|label| {
                label.contains("Confermo di voler registrare contenuti privati")
            })
        }));
        second.drop_without_applying_deltas();
        assert!(app.log_session.is_none());
    }

    #[test]
    fn logging_session_switch_and_stop_finish_after_display_frame() {
        use sanikey_core::logging::Level;

        fn assert_single_start_action(path: &std::path::Path) {
            let log = fs::read_to_string(path).expect("log sessione");
            let records = log
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
                .collect::<Vec<_>>();
            let actions = records
                .iter()
                .filter(|record| {
                    record["activity"] == "gui_logging_start_requested"
                        && record["target"]["name"] == "logging_start"
                })
                .collect::<Vec<_>>();
            assert_eq!(
                actions.len(),
                2,
                "un solo click di attivazione per sessione"
            );
            assert_eq!(actions[0]["event"], "started");
            assert_eq!(actions[1]["event"], "succeeded");
        }

        let directory = TestDirectory::new();
        let mut app = DesktopApp {
            log_directory: Some(directory.0.clone()),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
        let mut frame = eframe::Frame::_new_kittest();

        click_text(&mut app, &context, &mut frame, "Traccia");
        click_text(&mut app, &context, &mut frame, "Attiva / applica livello");
        let events_path = app.log_path.clone().expect("percorso log eventi");
        assert_eq!(app.active_log_level, Some(Level::Events));

        click_text(&mut app, &context, &mut frame, "Diagnostica");
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Confermo di voler registrare contenuti privati per questa sessione.",
        );
        click_text(&mut app, &context, &mut frame, "Attiva / applica livello");
        let diagnostic_path = app.log_path.clone().expect("percorso log diagnostico");
        assert_ne!(events_path, diagnostic_path);
        assert_eq!(app.active_log_level, Some(Level::Diagnostic));
        assert_eq!(app.selected_log_level, Level::Diagnostic);
        let ended_events = fs::read_to_string(&events_path).expect("log eventi terminato");
        assert!(ended_events.contains("\"event\":\"finished\""));
        assert_single_start_action(&events_path);

        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        app.pending_log_action = Some(super::PendingLogAction::Stop);
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        assert!(app.log_session.is_none());
        assert!(app.active_log_level.is_none());
        let ended_diagnostic =
            fs::read_to_string(&diagnostic_path).expect("log diagnostico terminato");
        assert!(ended_diagnostic.contains("logging_heading"));
        assert!(ended_diagnostic.contains("\"event\":\"finished\""));
        assert_single_start_action(&diagnostic_path);
    }

    #[test]
    fn gui_can_activate_trace_with_consent_record_a_span_and_stop() {
        use sanikey_core::logging::Level;

        let directory = TestDirectory::new();
        let mut app = DesktopApp {
            log_directory: Some(directory.0.clone()),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.style_mut_of(egui::Theme::Light, |style| style.animation_time = 0.0);
        let mut frame = eframe::Frame::_new_kittest();

        click_text(&mut app, &context, &mut frame, "Traccia");
        click_text(&mut app, &context, &mut frame, "Traccia completa");
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Confermo di voler registrare contenuti privati per questa sessione.",
        );
        click_text(&mut app, &context, &mut frame, "Attiva / applica livello");

        assert_eq!(app.active_log_level, Some(Level::Trace));
        let path = app.log_path.clone().expect("percorso log Trace GUI");
        let trace_session = app.log_session.clone().expect("sessione Trace attiva");
        trace_session.scoped(|| {
            let _ = app.trace_status_text();
        });
        click_text(&mut app, &context, &mut frame, "Disattiva");

        assert!(app.log_session.is_none());
        assert!(app.active_log_level.is_none());
        let log = fs::read_to_string(path).expect("log Trace GUI terminato");
        assert!(log.contains("desktop::DesktopApp::trace_status_text"));
        assert!(log.contains("\"event\":\"finished\""));
    }

    #[test]
    fn logging_session_finishes_when_desktop_exits() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            log_path: Some(path.clone()),
            active_log_level: Some(Level::Events),
            ..DesktopApp::default()
        };

        eframe::App::on_exit(&mut app);

        assert!(app.log_session.is_none());
        let log = fs::read_to_string(path).expect("log terminato in uscita");
        assert!(log.contains("\"event\":\"finished\""));
    }

    #[test]
    fn desktop_exit_with_active_worker_marks_log_incomplete_without_waiting() {
        use sanikey_core::logging::{Component, DisplayControl, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let worker_session = session.clone();
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let (worker_done_sender, worker_done_receiver) = std::sync::mpsc::channel();
        let worker_handle = thread::spawn(move || {
            let _ = release_receiver.recv();
            worker_session
                .record_displayed_text(
                    DisplayControl::new("worker_finishing_text"),
                    Some("valore sintetico dopo attesa"),
                )
                .expect("scrittura worker prima della chiusura");
            worker_done_sender.send(()).expect("worker terminato");
        });
        let mut app = DesktopApp {
            log_session: Some(session),
            worker_handle: Some(worker_handle),
            ..DesktopApp::default()
        };

        eframe::App::on_exit(&mut app);

        // Session events are flushed by the logging writer asynchronously.
        std::thread::sleep(std::time::Duration::from_millis(40));
        let before_release = fs::read_to_string(&path).expect("log sintetico aperto");
        assert!(!before_release.contains("\"event\":\"finished\""));
        assert!(before_release.contains("\"event\":\"shutdown_pending\""));
        assert!(before_release.contains("\"event\":\"shutdown_incomplete\""));
        release_sender.send(()).expect("rilascio worker sintetico");
        worker_done_receiver
            .recv_timeout(std::time::Duration::from_secs(1))
            .expect("worker sintetico terminato");
        std::thread::sleep(std::time::Duration::from_millis(40));
        let log = fs::read_to_string(&path).expect("log sintetico");
        let worker_record = log
            .find("worker_finishing_text")
            .expect("record worker presente");
        let incomplete_event = log
            .find("\"event\":\"shutdown_incomplete\"")
            .expect("evento sessione incompleta");
        assert!(worker_record > incomplete_event);
        assert!(!log.contains("\"event\":\"finished\""));
    }

    #[test]
    fn exit_without_saving_button_authorizes_close() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp {
            confirm_exit: true,
            ..DesktopApp::default()
        };
        for _ in 0..3 {
            run_app_frame(&mut app, &context, &mut frame, Vec::new())
                .drop_without_applying_deltas();
        }
        click_button(&mut app, &context, &mut frame, "Esci senza salvare");
        assert!(app.exit_authorized);
        assert!(!app.confirm_exit);
    }

    #[test]
    fn exit_without_saving_from_child_viewport_closes_main_window() {
        let context = egui::Context::default();
        let child = egui::ViewportId::from_hash_of("exit-test-child");
        let mut app = DesktopApp {
            confirm_exit: true,
            ..DesktopApp::default()
        };
        let mut input = egui::RawInput {
            viewport_id: child,
            ..Default::default()
        };
        input.viewports.insert(child, egui::ViewportInfo::default());
        let output = context.run_ui(input, |ui| app.exit_without_saving(ui.ctx()));
        assert!(app.exit_authorized);
        assert!(!app.confirm_exit);
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );
        assert!(
            !output
                .viewport_output
                .get(&child)
                .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close))
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn exit_without_saving_waits_for_worker_then_remains_authorized() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = receiver.recv();
        });
        let cancellation = CancellationToken::default();
        let mut app = DesktopApp {
            confirm_exit: true,
            worker_handle: Some(worker),
            cancellation: Some(cancellation.clone()),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        app.exit_without_saving(&context);
        assert!(app.exit_authorized);
        assert!(cancellation.is_cancelled());
        assert!(app.shutdown_requested_at.is_some());
        sender.send(()).expect("rilascio worker");
        app.join_worker();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );
        output.drop_without_applying_deltas();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .events
            .push(egui::ViewportEvent::Close);
        let output = context.run_ui(input, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        assert!(
            !output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::CancelClose)
        );
        assert!(!app.confirm_exit);
        output.drop_without_applying_deltas();
    }

    #[test]
    fn close_request_cancels_worker_and_force_close_records_incomplete_session() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = release_receiver.recv();
        });
        let cancellation = CancellationToken::default();
        let mut app = DesktopApp {
            log_session: Some(session),
            worker_handle: Some(worker),
            cancellation: Some(cancellation.clone()),
            ..DesktopApp::default()
        };

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .expect("viewport principale")
            .events
            .push(egui::ViewportEvent::Close);
        let output = context.run_ui(input, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::CancelClose)
        );
        output.drop_without_applying_deltas();
        assert!(cancellation.is_cancelled());
        assert!(app.status.contains("Chiusura in attesa"));
        app.force_incomplete_shutdown(&context);
        std::thread::sleep(std::time::Duration::from_millis(40));
        let log = fs::read_to_string(path).expect("log sintetico");
        assert!(log.contains("\"event\":\"shutdown_pending\""));
        assert!(log.contains("\"event\":\"shutdown_incomplete\""));
        assert!(!log.contains("\"event\":\"finished\""));
        assert!(
            app.log_action_error
                .as_deref()
                .is_some_and(|error| error.contains("incompleta"))
        );
        release_sender.send(()).expect("rilascio worker sintetico");
    }

    #[test]
    fn shutdown_timeout_shows_accessible_choice_without_blocking_ui() {
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = release_receiver.recv();
        });
        let mut app = DesktopApp {
            worker_handle: Some(worker),
            shutdown_requested_at: Some(
                std::time::Instant::now() - std::time::Duration::from_secs(11),
            ),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();

        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        app.force_incomplete_shutdown(&context);
        assert!(app.shutdown_incomplete);
        let mut close_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        close_input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .expect("viewport principale")
            .events
            .push(egui::ViewportEvent::Close);
        let close_output =
            context.run_ui(close_input, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        let commands = &close_output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::Close));
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
        close_output.drop_without_applying_deltas();
        release_sender.send(()).expect("rilascio worker sintetico");
        app.worker_handle
            .take()
            .expect("worker sintetico")
            .join()
            .expect("worker sintetico terminato");
        assert!(app.shutdown_timed_out);
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("Worker ancora attivo")),
            "visible: {visible_text:?}"
        );
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("Chiudi comunque")),
            "visible: {visible_text:?}"
        );
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("Continua ad attendere")),
            "visible: {visible_text:?}"
        );
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("registrazione log non è attiva"))
        );
        assert!(
            !visible_text
                .iter()
                .any(|text| text.contains("marcata come incompleta"))
        );
    }

    #[test]
    fn shutdown_choices_are_recorded_when_the_operator_clicks_them() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        session
            .shutdown_pending(Component::Desktop)
            .expect("marcatore di attesa sintetico");

        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = release_receiver.recv();
        });
        let mut app = DesktopApp {
            log_session: Some(session),
            worker_handle: Some(worker),
            shutdown_requested_at: Some(
                std::time::Instant::now() - std::time::Duration::from_secs(11),
            ),
            shutdown_timed_out: true,
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        {
            let mut click_button = |app: &mut DesktopApp, label: &str| {
                // Allow the scroll-to-timeout request to settle before locating the button.
                run_app_frame(app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
                let initial = run_app_frame(app, &context, &mut frame, Vec::new());
                let position = initial
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("pulsante sintetico non renderizzato: {label}"));
                initial.drop_without_applying_deltas();

                for event in [
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ] {
                    run_app_frame(app, &context, &mut frame, vec![event])
                        .drop_without_applying_deltas();
                }
            };

            click_button(&mut app, "Continua ad attendere");
            assert!(!app.shutdown_timed_out);
            assert!(app.shutdown_requested_at.is_some());

            app.shutdown_timed_out = true;
            click_button(&mut app, "Chiudi comunque");
            assert!(app.shutdown_incomplete);
        }

        release_sender.send(()).expect("rilascio worker sintetico");
        app.worker_handle
            .take()
            .expect("worker sintetico")
            .join()
            .expect("worker sintetico terminato");
        drop(app);

        let records = fs::read_to_string(log_path)
            .expect("log sintetico")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        for (activity, target) in [
            ("gui_shutdown_keep_waiting", "shutdown_keep_waiting"),
            ("gui_shutdown_force_close", "shutdown_force_close"),
        ] {
            let action = records
                .iter()
                .filter(|record| {
                    record["activity"] == activity && record["target"]["name"] == target
                })
                .collect::<Vec<_>>();
            assert_eq!(action.len(), 2, "ciclo action {activity}");
            assert_eq!(action[0]["event"], "started");
            assert_eq!(action[1]["event"], "succeeded");
        }
        assert!(
            records
                .iter()
                .any(|record| record["event"] == "shutdown_incomplete")
        );
    }

    #[test]
    fn failed_incomplete_marker_is_shown_before_operator_can_confirm_close() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, _path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        session
            .finish(Component::Desktop)
            .expect("chiusura log sintetico");
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = release_receiver.recv();
        });
        let mut app = DesktopApp {
            log_session: Some(session),
            worker_handle: Some(worker),
            shutdown_requested_at: Some(std::time::Instant::now()),
            shutdown_timed_out: true,
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        app.force_incomplete_shutdown(&context);
        assert!(app.shutdown_marker_write_failed);
        assert!(!app.shutdown_incomplete);
        assert!(app.shutdown_requested_at.is_some());
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        release_sender.send(()).expect("rilascio worker sintetico");
        app.worker_handle
            .take()
            .expect("worker sintetico")
            .join()
            .expect("worker sintetico terminato");
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("Impossibile scrivere nel log"))
        );
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("sessione di log sarà marcata come incompleta"))
        );
        assert!(
            visible_text
                .iter()
                .any(|text| text.contains("Chiudi senza aggiornare il log"))
        );
        app.force_incomplete_shutdown(&context);
        assert!(app.shutdown_incomplete);
        let close_output = context.run_ui(egui::RawInput::default(), |_| {});
        assert!(
            close_output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );
        close_output.drop_without_applying_deltas();
        assert!(app.shutdown_incomplete);
    }

    #[test]
    fn unfinished_worker_does_not_block_a_desktop_frame() {
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let (started_sender, started_receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            started_sender.send(()).expect("worker avviato");
            let _ = release_receiver.recv();
        });
        started_receiver.recv().expect("worker in attesa");
        let app = DesktopApp {
            worker_handle: Some(worker),
            ..DesktopApp::default()
        };
        let (completed_sender, completed_receiver) = std::sync::mpsc::channel();
        let frame = thread::spawn(move || {
            let mut app = app;
            app.receive_worker_events();
            completed_sender
                .send(app.worker_handle.is_some())
                .expect("frame completato");
        });

        let completed = completed_receiver.recv_timeout(std::time::Duration::from_millis(500));
        release_sender.send(()).expect("rilascio worker sintetico");
        frame.join().expect("frame headless terminato");
        assert_eq!(completed, Ok(true));
    }

    #[test]
    fn trace_session_is_scoped_into_desktop_workers() {
        use sanikey_core::logging::{Component, Level, Session, TraceValue, trace_current};

        let directory = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione sintetica");
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = spawn_logged_worker(None, Some(session.trace_link()), move |_| {
            let span = trace_current(Component::Desktop, "synthetic_desktop_worker", Vec::new)
                .expect("trace corrente nel worker");
            span.finish(TraceValue::Secret)
                .expect("chiusura trace sintetica");
            sender.send(()).expect("segnale worker completato");
            None
        });
        receiver
            .recv()
            .expect("worker terminato prima della lettura");
        worker.join().expect("worker terminato senza panic");
        session.finish(Component::Desktop).expect("fine sessione");

        let log = fs::read_to_string(path).expect("log sintetico");
        assert!(log.contains("synthetic_desktop_worker"));
    }

    #[test]
    fn trace_session_records_view_and_shutdown_without_repeating_or_leaking_status() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            status: "Stato sintetico\napi_key = \"synthetic-view-secret\"".to_owned(),
            ..DesktopApp::default()
        };
        session.scoped(|| {
            let _ = app.trace_status_text();
        });
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        eframe::App::on_exit(&mut app);
        drop(app);

        let contents = fs::read_to_string(path).expect("log Trace sintetico");
        assert!(contents.contains("desktop::eframe::App::ui"));
        assert!(contents.contains("desktop::DesktopApp::show_contents"));
        assert!(contents.contains("desktop::DesktopApp::trace_status_text"));
        assert!(contents.contains("desktop::eframe::App::on_exit"));
        assert!(contents.contains("desktop::DesktopApp::finish_log_session"));
        assert!(contents.contains("\"type\":\"function_enter\""));
        assert!(contents.contains("\"type\":\"function_exit\""));
        assert!(contents.contains("\"event\":\"finished\""));
        let status_capture_count = contents
            .lines()
            .filter(|line| {
                line.contains("\"type\":\"displayed_text\"")
                    && line.contains("\"control\":\"status\"")
                    && line.contains("Stato sintetico")
            })
            .count();
        assert_eq!(status_capture_count, 1);
        assert!(contents.contains("secret_omitted"));
        assert!(!contents.contains("synthetic-view-secret"));
        assert!(!contents.contains("\"outcome\":\"unfinished\""));
    }

    #[test]
    fn trace_session_covers_aifa_picker_selection_and_shutdown_boundaries() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace sintetica");
        let candidate = AifaCandidate {
            title: "CANDIDATE-PRIVATE-SYNTHETIC".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            active_ingredients: Vec::new(),
            form: None,
            strength: None,
            company: Some("api_key=SECRET-AIFA-SYNTHETIC".into()),
            atc: Vec::new(),
            routes: Vec::new(),
            packages: Vec::new(),
            mismatches: Vec::new(),
        };
        let search = AifaCandidateSearch {
            exact: vec![candidate.clone()],
            ..AifaCandidateSearch::default()
        };
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();

        session.scoped(|| {
            assert_eq!(
                super::AifaCandidateCategory::Exact.label(),
                "Candidati esatti"
            );
            assert_eq!(
                super::AifaCandidateCategory::Review.label(),
                "Candidati da rivedere"
            );
            let mut absent_session_failure = false;
            record_native_dialog_omission(
                None,
                &mut absent_session_failure,
                super::NativeDialog::PathFolder,
            );
            assert!(!absent_session_failure);
            app.set_status_with_trace_projection(
                "stato-sintetico".into(),
                super::TraceValue::data("stato-sintetico"),
            );
            app.invalidate_status_trace_if_changed();
            assert!(selected_aifa_candidate(&search, 0).is_some());
            app.start_aifa_decision(0, 0, AifaDecision::MarkNotApplicable);
            app.start_aifa_candidate_confirmation(0, 0, Box::new(candidate.clone()));
            app.start_aifa_candidate_confirmation_with_probe(0, 0, Box::new(candidate), |_| {
                Vec::new()
            });
            #[cfg(target_os = "linux")]
            app.choose_usb_target_with_picker(|| None);
            #[cfg(target_os = "linux")]
            assert_eq!(
                DesktopApp::invoke_usb_target_picker(|| {
                    Some(PathBuf::from(
                        "/synthetic/target/api_key=SECRET-PICKER-SYNTHETIC",
                    ))
                }),
                Some(PathBuf::from(
                    "/synthetic/target/api_key=SECRET-PICKER-SYNTHETIC",
                ))
            );

            let mut displayed_path = PathBuf::from("/synthetic/folder");
            let mut log_failure = false;
            let mut picker = || None;
            let mut render = |ui: &mut egui::Ui| {
                choose_folder_with_picker(
                    ui,
                    "Documenti sintetici",
                    &mut displayed_path,
                    Some(&session),
                    &mut log_failure,
                    DisplayControl::new("synthetic_folder"),
                    &mut picker,
                );
            };
            click_ui_button(&context, "Scegli…", &mut render);
            assert!(!log_failure);
            app.begin_shutdown();
            app.force_incomplete_shutdown(&context);
        });

        drop(app);
        drop(session);
        let log = fs::read_to_string(path).expect("log Trace sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        for function in [
            "desktop::AifaCandidateCategory::label",
            "desktop::DesktopApp::set_status_with_trace_projection",
            "desktop::DesktopApp::invalidate_status_trace_if_changed",
            "desktop::selected_aifa_candidate",
            "desktop::DesktopApp::start_aifa_decision",
            "desktop::DesktopApp::start_aifa_decision_with_probe",
            "desktop::DesktopApp::start_aifa_candidate_confirmation",
            "desktop::DesktopApp::start_aifa_candidate_confirmation_with_probe",
            "desktop::choose_folder_with_picker",
            "desktop::record_native_dialog_omission",
            "desktop::DesktopApp::begin_shutdown",
            "desktop::DesktopApp::force_incomplete_shutdown",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .unwrap_or_else(|| panic!("ingresso span mancante: {function}"));
            assert!(
                records.iter().any(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                }),
                "uscita correlata mancante: {function}"
            );
        }
        for (category, expected) in [
            ("exact", "Candidati esatti"),
            ("review", "Candidati da rivedere"),
        ] {
            let entry = records
                .iter()
                .find(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == "desktop::AifaCandidateCategory::label"
                        && record["arguments"].to_string().contains(category)
                })
                .expect("category entry");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                })
                .expect("correlated category exit");
            assert_eq!(exit["result"]["value"], expected);
        }
        #[cfg(target_os = "linux")]
        {
            let function = "desktop::DesktopApp::choose_usb_target_with_picker";
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .expect("ingresso span picker USB");
            assert!(records.iter().any(|record| {
                record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
            }));
        }
        assert!(log.contains("\"kind\":\"omitted\""));
        assert!(log.contains("\"reason\":\"external_component\""));
        assert!(log.contains("CANDIDATE-PRIVATE-SYNTHETIC"));
        assert!(log.contains("secret_omitted"));
        assert!(!log.contains("SECRET-AIFA-SYNTHETIC"));
        assert!(!log.contains("SECRET-PICKER-SYNTHETIC"));
    }

    #[test]
    fn events_level_records_typed_worker_lifecycle_without_private_values() {
        use sanikey_core::logging::{
            Activity, Component, FailureCategory, Level, Outcome, Session,
        };

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            ..DesktopApp::default()
        };
        let private_value = "dato privato sintetico";
        app.launch_operation_worker(Activity::Preflight, move |_| {
            assert!(Session::current().is_some());
            assert_eq!(private_value, "dato privato sintetico");
            Outcome::FailedWith(FailureCategory::Privacy)
        });
        app.worker_handle
            .take()
            .expect("worker avviato")
            .join()
            .expect("worker terminato");
        eframe::App::on_exit(&mut app);

        let log = fs::read_to_string(path).expect("log sintetico");
        assert!(log.contains("\"activity\":\"preflight\""));
        assert!(log.contains("\"event\":\"started\""));
        assert!(log.contains("\"event\":\"failed\""));
        assert!(log.contains("\"failure_category\":\"privacy\""));
        assert!(log.contains("\"type\":\"operation_phase\""));
        assert!(log.contains("\"duration_ms\":"));
        assert!(!log.contains("dato privato sintetico"));
    }

    #[test]
    fn events_level_distinguishes_private_free_gui_action_categories() {
        use sanikey_core::logging::{Activity, Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let activities = [
            (Activity::GuiProfilePathEdited, "gui_profile_path_edited"),
            (Activity::GuiFolderEdited, "gui_folder_edited"),
            (
                Activity::GuiFolderPickerRequested,
                "gui_folder_picker_requested",
            ),
            (Activity::GuiFolderChosen, "gui_folder_chosen"),
            (Activity::GuiPersonSelection, "gui_person_selection"),
            (Activity::GuiReviewEdit, "gui_review_edit"),
            (Activity::GuiPreflightRequested, "gui_preflight_requested"),
            (
                Activity::GuiPreflightRepeatRequested,
                "gui_preflight_repeat_requested",
            ),
            (
                Activity::GuiAifaReviewRequested,
                "gui_aifa_review_requested",
            ),
            (
                Activity::GuiObservationImportRequested,
                "gui_observation_import_requested",
            ),
            (Activity::GuiBuildRequested, "gui_build_requested"),
            (
                Activity::GuiUsbTargetSelectionRequested,
                "gui_usb_target_selection_requested",
            ),
            (Activity::GuiUsbConfirmation, "gui_usb_confirmation"),
            (Activity::GuiAifaCandidate, "gui_aifa_candidate"),
            (
                Activity::GuiAifaCandidateConfirmationRequested,
                "gui_aifa_candidate_confirmation_requested",
            ),
            (
                Activity::GuiAifaNotApplicableRequested,
                "gui_aifa_not_applicable_requested",
            ),
            (
                Activity::GuiProfileDialogOpened,
                "gui_profile_dialog_opened",
            ),
            (Activity::GuiAifaQueryEdited, "gui_aifa_query_edited"),
            (Activity::GuiPanelToggled, "gui_panel_toggled"),
            (Activity::GuiLogLevelSelected, "gui_log_level_selected"),
            (Activity::GuiConsentChanged, "gui_consent_changed"),
            (
                Activity::GuiLoggingStartRequested,
                "gui_logging_start_requested",
            ),
            (Activity::GuiLoggingStop, "gui_logging_stop"),
            (
                Activity::GuiBuildCancelRequested,
                "gui_build_cancel_requested",
            ),
        ];
        let mut failed = false;
        for (activity, _) in activities {
            record_ui_action(
                Some(&session),
                &mut failed,
                activity,
                DisplayControl::new("synthetic_action"),
            );
        }
        assert!(!failed);
        session.finish(Component::Desktop).expect("fine sessione");

        let log = fs::read_to_string(path).expect("log sintetico");
        for (_, activity) in activities {
            assert!(log.contains(&format!("\"activity\":\"{activity}\"")));
        }
        assert!(!log.contains("dato privato sintetico"));
    }

    #[test]
    fn per_person_folder_picker_cancel_is_logged_without_private_path_or_selection() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let private_path = directory.0.join("private-synthetic-folder");
        let mut displayed_path = private_path.clone();
        let mut log_failure = false;
        let mut picker_called = false;
        let mut picker = || {
            picker_called = true;
            None
        };
        let context = egui::Context::default();
        {
            let mut render = |ui: &mut egui::Ui| {
                choose_folder_with_picker(
                    ui,
                    "Documenti",
                    &mut displayed_path,
                    Some(&session),
                    &mut log_failure,
                    DisplayControl::indexed("source_documents", 0, None),
                    &mut picker,
                );
            };
            click_ui_button(&context, "Scegli…", &mut render);
        }

        assert!(picker_called, "picker sintetico invocato dal click");
        assert_eq!(
            displayed_path, private_path,
            "annullare conserva il percorso"
        );
        assert!(!log_failure);
        session.finish(Component::Desktop).expect("fine sessione");
        drop(session);

        let log = fs::read_to_string(path).expect("log sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let requested = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_folder_picker_requested"
                    && record["target"]["name"] == "source_documents"
                    && record["target"]["index"] == 0
            })
            .collect::<Vec<_>>();
        assert_eq!(requested.len(), 2);
        assert_eq!(requested[0]["event"], "started");
        assert_eq!(requested[1]["event"], "succeeded");
        assert!(
            records
                .iter()
                .all(|record| record["activity"] != "gui_folder_chosen"),
            "l'annullamento non equivale a una selezione"
        );
        assert!(!log.contains(&private_path.to_string_lossy().to_string()));
        assert!(!log.contains("private-synthetic-folder"));
    }

    #[test]
    fn build_cancel_click_is_logged_separately_from_success_or_cancellation() {
        use sanikey_core::logging::{Activity, Component, Level, Outcome, Session};

        for (outcome, expected_terminal_event) in [
            (Outcome::Succeeded, "succeeded"),
            (Outcome::Cancelled, "cancelled"),
        ] {
            let directory = TestDirectory::new();
            let (session, path) = Session::create_in_directory_with_level(
                &directory.0,
                Component::Desktop,
                Level::Events,
            )
            .expect("sessione sintetica");
            let operation = session
                .start_operation(Component::Desktop, Activity::Build)
                .expect("build sintetica avviata");
            let cancellation = CancellationToken::default();
            let (_sender, receiver) = std::sync::mpsc::channel::<DesktopEvent>();
            let mut app = DesktopApp {
                log_session: Some(session.clone()),
                receiver: Some(receiver),
                cancellation: Some(cancellation.clone()),
                ..DesktopApp::default()
            };
            let context = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();

            click_button(
                &mut app,
                &context,
                &mut frame,
                "Annulla dopo la persona corrente",
            );
            assert!(cancellation.is_cancelled());
            assert_eq!(
                app.status,
                "Annullamento richiesto; attendo il punto sicuro."
            );

            operation.finish(outcome).expect("esito build sintetica");
            session.finish(Component::Desktop).expect("fine sessione");
            drop(app);

            let records = fs::read_to_string(path)
                .expect("log sintetico")
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
                .collect::<Vec<_>>();
            let cancel_action = records
                .iter()
                .filter(|record| {
                    record["activity"] == "gui_build_cancel_requested"
                        && record["target"]["name"] == "cancel_build"
                })
                .collect::<Vec<_>>();
            assert_eq!(cancel_action.len(), 2);
            assert_eq!(cancel_action[0]["event"], "started");
            assert_eq!(cancel_action[1]["event"], "succeeded");

            let build_events = records
                .iter()
                .filter(|record| {
                    record["activity"] == "build" && record["operation_id"].is_number()
                })
                .collect::<Vec<_>>();
            assert_eq!(build_events.len(), 2);
            assert_eq!(build_events[0]["event"], "started");
            assert_eq!(build_events[1]["event"], expected_terminal_event);
        }
    }

    #[test]
    fn repeat_preflight_click_is_logged_separately_from_preflight_operation() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        app.review = Some(ReviewSummary::default());

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(&mut app, &context, &mut frame, "Rifai preflight");
        app.worker_handle
            .take()
            .expect("worker Preflight avviato dal click")
            .join()
            .expect("worker Preflight terminato");
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(path).expect("log sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let repeat_action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_preflight_repeat_requested"
                    && record["target"]["name"] == "repeat_preflight"
            })
            .collect::<Vec<_>>();
        assert_eq!(repeat_action.len(), 2);
        assert_eq!(repeat_action[0]["event"], "started");
        assert_eq!(repeat_action[1]["event"], "succeeded");

        let preflight = records
            .iter()
            .filter(|record| {
                record["activity"] == "preflight"
                    && record["operation_id"].is_number()
                    && record["event"].is_string()
            })
            .collect::<Vec<_>>();
        assert_eq!(preflight.len(), 2);
        assert_eq!(preflight[0]["event"], "started");
        assert!(matches!(
            preflight[1]["event"].as_str(),
            Some("succeeded" | "failed")
        ));
        assert_ne!(
            repeat_action[0]["operation_id"],
            preflight[0]["operation_id"]
        );
        assert!(!log.contains("documento sintetico"));
        assert!(!log.contains("patient-a"));
        assert!(!log.contains("Persona A"));
        assert!(!log.contains(&directory.0.to_string_lossy().to_string()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn usb_target_picker_trace_records_no_selection_and_selected_path() {
        use sanikey_core::logging::{Component, Level, Session};
        use serde_json::{Value, json};

        fn trace_field<'a>(fields: &'a [Value], name: &str) -> &'a Value {
            fields
                .iter()
                .find(|field| field["name"] == name)
                .map(|field| &field["content"])
                .unwrap_or_else(|| panic!("campo Trace {name} assente"))
        }

        let directory = TestDirectory::new();
        let selected_path = directory.0.join("destinazione privata sintetica Ω");
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace sintetica");

        let no_selection = session.scoped(|| DesktopApp::invoke_usb_target_picker(|| None));
        let selected =
            session.scoped(|| DesktopApp::invoke_usb_target_picker(|| Some(selected_path.clone())));
        session
            .finish(Component::Desktop)
            .expect("fine sessione Trace");

        assert!(no_selection.is_none());
        assert_eq!(selected, Some(selected_path.clone()));
        let log = fs::read_to_string(log_path).expect("log Trace sintetico");
        assert!(log.contains("destinazione privata sintetica Ω"));
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("record JSON Trace"))
            .collect::<Vec<_>>();
        let enters = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "desktop::DesktopApp::invoke_usb_target_picker"
            })
            .collect::<Vec<_>>();
        assert_eq!(enters.len(), 2);

        for (entry, expected_state, expected_path) in [
            (&enters[0], "no_selection", None),
            (&enters[1], "selected", Some(selected_path.as_path())),
        ] {
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "desktop::DesktopApp::invoke_usb_target_picker"
                        && record["call_id"] == entry["call_id"]
                })
                .expect("uscita correlata del picker");
            assert_eq!(exit["outcome"], "returned");
            assert!(exit["duration_ms"].as_u64().is_some());
            let arguments = entry["arguments"].as_array().expect("argomenti picker");
            assert_eq!(arguments.len(), 1);
            assert_eq!(arguments[0]["name"], "dialog");
            assert_eq!(arguments[0]["content"]["value"], "usb_target_folder");

            let result_fields = exit["result"]["value"]
                .as_array()
                .expect("record esito picker");
            assert_eq!(trace_field(result_fields, "state")["value"], expected_state);
            let recorded_path = trace_field(result_fields, "path");
            match expected_path {
                Some(expected_path) => assert_eq!(
                    recorded_path,
                    &json!({
                        "kind": "data",
                        "value": {"encoding": "utf8", "value": expected_path.to_str().unwrap()}
                    })
                ),
                None => assert_eq!(recorded_path, &json!({"kind":"data", "value":null})),
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn usb_target_picker_cancel_records_gui_action_without_operation_or_private_data() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        let mut picker_called = false;
        app.choose_usb_target_with_picker(|| {
            picker_called = true;
            None
        });
        assert!(picker_called, "il picker sintetico deve essere invocato");
        assert!(app.receiver.is_none(), "annullare non avvia un'operazione");
        assert!(app.usb_target.is_none());
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(path).expect("log sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let selection_action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_usb_target_selection_requested"
                    && record["target"]["name"] == "choose_usb"
            })
            .collect::<Vec<_>>();
        assert_eq!(selection_action.len(), 2);
        assert_eq!(selection_action[0]["event"], "started");
        assert_eq!(selection_action[1]["event"], "succeeded");
        assert!(
            records.iter().all(|record| {
                record["activity"] != "usb" || !record["operation_id"].is_number()
            }),
            "un picker annullato non deve avviare l'operazione USB"
        );
        assert!(!log.contains("dato privato sintetico"));
        assert!(!log.contains(&directory.0.to_string_lossy().to_string()));
    }

    #[test]
    fn gui_action_events_distinguish_static_controls_and_repeated_indices() {
        use sanikey_core::logging::{Activity, Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let mut failed = false;
        record_ui_action(
            Some(&session),
            &mut failed,
            Activity::GuiPanelToggled,
            DisplayControl::indexed("person_panel", 0, None),
        );
        record_ui_action(
            Some(&session),
            &mut failed,
            Activity::GuiPanelToggled,
            DisplayControl::indexed("person_panel", 1, None),
        );
        record_ui_action(
            Some(&session),
            &mut failed,
            Activity::GuiAifaQueryEdited,
            DisplayControl::indexed("aifa_manual_query", 0, Some(2)),
        );
        assert!(!failed);
        session.finish(Component::Desktop).expect("fine sessione");

        let log = fs::read_to_string(path).expect("log sintetico");
        assert!(log.contains(
            r#""target":{"child_index":null,"index":0,"leaf_index":null,"name":"person_panel","part":"value"}"#
        ));
        assert!(log.contains(
            r#""target":{"child_index":null,"index":1,"leaf_index":null,"name":"person_panel","part":"value"}"#
        ));
        assert!(log.contains(
            r#""target":{"child_index":2,"index":0,"leaf_index":null,"name":"aifa_manual_query","part":"value"}"#
        ));
        assert!(!log.contains("query privata sintetica"));
    }

    #[test]
    fn gui_actions_before_logging_activation_are_not_backfilled() {
        use sanikey_core::logging::{Activity, Component, Level, Session};

        let mut failed = false;
        record_ui_action(
            None,
            &mut failed,
            Activity::GuiProfileDialogOpened,
            DisplayControl::new("open_profile"),
        );
        record_ui_action(
            None,
            &mut failed,
            Activity::GuiAifaQueryEdited,
            DisplayControl::new("aifa_manual_query"),
        );
        record_ui_action(
            None,
            &mut failed,
            Activity::GuiPanelToggled,
            DisplayControl::new("duplicate_panel"),
        );
        assert!(!failed);

        let directory = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        session.finish(Component::Desktop).expect("fine sessione");
        let log = fs::read_to_string(path).expect("log sintetico");
        assert!(!log.contains("gui_profile_dialog_opened"));
        assert!(!log.contains("gui_aifa_query_edited"));
        assert!(!log.contains("gui_panel_toggled"));
    }

    #[test]
    fn logging_creation_error_is_kept_for_the_operator() {
        use sanikey_core::logging::Level;

        let directory = TestDirectory::new();
        let not_a_directory = directory.0.join("file");
        fs::write(&not_a_directory, "fixture sintetica").expect("file fixture");
        let mut app = DesktopApp {
            log_directory: Some(not_a_directory),
            pending_log_action: Some(super::PendingLogAction::Start(Level::Events)),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();

        assert!(app.log_session.is_none());
        assert!(
            app.log_action_error
                .as_deref()
                .is_some_and(|error| { error.contains("Impossibile avviare il log") })
        );
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit dell'errore");
        let error_is_accessible = tree.nodes.iter().any(|(_, node)| {
            [node.label(), node.value()]
                .into_iter()
                .flatten()
                .any(|text| text.contains("Impossibile avviare il log"))
        });
        output.drop_without_applying_deltas();
        assert!(error_is_accessible);
    }

    #[test]
    fn diagnostic_session_captures_person_heading_with_numeric_context() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Persone");
        let frame_output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = frame_output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap();
        let output = read_log_after_flush(&log_path);
        let missing = tree
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .filter(|text| !text.is_empty() && !output.contains(text))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        frame_output.drop_without_applying_deltas();
        assert!(
            missing.is_empty(),
            "Testo accessibile assente dal log: {missing:?}"
        );
        assert!(output.contains("Persona A (patient-a)"));
        click_text(&mut app, &context, &mut frame, "Persona A (patient-a)");
        let frame_output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = frame_output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap();
        let output = read_log_after_flush(&log_path);
        let missing = tree
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .filter(|text| !text.is_empty() && !output.contains(text))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        frame_output.drop_without_applying_deltas();
        assert!(
            missing.is_empty(),
            "Testo accessibile assente dal log dopo espansione: {missing:?}"
        );
        assert!(output.contains("\"control\":\"person_heading\""));
        assert!(output.contains("\"index\":0"));
        assert!(output.contains("\"control\":\"source_documents\""));
        assert!(output.contains("\"control\":\"metadata_directory\""));
        assert!(output.contains("\"control\":\"local_build\""));
    }

    #[test]
    fn trace_session_redacts_recognized_secret_assignments_inside_paths() {
        use sanikey_core::logging::{
            Component, Level, Session, TraceField, TraceValue, trace_current,
        };

        let directory = TestDirectory::new();
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace sintetica");
        let span = session
            .scoped(|| {
                trace_current(Component::Desktop, "desktop::synthetic_paths", || {
                    vec![
                        TraceField::new(
                            "secret_path",
                            trace_desktop_path(std::path::Path::new(
                                "/synthetic/private/api_key=SECRET-PATH-SYNTHETIC",
                            )),
                        ),
                        TraceField::new(
                            "ordinary_path",
                            trace_desktop_path(std::path::Path::new("/synthetic/ordinary")),
                        ),
                    ]
                })
            })
            .expect("span Trace sintetica");
        span.finish(TraceValue::data("synthetic complete"))
            .expect("chiusura span sintetica");
        session
            .finish(Component::Desktop)
            .expect("chiusura sessione");

        let log = fs::read_to_string(log_path).expect("log Trace sintetico");
        assert!(log.contains("\"kind\":\"secret_omitted\""));
        assert!(!log.contains("/synthetic/private/api_key"));
        assert!(log.contains("/synthetic/ordinary"));
        assert!(!log.contains("SECRET-PATH-SYNTHETIC"));
    }

    #[test]
    fn diagnostic_capture_covers_accessible_initial_screen_text() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .unwrap();
        let mut app = DesktopApp {
            log_session: Some(session),
            profile_path: "/profilo/sintetico".to_owned(),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = output.platform_output.accesskit_update.as_ref().unwrap();
        let log = read_log_after_flush(&log_path);
        let missing = tree
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .filter(|text| !text.is_empty() && !log.contains(text))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(
            missing.is_empty(),
            "Testo accessibile assente dal log: {missing:?}"
        );
    }

    #[test]
    fn diagnostic_capture_records_native_window_title_with_distinct_control() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        output.drop_without_applying_deltas();

        let log = read_log_after_flush(&log_path);
        let title = log
            .lines()
            .find(|line| line.contains("\"control\":\"window_title\""))
            .expect("record titolo finestra");
        let heading = log
            .lines()
            .find(|line| line.contains("\"control\":\"navigation_heading\""))
            .expect("record heading sidebar");
        assert!(title.contains("\"text\":\"SaniKey-ng\""));
        assert!(heading.contains("\"text\":\"SaniKey-ng\""));
    }

    #[test]
    fn diagnostic_capture_records_accessible_logging_failure_warning() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            log_failure: true,
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit del messaggio di errore");
        let warning = "Registrazione interrotta o incompleta; verifica il file di log.";
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.label().is_some_and(|label| label == warning)
                || node.value().is_some_and(|value| value == warning)
        }));
        output.drop_without_applying_deltas();

        let log = read_log_after_flush(&log_path);
        assert!(log.contains(warning));
        assert!(log.contains("\"control\":\"log_failure_warning\""));
    }

    #[test]
    fn native_dialog_omission_write_failure_is_shown_to_operator() {
        use sanikey_core::logging::{Component, Level, NativeDialog, Session};

        let directory = TestDirectory::new();
        let (session, _) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione diagnostica sintetica");
        session
            .finish(Component::Desktop)
            .expect("chiusura sessione");

        let mut log_failure = false;
        record_native_dialog_omission(Some(&session), &mut log_failure, NativeDialog::ProfileFile);
        assert!(log_failure);

        let mut app = DesktopApp {
            log_failure,
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit dell'avviso");
        assert!(tree.nodes.iter().any(|(_, node)| {
            [node.label(), node.value()]
                .into_iter()
                .flatten()
                .any(|text| text.contains("Registrazione interrotta o incompleta"))
        }));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn desktop_surfaces_a_session_failure_at_events_level() {
        use sanikey_core::logging::{Activity, Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, _) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        session
            .finish(Component::Desktop)
            .expect("chiusura anticipata fixture");
        assert!(
            session
                .start_operation(Component::Desktop, Activity::Profile)
                .is_err()
        );
        assert!(session.has_failed());

        let mut app = DesktopApp {
            log_session: Some(session),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        assert!(app.log_failure);
        let error_is_accessible = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit errore eventi")
            .nodes
            .iter()
            .any(|(_, node)| {
                [node.label(), node.value()]
                    .into_iter()
                    .flatten()
                    .any(|text| text.contains("Registrazione interrotta o incompleta"))
            });
        output.drop_without_applying_deltas();
        assert!(error_is_accessible);
    }

    #[test]
    fn finishing_a_session_surfaces_an_unfinished_worker_operation() {
        use sanikey_core::logging::{Activity, Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica");
        let operation = session
            .start_operation(Component::Desktop, Activity::Build)
            .expect("operazione worker sintetica");
        drop(operation);
        assert!(session.has_failed());

        let mut app = DesktopApp {
            log_session: Some(session),
            ..DesktopApp::default()
        };
        app.finish_log_session();

        assert!(app.log_session.is_none());
        assert!(app.log_failure);
        assert_eq!(
            app.log_action_error.as_deref(),
            Some("Registrazione interrotta o incompleta; verifica il file di log.")
        );
        let log = fs::read_to_string(log_path).expect("log sintetico chiuso");
        assert!(log.contains("\"event\":\"unfinished\""));
        assert!(log.contains("\"event\":\"finished\""));
    }

    #[test]
    fn diagnostic_capture_covers_accessible_preflight_review_text() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .unwrap();
        let mut app = DesktopApp {
            log_session: Some(session),
            review: Some(ReviewSummary {
                document_count: 2,
                duplicate_groups: vec![(
                    "Persona sintetica".into(),
                    "abc123".into(),
                    vec![PathBuf::from("/documento/sintetico")],
                )],
                selected_people: vec!["persona-sintetica".into()],
                person_document_counts: Vec::new(),
                duplicate_person_ids: Vec::new(),
            }),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Preflight");
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 2000.0),
                )),
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        let log = read_log_after_flush(&log_path);
        let missing = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .filter(|text| !text.is_empty() && !log.contains(text))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(
            missing.is_empty(),
            "Testo accessibile assente dal log: {missing:?}"
        );
        assert!(log.contains("/documento/sintetico"));
    }

    fn focused_widget_after_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<egui::Id> {
        let mut app = DesktopApp::default();
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..2 {
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            output.drop_without_applying_deltas();
        }
        let output = run_app_frame(
            &mut app,
            &context,
            &mut frame,
            vec![egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            }],
        );
        output.drop_without_applying_deltas();
        context.memory(|memory| memory.focused())
    }

    fn synthetic_result(person_id: &str) -> PatientBuildResult {
        PatientBuildResult {
            patient_id: person_id.to_owned(),
            build_root: PathBuf::new(),
            counts: BuildCounts::default(),
            duplicates: 0,
            warnings: 0,
            warning_messages: Vec::new(),
            database: PathBuf::new(),
            manifest: PathBuf::new(),
            checksums: PathBuf::new(),
            report: PathBuf::new(),
        }
    }

    #[test]
    fn configuration_reload_preserves_only_unchanged_person_overrides_by_id() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut old = profile.accounts().clone();
        let mut second = old.people[0].clone();
        second.id = "patient-b".into();
        old.people.push(second);
        let mut selections = old
            .people
            .iter()
            .map(super::selection_from_person)
            .collect::<Vec<_>>();
        selections[0].metadata_directory = directory.0.join("session-a");
        selections[1].metadata_directory = directory.0.join("session-b");
        let mut new = old.clone();
        new.people.reverse();
        new.people[0].metadata_directory = directory.0.join("changed-in-profile");
        new.people[0].enabled = !old.people[1].enabled;
        let reconciled = super::reconcile_session_selections(&old, &selections, &new);
        assert_eq!(
            reconciled[0].metadata_directory,
            new.people[0].metadata_directory
        );
        assert_eq!(reconciled[0].selected, new.people[0].enabled);
        assert_eq!(
            reconciled[1].metadata_directory,
            directory.0.join("session-a")
        );
    }

    #[test]
    fn import_keeps_profile_unchanged_and_selects_only_enabled_people() {
        let directory = TestDirectory::new();
        let profile_path = directory.0.join("accounts.toml");
        let source = directory.0.join("documenti");
        let metadata = directory.0.join("metadati");
        let output = directory.0.join("generati");
        let original = format!(
            r#"[global]
config_version = 1
[[person]]
id = "patient-a"
display_name = "Persona A"
source_documents = "{}"
metadata_directory = "{}"
local_build = "{}"
usb_uuid = "1A2B-3C4D"
enabled = true
[[person]]
id = "patient-b"
display_name = "Persona B"
source_documents = "{}"
metadata_directory = "{}"
local_build = "{}"
usb_uuid = "1A2B-3C4D"
enabled = false
"#,
            source.display(),
            metadata.display(),
            output.display(),
            source.display(),
            metadata.display(),
            output.display(),
        );
        fs::write(&profile_path, &original).expect("profilo sintetico");

        let mut app = DesktopApp::default();
        app.import_profile(&profile_path);

        assert_eq!(app.selections.len(), 2);
        assert!(app.selections[0].selected);
        assert!(!app.selections[1].selected);
        assert_eq!(
            fs::read_to_string(profile_path).expect("profilo conservato"),
            original
        );
    }

    #[test]
    fn invalid_profile_clears_loaded_state_and_reports_error() {
        let directory = TestDirectory::new();
        let profile_path = directory.0.join("invalid.toml");
        fs::write(&profile_path, "[global]\nconfig_version = 999\n").expect("profilo invalido");

        let mut app = DesktopApp::default();
        app.completed_people.push("persona sintetica".into());
        app.completed_builds.push(synthetic_result("patient-a"));
        app.usb_image = Some(sanikey_core::usb_image::UsbImageResult {
            root: directory.0.clone(),
            manifest: directory.0.join("manifest.json"),
            patients: 1,
            files: 1,
            bytes: 0,
        });
        #[cfg(target_os = "linux")]
        {
            app.usb_target = Some(directory.0.clone());
            app.confirm_usb_target = true;
        }
        app.import_profile(&profile_path);

        assert!(app.profile.is_none());
        assert!(app.selections.is_empty());
        assert!(app.completed_people.is_empty());
        assert!(app.completed_builds.is_empty());
        assert!(app.usb_image.is_none());
        #[cfg(target_os = "linux")]
        {
            assert!(app.usb_target.is_none());
            assert!(!app.confirm_usb_target);
        }
        assert!(app.status.contains("configuration"));
    }

    #[test]
    fn configuration_tab_opens_an_invalid_accounts_file_for_repair() {
        let directory = TestDirectory::new();
        let path = directory.0.join("invalid.toml");
        fs::write(&path, "[global]\nconfig_version = [\n").unwrap();
        let mut app = DesktopApp::default();
        app.import_profile(&path);
        assert!(app.profile.is_none());
        let context = egui::Context::default();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            app.show_configuration_editor_contents(ui, false);
        });
        assert!(app.config_editor.is_some());
        assert!(output.shapes.iter().any(|shape| match &shape.shape {
            egui::epaint::Shape::Text(text) =>
                text.galley.text().contains("Sintassi TOML non valida"),
            _ => false,
        }));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn preflight_lists_duplicate_document_paths_for_review() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);

        let summary = review_profile(profile.accounts(), profile.base_directory())
            .expect("preflight sintetico");

        assert_eq!(summary.document_count, 2);
        assert_eq!(summary.selected_people, ["Persona A"]);
        assert_eq!(summary.duplicate_groups.len(), 1);
        assert_eq!(summary.duplicate_groups[0].2.len(), 2);
    }

    #[test]
    fn manually_entered_relative_paths_use_the_profile_base() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp {
            profile: Some(profile),
            ..DesktopApp::default()
        };
        app.selections = app
            .profile
            .as_ref()
            .expect("profilo caricato")
            .accounts()
            .people
            .iter()
            .map(super::selection_from_person)
            .collect();
        app.selections[0].source_documents = PathBuf::from("patients/patient-a/documents");

        let config = app.effective_config().expect("config di sessione");

        assert_eq!(
            config.people[0].source_documents,
            directory.0.join("patients/patient-a/documents")
        );
    }

    #[test]
    fn person_selection_trace_records_inputs_output_duration_and_redacts_secret_paths() {
        use sanikey_core::logging::{Component, Level, Session};
        use serde_json::Value;

        fn field_content<'a>(fields: &'a [Value], name: &str) -> &'a Value {
            fields
                .iter()
                .find(|field| field["name"] == name)
                .map(|field| &field["content"])
                .unwrap_or_else(|| panic!("campo {name} assente"))
        }

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut person = profile.accounts().people[0].clone();
        person.display_name = "Persona sintetica privata".to_owned();
        person.source_documents =
            PathBuf::from("/synthetic/private/patients/patient-a/api_key=SECRET-SYNTHETIC");
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace sintetica");

        let selection = session.scoped(|| selection_from_person(&person));
        session.finish(Component::Desktop).expect("chiusura Trace");

        assert!(selection.selected);
        assert_eq!(selection.source_documents, person.source_documents);
        assert_eq!(selection.metadata_directory, person.metadata_directory);
        assert_eq!(selection.local_build, person.local_build);

        let contents = fs::read_to_string(log_path).expect("log Trace sintetico");
        assert!(contents.contains("Persona sintetica privata"));
        assert!(!contents.contains("SECRET-SYNTHETIC"));
        let entries: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
            .collect();
        let enter = entries
            .iter()
            .find(|entry| {
                entry["type"] == "function_enter"
                    && entry["function"] == "desktop::selection_from_person"
            })
            .expect("ingresso della funzione");
        let exit = entries
            .iter()
            .find(|entry| {
                entry["type"] == "function_exit"
                    && entry["function"] == "desktop::selection_from_person"
            })
            .expect("uscita della funzione");

        let arguments = enter["arguments"].as_array().expect("argomenti registrati");
        assert_eq!(arguments.len(), 2);
        assert_eq!(arguments[0]["name"], "person");
        assert_eq!(arguments[1]["name"], "paths");
        let person_fields = arguments[0]["content"]["value"]
            .as_array()
            .expect("record della persona");
        let debug_text = person_fields
            .iter()
            .find(|field| field["name"] == "value")
            .expect("valore debug della persona")["content"]["value"]["value"]
            .as_str()
            .expect("argomento privato serializzato");
        assert!(debug_text.contains("Persona sintetica privata"));
        assert_eq!(
            debug_text,
            sanikey_core::logging::redact_secret_assignments(&format!("{person:#?}"))
        );
        assert!(debug_text.contains("[secret_omitted]"));
        for field in [
            "id",
            "display_name",
            "source_documents",
            "metadata_directory",
            "local_build",
            "usb_uuid",
            "enabled",
            "ui",
            "search",
            "ingestion",
        ] {
            assert!(debug_text.contains(&format!("{field}:")), "campo {field}");
        }
        let input_paths = arguments[1]["content"]["value"]
            .as_array()
            .expect("percorsi di input");
        assert_eq!(input_paths.len(), 3);
        assert_eq!(
            field_content(input_paths, "source_documents")["kind"],
            "secret_omitted"
        );
        for (name, expected) in [
            ("metadata_directory", &person.metadata_directory),
            ("local_build", &person.local_build),
        ] {
            let content = field_content(input_paths, name);
            assert_eq!(content["kind"], "data");
            assert_eq!(content["value"]["encoding"], "utf8");
            assert_eq!(
                content["value"]["value"],
                expected.to_str().expect("percorso UTF-8")
            );
        }

        assert_eq!(exit["call_id"], enter["call_id"]);
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        let result_fields = exit["result"]["value"]
            .as_array()
            .expect("risultato strutturato");
        assert_eq!(result_fields.len(), 4);
        assert_eq!(field_content(result_fields, "selected")["value"], true);
        assert_eq!(
            field_content(result_fields, "source_documents")["kind"],
            "secret_omitted"
        );
        for (name, expected) in [
            ("metadata_directory", &person.metadata_directory),
            ("local_build", &person.local_build),
        ] {
            let content = field_content(result_fields, name);
            assert_eq!(content["kind"], "data");
            assert_eq!(content["value"]["encoding"], "utf8");
            assert_eq!(
                content["value"]["value"],
                expected.to_str().expect("percorso UTF-8")
            );
        }
    }

    #[test]
    fn preflight_rejects_empty_selected_folder_paths() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp {
            profile: Some(profile),
            ..DesktopApp::default()
        };
        app.selections = app
            .profile
            .as_ref()
            .expect("profilo caricato")
            .accounts()
            .people
            .iter()
            .map(super::selection_from_person)
            .collect();
        app.selections[0].source_documents.clear();

        app.start_preflight();

        assert!(app.receiver.is_none());
        assert!(app.status.contains("Completa tutti i percorsi"));
    }

    #[test]
    fn changing_tabs_hides_finished_progress_but_keeps_live_progress() {
        for operation_active in [false, true] {
            let (sender, receiver) = std::sync::mpsc::channel();
            let mut app = DesktopApp {
                progress: Some(if operation_active { 0.42 } else { 1.0 }),
                receiver: operation_active.then_some(receiver),
                status: "Stato sintetico".to_owned(),
                ..DesktopApp::default()
            };
            let context = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            context.data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique(super::DESKTOP_TAB_ID),
                    super::DesktopTab::Preflight,
                )
            });
            click_text(&mut app, &context, &mut frame, "AIFA");
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            let percentage = if operation_active { "42%" } else { "100%" };
            let visible = output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.text() == percentage));
            assert_eq!(visible, operation_active);
            assert_eq!(app.progress, operation_active.then_some(0.42));
            assert_eq!(app.status, "Stato sintetico");
            output.drop_without_applying_deltas();
            if operation_active {
                sender
                    .send(DesktopEvent::Preflight(Ok(ReviewSummary {
                        document_count: 0,
                        duplicate_groups: Vec::new(),
                        selected_people: vec!["persona-sintetica".into()],
                        person_document_counts: Vec::new(),
                        duplicate_person_ids: Vec::new(),
                    })))
                    .expect("preflight sintetico completato");
                app.receive_worker_events();
                assert_eq!(app.progress, Some(1.0));
                let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
                assert!(app.progress.is_none());
                assert!(app.status.starts_with("Controlli completati"));
                assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.text() == "100%")));
                output.drop_without_applying_deltas();
            }
            drop(sender);
        }
    }

    #[test]
    fn preflight_starts_with_indeterminate_progress() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.progress = Some(0.67);

        app.start_preflight();

        assert!(app.progress.is_none());
        assert!(app.receiver.is_some());
    }

    #[test]
    fn build_starts_before_input_fingerprint_failure_is_reported() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.selections[0].source_documents = directory.0.join("missing-source");

        app.start_build();

        assert!(app.receiver.is_some());
        assert_eq!(app.progress, Some(0.0));
        assert!(app.status.contains("Build in corso"));
        app.worker_handle
            .take()
            .expect("worker avviato")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.status.contains("Build fallita"));
        assert!(
            app.status
                .contains("Impossibile verificare gli input della build")
        );
        assert!(app.completed_build_input_fingerprints.is_empty());
    }

    #[test]
    fn build_fingerprint_cancellation_stops_before_the_next_person() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let first = profile.accounts().people[0].clone();
        let mut second = first.clone();
        second.id = "second-synthetic-person".to_owned();
        let cancellation = CancellationToken::default();
        let mut visited = 0;
        let result = super::fingerprint_selected_inputs(&[first, second], &cancellation, |_| {
            visited += 1;
            cancellation.cancel();
            Ok::<_, ()>("synthetic-fingerprint".to_owned())
        });
        assert!(matches!(result, Ok(None)));
        assert_eq!(visited, 1);
    }

    #[test]
    fn build_fingerprint_error_preserves_detail_only_in_display() {
        use sanikey_core::operation::OperationLocale;
        let error = super::build_input_fingerprint_error(
            &super::session_snapshot::SnapshotError::Io("synthetic-private-detail".into()),
        );
        assert!(error.message().contains("synthetic-private-detail"));
        assert!(matches!(
            error.trace_message_projection(),
            TraceValue::Secret
        ));
        for locale in [
            OperationLocale::ITALIAN,
            OperationLocale::FRENCH,
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            assert!(
                error
                    .localized_message(locale)
                    .unwrap()
                    .contains("synthetic-private-detail")
            );
        }
    }

    #[test]
    fn long_paths_wrap_without_losing_their_beginning_or_end() {
        let path = std::path::Path::new(
            "/synthetic/data/patient-a/documents/Cardiologist/19990700 Pressure.xls",
        );
        let expected = path.display().to_string();
        let context = egui::Context::default();
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(360.0, 240.0),
                )),
                ..Default::default()
            },
            |ui| show_path(ui, "Documento:", path),
        );

        assert!(output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::epaint::Shape::Text(text) if text.galley.text() == expected
            )
        }));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn path_fields_expand_with_the_available_window_width() {
        let measure_width = |viewport_width| {
            let context = egui::Context::default();
            let mut measured_width = 0.0;
            let output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(viewport_width, 160.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let label = ui.label("Percorso sintetico:");
                    ui.horizontal_wrapped(|ui| {
                        let mut path = "/synthetic/profile/path".to_owned();
                        measured_width = add_responsive_path_edit(ui, label.id, &mut path, 100.0)
                            .rect
                            .width();
                    });
                },
            );
            output.drop_without_applying_deltas();
            measured_width
        };

        let narrow_width = measure_width(400.0);
        let wide_width = measure_width(800.0);
        assert!(wide_width > narrow_width);
        assert!(wide_width - narrow_width > 300.0);
    }

    #[test]
    fn open_settings_previews_unsaved_font_sizes_and_field_color() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp {
            show_settings: true,
            ..DesktopApp::default()
        };
        app.settings_draft.ui_font_size = 23;
        app.settings_draft.editor_font_size = 21;
        app.settings_draft.field_background_color = "#EDEDED".into();
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let style = context.style_of(egui::Theme::Light);
        assert_eq!(style.text_styles[&egui::TextStyle::Body].size, 23.0);
        assert_eq!(style.text_styles[&egui::TextStyle::Monospace].size, 21.0);
        assert_eq!(
            style.visuals.text_edit_bg_color,
            Some(egui::Color32::from_rgb(237, 237, 237))
        );
        assert_ne!(app.settings.ui_font_size, 23);
        app.show_settings = false;
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        assert_eq!(
            context.style_of(egui::Theme::Light).text_styles[&egui::TextStyle::Body].size,
            f32::from(app.settings.ui_font_size)
        );
    }

    #[test]
    fn settings_preview_colors_apply_to_headings_and_status_without_saving() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp {
            show_settings: true,
            ..DesktopApp::default()
        };
        app.settings_draft.background_color = "#101010".into();
        app.settings_draft.field_background_color = "#101010".into();
        app.settings_draft.text_color = "#FFFFFF".into();
        app.settings_draft.accent_color = "#FFFF00".into();
        assert!(super::settings_palette_is_legible(&app.settings_draft));
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let colors = |label: &str| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::epaint::Shape::Text(text) if text.galley.text() == label => text
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.color),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let background = egui::Color32::from_rgb(16, 16, 16);
        let accent = egui::Color32::YELLOW;
        let foreground = egui::Color32::WHITE;
        assert!(colors("Configurazione della GUI").contains(&accent));
        assert!(colors("Profilo").contains(&accent));
        assert!(colors("Aprire un profilo account per iniziare").contains(&foreground));
        assert!(super::color_contrast(accent, background) >= 4.5);
        assert!(super::color_contrast(foreground, background) >= 4.5);
        assert_ne!(
            app.settings.background_color,
            app.settings_draft.background_color
        );
        output.drop_without_applying_deltas();
        app.show_settings = false;
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        assert_eq!(
            context.style_of(egui::Theme::Light).visuals.panel_fill,
            super::STRAW_BACKGROUND
        );
    }

    #[test]
    fn applying_language_preview_and_reset_do_not_write_settings_file() {
        let directory = tempfile::tempdir().expect("directory fixture");
        let path = directory.path().join("gui.toml");
        std::fs::write(&path, "[desktop]\nlanguage = 'en'\nui_font_size = 19\n")
            .expect("settings fixture");
        let saved_bytes = std::fs::read(&path).expect("read saved fixture");
        let saved = super::settings::Settings::load(&path).expect("load saved fixture");
        let mut app = DesktopApp {
            settings: saved.clone(),
            settings_draft: saved,
            ..DesktopApp::default()
        };

        app.settings_draft.language = super::settings::Language::Chinese;
        app.apply_gui_settings_preview();
        assert_eq!(app.settings.language, super::settings::Language::Chinese);
        assert!(app.settings_pending_save);
        assert_eq!(
            std::fs::read(&path).expect("preview leaves file untouched"),
            saved_bytes
        );

        app.settings_draft.language = super::settings::Language::Italian;
        app.apply_gui_settings_preview();
        assert_eq!(app.settings.language, super::settings::Language::Italian);
        assert!(app.settings_pending_save);
        app.reset_gui_settings_preview();
        assert_eq!(app.settings.language, super::settings::Language::Italian);
        assert_eq!(app.settings.ui_font_size, 14);
        assert_eq!(app.settings.editor_font_size, 14);
        assert_eq!(app.settings.text_color, "#0033CC");
        assert_eq!(app.settings.background_color, "#FFF8D6");
        assert_eq!(app.settings_draft, app.settings);
        assert!(app.settings_pending_save);
        assert_eq!(
            std::fs::read(&path).expect("reset leaves file untouched"),
            saved_bytes
        );
    }

    #[test]
    fn profile_help_trace_and_preferences_have_no_missing_translation_markers() {
        use super::settings::Language;
        for language in [
            Language::Italian,
            Language::French,
            Language::English,
            Language::German,
            Language::Spanish,
            Language::Chinese,
            Language::Arabic,
        ] {
            let mut app = DesktopApp::default();
            app.settings.language = language;
            app.settings_draft = app.settings.clone();
            let context = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            for tab in [
                super::DesktopTab::Profile,
                super::DesktopTab::Help,
                super::DesktopTab::Trace,
                super::DesktopTab::Preferences,
            ] {
                context.data_mut(|data| {
                    data.insert_temp(egui::Id::unique(super::DESKTOP_TAB_ID), tab)
                });
                run_app_frame(&mut app, &context, &mut frame, Vec::new())
                    .drop_without_applying_deltas();
                let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
                let missing = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text)
                            if text.galley.text().contains("missing translation") =>
                        {
                            Some(text.galley.text().to_owned())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                output.drop_without_applying_deltas();
                assert!(missing.is_empty(), "{language:?} / {tab:?}: {missing:?}");
            }
        }
    }

    #[test]
    fn chinese_status_text_uses_the_configured_foreground_color() {
        let mut app = DesktopApp::default();
        app.settings.language = super::settings::Language::Chinese;
        app.settings.text_color = "#004488".into();
        app.settings_draft = app.settings.clone();
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        for expected in [
            egui::Color32::from_rgb(0, 68, 136),
            egui::Color32::from_rgb(0, 34, 102),
        ] {
            app.settings.text_color = format!(
                "#{:02X}{:02X}{:02X}",
                expected.r(),
                expected.g(),
                expected.b()
            );
            run_app_frame(&mut app, &context, &mut frame, Vec::new())
                .drop_without_applying_deltas();
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            let color = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text)
                        if text.galley.text() == "打开账户配置以开始使用" =>
                    {
                        text.galley
                            .job
                            .sections
                            .first()
                            .map(|section| section.format.color)
                    }
                    _ => None,
                });
            output.drop_without_applying_deltas();
            assert_eq!(color, Some(expected));
        }
    }

    #[test]
    fn chinese_status_fallback_glyph_is_tinted_after_color_changes() {
        use eframe::egui::epaint::text::{
            FallbackRequest, FontData, FontInsert, FontPriority, InsertFontFamily,
        };

        let mut app = DesktopApp::default();
        app.settings.language = super::settings::Language::Chinese;
        app.status = "Configura prima un editor esterno nelle preferenze.".to_owned();
        let context = egui::Context::default();
        context.add_font_provider(std::sync::Arc::new(|request: &FallbackRequest<'_>| {
            (request.cluster == "中").then(|| FontInsert {
                name: "synthetic-han-ebdt".to_owned(),
                data: FontData::from_static(include_bytes!(
                    "../../sanikey-bidi-tests/fixtures/synthetic-han-ebdt.ttf"
                )),
                families: vec![InsertFontFamily {
                    family: request.family.clone(),
                    priority: FontPriority::Lowest,
                }],
            })
        }));
        let mut frame = eframe::Frame::_new_kittest();

        for expected in [
            egui::Color32::from_rgb(15, 24, 175),
            egui::Color32::from_rgb(160, 32, 48),
        ] {
            app.settings.text_color = format!(
                "#{:02X}{:02X}{:02X}",
                expected.r(),
                expected.g(),
                expected.b()
            );
            run_app_frame(&mut app, &context, &mut frame, Vec::new())
                .drop_without_applying_deltas();
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            let (shape, first_vertex, is_color) = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text)
                        if text.galley.text() == "请先在偏好设置中配置外部编辑器。" =>
                    {
                        let glyph = text.galley.rows[0]
                            .glyphs
                            .iter()
                            .find(|glyph| glyph.chr == '中')?;
                        Some((clipped.clone(), glyph.first_vertex as usize, glyph.is_color))
                    }
                    _ => None,
                })
                .expect("rendered Chinese status");
            let primitives = context.tessellate(vec![shape], output.pixels_per_point);
            let color = primitives
                .iter()
                .find_map(|clipped| match &clipped.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => {
                        mesh.vertices.get(first_vertex).map(|vertex| vertex.color)
                    }
                    _ => None,
                });
            output.drop_without_applying_deltas();
            assert!(!is_color, "monochrome glyph must be tinted");
            assert_eq!(color, Some(expected));
        }
    }

    #[test]
    fn gui_settings_require_legible_screen_and_field_palettes_to_save() {
        let mut settings = super::settings::Settings::default();
        assert!(super::gui_settings_can_save(&settings, true, true));

        settings.text_color = settings.background_color.clone();
        assert!(!super::gui_settings_can_save(&settings, true, true));
        settings.text_color = super::settings::Settings::default().text_color;

        settings.field_background_color = settings.text_color.clone();
        assert!(!super::gui_settings_can_save(&settings, true, true));
        settings.field_background_color =
            super::settings::Settings::default().field_background_color;

        settings.accent_color = settings.background_color.clone();
        assert!(!super::gui_settings_can_save(&settings, true, true));
        settings.accent_color = super::settings::Settings::default().accent_color;
        assert!(!super::gui_settings_can_save(&settings, true, false));
        assert!(!super::gui_settings_can_save(&settings, false, true));
    }

    #[test]
    fn palette_gate_checks_generated_widget_states_and_disabled_alpha() {
        let settings = super::settings::Settings::default();
        let visuals = super::desktop_visuals_for_settings(&settings);
        let text = visuals.text_color();
        let background = visuals.panel_fill;
        let widget_backgrounds = [
            visuals.widgets.noninteractive.bg_fill,
            visuals.widgets.inactive.bg_fill,
            visuals.widgets.hovered.bg_fill,
            visuals.widgets.active.bg_fill,
            visuals.widgets.open.bg_fill,
            visuals.selection.bg_fill,
            visuals.extreme_bg_color,
        ];
        for fill in widget_backgrounds {
            assert!(super::color_contrast(text, fill) >= 4.5);
            let disabled_surface = super::blend_color(fill, background, visuals.disabled_alpha());
            let disabled_text =
                super::blend_color(text, disabled_surface, visuals.disabled_alpha());
            assert_ne!(
                disabled_text, text,
                "lo stato disabilitato resta percepibile"
            );
            assert!(
                super::color_contrast(disabled_text, disabled_surface) >= 4.5,
                "testo disabilitato leggibile su {disabled_surface:?}"
            );
        }
        let disabled_accent = super::blend_color(
            visuals.hyperlink_color,
            background,
            visuals.disabled_alpha(),
        );
        assert!(super::color_contrast(disabled_accent, background) >= 4.5);
        assert!(super::gui_settings_can_save(&settings, true, true));

        let mut active_state_failure = super::settings::Settings::default();
        active_state_failure.background_color = "#FFFFFF".into();
        active_state_failure.field_background_color = "#FFFFFF".into();
        active_state_failure.text_color = "#595959".into();
        active_state_failure.accent_color = "#333333".into();
        let visuals = super::desktop_visuals_for_settings(&active_state_failure);
        assert!(super::color_contrast(visuals.text_color(), visuals.panel_fill) >= 4.5);
        assert!(super::color_contrast(visuals.hyperlink_color, visuals.panel_fill) >= 4.5);
        assert!(super::color_contrast(visuals.text_color(), visuals.widgets.active.bg_fill) < 4.5);
        assert!(!super::gui_settings_can_save(
            &active_state_failure,
            true,
            true
        ));

        let mut disabled_state_failure = super::settings::Settings::default();
        disabled_state_failure.background_color = "#FFFFFF".into();
        disabled_state_failure.field_background_color = "#FFFFFF".into();
        disabled_state_failure.text_color = "#767676".into();
        disabled_state_failure.accent_color = "#0033CC".into();
        assert!(
            super::color_contrast(
                super::configured_color(&disabled_state_failure.text_color, super::BLUE_TEXT),
                egui::Color32::WHITE
            ) >= 4.5
        );
        assert!(!super::gui_settings_can_save(
            &disabled_state_failure,
            true,
            true
        ));
    }

    #[test]
    fn unreadable_selected_font_is_reported_without_caching_it_as_loaded() {
        let context = egui::Context::default();
        let mut settings = super::settings::Settings::default();
        settings.language = super::settings::Language::Chinese;
        settings.font_path = Some(PathBuf::from("/synthetic/missing-font.ttf"));

        let error = super::apply_desktop_settings(&context, &settings)
            .expect_err("font sintetico inesistente");
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert_eq!(
            context.data(|data| data
                .get_temp::<Option<(PathBuf, u32)>>(egui::Id::unique("desktop_font_path",))),
            None,
            "il font non leggibile non va memorizzato come caricato"
        );
        assert!(!super::gui_settings_can_save(&settings, true, false));

        // Il glossario deve restare accessibile anche con un font selezionato mancante.
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.label(super::typography::bold("Termine sintetico"));
        });
        output.drop_without_applying_deltas();

        let message = main_i18n::localized_message(
            "desktop.settings.font_unreadable",
            "Il carattere selezionato non è leggibile. Scegline un altro o ripristina quello predefinito.",
            "La police sélectionnée est illisible. Choisissez-en une autre ou rétablissez la police par défaut.",
            [],
        );
        assert!(
            main_i18n::render_message(&message, super::settings::Language::Italian)
                .contains("non è leggibile")
        );
        assert!(
            main_i18n::render_message(&message, super::settings::Language::French)
                .contains("illisible")
        );

        settings.font_path = None;
        assert!(super::apply_desktop_settings(&context, &settings).is_ok());
        assert!(super::gui_settings_can_save(&settings, true, true));
    }

    #[test]
    fn invalid_font_format_is_rejected_without_caching_or_unwinding() {
        let directory = tempfile::tempdir().expect("directory fixture");
        let path = directory.path().join("invalid-collection.ttc");
        fs::write(&path, b"ttcf\x00\x01\x00\x00\xFF\xFF\xFF\xFF").expect("font collection fixture");
        let context = egui::Context::default();
        let mut settings = super::settings::Settings::default();
        settings.font_path = Some(path);
        settings.font_index = 0;

        let error =
            super::apply_desktop_settings(&context, &settings).expect_err("header TTC troncato");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(
            context.data(|data| data
                .get_temp::<Option<(PathBuf, u32)>>(egui::Id::unique("desktop_font_path"),)),
            None,
            "una faccia non valida non va registrata come caricata"
        );
    }

    #[test]
    fn unreadable_font_shows_localized_warning_and_disables_settings_save() {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut settings = super::settings::Settings::default();
        settings.language = super::settings::Language::French;
        settings.font_path = Some(PathBuf::from("/synthetic/missing-font.ttf"));
        let mut app = DesktopApp {
            settings: settings.clone(),
            settings_draft: settings,
            show_settings: true,
            ..DesktopApp::default()
        };

        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let warning_is_visible = output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::epaint::Shape::Text(text)
                    if text.galley.text().contains("La police sélectionnée est illisible")
            )
        });
        output.drop_without_applying_deltas();
        assert!(warning_is_visible);
    }

    #[test]
    fn desktop_theme_uses_straw_background_and_navy_text() {
        let context = egui::Context::default();
        configure_desktop_theme(&context);
        let visuals = desktop_visuals();

        assert_eq!(visuals.panel_fill, STRAW_BACKGROUND);
        assert_eq!(visuals.window_fill, STRAW_BACKGROUND);
        assert_eq!(visuals.extreme_bg_color, FIELD_BACKGROUND);
        assert_eq!(visuals.override_text_color, Some(BLUE_TEXT));
        assert_eq!(BLUE_TEXT.r(), 0);
        assert!(BLUE_TEXT.b() > BLUE_TEXT.g() * 3);
        assert_eq!(visuals.disabled_alpha(), 0.9);
        // Disabled controls are slightly attenuated but must remain legible.
        let background = visuals.widgets.inactive.bg_fill;
        let blend = |foreground: u8, background: u8| {
            (0.9 * f32::from(foreground) + 0.1 * f32::from(background)).round() as u8
        };
        let disabled_text = egui::Color32::from_rgb(
            blend(BLUE_TEXT.r(), background.r()),
            blend(BLUE_TEXT.g(), background.g()),
            blend(BLUE_TEXT.b(), background.b()),
        );
        assert!(super::color_contrast(disabled_text, background) >= 4.5);
        let configured_visuals = context.style_of(egui::Theme::Light).visuals.clone();
        assert_eq!(configured_visuals.panel_fill, STRAW_BACKGROUND);
        assert_eq!(configured_visuals.override_text_color, Some(BLUE_TEXT));
    }

    #[test]
    fn desktop_follows_system_theme_while_preserving_custom_palette() {
        let context = egui::Context::default();
        let mut settings = super::settings::Settings::default();
        settings.background_color = "#FDF0CA".into();
        settings.text_color = "#102066".into();
        super::apply_desktop_settings(&context, &settings).expect("impostazioni sintetiche valide");
        context
            .run_ui(
                egui::RawInput {
                    system_theme: Some(egui::Theme::Dark),
                    ..Default::default()
                },
                |_| {},
            )
            .drop_without_applying_deltas();
        assert_eq!(context.theme(), egui::Theme::Dark);
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let style = context.style_of(theme);
            assert_eq!(
                style.visuals.panel_fill,
                egui::Color32::from_rgb(253, 240, 202)
            );
            assert_eq!(
                style.visuals.override_text_color,
                Some(egui::Color32::from_rgb(16, 32, 102))
            );
        }
    }

    #[test]
    fn personal_settings_change_colors_and_font_sizes() {
        let context = egui::Context::default();
        let mut settings = super::settings::Settings::default();
        settings.background_color = "#FDF0CA".into();
        settings.text_color = "#102066".into();
        settings.accent_color = "#2056A0".into();
        settings.ui_font_size = 20;
        settings.editor_font_size = 18;
        super::apply_desktop_settings(&context, &settings).expect("impostazioni sintetiche valide");
        let style = context.style_of(egui::Theme::Light);
        assert_eq!(
            style.visuals.panel_fill,
            egui::Color32::from_rgb(253, 240, 202)
        );
        assert_eq!(
            style.visuals.override_text_color,
            Some(egui::Color32::from_rgb(16, 32, 102))
        );
        assert_eq!(style.text_styles[&egui::TextStyle::Body].size, 20.0);
        assert_eq!(style.text_styles[&egui::TextStyle::Monospace].size, 18.0);
        assert_eq!(style.visuals.disabled_alpha(), 0.9);
        assert_eq!(
            style.visuals.widgets.inactive.fg_stroke.color,
            egui::Color32::from_rgb(16, 32, 102)
        );
        assert!(super::color_contrast(style.visuals.panel_fill, style.visuals.text_color()) >= 4.5);
        settings.background_color = "#101820".into();
        settings.field_background_color = "#101820".into();
        settings.text_color = "#FFFFFF".into();
        super::apply_desktop_settings(&context, &settings).expect("impostazioni sintetiche valide");
        let dark_style = context.style_of(egui::Theme::Light);
        settings.language = super::settings::Language::Italian;
        settings.text_color = "#0033CC".into();
        super::apply_desktop_settings(&context, &settings).expect("impostazioni sintetiche valide");
        assert_eq!(
            context
                .style_of(egui::Theme::Light)
                .visuals
                .override_text_color,
            Some(BLUE_TEXT)
        );
        assert!(
            super::color_contrast(
                dark_style.visuals.widgets.inactive.bg_fill,
                egui::Color32::WHITE
            ) >= 4.5
        );
        assert!(
            super::color_contrast(dark_style.visuals.extreme_bg_color, egui::Color32::WHITE) >= 4.5
        );
    }

    #[test]
    fn settings_error_is_visible_but_omitted_from_trace() {
        use sanikey_core::logging::{Component, Level, Session};
        let directory = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            settings_error: Some(main_i18n::localized_message(
                "desktop.settings.save_failed",
                "Impossibile salvare le impostazioni personali: {detail}",
                "Impossible d’enregistrer les paramètres personnels : {detail}",
                [("detail", "SETTINGS-SECRET-SYNTHETIC".to_owned())],
            )),
            show_settings: true,
            ..DesktopApp::default()
        };
        app.settings.language = super::settings::Language::French;
        app.settings_draft.language = super::settings::Language::French;
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Help");
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 3000.0),
                )),
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        let visible = output.shapes.iter().any(|clipped| matches!(&clipped.shape, egui::epaint::Shape::Text(text) if text.galley.text().contains("SETTINGS-SECRET-SYNTHETIC")));
        let french_prefix = output.shapes.iter().any(|clipped| matches!(&clipped.shape, egui::epaint::Shape::Text(text) if text.galley.text().contains("Impossible d’enregistrer les paramètres personnels")));
        output.drop_without_applying_deltas();
        assert!(visible);
        assert!(french_prefix);
        assert_eq!(
            main_i18n::render_message(
                app.settings_error.as_ref().expect("errore strutturato"),
                super::settings::Language::Italian,
            ),
            "Impossibile salvare le impostazioni personali: SETTINGS-SECRET-SYNTHETIC"
        );
        session
            .finish(Component::Desktop)
            .expect("chiusura log sintetico");
        assert!(
            !fs::read_to_string(path)
                .expect("log sintetico")
                .contains("SETTINGS-SECRET-SYNTHETIC")
        );
    }

    #[test]
    fn help_opens_the_indexed_guide() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp::default();
        click_text(&mut app, &context, &mut frame, "Help");
        click_button(&mut app, &context, &mut frame, "Apri la guida completa");
        assert!(app.show_guide);
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let index_visible = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => text.galley.text().contains("A cosa serve SaniKey"),
            _ => false,
        });
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        assert!(
            index_visible,
            "il manuale aperto deve mostrare il proprio indice: {visible_text:?}"
        );
    }

    #[test]
    fn field_labels_use_italic_style_with_the_selected_text_family() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp::default();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let format = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) if text.galley.text() == label => text
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("testo non trovato: {label}"))
        };
        let label = format("Profilo account");
        let explanation =
            format("Per creare o modificare il file dei profili usa la scheda Configurazione.");
        assert!(
            label.italics,
            "il nome del campo deve usare uno stile distinto"
        );
        assert!(
            !explanation.italics,
            "il testo esplicativo deve restare ordinario"
        );
        assert_eq!(
            label.font_id.family, explanation.font_id.family,
            "lo stile conserva il font scelto"
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn navigation_width_follows_the_configured_font_size() {
        fn profile_heading_x(
            app: &mut DesktopApp,
            context: &egui::Context,
            frame: &mut eframe::Frame,
        ) -> f32 {
            let output = run_app_frame(app, context, frame, Vec::new());
            let position = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) if text.galley.text() == "Profilo" => {
                        Some(text.pos.x)
                    }
                    _ => None,
                })
                .fold(0.0, f32::max);
            output.drop_without_applying_deltas();
            position
        }
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp::default();
        app.settings.ui_font_size = 12;
        let normal = profile_heading_x(&mut app, &context, &mut frame);
        app.settings.ui_font_size = 26;
        let large = profile_heading_x(&mut app, &context, &mut frame);
        assert!(
            normal > 0.0 && large > normal + 20.0,
            "la colonna deve adattarsi al carattere: {normal} -> {large}"
        );
    }

    #[test]
    fn french_navigation_fits_before_content_at_large_font_size() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp::default();
        app.settings.language = super::settings::Language::French;
        app.settings.ui_font_size = 26;
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.pos.x,
                    text.galley.size().x,
                )),
                _ => None,
            })
            .collect();
        let content_start = texts
            .iter()
            .filter(|(label, _, _)| label == "Profil")
            .map(|(_, x, _)| *x)
            .fold(0.0, f32::max);
        for (label, x, width) in &texts {
            if [
                "Nouvelle session",
                "Profil",
                "Personnes",
                "Configuration",
                "Observations",
                "AIFA",
                "Build",
                "USB",
                "Aide",
            ]
            .contains(&label.as_str())
                && *x < content_start
            {
                assert!(
                    x + width < content_start,
                    "le libellé {label} déborde sur le contenu"
                );
            }
        }
        assert!(content_start > 0.0);
        output.drop_without_applying_deltas();
    }

    #[test]
    fn new_session_button_text_contrasts_with_its_background() {
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = DesktopApp::default();
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let text_color = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == "Nuova sessione" => text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color),
                _ => None,
            });
        output.drop_without_applying_deltas();
        let color = text_color.expect("testo del comando nella navigazione");
        assert!(super::color_contrast(color, egui::Color32::from_rgb(39, 91, 104)) >= 4.5);
    }

    #[test]
    fn selected_person_name_is_visibly_highlighted() {
        fn background(
            app: &mut DesktopApp,
            context: &egui::Context,
            frame: &mut eframe::Frame,
        ) -> egui::Color32 {
            let output = run_app_frame(app, context, frame, Vec::new());
            let color = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text)
                        if text.galley.text() == "Persona A (patient-a)" =>
                    {
                        text.galley
                            .job
                            .sections
                            .first()
                            .map(|section| section.format.background)
                    }
                    _ => None,
                });
            output.drop_without_applying_deltas();
            color.expect("nome persona presente nel pannello")
        }
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let selection = selection_from_person(&profile.accounts().people[0]);
        let mut app = DesktopApp {
            profile: Some(profile),
            selections: vec![selection],
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Persone");
        let selected = background(&mut app, &context, &mut frame);
        app.selections[0].selected = false;
        let unselected = background(&mut app, &context, &mut frame);
        assert_eq!(selected, egui::Color32::from_rgb(255, 226, 130));
        assert_ne!(selected, unselected);
    }

    #[test]
    fn build_emits_progress_success_and_incremental_resume_results() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let (sender, receiver) = std::sync::mpsc::channel();

        build_selected_people(vec![person.clone()], CancellationToken::default(), sender);
        let first = collect_events(receiver);
        assert!(first.iter().any(|event| matches!(
            event,
            DesktopEvent::Progress(OperationEvent::Progress {
                completed: 0,
                total: Some(100),
                ..
            })
        )));
        assert!(first.iter().any(|event| matches!(
            event,
            DesktopEvent::Progress(OperationEvent::Progress {
                completed: 100,
                total: Some(100),
                ..
            })
        )));
        assert!(
            first
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Succeeded)))
        );

        let (sender, receiver) = std::sync::mpsc::channel();
        build_selected_people(vec![person], CancellationToken::default(), sender);
        let resumed = collect_events(receiver);
        assert!(resumed.iter().any(|event| matches!(
            event,
            DesktopEvent::PatientBuilt(result) if result.counts.cached_documents == 1
        )));
        assert!(
            resumed
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Succeeded)))
        );
    }

    #[test]
    fn build_progress_aggregates_people_without_reaching_full_on_cancellation() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let first = profile.accounts().people[0].clone();
        let mut second = first.clone();
        second.id = "second".to_owned();
        let (sender, receiver) = std::sync::mpsc::channel();
        super::build_selected_people_progress(
            vec![first.clone(), second.clone()],
            CancellationToken::default(),
            sender,
            |person, progress| {
                progress(0);
                progress(50);
                progress(100);
                Ok(synthetic_result(&person.id))
            },
        );
        let events = collect_events(receiver);
        let values: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                DesktopEvent::Progress(OperationEvent::Progress {
                    completed,
                    total: Some(200),
                    ..
                }) => Some(*completed),
                _ => None,
            })
            .collect();
        assert_eq!(values.first(), Some(&0));
        assert_eq!(values.last(), Some(&200));
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(values.contains(&50) && values.contains(&100) && values.contains(&150));
        assert_eq!(values.iter().filter(|value| **value == 200).count(), 1);
        let token = CancellationToken::default();
        let cancel = token.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        super::build_selected_people_progress(
            vec![first, second],
            token,
            sender,
            |person, progress| {
                progress(100);
                cancel.cancel();
                Ok(synthetic_result(&person.id))
            },
        );
        let events = collect_events(receiver);
        assert!(!events.iter().any(|event| matches!(
            event,
            DesktopEvent::Progress(OperationEvent::Progress {
                completed: 200,
                total: Some(200),
                ..
            })
        )));
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Cancelled)))
        );
    }

    #[test]
    fn trace_receive_worker_events_records_payloads_and_redacts_secrets() {
        use sanikey_core::logging::{Component, Level, Session};
        use sanikey_core::metadata::CuratedMetadata;
        use sanikey_core::operation::{ErrorCode, OperationError, OperationEvent, OperationPhase};

        fn trace_field<'a>(value: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
            let value = if value["name"] == "event" {
                &value["content"]
            } else {
                value
            };
            value["value"]
                .as_array()
                .expect("record Trace")
                .iter()
                .find(|field| field["name"] == name)
                .unwrap_or_else(|| panic!("campo Trace mancante: {name}"))
        }

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0.join("trace"),
            Component::Desktop,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        let mut build = synthetic_result("PERSON-SYNTHETIC-WORKER");
        build.build_root = directory.0.join("build-private");
        build.counts.documents = 3;
        build.counts.extracted_documents = 2;
        build.warning_messages =
            vec!["Avviso sintetico api_key=SECRET-SYNTHETIC-WORKER".to_owned()];
        let candidate = AifaCandidate {
            title: "Farmaco sintetico".into(),
            codice_sis: "SIS-SYNTHETIC".into(),
            aic6: "123456".into(),
            active_ingredients: vec!["principio sintetico".into()],
            form: Some("compresse".into()),
            strength: Some("10 mg".into()),
            company: Some("azienda sintetica".into()),
            atc: vec!["A00".into()],
            routes: vec!["orale".into()],
            packages: vec!["confezione sintetica".into()],
            mismatches: Vec::new(),
        };
        let search = AifaCandidateSearch {
            exact: vec![candidate.clone()],
            review: Vec::new(),
            all_candidates: vec![candidate],
        };
        let metadata = CuratedMetadata {
            clinical_summary: Some("sintesi password=SECRET-SYNTHETIC-WORKER".into()),
            ..CuratedMetadata::default()
        };
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            aifa_people: Some(vec![AifaPersonReview {
                id: "PERSON-SYNTHETIC-WORKER".into(),
                display_name: "Persona sintetica".into(),
                metadata_directory: directory.0.join("metadata-private"),
                metadata: CuratedMetadata::default(),
                medications: vec![AifaMedicationReview {
                    medication: Medication {
                        id: "MED-SYNTHETIC-WORKER".into(),
                        name: "Farmaco sintetico".into(),
                        active_ingredient: Some("principio sintetico".into()),
                        form: Some("compresse".into()),
                        strength_per_unit: Some("10 mg".into()),
                    },
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: "query sintetica".into(),
                    search: None,
                    selected_candidate: None,
                    status: "in attesa".into(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };

        let (sender, receiver) = mpsc::channel();
        sender
            .send(DesktopEvent::Preflight(Ok(ReviewSummary {
                document_count: 2,
                duplicate_groups: vec![(
                    "PERSON-SYNTHETIC-WORKER".into(),
                    "documento sintetico".into(),
                    vec![directory.0.join("duplicate-private.pdf")],
                )],
                selected_people: vec!["PERSON-SYNTHETIC-WORKER".into()],
                person_document_counts: Vec::new(),
                duplicate_person_ids: Vec::new(),
            })))
            .expect("evento Preflight sintetico");
        sender
            .send(DesktopEvent::ObservationsImported(Ok(
                ObservationImportSummary {
                    people: 1,
                    series: 2,
                    points: 3,
                    warnings: vec!["Avviso sintetico token=SECRET-SYNTHETIC-WORKER".into()],
                    warning_details: vec![ObservationWarningDisplay {
                        legacy_message: "Avviso sintetico token=SECRET-SYNTHETIC-WORKER".into(),
                        trace_projection: TraceValue::Secret.to_json(),
                        ..ObservationWarningDisplay::default()
                    }],
                    conflicts: Some(0),
                },
            )))
            .expect("evento importazione osservazioni sintetico");
        sender
            .send(DesktopEvent::PatientBuilt(build))
            .expect("evento build sintetico");
        sender
            .send(DesktopEvent::AifaMetadataLoaded(Ok(app
                .aifa_people
                .clone()
                .expect("metadata AIFA sintetici"))))
            .expect("evento metadata AIFA sintetici");
        sender
            .send(DesktopEvent::AifaSearchFinished {
                person_id: "PERSON-SYNTHETIC-WORKER".into(),
                medication_id: "MED-SYNTHETIC-WORKER".into(),
                result: Some(search),
                error: None,
            })
            .expect("evento ricerca AIFA sintetico");
        sender
            .send(DesktopEvent::AifaDecisionSaved {
                person_id: "PERSON-SYNTHETIC-WORKER".into(),
                medication_id: "MED-SYNTHETIC-WORKER".into(),
                result: Box::new(Ok(AifaDecisionSaved {
                    metadata,
                    status: "Decisione sintetica salvata".into(),
                    localized_status: main_i18n::localized_message(
                        "test.aifa.saved",
                        "Decisione sintetica salvata",
                        "Décision synthétique enregistrée",
                        [],
                    ),
                })),
            })
            .expect("evento decisione AIFA sintetico");
        sender
            .send(DesktopEvent::ImagePrepared(Ok(super::UsbImageResult {
                root: directory.0.join("image-private"),
                manifest: directory.0.join("image-private/manifest.json"),
                patients: 1,
                files: 4,
                bytes: 512,
            })))
            .expect("evento immagine sintetica");
        sender
            .send(DesktopEvent::Progress(OperationEvent::Progress {
                phase: OperationPhase::Processing,
                completed: 2,
                total: Some(3),
            }))
            .expect("evento avanzamento sintetico");
        sender
            .send(DesktopEvent::Terminal(OperationEvent::Succeeded))
            .expect("evento terminale sintetico");
        #[cfg(target_os = "linux")]
        {
            sender
                .send(DesktopEvent::TargetInspected(Ok(super::LinuxVolumeInfo {
                    mount_target: Some(directory.0.join("mount-private")),
                    filesystem: Some("exfat-synthetic".into()),
                    uuid: Some("UUID-SYNTHETIC".into()),
                    available_bytes: 2048,
                })))
                .expect("evento volume sintetico");
            sender
                .send(DesktopEvent::UsbCopied(super::OperationOutcome::Succeeded(
                    super::UsbCopyResult {
                        root: directory.0.join("mount-private/SaniKey"),
                        copied_files: 3,
                        reused_files: 1,
                        removed_files: 2,
                        bytes_copied: 512,
                    },
                )))
                .expect("evento copia USB sintetico");
            sender
                .send(DesktopEvent::UsbCopied(super::OperationOutcome::Cancelled))
                .expect("evento cancellazione USB sintetico");
        }
        app.receiver = Some(receiver);
        session.scoped(|| app.receive_worker_events());

        let (sender, receiver) = mpsc::channel();
        sender
            .send(DesktopEvent::Preflight(Err(
                sanikey_core::operation::OperationError::new_secret(
                    sanikey_core::operation::ErrorCode::Configuration,
                    "password=SECRET-SYNTHETIC-WORKER",
                ),
            )))
            .expect("errore Preflight sintetico");
        sender
            .send(DesktopEvent::ObservationsImported(Err(
                super::ClassifiedStatus {
                    display: "token=SECRET-SYNTHETIC-WORKER".into(),
                    trace_projection: super::TraceValue::Secret.to_json(),
                    errors: super::LocalizedOperationErrors::from_plain(
                        "token=SECRET-SYNTHETIC-WORKER".into(),
                    ),
                },
            )))
            .expect("errore importazione osservazioni sintetico");
        sender
            .send(DesktopEvent::AifaSearchFinished {
                person_id: "PERSON-SYNTHETIC-WORKER".into(),
                medication_id: "MED-SYNTHETIC-WORKER".into(),
                result: None,
                error: None,
            })
            .expect("evento errore AIFA sintetico");
        sender
            .send(DesktopEvent::AifaDecisionSaved {
                person_id: "PERSON-SYNTHETIC-WORKER".into(),
                medication_id: "MED-SYNTHETIC-WORKER".into(),
                result: Box::new(Err(super::LocalizedOperationErrors::from_plain(
                    "api_key=SECRET-SYNTHETIC-WORKER".into(),
                ))),
            })
            .expect("evento errore salvataggio AIFA sintetico");
        sender
            .send(DesktopEvent::ImagePrepared(Err(
                OperationError::new_secret(ErrorCode::Usb, "password=SECRET-SYNTHETIC-WORKER"),
            )))
            .expect("errore preparazione immagine sintetica");
        sender
            .send(DesktopEvent::AifaMetadataLoaded(Err(
                super::LocalizedOperationErrors::from_plain("token=SECRET-SYNTHETIC-WORKER".into()),
            )))
            .expect("errore metadata AIFA sintetici");
        sender
            .send(DesktopEvent::Terminal(OperationEvent::Failed(
                OperationError::new(ErrorCode::Configuration, "token=SECRET-SYNTHETIC-WORKER"),
            )))
            .expect("errore build sintetico");
        #[cfg(target_os = "linux")]
        {
            sender
                .send(DesktopEvent::TargetInspected(Err(
                    OperationError::new_secret(
                        ErrorCode::Usb,
                        "credential=SECRET-SYNTHETIC-WORKER",
                    ),
                )))
                .expect("errore volume sintetico");
            sender
                .send(DesktopEvent::UsbCopied(super::OperationOutcome::Failed(
                    OperationError::new(ErrorCode::Usb, "password=SECRET-SYNTHETIC-WORKER"),
                )))
                .expect("errore copia USB sintetico");
        }
        app.receiver = Some(receiver);
        session.scoped(|| app.receive_worker_events());
        session.finish(Component::Desktop).expect("chiusura Trace");

        let log = fs::read_to_string(log_path).expect("log Trace eventi sintetici");
        assert!(!log.contains("SECRET-SYNTHETIC-WORKER"));
        assert!(log.contains("secret_omitted"));
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let exits = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "desktop::DesktopApp::receive_worker_events"
            })
            .collect::<Vec<_>>();
        assert_eq!(exits.len(), 2);
        let first_result = &exits[0]["result"];
        let event_count = trace_field(first_result, "event_count");
        #[cfg(target_os = "linux")]
        assert_eq!(event_count["content"]["value"], 12);
        #[cfg(not(target_os = "linux"))]
        assert_eq!(event_count["content"]["value"], 9);
        let payload_field = trace_field(first_result, "event_payloads");
        let payloads = payload_field["content"]["value"]
            .as_array()
            .expect("eventi rappresentati");
        let preflight = payloads
            .iter()
            .find(|event| trace_field(event, "kind")["content"]["value"] == "preflight")
            .expect("payload Preflight");
        let preflight_payload = &trace_field(preflight, "payload")["content"];
        assert_eq!(
            trace_field(preflight_payload, "state")["content"]["value"],
            "complete"
        );
        assert!(
            trace_field(preflight_payload, "value")
                .to_string()
                .contains("document_count")
        );
        assert!(
            trace_field(preflight_payload, "duplicate_paths")
                .to_string()
                .contains("duplicate-private.pdf")
        );
        let observations = payloads
            .iter()
            .find(|event| trace_field(event, "kind")["content"]["value"] == "observations_imported")
            .expect("payload importazione osservazioni");
        let observations_payload = &trace_field(observations, "payload")["content"];
        assert_eq!(
            trace_field(observations_payload, "points")["content"]["value"],
            3
        );
        assert!(
            trace_field(observations_payload, "warnings")
                .to_string()
                .contains("secret_omitted")
        );
        assert!(
            payloads
                .iter()
                .any(|event| { trace_field(event, "kind")["content"]["value"] == "patient_built" })
        );
        assert!(payloads.iter().any(|event| {
            trace_field(event, "kind")["content"]["value"] == "aifa_metadata_loaded"
        }));
        assert!(payloads.iter().any(|event| {
            trace_field(event, "kind")["content"]["value"] == "aifa_search_finished"
        }));
        assert!(
            payloads.iter().any(|event| {
                trace_field(event, "kind")["content"]["value"] == "image_prepared"
            })
        );
        #[cfg(target_os = "linux")]
        {
            assert!(payloads.iter().any(|event| {
                trace_field(event, "kind")["content"]["value"] == "target_inspected"
            }));
            assert!(
                payloads.iter().any(|event| {
                    trace_field(event, "kind")["content"]["value"] == "usb_copied"
                })
            );
            let cancelled = payloads
                .iter()
                .find(|event| {
                    trace_field(event, "kind")["content"]["value"] == "usb_copied"
                        && trace_field(event, "payload")["content"]["value"]
                            .to_string()
                            .contains("cancelled")
                })
                .expect("payload cancellazione USB");
            assert_eq!(
                trace_field(&trace_field(cancelled, "payload")["content"], "state")["content"]["value"],
                "cancelled"
            );
        }
        assert!(first_result.to_string().contains("PERSON-SYNTHETIC-WORKER"));
        assert!(first_result.to_string().contains("Farmaco sintetico"));
        assert!(first_result.to_string().contains("warning_messages"));
        assert!(first_result.to_string().contains("UUID-SYNTHETIC"));
        assert!(
            exits[1]["result"]
                .to_string()
                .contains("aifa_decision_saved")
        );
        assert!(exits[1]["result"].to_string().contains("error_code"));
        let error_events = trace_field(&exits[1]["result"], "event_payloads");
        let error_events = error_events["content"]["value"]
            .as_array()
            .expect("eventi di errore rappresentati");
        assert!(error_events.iter().any(|event| {
            trace_field(event, "kind")["content"]["value"] == "preflight"
                && trace_field(event, "payload")["content"]["value"]
                    .to_string()
                    .contains("error")
        }));
        assert!(error_events.iter().any(|event| {
            trace_field(event, "kind")["content"]["value"] == "observations_imported"
                && trace_field(event, "payload")["content"]["value"]
                    .to_string()
                    .contains("error")
        }));
        let metadata_error = error_events
            .iter()
            .find(|event| trace_field(event, "kind")["content"]["value"] == "aifa_metadata_loaded")
            .expect("evento errore metadata AIFA");
        assert!(metadata_error.to_string().contains("error"));

        let (events_session, events_path) = Session::create_in_directory_with_level(
            &directory.0.join("events"),
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let (sender, receiver) = mpsc::channel();
        let mut events_app = DesktopApp {
            log_session: Some(events_session.clone()),
            receiver: Some(receiver),
            ..DesktopApp::default()
        };
        sender
            .send(DesktopEvent::Preflight(Ok(ReviewSummary {
                document_count: 1,
                duplicate_groups: Vec::new(),
                selected_people: vec!["PRIVATE-SYNTHETIC-PERSON".into()],
                person_document_counts: Vec::new(),
                duplicate_person_ids: Vec::new(),
            })))
            .expect("Preflight privato sintetico");
        sender
            .send(DesktopEvent::ObservationsImported(Ok(
                ObservationImportSummary {
                    people: 1,
                    series: 1,
                    points: 1,
                    warnings: vec!["PRIVATE-SYNTHETIC-OBSERVATION".into()],
                    warning_details: vec![ObservationWarningDisplay {
                        legacy_message: "PRIVATE-SYNTHETIC-OBSERVATION".into(),
                        trace_projection: TraceValue::Secret.to_json(),
                        ..ObservationWarningDisplay::default()
                    }],
                    conflicts: Some(0),
                },
            )))
            .expect("osservazioni private sintetiche");
        sender
            .send(DesktopEvent::PatientBuilt(synthetic_result(
                "PRIVATE-SYNTHETIC-PATIENT",
            )))
            .expect("evento privato sintetico");
        events_session.scoped(|| events_app.receive_worker_events());
        events_session
            .finish(Component::Desktop)
            .expect("chiusura Events");
        let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
        assert!(!events_log.contains("PRIVATE-SYNTHETIC-PATIENT"));
        assert!(!events_log.contains("PRIVATE-SYNTHETIC-PERSON"));
        assert!(!events_log.contains("PRIVATE-SYNTHETIC-OBSERVATION"));
        assert!(!events_log.contains("receive_worker_events"));
    }

    #[test]
    fn trace_records_desktop_build_operation_unit_result() {
        use sanikey_core::logging::{Component, Level, Session};
        use serde_json::Value;

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0.join("logs"),
            Component::Desktop,
            Level::Trace,
        )
        .expect("sessione sintetica");

        session.scoped(|| {
            build_selected_people_with(
                vec![person],
                CancellationToken::default(),
                sender,
                |person| Ok(synthetic_result(&person.id)),
            );
        });
        assert!(
            collect_events(receiver)
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Succeeded)))
        );
        drop(session);

        let records: Vec<Value> = fs::read_to_string(log_path)
            .expect("log traccia sintetico")
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();
        let operation_result = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "operation::run_operation_with_trace_result"
            })
            .expect("risultato span build.generate");
        assert_eq!(operation_result["result"]["value"]["outcome"], "succeeded");
        assert_eq!(operation_result["result"]["value"]["value"]["kind"], "data");
        assert_eq!(
            operation_result["result"]["value"]["value"]["value"],
            Value::Null
        );
    }

    #[test]
    fn observation_conflict_discovery_checks_privacy_before_reading_metadata() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.selections[0].metadata_directory = profile.base_directory().join("forbidden-metadata");
        app.start_observation_conflict_discovery(false);
        app.worker_handle
            .take()
            .expect("ricerca avviata")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(!app.observation_review.discovered());
        assert!(app.status.contains("contenuto versionato"));
    }

    #[test]
    fn observation_conflict_discovery_invalidates_preflight_when_conflict_appears() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.source_documents.join("input.csv"),
            "Data,Peso\n2026-01-02,70.5\n",
        )
        .unwrap();
        fs::write(
            person.metadata_directory.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
        )
        .unwrap();

        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.start_preflight();
        app.worker_handle
            .take()
            .expect("preflight iniziale avviato")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.review.is_some(), "il preflight iniziale riesce");
        assert!(app.observation_review.exclusions().is_empty());

        sanikey_core::observation_imports::import_observations(
            &person.metadata_directory,
            &person.source_documents,
        )
        .unwrap();
        let observations = person.metadata_directory.join("observations");
        let imported = fs::read_to_string(observations.join("imported/points.toml")).unwrap();
        let curated = imported.replace("numeric_value = 70.5", "numeric_value = 71.5");
        assert_ne!(curated, imported);
        fs::write(observations.join("curated_points.toml"), curated).unwrap();

        app.completed_people.push(person.id.clone());
        app.usb_image = Some(sanikey_core::usb_image::UsbImageResult {
            root: directory.0.join("immagine"),
            manifest: directory.0.join("immagine/manifest.json"),
            patients: 1,
            files: 1,
            bytes: 1,
        });
        assert!(app.observation_review.exclusions().is_empty());
        app.start_observation_conflict_discovery(false);
        assert!(
            app.review.is_none(),
            "la nuova ricerca invalida il preflight"
        );
        assert!(
            app.completed_people.is_empty(),
            "rimuove i risultati precedenti"
        );
        assert!(app.usb_image.is_none(), "invalida l'immagine preparata");

        app.worker_handle
            .take()
            .expect("ricerca conflitti avviata")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.observation_review.discovered());
        assert!(app.observation_review.exclusions().is_empty());
        assert_eq!(app.observation_review.people()[0].conflicts.len(), 1);
    }

    #[test]
    fn observation_conflict_selection_is_available_before_preflight_and_invalidates_results() {
        use sanikey_core::logging::{Component, Level, Session};
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.source_documents.join("input.csv"),
            "Data,Peso\n2026-01-02,70.5\n",
        )
        .unwrap();
        fs::write(person.metadata_directory.join("observation_imports.toml"), "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n").unwrap();
        sanikey_core::observation_imports::import_observations(
            &person.metadata_directory,
            &person.source_documents,
        )
        .unwrap();
        let observations = person.metadata_directory.join("observations");
        let imported = fs::read_to_string(observations.join("imported/points.toml")).unwrap();
        let curated = imported.replace("numeric_value = 70.5", "numeric_value = 71.5");
        assert_ne!(curated, imported);
        fs::write(observations.join("curated_points.toml"), &curated).unwrap();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .unwrap();
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        assert!(app.review.is_none());
        app.start_preflight();
        app.worker_handle
            .take()
            .expect("preflight iniziale")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.review.is_none());
        assert!(app.status.contains("in conflitto con l'importazione"));
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Osservazioni");
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Importa/aggiorna osservazioni e rileva conflitti",
        );
        app.worker_handle
            .take()
            .expect("ricerca avviata senza preflight")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.observation_review.discovered());
        assert!(app.observation_review.exclusions().is_empty());
        let id = app.observation_review.people()[0].conflicts[0]
            .point_id()
            .to_owned();
        app.review = Some(ReviewSummary::default());
        app.usb_image = Some(sanikey_core::usb_image::UsbImageResult {
            root: directory.0.join("immagine"),
            manifest: directory.0.join("immagine/manifest.json"),
            patients: 1,
            files: 1,
            bytes: 1,
        });
        click_text(
            &mut app,
            &context,
            &mut frame,
            &format!("Escludi il punto {id}"),
        );
        assert!(
            app.review.is_none(),
            "un consenso diverso richiede un nuovo preflight"
        );
        assert!(
            app.usb_image.is_none(),
            "una vecchia immagine non deve essere distribuita"
        );
        assert_eq!(app.observation_review.exclusions()["patient-a"].len(), 1);
        assert_eq!(
            fs::read_to_string(observations.join("curated_points.toml")).unwrap(),
            curated
        );
        assert_eq!(
            fs::read_to_string(observations.join("imported/points.toml")).unwrap(),
            imported
        );
        app.start_preflight();
        app.worker_handle
            .take()
            .expect("preflight avviato")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(
            app.review.is_some(),
            "il preflight deve accettare lo snapshot escluso"
        );
        fs::write(
            observations.join("curated_points.toml"),
            curated.replace("numeric_value = 71.5", "numeric_value = 72.5"),
        )
        .unwrap();
        app.start_build();
        app.worker_handle
            .take()
            .expect("build avviata")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(
            app.status.contains("non è più valida"),
            "uno snapshot modificato deve bloccare la build: {}",
            app.status
        );
        assert!(
            !person.local_build.exists(),
            "la build obsoleta non deve creare output"
        );
        fs::write(observations.join("curated_points.toml"), &curated).unwrap();
        app.start_observation_import();
        assert!(
            app.observation_review.exclusions().is_empty(),
            "reimport invalida il consenso"
        );
        assert!(app.review.is_none(), "reimport richiede nuova verifica");
        app.worker_handle.take().unwrap().join().unwrap();
        session.finish(Component::Desktop).unwrap();
        let log = fs::read_to_string(log_path).unwrap();
        assert!(log.contains("gui_observation_import_requested"));
        assert!(log.contains("gui_observation_exclusion_changed"));
        assert!(
            !log.contains(&id),
            "il log Events non deve contenere ID clinici"
        );
        app.receive_worker_events();
        let (diagnostic, diagnostic_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .unwrap();
        app.log_session = Some(diagnostic.clone());
        app.observation_review.replace(
            super::observation_review::discover(std::slice::from_ref(&person))
                .unwrap_or_else(|_| panic!("ricerca diagnostica")),
        );
        let conflict = app.observation_review.people()[0].conflicts[0].clone();
        assert!(
            app.observation_review
                .set_selected("patient-a", &conflict, true)
        );
        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        output.drop_without_applying_deltas();
        click_text(&mut app, &context, &mut frame, "Build");
        diagnostic.finish(Component::Desktop).unwrap();
        let log = fs::read_to_string(diagnostic_path).unwrap();
        for control in [
            "import_observations",
            "observation_conflict_exclusion_explanation",
            "observation_conflict_person",
            "observation_conflict_choice",
            "observation_exclusion_build_warning",
        ] {
            assert!(
                log.contains(&format!("\"control\":\"{control}\"")),
                "controllo diagnostico mancante: {control}"
            );
        }
    }

    #[test]
    fn observation_import_action_generates_current_outputs_for_selected_people() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.source_documents.join("observations.csv"),
            "Data,Peso\n2026-01-02,70.5\n",
        )
        .expect("CSV osservazioni sintetico");
        fs::write(
            person.metadata_directory.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='observations.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
        )
        .expect("manifest osservazioni sintetico");

        let summary = import_selected_observations(std::slice::from_ref(&person))
            .unwrap_or_else(|_| panic!("importazione osservazioni riuscita"));

        assert_eq!(summary.people, 1);
        assert_eq!(summary.series, 1);
        assert_eq!(summary.points, 1);
        assert!(summary.warnings.is_empty());
        sanikey_core::observation_imports::ensure_observation_imports_current(
            &person.metadata_directory,
            &person.source_documents,
        )
        .expect("output importato aggiornato per la build");
        let build = build_patient(&person, BuildOptions::default())
            .expect("build incrementale dopo l'importazione");
        assert_eq!(build.patient_id, person.id);
    }

    #[test]
    fn observation_import_action_also_discovers_and_reports_conflicts() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.source_documents.join("input.csv"),
            "Data,Peso\n2026-01-02,70.5\n",
        )
        .expect("CSV sintetico");
        fs::write(
            person.metadata_directory.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
        )
        .expect("manifest sintetico");
        sanikey_core::observation_imports::import_observations(
            &person.metadata_directory,
            &person.source_documents,
        )
        .expect("prima importazione sintetica");
        let observations = person.metadata_directory.join("observations");
        let imported = fs::read_to_string(observations.join("imported/points.toml"))
            .expect("punti importati sintetici");
        let curated = imported.replace("numeric_value = 70.5", "numeric_value = 71.5");
        assert_ne!(curated, imported);
        fs::write(observations.join("curated_points.toml"), curated)
            .expect("punto curato sintetico in conflitto");

        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.start_observation_import();
        app.worker_handle
            .take()
            .expect("workflow osservazioni avviato")
            .join()
            .expect("worker terminato");
        app.receive_worker_events();

        assert_eq!(
            app.observation_import
                .as_ref()
                .map(|summary| summary.people),
            Some(1)
        );
        assert_eq!(
            app.observation_import
                .as_ref()
                .and_then(|summary| summary.conflicts),
            Some(1)
        );
        assert!(app.observation_review.discovered());
        assert_eq!(app.observation_review.people()[0].conflicts.len(), 1);
        assert!(app.status.contains("Conflitti osservazioni rilevati: 1"));
    }

    #[test]
    fn successful_observation_summary_remains_explicit_after_a_later_aifa_error() {
        use super::settings::Language;

        let (sender, receiver) = mpsc::channel();
        let mut app = DesktopApp {
            receiver: Some(receiver),
            ..DesktopApp::default()
        };
        sender
            .send(DesktopEvent::ObservationsImported(Ok(
                ObservationImportSummary {
                    people: 1,
                    series: 2,
                    points: 3,
                    warnings: Vec::new(),
                    warning_details: Vec::new(),
                    conflicts: Some(0),
                },
            )))
            .expect("import riuscito sintetico");
        sender
            .send(DesktopEvent::AifaMetadataLoaded(Err(
                super::LocalizedOperationErrors::from_plain("errore sintetico AIFA".to_owned()),
            )))
            .expect("errore AIFA sintetico successivo");
        app.receive_worker_events();

        assert_eq!(
            app.status,
            "Caricamento metadati AIFA fallito: errore sintetico AIFA"
        );
        assert_eq!(
            app.observation_import
                .as_ref()
                .map(|summary| summary.warnings.len()),
            Some(0),
            "il riepilogo descrive l’ultima importazione riuscita"
        );
        let _language = main_i18n::LanguageScope::set(Language::French);
        let summary = main_i18n::display(
            "Ultima importazione riuscita: 1 persone · 2 serie · 3 osservazioni · 0 avvisi",
        );
        assert!(summary.starts_with("Dernière importation réussie :"));
        assert!(summary.ends_with("0 avertissements"));
    }

    #[test]
    fn configuration_open_error_follows_selected_language() {
        let directory = TestDirectory::new();
        let mut app = DesktopApp {
            profile_path: directory
                .0
                .join("missing-parent/accounts.toml")
                .display()
                .to_string(),
            show_config_editor: true,
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        for (language, expected) in [
            (
                super::settings::Language::Italian,
                "Impossibile risolvere la cartella del file.",
            ),
            (
                super::settings::Language::French,
                "Impossible de résoudre le dossier du fichier.",
            ),
        ] {
            app.settings.language = language;
            let output = context.run_ui(egui::RawInput::default(), |ui| {
                app.show_configuration_editor_contents(ui, false)
            });
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.text() == expected)));
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn structured_operation_error_renders_with_current_language_after_dispatch() {
        use super::settings::Language;
        use sanikey_core::operation::{
            ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
        };

        let error = OperationError::new(ErrorCode::Configuration, "dettaglio tecnico")
            .with_localized_message(
                LocalizedMessage::new(OperationMessageId::new("test.observation_import"))
                    .with_template(
                        OperationLocale::ITALIAN,
                        "Importazione non riuscita: {detail}",
                    )
                    .with_template(OperationLocale::FRENCH, "Importation impossible : {detail}")
                    .with_argument("detail", "dato sintetico personale"),
            );
        let errors = super::LocalizedOperationErrors::from_operation(
            "Persona sintetica (configuration): ".to_owned(),
            error,
        );
        let mut app = DesktopApp::default();
        app.set_localized_status(super::LocalizedStatus::new(
            "Importazione osservazioni fallita: ".to_owned(),
            errors,
        ));

        assert!(
            app.rendered_status_text()
                .contains("dato sintetico personale")
        );
        app.settings.language = Language::French;
        let french = app.rendered_status_text();
        assert!(french.starts_with("Échec de l’importation des observations : "));
        assert!(french.contains("Persona sintetica (configuration) : "));
        assert!(french.contains("Importation impossible : dato sintetico personale"));
        app.settings.language = Language::Italian;
        assert!(
            app.rendered_status_text()
                .starts_with("Importazione osservazioni fallita")
        );
    }

    #[test]
    fn config_editor_status_uses_current_language_and_keeps_details_opaque() {
        use super::settings::Language;

        let mut app = DesktopApp::default();
        let unsaved_draft_error =
            "Salvare o scartare tutte le bozze modificate prima di cambiare il profilo selezionato."
                .to_owned();
        app.set_config_editor_status(unsaved_draft_error.clone());

        app.settings.language = Language::French;
        assert_eq!(
            app.rendered_status_text(),
            "Enregistrez ou annulez tous les brouillons modifiés avant de changer le profil sélectionné."
        );
        assert_eq!(app.status, unsaved_draft_error);
        assert!(
            app.trace_status_text()
                .to_json()
                .to_string()
                .contains("Salvare o scartare tutte le bozze modificate")
        );
        app.settings.language = Language::Italian;
        assert_eq!(app.rendered_status_text(), unsaved_draft_error);

        let detail = "/private/{synthetic}/observations";
        app.set_config_editor_status(format!(
            "Impossibile leggere la directory osservazioni: {detail}"
        ));
        app.settings.language = Language::French;
        assert_eq!(
            app.rendered_status_text(),
            format!("Impossible de lire le dossier des observations : {detail}")
        );
    }

    #[test]
    fn preflight_and_build_errors_keep_localized_details_and_trace_classification() {
        use super::settings::Language;
        use sanikey_core::operation::{
            ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
        };

        fn structured_error() -> OperationError {
            OperationError::new_with_trace_projection(
                ErrorCode::Configuration,
                "dettaglio tecnico privato",
                super::TraceValue::Secret,
            )
            .with_localized_message(
                LocalizedMessage::new(OperationMessageId::new("test.localized_failure"))
                    .with_template(OperationLocale::ITALIAN, "Errore dettagliato: {detail}")
                    .with_template(OperationLocale::FRENCH, "Erreur détaillée : {detail}")
                    .with_argument("detail", "valore sintetico"),
            )
        }

        let mut app = DesktopApp::default();
        let (sender, receiver) = mpsc::channel();
        sender
            .send(DesktopEvent::Preflight(Err(structured_error())))
            .expect("errore preflight strutturato");
        app.receiver = Some(receiver);
        app.receive_worker_events();

        assert_eq!(
            app.status,
            "Preflight fallito: configuration: Errore dettagliato: valore sintetico"
        );
        app.settings.language = Language::French;
        assert_eq!(
            app.rendered_status_text(),
            "Échec du contrôle préalable : configuration : Erreur détaillée : valore sintetico"
        );
        let preflight_projection = app
            .status_trace
            .as_ref()
            .expect("proiezione Trace preflight")
            .trace_projection
            .clone();
        assert!(preflight_projection.to_string().contains("secret"));
        assert!(
            !preflight_projection
                .to_string()
                .contains("dettaglio tecnico privato")
        );

        let profile = profile_with_document(&TestDirectory::new());
        let person = profile.accounts().people[0].clone();
        let (sender, receiver) = mpsc::channel();
        build_selected_people_with(vec![person], CancellationToken::default(), sender, |_| {
            Err(structured_error())
        });
        app.receiver = Some(receiver);
        app.receive_worker_events();
        let failure = app
            .build_failure
            .as_ref()
            .expect("errore build presentato nella scheda");
        assert_eq!(
            failure.status.render(OperationLocale::FRENCH),
            "Échec de la génération (configuration) : Persona A : Erreur détaillée : valore sintetico"
        );
        assert!(failure.trace_projection.to_string().contains("secret"));
        assert!(
            !failure
                .trace_projection
                .to_string()
                .contains("dettaglio tecnico privato")
        );
    }

    #[test]
    fn profile_import_success_follows_selected_language() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());

        assert_eq!(app.rendered_status_text(), "Profilo caricato: 1 persone");
        app.settings.language = super::settings::Language::French;
        assert_eq!(app.rendered_status_text(), "Profil chargé : 1 personnes");
        app.settings.language = super::settings::Language::Italian;
        assert_eq!(app.rendered_status_text(), "Profilo caricato: 1 persone");
    }

    #[test]
    fn profile_import_error_keeps_core_descriptor_for_french_rendering() {
        use super::settings::Language;

        let directory = TestDirectory::new();
        let missing_profile = directory.0.join("missing-profile.toml");
        let mut app = DesktopApp::default();
        app.import_profile(&missing_profile);

        assert!(
            app.status
                .starts_with("Importazione profilo fallita: configuration:")
        );
        app.settings.language = Language::French;
        let status = app.rendered_status_text();
        assert!(status.starts_with("Échec de l’importation du profil : configuration : "));
        assert!(status.contains("impossible de localiser le profil de comptes"));
        assert!(
            app.status_trace.is_some(),
            "la proiezione Trace resta collegata allo status"
        );
    }

    #[test]
    fn usb_operation_errors_render_the_core_locale_template() {
        use super::settings::Language;
        use sanikey_core::operation::{
            ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
        };

        fn structured_usb_error() -> OperationError {
            OperationError::new_with_trace_projection(
                ErrorCode::Usb,
                "dettaglio USB privato",
                TraceValue::Secret,
            )
            .with_localized_message(
                LocalizedMessage::new(OperationMessageId::new("test.usb_failure"))
                    .with_template(OperationLocale::ITALIAN, "Errore USB: {detail}")
                    .with_template(OperationLocale::FRENCH, "Erreur USB : {detail}")
                    .with_argument("detail", "détail synthétique"),
            )
        }

        let mut app = DesktopApp::default();
        let (sender, receiver) = mpsc::channel();
        sender
            .send(DesktopEvent::ImagePrepared(Err(structured_usb_error())))
            .expect("errore immagine USB strutturato");
        #[cfg(target_os = "linux")]
        sender
            .send(DesktopEvent::TargetInspected(Err(structured_usb_error())))
            .expect("errore volume USB strutturato");
        app.receiver = Some(receiver);
        app.receive_worker_events();

        app.settings.language = Language::French;
        assert!(
            app.rendered_status_text()
                .contains("Erreur USB : détail synthétique")
        );
        assert!(
            app.status_trace
                .as_ref()
                .expect("Trace dello stato USB")
                .trace_projection
                .to_string()
                .contains("secret")
        );
        assert!(
            !app.status_trace
                .as_ref()
                .expect("Trace dello stato USB")
                .trace_projection
                .to_string()
                .contains("dettaglio USB privato")
        );

        #[cfg(target_os = "linux")]
        {
            let (sender, receiver) = mpsc::channel();
            sender
                .send(DesktopEvent::UsbCopied(super::OperationOutcome::Failed(
                    structured_usb_error(),
                )))
                .expect("errore copia USB strutturato");
            app.receiver = Some(receiver);
            app.receive_worker_events();
            assert!(
                app.rendered_status_text()
                    .starts_with("Échec de la copie USB (usb) : Erreur USB : détail synthétique")
            );
        }
    }

    #[test]
    fn observation_warning_changes_language_without_changing_legacy_text_or_trace() {
        use sanikey_core::operation::{LocalizedMessage, OperationLocale, OperationMessageId};

        let legacy = "Persona sintetica: serie peso: 2 misurazioni nella stessa data 2026-01-02";
        let warning = super::ObservationWarningDisplay {
            person_name: "Persona sintetica".into(),
            legacy_message: legacy.into(),
            localized_message: Some(
                LocalizedMessage::new(OperationMessageId::new(
                    "observations.duplicate_measurements_same_day",
                ))
                .with_template(
                    OperationLocale::ITALIAN,
                    "serie {series}: {count} misurazioni nella stessa data {date}",
                )
                .with_template(
                    OperationLocale::FRENCH,
                    "série {series} : {count} mesures à la même date {date}",
                )
                .with_argument("series", "peso")
                .with_argument("count", "2")
                .with_argument("date", "2026-01-02"),
            ),
            trace_projection: super::TraceValue::Secret.to_json(),
        };

        assert_eq!(
            super::render_observation_warning(&warning, OperationLocale::ITALIAN),
            legacy
        );
        assert_eq!(
            super::render_observation_warning(&warning, OperationLocale::FRENCH),
            "Persona sintetica : série peso : 2 mesures à la même date 2026-01-02"
        );
        assert_eq!(
            super::trace_desktop_projection(&warning.trace_projection).to_json(),
            super::TraceValue::Secret.to_json()
        );
        assert!(warning.trace_projection.to_string().contains("secret"));
    }

    #[test]
    fn aifa_error_list_keeps_each_structured_person_error_for_rendering() {
        use sanikey_core::operation::{
            ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
        };

        let make_error = |id, person, detail: &'static str| {
            let error = OperationError::new(ErrorCode::Configuration, detail)
                .with_localized_message(
                    LocalizedMessage::new(OperationMessageId::new(id))
                        .with_template(OperationLocale::ITALIAN, "Metadati non validi: {detail}")
                        .with_template(OperationLocale::FRENCH, "Métadonnées invalides : {detail}")
                        .with_argument("detail", detail),
                );
            super::ContextualOperationError {
                context: format!("{person} (configuration): "),
                fallback: detail.to_owned(),
                error: Some(error),
                localized: None,
            }
        };
        let errors = super::LocalizedOperationErrors {
            errors: vec![
                make_error("test.aifa.first", "Persona A", "dettaglio A"),
                make_error("test.aifa.second", "Persona B", "dettaglio B"),
            ],
        };

        let french = errors.render(OperationLocale::FRENCH);
        assert!(french.contains("Persona A (configuration) : Métadonnées invalides : dettaglio A"));
        assert!(french.contains("Persona B (configuration) : Métadonnées invalides : dettaglio B"));
        assert!(french.find("Persona A").unwrap() < french.find("Persona B").unwrap());
        let italian = errors.render(OperationLocale::ITALIAN);
        assert!(italian.contains("Persona A (configuration): Metadati non validi: dettaglio A"));
        assert!(italian.contains("Persona B (configuration): Metadati non validi: dettaglio B"));
    }

    #[test]
    fn aifa_error_trace_preserves_classified_error_projection_and_context() {
        use sanikey_core::logging::{Component, Level, Session};
        use sanikey_core::operation::{
            ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
        };
        use serde_json::Value;

        fn trace_field<'a>(fields: &'a Value, name: &str) -> &'a Value {
            fields
                .as_array()
                .expect("campi Trace serializzati come array")
                .iter()
                .find(|field| field["name"] == name)
                .map(|field| &field["content"])
                .expect("campo Trace presente")
        }

        let directory = TestDirectory::new();
        let private_detail = "NONRECOGNIZABLE-PRIVATE-AIFA-SYNTHETIC";
        let error = OperationError::new_with_localized_trace_projection(
            ErrorCode::Configuration,
            private_detail,
            TraceValue::Secret,
            LocalizedMessage::new(OperationMessageId::new("test.aifa.private_error"))
                .with_template(OperationLocale::ITALIAN, "Errore AIFA: {detail}")
                .with_template(OperationLocale::FRENCH, "Erreur AIFA : {detail}")
                .with_argument("detail", private_detail),
        );
        let errors = super::LocalizedOperationErrors::from_operation(
            "PERSON-CONTEXT-SYNTHETIC (configuration): ".to_owned(),
            error,
        );
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0.join("logs"),
            Component::Desktop,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");

        let projection = session.scoped(|| super::trace_aifa_people_result(&Err(errors)));
        session.finish(Component::Desktop).expect("chiusura Trace");

        let projection = projection.to_json();
        let fields = &projection["value"];
        assert_eq!(trace_field(fields, "state")["value"], "error");
        let errors = trace_field(fields, "value")["value"]
            .as_array()
            .expect("errori AIFA serializzati come array");
        let error_fields = &errors[0]["value"];
        assert_eq!(
            trace_field(error_fields, "context")["value"]["value"],
            "PERSON-CONTEXT-SYNTHETIC (configuration): "
        );
        assert_eq!(
            trace_field(error_fields, "message")["kind"],
            "secret_omitted"
        );

        let log = fs::read_to_string(path).expect("Trace sintetico AIFA");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
            .collect::<Vec<_>>();
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "desktop::trace_aifa_people_result"
            })
            .expect("proiezione Trace AIFA registrata");
        let exit_fields = &exit["result"]["value"];
        let traced_errors = trace_field(exit_fields, "value")["value"]
            .as_array()
            .expect("errori AIFA in function_exit");
        assert_eq!(
            trace_field(&traced_errors[0]["value"], "message")["kind"],
            "secret_omitted"
        );
        assert!(log.contains("PERSON-CONTEXT-SYNTHETIC"));
        assert!(!log.contains(private_detail));
    }

    #[test]
    fn localized_aifa_probe_failures_render_per_current_language_without_leaking_debug() {
        use sanikey_core::aifa::LocalizedLeafletDownloadFailure;
        use sanikey_core::operation::{LocalizedMessage, OperationLocale, OperationMessageId};

        let private_detail = "token=SECRET-AIFA-SYNTHETIC";
        let failure = LocalizedLeafletDownloadFailure {
            failure: LeafletDownloadFailure {
                medication_id: "drug-synthetic".to_owned(),
                kind: "FI".to_owned(),
                url: "https://example.invalid/fi".to_owned(),
                reason: format!("errore di rete: {private_detail}"),
            },
            reason: LocalizedMessage::new(OperationMessageId::new("aifa.test.probe"))
                .with_template(OperationLocale::ITALIAN, "errore di rete: {detail}")
                .with_template(OperationLocale::FRENCH, "erreur de réseau : {detail}")
                .with_argument("detail", private_detail),
        };
        let errors =
            super::LocalizedOperationErrors::from_localized_leaflet_failures(vec![failure]);

        assert_eq!(
            errors.render(OperationLocale::ITALIAN),
            format!("FI: errore di rete: {private_detail}")
        );
        assert_eq!(
            errors.render(OperationLocale::FRENCH),
            format!("FI : erreur de réseau : {private_detail}")
        );
        assert!(format!("{errors:?}").contains("localized_present: true"));
        assert!(!format!("{errors:?}").contains(private_detail));
    }

    #[test]
    fn aifa_and_volume_worker_statuses_follow_language_changes() {
        use super::settings::Language;

        let medication = Medication {
            id: "drug-synthetic".into(),
            name: "Farmaco {review} sintetico".into(),
            active_ingredient: None,
            form: None,
            strength_per_unit: None,
        };
        let mut app = DesktopApp {
            aifa_people: Some(vec![AifaPersonReview {
                id: "person-synthetic".into(),
                display_name: "Persona sintetica".into(),
                metadata_directory: PathBuf::from("metadata"),
                metadata: CuratedMetadata::default(),
                medications: vec![AifaMedicationReview {
                    medication,
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: None,
                    selected_candidate: None,
                    status: String::new(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };
        let (sender, receiver) = mpsc::channel();
        sender
            .send(DesktopEvent::AifaSearchFinished {
                person_id: "person-synthetic".into(),
                medication_id: "drug-synthetic".into(),
                result: Some(AifaCandidateSearch::default()),
                error: None,
            })
            .expect("evento AIFA sintetico");
        app.receiver = Some(receiver);
        app.receive_worker_events();

        let review = app.aifa_people.as_ref().unwrap();
        let status = review[0].medications[0]
            .localized_status
            .as_ref()
            .expect("stato worker strutturato");
        assert_eq!(
            main_i18n::render_message(status, Language::Italian),
            "Nessun candidato restituito da AIFA."
        );
        app.settings.language = Language::French;
        assert_eq!(
            main_i18n::render_message(status, Language::French),
            "Aucun candidat retourné par l’AIFA."
        );
        assert_eq!(
            review[0].medications[0].medication.name,
            "Farmaco {review} sintetico"
        );

        #[cfg(target_os = "linux")]
        {
            let (sender, receiver) = mpsc::channel();
            sender
                .send(DesktopEvent::TargetInspected(Ok(super::LinuxVolumeInfo {
                    mount_target: None,
                    filesystem: None,
                    uuid: None,
                    available_bytes: 0,
                })))
                .expect("evento volume sintetico");
            app.receiver = Some(receiver);
            app.receive_worker_events();
            assert_eq!(
                app.rendered_status_text(),
                "Volume Linux lu. Vérifiez la cible et confirmez avant la copie."
            );
            app.settings.language = Language::Italian;
            assert_eq!(
                app.rendered_status_text(),
                "Volume Linux letto. Verifica target e conferma prima della copia."
            );
        }
    }

    #[test]
    fn observation_import_trace_preserves_display_projection_and_event_privacy() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let source = person.source_documents.join("observations.csv");
        let manifest = person.metadata_directory.join("observation_imports.toml");
        fs::write(
            &source,
            "Data,nota,api_key\n2026-01-02,ORDINARY-SUCCESS-MARKER,SECRET-SUCCESS-MARKER\n",
        )
        .expect("CSV di successo sintetico");
        fs::write(
            &manifest,
            "[[series]]\nid='note'
name='Nota'
value_type='text'

[[source]]
path='observations.csv'
series_id='note'
[source.columns]
date='Data'
text_value='nota'
",
        )
        .expect("manifest di successo sintetico");

        let (session, log_path) =
            Session::create_in_directory_with_level(&directory.0, Component::Desktop, Level::Trace)
                .expect("sessione Trace GUI sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());

        app.start_observation_import();
        app.worker_handle
            .take()
            .expect("worker importazione riuscita")
            .join()
            .expect("worker terminato");
        app.receive_worker_events();
        assert!(app.observation_import.is_some());
        assert!(app.observation_review.discovered());
        let success_log = fs::read_to_string(&log_path).expect("Trace dopo import riuscita");
        assert!(success_log.contains("ORDINARY-SUCCESS-MARKER"));
        assert!(!success_log.contains("SECRET-SUCCESS-MARKER"));

        let secret = "SECRET-API-KEY-COLUMN";
        let ordinary = "ORDINARY-ERROR-CONTEXT";
        fs::write(
            &source,
            format!("Data,api_key,Nota\n2026-01-03,{secret},{ordinary}\n"),
        )
        .expect("CSV errore sintetico");
        fs::write(
            &manifest,
            "[[series]]\nid='weight'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='observations.csv'\nseries_id='weight'\n[source.columns]\ndate='Data'\nnumeric_value='api_key'\n",
        )
        .expect("manifest errore sintetico");

        app.start_observation_import();
        app.worker_handle
            .take()
            .expect("worker importazione fallita")
            .join()
            .expect("worker terminato");
        app.receive_worker_events();
        assert!(
            app.status.contains(secret),
            "testo GUI originale conservato"
        );

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let rendered = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let visible_text = rendered
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        rendered.drop_without_applying_deltas();
        assert!(visible_text.iter().any(|text| text.contains(secret)));

        app.status = format!("Stato successivo {ordinary}");
        let changed = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        changed.drop_without_applying_deltas();
        assert!(
            app.status_trace.is_none(),
            "proiezione invalidata sul nuovo testo"
        );
        session
            .finish(Component::Desktop)
            .expect("fine sessione Trace");
        drop(app);

        let log = fs::read_to_string(log_path).expect("log Trace finale");
        assert!(!log.contains(secret));
        assert!(log.contains("secret_omitted"));
        assert!(
            log.contains(ordinary),
            "testo non classificato registrabile"
        );
        assert!(log.contains("ORDINARY-SUCCESS-MARKER"));

        let (diagnostic_session, diagnostic_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione Diagnostic sintetica");
        let mut diagnostic_app = DesktopApp {
            log_session: Some(diagnostic_session.clone()),
            ..DesktopApp::default()
        };
        diagnostic_app.import_profile(profile.source_path());
        diagnostic_app.start_observation_import();
        diagnostic_app
            .worker_handle
            .take()
            .expect("worker Diagnostic sintetico")
            .join()
            .expect("worker Diagnostic terminato");
        diagnostic_app.receive_worker_events();
        assert!(diagnostic_app.status.contains(secret));
        let expected_diagnostic_status = diagnostic_app.status.replace(secret, "[secret_omitted]");

        let diagnostic_rendered =
            run_app_frame(&mut diagnostic_app, &context, &mut frame, Vec::new());
        let diagnostic_visible = diagnostic_rendered
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        diagnostic_rendered.drop_without_applying_deltas();
        assert!(diagnostic_visible.iter().any(|text| text.contains(secret)));
        diagnostic_app.status = "Stato Diagnostic successivo ORDINARY-DIAGNOSTIC-MARKER".into();
        let diagnostic_changed =
            run_app_frame(&mut diagnostic_app, &context, &mut frame, Vec::new());
        diagnostic_changed.drop_without_applying_deltas();
        assert!(diagnostic_app.status_trace.is_none());
        diagnostic_session
            .finish(Component::Desktop)
            .expect("fine sessione Diagnostic");
        drop(diagnostic_app);
        let diagnostic_log = fs::read_to_string(diagnostic_path).expect("log Diagnostic finale");
        assert!(!diagnostic_log.contains(secret));
        assert!(diagnostic_log.contains("secret_omitted"));
        assert!(diagnostic_log.contains("valore numerico osservazione non valido"));
        assert!(diagnostic_log.contains("ORDINARY-DIAGNOSTIC-MARKER"));
        assert!(diagnostic_log.lines().any(|line| {
            let record: serde_json::Value = serde_json::from_str(line).expect("record Diagnostic");
            record["type"] == "displayed_text"
                && record["control"] == "status"
                && record["text"] == expected_diagnostic_status
        }));

        let (events_session, events_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let mut events_app = DesktopApp {
            log_session: Some(events_session.clone()),
            ..DesktopApp::default()
        };
        events_app.import_profile(profile.source_path());
        events_app.start_observation_import();
        events_app
            .worker_handle
            .take()
            .expect("worker Events sintetico")
            .join()
            .expect("worker Events terminato");
        events_app.receive_worker_events();
        assert!(events_app.status.contains(secret));
        events_session
            .finish(Component::Desktop)
            .expect("fine sessione Events");
        drop(events_app);
        let events_log = fs::read_to_string(events_path).expect("log Events finale");
        assert!(!events_log.contains(secret));
        assert!(!events_log.contains("ORDINARY-ERROR-CONTEXT"));
        assert!(!events_log.contains("function_enter"));
    }

    #[test]
    fn build_reports_failure_and_stops_at_a_pre_requested_cancellation() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut person = profile.accounts().people[0].clone();
        let blocked_output = directory.0.join("output-is-a-file");
        fs::write(&blocked_output, "file sintetico").expect("conflitto output");
        person.local_build = blocked_output;
        let (sender, receiver) = std::sync::mpsc::channel();
        build_selected_people(vec![person.clone()], CancellationToken::default(), sender);
        assert!(
            collect_events(receiver)
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Failed(_))))
        );

        let cancellation = CancellationToken::default();
        cancellation.cancel();
        let (sender, receiver) = std::sync::mpsc::channel();
        build_selected_people(vec![person], cancellation, sender);
        let cancelled = collect_events(receiver);
        assert!(
            !cancelled
                .iter()
                .any(|event| matches!(event, DesktopEvent::PatientBuilt(_)))
        );
        assert!(
            cancelled
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Cancelled)))
        );
    }

    #[test]
    fn build_button_click_is_recorded_as_a_typed_events_action() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let blocked_output = directory.0.join("output-is-a-file");
        fs::write(&blocked_output, "fixture sintetica").expect("conflitto output sintetico");
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        app.selections[0].local_build = blocked_output;
        app.review = Some(ReviewSummary {
            selected_people: vec!["Persona A sintetica".to_owned()],
            ..ReviewSummary::default()
        });

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(&mut app, &context, &mut frame, "Avvia build incrementale");
        app.worker_handle
            .take()
            .expect("worker build avviato dal click")
            .join()
            .expect("worker terminato");
        app.receive_worker_events();
        assert!(app.status.starts_with("Build fallita"));
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(log_path).expect("log Events sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_build_requested"
                    && record["target"]["name"] == "start_build"
            })
            .collect::<Vec<_>>();
        assert_eq!(action.len(), 2);
        assert_eq!(action[0]["event"], "started");
        assert_eq!(action[1]["event"], "succeeded");
        assert!(!log.contains("patient-a"));
        assert!(!log.contains("output-is-a-file"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn starting_a_new_build_invalidates_the_previous_usb_confirmation() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let blocked_output = directory.0.join("output-is-a-file");
        fs::write(&blocked_output, "fixture sintetica").expect("conflitto output sintetico");
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.selections[0].local_build = blocked_output;
        app.usb_image = Some(sanikey_core::usb_image::UsbImageResult {
            root: directory.0.join("previous-image"),
            manifest: directory.0.join("previous-image/manifest.json"),
            patients: 1,
            files: 1,
            bytes: 1,
        });
        app.usb_target = Some(directory.0.join("previous-volume"));
        app.usb_volume = Some(sanikey_core::linux_volume::LinuxVolumeInfo {
            mount_target: Some(directory.0.clone()),
            filesystem: Some("exfat".to_owned()),
            uuid: Some("SYNTHETIC-UUID".to_owned()),
            available_bytes: 4096,
        });
        app.confirm_usb_target = true;
        app.usb_copy = Some(sanikey_core::usb_copy::UsbCopyResult {
            root: directory.0.join("previous-volume/SaniKey"),
            copied_files: 1,
            reused_files: 0,
            removed_files: 0,
            bytes_copied: 1,
        });

        app.start_build();

        assert!(app.usb_image.is_none());
        assert!(app.usb_target.is_none());
        assert!(app.usb_volume.is_none());
        assert!(!app.confirm_usb_target);
        assert!(app.usb_copy.is_none());
        app.worker_handle
            .take()
            .expect("worker build avviato")
            .join()
            .expect("worker build terminato");
    }

    #[test]
    fn terminal_events_set_distinct_success_failure_and_cancel_states() {
        let cases = [
            (OperationEvent::Succeeded, "Build completata."),
            (
                OperationEvent::Failed(sanikey_core::operation::OperationError::new(
                    sanikey_core::operation::ErrorCode::Configuration,
                    "configurazione sintetica invalida",
                )),
                "Build fallita (configuration)",
            ),
            (
                OperationEvent::Cancelled,
                "Build annullata al punto sicuro.",
            ),
        ];

        for (event, expected_status) in cases {
            let (sender, receiver) = std::sync::mpsc::channel();
            let mut app = DesktopApp {
                receiver: Some(receiver),
                cancellation: Some(CancellationToken::default()),
                ..DesktopApp::default()
            };
            sender
                .send(DesktopEvent::Terminal(event))
                .expect("evento terminale sintetico");
            drop(sender);

            app.receive_worker_events();

            assert!(app.status.starts_with(expected_status));
            if expected_status == "Build completata." {
                assert_eq!(app.result_status.as_deref(), Some(expected_status));
                assert_eq!(app.progress, Some(1.0));
            }
            assert!(app.receiver.is_none());
            assert!(app.cancellation.is_none());
        }
    }

    #[test]
    fn classified_worker_failures_keep_display_and_trace_projection_at_every_level() {
        use sanikey_core::logging::{Component, Level, Session};
        use sanikey_core::operation::{ErrorCode, OperationError};

        fn classified_error(secret: &str, ordinary: &str) -> OperationError {
            let message = format!("errore worker: {secret}; contesto {ordinary}");
            let projection = super::TraceValue::data(serde_json::json!({"parts": [
                super::TraceValue::data("errore worker: ").to_json(),
                super::TraceValue::Secret.to_json(),
                super::TraceValue::data(format!("; contesto {ordinary}")).to_json(),
            ]}));
            OperationError::new_with_trace_projection(ErrorCode::Configuration, message, projection)
        }

        fn deliver_worker_event(app: &mut DesktopApp, event: DesktopEvent) {
            let (sender, receiver) = mpsc::channel();
            app.receiver = Some(receiver);
            thread::spawn(move || sender.send(event).expect("evento worker sintetico"))
                .join()
                .expect("worker sintetico terminato");
            app.receive_worker_events();
        }

        fn render_texts(
            app: &mut DesktopApp,
            context: &egui::Context,
            frame: &mut eframe::Frame,
        ) -> Vec<String> {
            let output = run_app_frame(app, context, frame, Vec::new());
            let texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            output.drop_without_applying_deltas();
            texts
        }

        for level in [Level::Trace, Level::Diagnostic, Level::Events] {
            let directory = TestDirectory::new();
            let (session, log_path) =
                Session::create_in_directory_with_level(&directory.0, Component::Desktop, level)
                    .expect("sessione GUI sintetica");
            let mut app = DesktopApp {
                log_session: Some(session.clone()),
                ..DesktopApp::default()
            };
            let context = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();

            let build_secret = "SECRET-BUILD-WORKER-MARKER";
            let build_ordinary = "ORDINARY-BUILD-CONTEXT";
            deliver_worker_event(
                &mut app,
                DesktopEvent::Terminal(OperationEvent::Failed(classified_error(
                    build_secret,
                    build_ordinary,
                ))),
            );
            assert!(app.status.contains(build_secret));
            let expected_build_text = app.status.replace(build_secret, "[secret_omitted]");
            assert!(
                render_texts(&mut app, &context, &mut frame)
                    .iter()
                    .any(|text| text.contains(build_secret))
            );

            #[cfg(target_os = "linux")]
            {
                let usb_secret = "SECRET-USB-WORKER-MARKER";
                let usb_ordinary = "ORDINARY-USB-CONTEXT";
                deliver_worker_event(
                    &mut app,
                    DesktopEvent::UsbCopied(super::OperationOutcome::Failed(classified_error(
                        usb_secret,
                        usb_ordinary,
                    ))),
                );
                assert!(app.status.contains(usb_secret));
                assert!(
                    render_texts(&mut app, &context, &mut frame)
                        .iter()
                        .any(|text| text.contains(usb_secret))
                );
            }

            app.status = "Stato successivo ORDINARY-FOLLOWUP-STATUS".to_owned();
            assert!(
                render_texts(&mut app, &context, &mut frame)
                    .iter()
                    .any(|text| text.contains("ORDINARY-FOLLOWUP-STATUS"))
            );
            assert!(
                app.status_trace.is_none(),
                "override invalidato al cambio stato"
            );

            deliver_worker_event(
                &mut app,
                DesktopEvent::Terminal(OperationEvent::Failed(OperationError::new(
                    ErrorCode::Configuration,
                    "errore ordinario ORDINARY-UNCLASSIFIED-MARKER",
                ))),
            );
            assert!(app.status.contains("ORDINARY-UNCLASSIFIED-MARKER"));
            let expected_ordinary_text = app.status.clone();
            assert!(
                render_texts(&mut app, &context, &mut frame)
                    .iter()
                    .any(|text| text.contains("ORDINARY-UNCLASSIFIED-MARKER"))
            );

            session
                .finish(Component::Desktop)
                .expect("fine sessione GUI");
            drop(app);
            let log = fs::read_to_string(log_path).expect("log GUI sintetico");
            assert!(!log.contains(build_secret));
            assert!(!log.contains("SECRET-USB-WORKER-MARKER"));
            if level == Level::Events {
                assert!(!log.contains(build_ordinary));
                assert!(!log.contains("ORDINARY-USB-CONTEXT"));
                assert!(!log.contains("ORDINARY-UNCLASSIFIED-MARKER"));
                assert!(!log.contains("function_enter"));
                assert!(!log.contains("error_message"));
            } else {
                let displayed: Vec<serde_json::Value> = log
                    .lines()
                    .map(|line| serde_json::from_str(line).expect("record GUI JSON"))
                    .filter(|record: &serde_json::Value| {
                        record["type"] == "displayed_text" && record["control"] == "status"
                    })
                    .collect();
                assert!(
                    displayed
                        .iter()
                        .any(|record| record["text"] == expected_build_text)
                );
                assert!(
                    displayed
                        .iter()
                        .any(|record| record["text"] == expected_ordinary_text)
                );
                assert!(log.contains("secret_omitted"));
                assert!(log.contains(build_ordinary));
                #[cfg(target_os = "linux")]
                assert!(log.contains("ORDINARY-USB-CONTEXT"));
                assert!(log.contains("ORDINARY-FOLLOWUP-STATUS"));
                assert!(log.contains("ORDINARY-UNCLASSIFIED-MARKER"));
            }
        }
    }

    #[test]
    fn cancellation_requested_during_a_person_stops_at_the_next_person_boundary() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let first = profile.accounts().people[0].clone();
        let mut second = first.clone();
        second.id = "patient-b".to_owned();
        let cancellation = CancellationToken::default();
        let action_cancellation = cancellation.clone();
        let (sender, receiver) = std::sync::mpsc::channel();

        build_selected_people_with(vec![first, second], cancellation, sender, move |person| {
            action_cancellation.cancel();
            Ok(synthetic_result(&person.id))
        });
        let events = collect_events(receiver);

        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, DesktopEvent::PatientBuilt(_)))
                .count(),
            1
        );
        assert!(events.iter().any(|event| matches!(
            event,
            DesktopEvent::Progress(OperationEvent::Progress {
                completed: 100,
                total: Some(200),
                ..
            })
        )));
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DesktopEvent::Terminal(OperationEvent::Cancelled)))
        );
    }

    #[test]
    fn desktop_ui_renders_with_keyboard_focus_themes_scaling_and_narrow_viewports() {
        let mut app = DesktopApp::default();
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        for (width, height, pixels_per_point, theme) in [
            (800.0, 600.0, 1.0, egui::Theme::Light),
            (400.0, 280.0, 2.0, egui::Theme::Dark),
        ] {
            context.set_theme(egui::ThemePreference::System);
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, height),
                )),
                system_theme: Some(theme),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .expect("viewport principale")
                .native_pixels_per_point = Some(pixels_per_point);
            let output = context.run_ui(input, |ui| {
                eframe::App::ui(&mut app, ui, &mut frame);
            });
            if width == 400.0 {
                let button = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text)
                            if text.galley.text().contains("Apri profilo") =>
                        {
                            Some((clipped.clip_rect, text.visual_bounding_rect()))
                        }
                        _ => None,
                    });
                let (clip_rect, text_rect) =
                    button.expect("etichetta pulsante profilo renderizzata");
                assert!(
                    clip_rect.contains_rect(text_rect),
                    "etichetta pulsante profilo tagliata nel viewport stretto"
                );
            }
            output.drop_without_applying_deltas();

            assert_eq!(context.pixels_per_point(), pixels_per_point);
            assert_eq!(context.theme(), theme);
        }

        let first_focus = focused_widget_after_key(egui::Key::Tab, egui::Modifiers::NONE)
            .expect("Tab porta il focus a un controllo");
        let last_focus = focused_widget_after_key(egui::Key::Tab, egui::Modifiers::SHIFT)
            .expect("Shift+Tab porta il focus a un controllo");
        assert_ne!(
            first_focus, last_focus,
            "Tab e Shift+Tab raggiungono controlli distinti alle estremita dell'ordine"
        );
    }

    #[test]
    fn accessibility_tree_exposes_form_names_and_invalid_profile_status() {
        let directory = TestDirectory::new();
        let profile_path = directory.0.join("invalid.toml");
        fs::write(&profile_path, "[global]\nconfig_version = 999\n")
            .expect("profilo sintetico non valido");
        let mut app = DesktopApp::default();
        app.import_profile(&profile_path);

        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            eframe::App::ui(&mut app, ui, &mut frame);
        });
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit prodotto dal frame");
        let labels = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let input_name = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::TextInput)
            .and_then(|(_, node)| node.labelled_by().first())
            .and_then(|label_id| tree.nodes.iter().find(|(node_id, _)| node_id == label_id))
            .and_then(|(_, node)| node.value())
            .map(str::to_owned);
        let status_is_accessible = tree
            .nodes
            .iter()
            .any(|(_, node)| node.value() == Some(app.status.as_str()));

        output.drop_without_applying_deltas();
        assert_eq!(input_name.as_deref(), Some("Profilo account"));
        assert!(
            labels.iter().any(|label| label == "Apri profilo… (Ctrl+O)"),
            "{labels:?}"
        );
        assert!(status_is_accessible);
    }

    #[test]
    fn observation_import_runs_without_preflight_and_checks_privacy() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        assert!(app.review.is_none());
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Osservazioni");
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Importa/aggiorna osservazioni",
        );
        app.worker_handle
            .take()
            .expect("import avviato senza preflight")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.observation_import.is_some(), "{}", app.status);

        let root = profile.base_directory().to_path_buf();
        fs::rename(&root, root.with_extension("moved")).expect("sposta base sintetica");
        app.start_observation_import();
        app.worker_handle
            .take()
            .expect("secondo import avviato")
            .join()
            .unwrap();
        app.receive_worker_events();
        assert!(app.observation_import.is_none());
        assert!(
            app.status.contains("root del repository non risolvibile"),
            "{}",
            app.status
        );
    }

    #[test]
    fn observation_import_action_is_accessible_after_preflight() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut app = DesktopApp::default();
        app.import_profile(profile.source_path());
        app.review = Some(ReviewSummary {
            selected_people: vec!["Persona A".to_owned()],
            ..ReviewSummary::default()
        });

        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Osservazioni");
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            eframe::App::ui(&mut app, ui, &mut frame);
        });
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit prodotto dal frame");
        let labels = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .map(str::to_owned)
            .collect::<Vec<_>>();

        output.drop_without_applying_deltas();
        assert!(
            labels
                .iter()
                .any(|label| label == "Importa/aggiorna osservazioni e rileva conflitti"),
            "{labels:?}"
        );
    }

    #[test]
    fn events_aifa_review_click_is_separate_from_local_load_outcome() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.metadata_directory.join("medications.toml"),
            "[[medication]]\nid='PRIVATE-DRUG-ID'\nname='PRIVATE-DRUG-NAME'\n",
        )
        .expect("farmaco sintetico");
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        app.review = Some(ReviewSummary {
            selected_people: vec!["Persona A sintetica".to_owned()],
            ..ReviewSummary::default()
        });

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(&mut app, &context, &mut frame, "Rivedi riferimenti AIFA");
        app.worker_handle
            .take()
            .expect("worker AIFA avviato dal click")
            .join()
            .expect("worker terminato");
        assert!(!app.log_failure);
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(log_path).expect("log Events sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_aifa_review_requested"
                    && record["target"]["name"] == "review_aifa"
            })
            .collect::<Vec<_>>();
        assert_eq!(
            action.len(),
            2,
            "click GUI registrato come azione tipizzata"
        );
        assert_eq!(action[0]["event"], "started");
        assert_eq!(action[1]["event"], "succeeded");

        let operation = records
            .iter()
            .filter(|record| record["activity"] == "aifa")
            .collect::<Vec<_>>();
        let operation_start = operation
            .iter()
            .find(|record| record["event"] == "started")
            .expect("avvio caricamento AIFA");
        let operation_success = operation
            .iter()
            .find(|record| record["event"] == "succeeded")
            .expect("esito caricamento AIFA");
        assert_eq!(
            operation_start["operation_id"],
            operation_success["operation_id"]
        );
        assert_ne!(action[0]["operation_id"], operation_start["operation_id"]);
        for private_value in [
            "patient-a",
            "Persona A",
            "PRIVATE-DRUG-ID",
            "PRIVATE-DRUG-NAME",
            "metadata",
        ] {
            assert!(
                !log.contains(private_value),
                "dato privato nel log Events: {private_value}"
            );
        }
    }

    #[test]
    fn events_observation_import_click_is_separate_from_operation_outcome() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        fs::write(
            person.source_documents.join("observations.csv"),
            "Data,Peso\n2026-01-02,70.5\n",
        )
        .expect("CSV osservazioni sintetico");
        fs::write(
            person.metadata_directory.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='observations.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
        )
        .expect("manifest osservazioni sintetico");
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        app.review = Some(ReviewSummary {
            selected_people: vec!["Persona A sintetica".to_owned()],
            ..ReviewSummary::default()
        });

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(
            &mut app,
            &context,
            &mut frame,
            "Importa/aggiorna osservazioni",
        );
        app.worker_handle
            .take()
            .expect("worker importazione avviato dal click")
            .join()
            .expect("worker terminato");
        assert!(!app.log_failure);
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(log_path).expect("log Events sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_observation_import_requested"
                    && record["target"]["name"] == "import_observations"
            })
            .collect::<Vec<_>>();
        assert_eq!(
            action.len(),
            2,
            "click GUI registrato come azione tipizzata"
        );
        assert_eq!(action[0]["event"], "started");
        assert_eq!(action[1]["event"], "succeeded");

        let operation = records
            .iter()
            .filter(|record| record["activity"] == "observations")
            .collect::<Vec<_>>();
        let operation_start = operation
            .iter()
            .find(|record| record["event"] == "started")
            .expect("avvio operazione osservazioni");
        let operation_success = operation
            .iter()
            .find(|record| record["event"] == "succeeded")
            .expect("esito operazione osservazioni");
        assert_eq!(
            operation_start["operation_id"],
            operation_success["operation_id"]
        );
        assert_ne!(action[0]["operation_id"], operation_start["operation_id"]);
        for private_value in [
            "patient-a",
            "Persona A",
            "observations.csv",
            "70.5",
            "metadata",
        ] {
            assert!(
                !log.contains(private_value),
                "dato privato nel log Events: {private_value}"
            );
        }
    }

    #[test]
    fn preflight_with_an_empty_path_is_disabled_and_explains_why() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione sintetica Events");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            ..DesktopApp::default()
        };
        app.import_profile(profile.source_path());
        app.selections[0].source_documents = PathBuf::new();
        let initial_status = app.status.clone();

        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Preflight");
        let initial = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = initial
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero accessibile");
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label() == Some("Controlla preflight e anomalie") && node.is_disabled()
            }),
            "il preflight deve essere disabilitato"
        );
        assert!(tree.nodes.iter().any(|(_, node)| {
            [node.label(), node.value()].into_iter().flatten().any(|text| text.contains("Completa tutti i percorsi delle persone selezionate prima del preflight."))
        }), "il prerequisito deve essere accessibile");
        let button_position = initial
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.text() == "Controlla preflight e anomalie" =>
                {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("pulsante preflight renderizzato");
        initial.drop_without_applying_deltas();

        let moved = run_app_frame(
            &mut app,
            &context,
            &mut frame,
            vec![egui::Event::PointerMoved(button_position)],
        );
        moved.drop_without_applying_deltas();
        let pressed = run_app_frame(
            &mut app,
            &context,
            &mut frame,
            vec![egui::Event::PointerButton {
                pos: button_position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        pressed.drop_without_applying_deltas();
        let released = run_app_frame(
            &mut app,
            &context,
            &mut frame,
            vec![egui::Event::PointerButton {
                pos: button_position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        released.drop_without_applying_deltas();

        assert_eq!(app.status, initial_status);
        assert!(!app.log_failure);
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(path).expect("log Events sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_preflight_requested"
                    && record["target"]["name"] == "start_preflight"
            })
            .collect::<Vec<_>>();
        assert!(
            action.is_empty(),
            "nessuna azione GUI quando il preflight è disabilitato"
        );
        assert!(
            records
                .iter()
                .all(|record| record["activity"] != "preflight")
        );
        assert!(!log.contains(&directory.0.to_string_lossy().to_string()));
    }

    #[test]
    fn clicking_preflight_with_a_valid_profile_exposes_the_duplicate_review() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let profile_path = profile.source_path().to_path_buf();
        let mut app = DesktopApp::default();
        app.import_profile(&profile_path);

        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Preflight");
        let initial = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let button_position = initial
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.text() == "Controlla preflight e anomalie" =>
                {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("pulsante preflight renderizzato");
        initial.drop_without_applying_deltas();

        for event in [
            egui::Event::PointerMoved(button_position),
            egui::Event::PointerButton {
                pos: button_position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: button_position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            let output = run_app_frame(&mut app, &context, &mut frame, vec![event]);
            output.drop_without_applying_deltas();
        }

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.review.is_none() && std::time::Instant::now() < deadline {
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            output.drop_without_applying_deltas();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(app.review.is_some(), "preflight completato entro 5 secondi");
        assert_eq!(app.review.as_ref().expect("riepilogo").document_count, 2);
        assert_eq!(
            app.review
                .as_ref()
                .expect("riepilogo")
                .duplicate_groups
                .len(),
            1
        );

        let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit dopo il preflight");
        let review_is_accessible = tree
            .nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Riepilogo preflight"));
        let status_is_accessible = tree
            .nodes
            .iter()
            .any(|(_, node)| node.value() == Some(app.status.as_str()));
        output.drop_without_applying_deltas();

        assert!(review_is_accessible);
        assert!(status_is_accessible);
    }

    #[test]
    fn build_discards_result_when_inputs_change_before_completion_event() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let profile_path = profile.source_path().to_path_buf();
        let expected_profile_fingerprint =
            super::session_snapshot::profile_fingerprint(&profile_path).unwrap();
        let expected = super::session_snapshot::input_fingerprint(
            &person.source_documents,
            &person.metadata_directory,
            &super::external_config_inputs(&person),
        )
        .unwrap();
        let changed_input = person.source_documents.join("changed-during-build.txt");
        let (sender, receiver) = std::sync::mpsc::channel();
        super::build_selected_people_progress(
            vec![person.clone()],
            CancellationToken::default(),
            sender,
            |built_person, _progress| {
                std::fs::write(&changed_input, b"synthetic mutation during build").unwrap();
                super::build_with_stable_inputs(
                    built_person,
                    &expected,
                    &profile_path,
                    &expected_profile_fingerprint,
                    || Ok(synthetic_result(&built_person.id)),
                )
            },
        );
        let events = collect_events(receiver);
        assert!(!events.iter().any(|event| matches!(
            event,
            DesktopEvent::PatientBuilt(result) if result.patient_id == person.id
        )));
        assert!(
            events.iter().any(|event| matches!(
                event,
                DesktopEvent::Terminal(OperationEvent::Failed { .. })
            ))
        );
    }

    #[test]
    fn build_discards_result_when_background_changes_during_build() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let mut person = profile.accounts().people[0].clone();
        let profile_path = profile.source_path().to_path_buf();
        let expected_profile_fingerprint =
            super::session_snapshot::profile_fingerprint(&profile_path).unwrap();
        let background = directory.0.join("background.png");
        std::fs::write(&background, b"synthetic background v1").unwrap();
        person.ui.background_image = Some(background.clone());
        let expected = super::session_snapshot::input_fingerprint(
            &person.source_documents,
            &person.metadata_directory,
            &super::external_config_inputs(&person),
        )
        .unwrap();
        let result = super::build_with_stable_inputs(
            &person,
            &expected,
            &profile_path,
            &expected_profile_fingerprint,
            || {
                std::fs::write(&background, b"synthetic background v2").unwrap();
                Ok(synthetic_result(&person.id))
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn build_discards_result_when_loaded_profile_changes_during_build() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let profile_path = profile.source_path().to_path_buf();
        let expected_profile_fingerprint =
            super::session_snapshot::profile_fingerprint(&profile_path).unwrap();
        let expected = super::session_snapshot::input_fingerprint(
            &person.source_documents,
            &person.metadata_directory,
            &super::external_config_inputs(&person),
        )
        .unwrap();
        let result = super::build_with_stable_inputs(
            &person,
            &expected,
            &profile_path,
            &expected_profile_fingerprint,
            || {
                std::fs::write(&profile_path, b"synthetic changed profile").unwrap();
                Ok(synthetic_result(&person.id))
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn duplicate_checkbox_selection_is_applied_by_the_build_worker() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let review = review_profile(profile.accounts(), profile.base_directory())
            .expect("preflight sintetico per duplicati");
        let (person_name, _, duplicate_paths) = review
            .duplicate_groups
            .first()
            .expect("gruppo duplicati sintetico");
        assert_eq!(person_name, &person.display_name);
        assert_eq!(duplicate_paths.len(), 2);
        let excluded = duplicate_paths[0].clone();
        let retained = duplicate_paths[1].clone();

        let mut app = DesktopApp {
            profile: Some(profile.clone()),
            profile_path: profile.source_path().display().to_string(),
            loaded_profile_fingerprint: Some(
                super::session_snapshot::profile_fingerprint(profile.source_path())
                    .expect("impronta profilo sintetico"),
            ),
            selections: vec![selection_from_person(&person)],
            review: Some(review),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "Preflight");
        click_text(
            &mut app,
            &context,
            &mut frame,
            &excluded.display().to_string(),
        );
        assert!(
            app.excluded_duplicates
                .contains(&(person.id.clone(), excluded.clone()))
        );

        app.start_build();
        while app
            .worker_handle
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            std::thread::yield_now();
        }
        app.join_worker();
        app.receive_worker_events();

        assert_eq!(app.completed_builds.len(), 1);
        let result = &app.completed_builds[0];
        assert_eq!(result.counts.documents, 1);
        let payload = fs::read_to_string(result.build_root.join("web/data/documents.json"))
            .expect("export documenti build");
        let documents: serde_json::Value =
            serde_json::from_str(&payload).expect("JSON documenti build");
        let paths = documents
            .as_array()
            .expect("array documenti")
            .iter()
            .filter_map(|document| document["path"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(paths.len(), 1);
        assert!(paths[0].contains(&retained.file_name().unwrap().to_string_lossy().to_string()));
        assert!(!paths[0].contains(&excluded.file_name().unwrap().to_string_lossy().to_string()));
        assert_eq!(
            fs::read(&excluded).expect("originale escluso intatto"),
            b"documento sintetico"
        );
        assert_eq!(
            fs::read(&retained).expect("originale incluso intatto"),
            b"documento sintetico"
        );
    }

    #[test]
    fn editing_selection_without_changes_preserves_the_preflight_summary() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let review = review_profile(profile.accounts(), profile.base_directory())
            .expect("preflight sintetico");
        let expected_people = review.selected_people.clone();
        let expected_duplicates = review.duplicate_groups.clone();
        let mut app = DesktopApp {
            profile: Some(profile.clone()),
            profile_path: profile.source_path().display().to_string(),
            selections: vec![selection_from_person(&person)],
            review: Some(review),
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        click_button(&mut app, &context, &mut frame, "Modifica selezione");

        assert!(app.editing_selection);
        let review = app.review.as_ref().expect("riepilogo conservato");
        assert_eq!(review.selected_people, expected_people);
        assert_eq!(review.duplicate_groups, expected_duplicates);
    }

    #[test]
    fn new_session_waits_for_the_worker_then_resets_session_state() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile.accounts().people[0].clone();
        let (event_sender, event_receiver) = std::sync::mpsc::channel();
        let (release_sender, release_receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            release_receiver.recv().expect("rilascio worker sintetico");
            event_sender
                .send(DesktopEvent::Terminal(OperationEvent::Cancelled))
                .expect("esito worker sintetico");
        });
        let cancellation = CancellationToken::default();
        let mut app = DesktopApp {
            profile: Some(profile.clone()),
            profile_path: profile.source_path().display().to_string(),
            selections: vec![selection_from_person(&person)],
            review: Some(
                review_profile(profile.accounts(), profile.base_directory())
                    .expect("preflight sintetico"),
            ),
            receiver: Some(event_receiver),
            cancellation: Some(cancellation.clone()),
            worker_handle: Some(worker),
            completed_people: vec![person.id.clone()],
            ..DesktopApp::default()
        };
        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        click_button(&mut app, &context, &mut frame, "Nuova sessione");
        click_button(&mut app, &context, &mut frame, "Conferma nuova sessione");
        assert!(cancellation.is_cancelled());
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();
        assert!(app.new_session_pending);
        assert!(
            app.profile.is_some(),
            "la sessione attende il worker attivo"
        );
        assert!(app.completed_people.contains(&person.id));

        release_sender.send(()).expect("rilascio worker");
        while app
            .worker_handle
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            std::thread::yield_now();
        }
        run_app_frame(&mut app, &context, &mut frame, Vec::new()).drop_without_applying_deltas();

        assert!(!app.new_session_pending);
        assert!(app.profile.is_none());
        assert!(app.profile_path.is_empty());
        assert!(app.selections.is_empty());
        assert!(app.review.is_none());
        assert!(app.completed_people.is_empty());
    }

    #[test]
    fn warning_text_color_contrasts_with_custom_backgrounds() {
        let mut settings = super::settings::Settings::default();
        settings.background_color = "#808080".to_owned();
        settings.text_color = "#000000".to_owned();
        settings.accent_color = "#000000".to_owned();
        assert!(super::settings_palette_is_legible(&settings));
        for background in [
            egui::Color32::from_rgb(255, 248, 214),
            egui::Color32::from_rgb(18, 18, 18),
            super::desktop_visuals_for_settings(&settings).panel_fill,
        ] {
            let color = warning_text_color(background);
            assert!(
                super::color_contrast(color, background) >= 4.5,
                "warning {color:?} on {background:?}"
            );
        }
        assert_ne!(
            warning_text_color(egui::Color32::WHITE),
            egui::Color32::DARK_RED
        );
        assert_ne!(
            warning_text_color(egui::Color32::BLACK),
            egui::Color32::LIGHT_RED
        );
    }

    #[test]
    fn aifa_review_loads_synthetic_medications_from_the_selected_person() {
        let directory = TestDirectory::new();
        let profile = profile_with_document(&directory);
        let person = profile
            .accounts()
            .people
            .first()
            .expect("persona sintetica");
        fs::write(
            person.metadata_directory.join("medications.toml"),
            "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\nactive_ingredient='principio'\nform='compresse'\nstrength_per_unit='10 mg'\n",
        )
        .expect("farmaco sintetico");
        fs::write(
            person.metadata_directory.join("observations.toml"),
            "questo non è TOML valido = [\n",
        )
        .expect("metadati osservazioni invalidi sintetici");

        let loaded = load_aifa_people(std::slice::from_ref(person))
            .expect("metadati AIFA caricati indipendentemente dalle osservazioni");

        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "patient-a");
        assert_eq!(loaded[0].medications.len(), 1);
        assert_eq!(
            loaded[0].medications[0].medication.name,
            "Farmaco sintetico"
        );
    }

    #[test]
    fn aifa_confirmation_error_is_visible_for_the_medication_in_both_languages() {
        use super::settings::Language;
        use sanikey_core::operation::OperationLocale;

        let (sender, receiver) = mpsc::channel();
        let mut app = DesktopApp {
            receiver: Some(receiver),
            aifa_people: Some(vec![AifaPersonReview {
                id: "person-synthetic".into(),
                display_name: "Persona sintetica".into(),
                metadata_directory: PathBuf::from("metadata"),
                metadata: CuratedMetadata::default(),
                medications: vec![AifaMedicationReview {
                    medication: Medication {
                        id: "drug-synthetic".into(),
                        name: "Farmaco sintetico".into(),
                        active_ingredient: None,
                        form: None,
                        strength_per_unit: None,
                    },
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: Some(AifaCandidateSearch::default()),
                    selected_candidate: None,
                    status: "2 candidati".into(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };
        sender
            .send(DesktopEvent::AifaDecisionSaved {
                person_id: "person-synthetic".into(),
                medication_id: "drug-synthetic".into(),
                result: Box::new(Err(super::LocalizedOperationErrors::from_plain(
                    "FI: HTTP 500\nRCP: HTTP 500".into(),
                ))),
            })
            .unwrap();
        app.receive_worker_events();
        let medication = &app.aifa_people.as_ref().unwrap()[0].medications[0];
        assert!(medication.search.is_some(), "la ricerca resta disponibile");
        let localized = medication.localized_status.as_ref().unwrap();
        assert!(
            localized
                .render_for(OperationLocale::ITALIAN)
                .unwrap()
                .contains("FI: HTTP 500")
        );
        assert!(
            localized
                .render_for(OperationLocale::FRENCH)
                .unwrap()
                .starts_with("Référence AIFA non enregistrée")
        );
        assert!(app.rendered_status_text().contains("RCP: HTTP 500"));

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        context.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique(super::DESKTOP_TAB_ID),
                super::DesktopTab::Aifa,
            )
        });
        for language in [Language::Italian, Language::French] {
            app.settings.language = language;
            let output = run_app_frame(&mut app, &context, &mut frame, Vec::new());
            let error_styles: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text)
                        if text.galley.text().contains("FI: HTTP 500") =>
                    {
                        text.galley.job.sections.first().map(|section| {
                            (
                                section.format.color,
                                section.format.background,
                                section.format.font_id.size,
                            )
                        })
                    }
                    _ => None,
                })
                .collect();
            output.drop_without_applying_deltas();
            assert!(
                error_styles.len() >= 2,
                "errore AIFA assente dal banner o dal farmaco: {error_styles:?}"
            );
            assert!(
                error_styles.iter().all(|(color, background, size)| *color
                    == egui::Color32::DARK_RED
                    && *background == egui::Color32::WHITE
                    && *size > f32::from(app.settings.ui_font_size)),
                "errore non evidenziato in rosso e ingrandito: {error_styles:?}"
            );
        }
        assert!(
            app.pending_aifa_error_scroll.is_none(),
            "il messaggio ha richiesto lo scorrimento"
        );
        assert!(super::color_contrast(egui::Color32::DARK_RED, egui::Color32::WHITE) >= 4.5);
        let (sender, receiver) = mpsc::channel();
        app.receiver = Some(receiver);
        sender
            .send(DesktopEvent::AifaSearchFinished {
                person_id: "person-synthetic".into(),
                medication_id: "drug-synthetic".into(),
                result: None,
                error: None,
            })
            .unwrap();
        app.receive_worker_events();
        assert_eq!(app.error_status.as_deref(), Some(app.status.as_str()));
        assert!(app.status.contains("Servizio AIFA non disponibile"));
        assert!(
            app.aifa_error_statuses
                .contains(&("person-synthetic".into(), "drug-synthetic".into()))
        );
        let (sender, receiver) = mpsc::channel();
        app.receiver = Some(receiver);
        sender
            .send(DesktopEvent::AifaSearchFinished {
                person_id: "person-synthetic".into(),
                medication_id: "drug-synthetic".into(),
                result: Some(AifaCandidateSearch::default()),
                error: Some(main_i18n::localized_message(
                    "test.aifa.partial_failure",
                    "HTTP 500",
                    "HTTP 500",
                    [],
                )),
            })
            .unwrap();
        app.receive_worker_events();
        assert!(
            app.aifa_people.as_ref().unwrap()[0].medications[0]
                .search
                .is_some()
        );
        assert_eq!(app.error_status.as_deref(), Some(app.status.as_str()));
        for (language, expected) in [
            (Language::Italian, "Ricerca AIFA incompleta"),
            (Language::French, "Recherche AIFA incomplète"),
        ] {
            app.settings.language = language;
            let status = app.rendered_status_text();
            assert!(
                status.contains(expected) && status.contains("HTTP 500"),
                "{status}"
            );
        }
        for background in [
            egui::Color32::WHITE,
            egui::Color32::BLACK,
            egui::Color32::GRAY,
        ] {
            assert!(super::color_contrast(warning_text_color(background), background) >= 4.5);
        }
    }

    #[test]
    fn aifa_buttons_remain_visible_and_follow_availability() {
        let candidate = AifaCandidate {
            title: "Farmaco sintetico".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            active_ingredients: Vec::new(),
            form: None,
            strength: None,
            company: None,
            atc: Vec::new(),
            routes: Vec::new(),
            packages: Vec::new(),
            mismatches: Vec::new(),
        };
        let mut app = DesktopApp {
            aifa_people: Some(vec![AifaPersonReview {
                id: "persona-sintetica".into(),
                display_name: "Persona sintetica".into(),
                metadata_directory: PathBuf::from("metadata"),
                metadata: CuratedMetadata::default(),
                medications: vec![AifaMedicationReview {
                    medication: Medication {
                        id: "farmaco".into(),
                        name: "Farmaco sintetico".into(),
                        active_ingredient: None,
                        form: None,
                        strength_per_unit: None,
                    },
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: None,
                    selected_candidate: None,
                    status: String::new(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };
        let (sender, receiver) = mpsc::channel();
        let mut receiver = Some(receiver);
        let mut confirmation_position = None;
        for state in 0..5 {
            let item = &mut app.aifa_people.as_mut().unwrap()[0].medications[0];
            match state {
                1 => item.search = Some(AifaCandidateSearch::default()),
                2 => {
                    item.search = Some(AifaCandidateSearch {
                        exact: vec![candidate.clone()],
                        ..AifaCandidateSearch::default()
                    });
                    item.selected_candidate = Some(99);
                }
                3 => {
                    item.selected_candidate = Some(0);
                    item.query = "ricerca".into();
                }
                4 => app.receiver = receiver.take(),
                _ => {}
            }
            let context = egui::Context::default();
            context.enable_accesskit();
            context.data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique(super::DESKTOP_TAB_ID),
                    super::DesktopTab::Aifa,
                )
            });
            let mut frame = eframe::Frame::_new_kittest();
            let output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1600.0, 3000.0),
                    )),
                    ..Default::default()
                },
                |ui| eframe::App::ui(&mut app, ui, &mut frame),
            );
            let tree = output
                .platform_output
                .accesskit_update
                .as_ref()
                .expect("albero AIFA");
            for (label, disabled) in [
                ("Conferma candidato e verifica FI/RCP", state != 3),
                ("Conferma stato non AIFA", state == 4),
                ("Cerca nome e principio attivo", state == 4),
                ("Cerca testo", state != 3),
            ] {
                let button = tree
                    .nodes
                    .iter()
                    .find_map(|(_, node)| (node.label() == Some(label)).then_some(node))
                    .unwrap_or_else(|| panic!("pulsante assente: {label}, stato {state}"));
                assert_eq!(
                    button.is_disabled(),
                    disabled,
                    "pulsante {label}, stato {state}"
                );
            }
            let (position, color) = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::epaint::Shape::Text(text)
                        if text.galley.text() == "Conferma candidato e verifica FI/RCP" =>
                    {
                        Some((
                            text.visual_bounding_rect().center(),
                            text.galley.job.sections[0].format.color,
                        ))
                    }
                    _ => None,
                })
                .expect("pulsante conferma visibile");
            if state != 3 {
                assert_eq!(
                    color.r(),
                    color.g(),
                    "il testo disabilitato deve essere grigio"
                );
                assert_eq!(
                    color.g(),
                    color.b(),
                    "il testo disabilitato deve essere grigio"
                );
            }
            if let Some(previous) = confirmation_position {
                assert!(
                    position.distance(previous) <= 2.0,
                    "il pulsante deve restare nella stessa posizione"
                );
            }
            confirmation_position = Some(position);
            output.drop_without_applying_deltas();
            if state == 0 {
                for event in [
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ] {
                    context
                        .run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(1600.0, 3000.0),
                                )),
                                events: vec![event],
                                ..Default::default()
                            },
                            |ui| eframe::App::ui(&mut app, ui, &mut frame),
                        )
                        .drop_without_applying_deltas();
                }
                assert!(
                    app.worker_handle.is_none(),
                    "il pulsante disabilitato non deve avviare operazioni"
                );
                assert!(app.receiver.is_none());
            }
        }
        drop(sender);
    }

    #[test]
    fn aifa_review_exposes_search_and_confirmation_controls_accessibly() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Diagnostic,
        )
        .expect("sessione sintetica");
        let mut app = DesktopApp {
            log_session: Some(session),
            aifa_people: Some(vec![AifaPersonReview {
                id: "patient-a".into(),
                display_name: "Persona A sintetica".into(),
                metadata_directory: PathBuf::from("metadata"),
                metadata: CuratedMetadata::default(),
                medications: vec![AifaMedicationReview {
                    medication: Medication {
                        id: "drug-a".into(),
                        name: "Farmaco sintetico".into(),
                        active_ingredient: Some("principio".into()),
                        form: Some("compresse".into()),
                        strength_per_unit: Some("10 mg".into()),
                    },
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: Some(AifaCandidateSearch {
                        exact: vec![AifaCandidate {
                            title: "Farmaco sintetico 10 mg".into(),
                            codice_sis: "123".into(),
                            aic6: "456".into(),
                            active_ingredients: vec!["principio".into()],
                            form: Some("compresse".into()),
                            strength: Some("10 mg".into()),
                            company: Some("Azienda sintetica".into()),
                            atc: Vec::new(),
                            routes: Vec::new(),
                            packages: Vec::new(),
                            mismatches: Vec::new(),
                        }],
                        review: vec![AifaCandidate {
                            title: "Farmaco da rivedere".into(),
                            codice_sis: "789".into(),
                            aic6: "012".into(),
                            active_ingredients: vec!["principio alternativo".into()],
                            form: Some("capsule".into()),
                            strength: Some("20 mg".into()),
                            company: Some("Altra azienda".into()),
                            atc: Vec::new(),
                            routes: Vec::new(),
                            packages: Vec::new(),
                            mismatches: vec!["principio attivo".into()],
                        }],
                        ..AifaCandidateSearch::default()
                    }),
                    selected_candidate: Some(0),
                    status: "Ricerca sintetica pronta.".into(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };

        let context = egui::Context::default();
        context.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        click_text(&mut app, &context, &mut frame, "AIFA");
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 3000.0),
                )),
                ..Default::default()
            },
            |ui| eframe::App::ui(&mut app, ui, &mut frame),
        );
        let log = read_log_after_flush(&log_path);
        assert!(log.contains("\"control\":\"aifa_medication_name\""));
        assert!(log.contains("Farmaco sintetico"));
        assert!(log.contains("Ricerca sintetica pronta."));
        assert!(log.contains("Principi attivi: principio"));
        assert!(log.contains("\"control\":\"aifa_identifier\""));
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit AIFA");
        let labels = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let manual_search_is_labelled = tree.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::TextInput
                && node.labelled_by().iter().any(|label_id| {
                    tree.nodes
                        .iter()
                        .find(|(node_id, _)| node_id == label_id)
                        .and_then(|(_, label)| label.value())
                        == Some("Ricerca manuale")
                })
        });

        let missing = tree
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()])
            .flatten()
            .filter(|text| !text.is_empty() && !log.contains(text))
            .map(str::to_owned)
            .collect::<Vec<_>>();

        output.drop_without_applying_deltas();
        assert!(
            missing.is_empty(),
            "Testo accessibile assente dal log: {missing:?}"
        );
        assert!(manual_search_is_labelled);
        assert!(
            labels
                .iter()
                .any(|label| label == "Cerca nome e principio attivo")
        );
        assert!(
            labels
                .iter()
                .any(|label| label == "Conferma stato non AIFA")
        );
        assert!(
            labels
                .iter()
                .any(|label| { label == "Conferma candidato e verifica FI/RCP" })
        );
        assert!(log.contains("Candidati esatti"));
        assert!(log.contains("Candidati da rivedere"));
        assert!(log.contains("Farmaco da rivedere · 20 mg · capsule"));
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Farmaco sintetico 10 mg · 10 mg · compresse",
        );
        assert_eq!(
            app.aifa_people.as_ref().unwrap()[0].medications[0].selected_candidate,
            Some(0),
            "il candidato esatto resta selezionabile"
        );
        assert_eq!(
            selected_aifa_candidate(
                app.aifa_people.as_ref().unwrap()[0].medications[0]
                    .search
                    .as_ref()
                    .unwrap(),
                0,
            )
            .unwrap()
            .codice_sis,
            "123"
        );
        click_text(
            &mut app,
            &context,
            &mut frame,
            "Farmaco da rivedere · 20 mg · capsule",
        );
        assert_eq!(
            app.aifa_people.as_ref().unwrap()[0].medications[0].selected_candidate,
            Some(1),
            "il candidato da rivedere resta selezionabile dopo quelli esatti"
        );
        assert_eq!(
            selected_aifa_candidate(
                app.aifa_people.as_ref().unwrap()[0].medications[0]
                    .search
                    .as_ref()
                    .unwrap(),
                1,
            )
            .unwrap()
            .codice_sis,
            "789"
        );
    }

    #[test]
    fn aifa_non_applicable_click_is_logged_separately_from_local_operation() {
        use sanikey_core::logging::{Component, Level, Session};

        let directory = TestDirectory::new();
        let metadata_directory = directory.0.join("private-aifa-metadata");
        fs::create_dir_all(&metadata_directory).expect("metadati sintetici");
        fs::write(
            metadata_directory.join("medications.toml"),
            "[[medication]]\nid='PRIVATE-DRUG-ID'\nname='PRIVATE-DRUG-NAME'\n",
        )
        .expect("farmaco sintetico");
        let metadata = load_curated_metadata(&metadata_directory).expect("metadati caricati");
        let medication = metadata.medications[0].clone();
        let (session, path) = Session::create_in_directory_with_level(
            &directory.0,
            Component::Desktop,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        let mut app = DesktopApp {
            log_session: Some(session.clone()),
            aifa_people: Some(vec![AifaPersonReview {
                id: "PRIVATE-PERSON-ID".into(),
                display_name: "PRIVATE-PERSON-NAME".into(),
                metadata_directory: metadata_directory.clone(),
                metadata,
                medications: vec![AifaMedicationReview {
                    medication,
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: Some(AifaCandidateSearch::default()),
                    selected_candidate: None,
                    status: String::new(),
                    localized_status: None,
                }],
            }]),
            ..DesktopApp::default()
        };

        let context = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        click_button(&mut app, &context, &mut frame, "Conferma stato non AIFA");
        app.worker_handle
            .take()
            .expect("operazione locale avviata dal click")
            .join()
            .expect("worker terminato");
        assert!(!app.log_failure);
        let saved = load_curated_metadata(&metadata_directory).expect("rilettura metadati");
        assert_eq!(saved.medication_leaflet_exclusions.len(), 1);
        assert_eq!(saved.medication_leaflet_exclusions[0].reason, "non_aifa");
        session.finish(Component::Desktop).expect("fine sessione");
        drop(app);

        let log = fs::read_to_string(path).expect("log Events sintetico");
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
            .collect::<Vec<_>>();
        let action = records
            .iter()
            .filter(|record| {
                record["activity"] == "gui_aifa_not_applicable_requested"
                    && record["target"]["name"] == "aifa_confirm_exclusion"
            })
            .collect::<Vec<_>>();
        assert_eq!(action.len(), 2, "azione GUI avviata e registrata");
        assert_eq!(action[0]["event"], "started");
        assert_eq!(action[1]["event"], "succeeded");
        assert_eq!(action[0]["target"]["index"], 0);
        assert_eq!(action[0]["target"]["child_index"], 0);

        let operation = records
            .iter()
            .filter(|record| record["activity"] == "aifa")
            .collect::<Vec<_>>();
        let operation_start = operation
            .iter()
            .find(|record| record["event"] == "started")
            .expect("avvio operazione AIFA");
        let operation_success = operation
            .iter()
            .find(|record| record["event"] == "succeeded")
            .expect("esito operazione AIFA");
        assert_eq!(
            operation_start["operation_id"],
            operation_success["operation_id"]
        );
        assert_ne!(action[0]["operation_id"], operation_start["operation_id"]);
        for private_value in [
            "PRIVATE-DRUG-ID",
            "PRIVATE-DRUG-NAME",
            "PRIVATE-PERSON-ID",
            "PRIVATE-PERSON-NAME",
            "private-aifa-metadata",
        ] {
            assert!(
                !log.contains(private_value),
                "dato privato nel log: {private_value}"
            );
        }
    }

    #[test]
    fn aifa_candidate_confirmation_dispatch_logs_action_and_operation_outcome_separately() {
        use sanikey_core::logging::{Component, Level, Session};

        for (probe_fails, expected_outcome) in [(false, "succeeded"), (true, "failed")] {
            let directory = TestDirectory::new();
            let metadata_directory = directory.0.join("private-aifa-metadata");
            fs::create_dir_all(&metadata_directory).expect("metadati sintetici");
            fs::write(
                metadata_directory.join("medications.toml"),
                "[[medication]]\nid='PRIVATE-DRUG-ID'\nname='PRIVATE-DRUG-NAME'\n",
            )
            .expect("farmaco sintetico");
            let metadata = load_curated_metadata(&metadata_directory).expect("metadati caricati");
            let medication = metadata.medications[0].clone();
            let (session, path) = Session::create_in_directory_with_level(
                &directory.0,
                Component::Desktop,
                Level::Events,
            )
            .expect("sessione Events sintetica");
            let mut app = DesktopApp {
                log_session: Some(session.clone()),
                aifa_people: Some(vec![AifaPersonReview {
                    id: "PRIVATE-PERSON-ID".into(),
                    display_name: "PRIVATE-PERSON-NAME".into(),
                    metadata_directory,
                    metadata,
                    medications: vec![AifaMedicationReview {
                        medication,
                        local_leaflet_available: false,
                        local_rcp_available: false,
                        local_downloaded_at: None,
                        query: String::new(),
                        search: Some(AifaCandidateSearch::default()),
                        selected_candidate: Some(0),
                        status: String::new(),
                        localized_status: None,
                    }],
                }]),
                ..DesktopApp::default()
            };
            let candidate = Box::new(AifaCandidate {
                title: "PRIVATE-CANDIDATE-TITLE".into(),
                codice_sis: "123".into(),
                aic6: "456".into(),
                active_ingredients: Vec::new(),
                form: None,
                strength: None,
                company: None,
                atc: Vec::new(),
                routes: Vec::new(),
                packages: Vec::new(),
                mismatches: Vec::new(),
            });

            app.start_aifa_candidate_confirmation_with_probe(0, 0, candidate, move |reference| {
                if probe_fails {
                    vec![LeafletDownloadFailure {
                        medication_id: reference.medication_id.clone(),
                        kind: "FI".into(),
                        url: "https://example.invalid/private-fi.pdf".into(),
                        reason: "synthetic failure".into(),
                    }]
                } else {
                    Vec::new()
                }
            });
            app.worker_handle
                .take()
                .expect("worker di conferma avviato")
                .join()
                .expect("worker terminato");
            assert!(!app.log_failure);
            session.finish(Component::Desktop).expect("fine sessione");
            drop(app);

            let log = fs::read_to_string(path).expect("log Events sintetico");
            let records = log
                .lines()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
                .collect::<Vec<_>>();
            let action = records
                .iter()
                .filter(|record| {
                    record["activity"] == "gui_aifa_candidate_confirmation_requested"
                        && record["target"]["name"] == "aifa_confirm_candidate"
                })
                .collect::<Vec<_>>();
            assert_eq!(
                action.len(),
                2,
                "azione GUI registrata indipendentemente dall'esito"
            );
            assert_eq!(action[0]["event"], "started");
            assert_eq!(action[1]["event"], "succeeded");
            assert_eq!(action[0]["target"]["index"], 0);
            assert_eq!(action[0]["target"]["child_index"], 0);

            let operation = records
                .iter()
                .filter(|record| record["activity"] == "aifa")
                .collect::<Vec<_>>();
            let operation_start = operation
                .iter()
                .find(|record| record["event"] == "started")
                .expect("avvio operazione AIFA");
            let operation_outcome = operation
                .iter()
                .find(|record| record["event"] == expected_outcome)
                .expect("esito operazione AIFA atteso");
            assert_eq!(
                operation_start["operation_id"],
                operation_outcome["operation_id"]
            );
            assert_ne!(action[0]["operation_id"], operation_start["operation_id"]);

            for private_value in [
                "PRIVATE-DRUG-ID",
                "PRIVATE-DRUG-NAME",
                "PRIVATE-PERSON-ID",
                "PRIVATE-PERSON-NAME",
                "PRIVATE-CANDIDATE-TITLE",
                "private-aifa-metadata",
                "private-fi.pdf",
                "synthetic failure",
            ] {
                assert!(
                    !log.contains(private_value),
                    "dato privato nel log: {private_value}"
                );
            }
        }
    }

    #[test]
    fn aifa_confirmation_updates_only_the_second_person_with_shared_medication_id() {
        let directory = TestDirectory::new();
        let medication = Medication {
            id: "drug-a".into(),
            name: "Farmaco sintetico".into(),
            active_ingredient: None,
            form: None,
            strength_per_unit: None,
        };
        let mut people = Vec::new();
        for id in ["patient-a", "patient-b"] {
            let path = directory.0.join(id);
            fs::create_dir_all(&path).expect("metadati sintetici");
            fs::write(
                path.join("medications.toml"),
                "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\n",
            )
            .expect("farmaco sintetico");
            let metadata = load_curated_metadata(&path).expect("metadati caricati");
            people.push(AifaPersonReview {
                id: id.into(),
                display_name: id.into(),
                metadata_directory: path,
                metadata,
                medications: vec![AifaMedicationReview {
                    medication: medication.clone(),
                    local_leaflet_available: false,
                    local_rcp_available: false,
                    local_downloaded_at: None,
                    query: String::new(),
                    search: Some(AifaCandidateSearch::default()),
                    selected_candidate: Some(0),
                    status: String::new(),
                    localized_status: None,
                }],
            });
        }
        let candidate = AifaCandidate {
            title: "Farmaco sintetico".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            active_ingredients: Vec::new(),
            form: None,
            strength: None,
            company: None,
            atc: Vec::new(),
            routes: Vec::new(),
            packages: Vec::new(),
            mismatches: Vec::new(),
        };
        let saved = save_aifa_decision_with(
            &people[1].metadata_directory,
            people[1].metadata.clone(),
            &medication,
            AifaDecision::Confirm(Box::new(candidate)),
            |_| Vec::new(),
        )
        .expect("salvataggio sintetico");
        let (sender, receiver) = std::sync::mpsc::channel();
        sender
            .send(DesktopEvent::AifaDecisionSaved {
                person_id: "patient-b".into(),
                medication_id: "drug-a".into(),
                result: Box::new(Ok(saved)),
            })
            .expect("evento");
        let mut app = DesktopApp {
            receiver: Some(receiver),
            aifa_people: Some(people),
            ..DesktopApp::default()
        };
        app.receive_worker_events();
        let people = app.aifa_people.as_ref().expect("persone");
        assert!(people[0].metadata.medication_leaflets.is_empty());
        assert!(people[0].medications[0].search.is_some());
        assert_eq!(
            people[1].metadata.medication_leaflets[0].medication_id,
            "drug-a"
        );
        assert!(people[1].medications[0].search.is_none());
        assert!(people[1].medications[0].status.contains("salvato"));
        assert_eq!(
            load_curated_metadata(&people[1].metadata_directory)
                .expect("rilettura")
                .medication_leaflets
                .len(),
            1
        );
    }

    #[test]
    fn aifa_confirmation_persists_only_after_synthetic_fi_rcp_probe() {
        let directory = TestDirectory::new();
        let medication_directory = directory.0.join("metadata");
        fs::create_dir_all(&medication_directory).expect("metadati");
        fs::write(
            medication_directory.join("medications.toml"),
            "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\n\n[[medication]]\nid='drug-b'\nname='Altro farmaco'\n",
        )
        .expect("farmaci sintetici");
        fs::write(
            medication_directory.join("medication_leaflets.toml"),
            "[[unavailable]]\nmedication_id='drug-a'\nreason='non_aifa'\n",
        )
        .expect("esclusione AIFA iniziale");
        let metadata = CuratedMetadata {
            medications: vec![
                Medication {
                    id: "drug-a".into(),
                    name: "Farmaco sintetico".into(),
                    active_ingredient: None,
                    form: None,
                    strength_per_unit: None,
                },
                Medication {
                    id: "drug-b".into(),
                    name: "Altro farmaco".into(),
                    active_ingredient: None,
                    form: None,
                    strength_per_unit: None,
                },
            ],
            medication_leaflet_exclusions: vec![MedicationLeafletExclusion {
                medication_id: "drug-a".into(),
                reason: "non_aifa".into(),
            }],
            ..CuratedMetadata::default()
        };
        let candidate = AifaCandidate {
            title: "Farmaco da rivedere 20 mg".into(),
            codice_sis: "789".into(),
            aic6: "012".into(),
            active_ingredients: vec!["principio".into()],
            form: Some("compresse".into()),
            strength: Some("10 mg".into()),
            company: Some("Azienda sintetica".into()),
            atc: Vec::new(),
            routes: Vec::new(),
            packages: Vec::new(),
            mismatches: Vec::new(),
        };
        let medication = metadata.medications[0].clone();
        let search = AifaCandidateSearch {
            exact: vec![AifaCandidate {
                title: "Farmaco esatto 10 mg".into(),
                codice_sis: "123".into(),
                aic6: "456".into(),
                active_ingredients: Vec::new(),
                form: None,
                strength: None,
                company: None,
                atc: Vec::new(),
                routes: Vec::new(),
                packages: Vec::new(),
                mismatches: Vec::new(),
            }],
            review: vec![candidate],
            ..AifaCandidateSearch::default()
        };
        let selected_candidate = selected_aifa_candidate(&search, 1)
            .expect("selezione del candidato da rivedere dopo l'esatto")
            .clone();

        let saved = save_aifa_decision_with(
            &medication_directory,
            metadata,
            &medication,
            AifaDecision::Confirm(Box::new(selected_candidate)),
            |reference| {
                assert_eq!(reference.medication_id, "drug-a");
                assert_eq!(reference.codice_sis, "789");
                assert_eq!(reference.aic6, "012");
                Vec::new()
            },
        )
        .expect("conferma sintetica salvata");
        let reloaded = load_curated_metadata(&medication_directory).expect("rilettura");

        assert_eq!(reloaded.medication_leaflets.len(), 1);
        assert_eq!(reloaded.medication_leaflets[0].codice_sis, "789");
        assert_eq!(reloaded.medication_leaflets[0].aic6, "012");
        assert!(reloaded.medication_leaflet_exclusions.is_empty());
        assert_eq!(saved.metadata.medications.len(), 2);
        assert!(saved.status.contains("verifica FI/RCP"));
    }

    #[test]
    fn aifa_non_applicable_decision_preserves_other_references() {
        let directory = TestDirectory::new();
        let medication_directory = directory.0.join("metadata");
        fs::create_dir_all(&medication_directory).expect("metadati");
        fs::write(
            medication_directory.join("medications.toml"),
            "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\n\n[[medication]]\nid='drug-b'\nname='Altro farmaco'\n",
        )
        .expect("farmaci sintetici");
        fs::write(
            medication_directory.join("medication_leaflets.toml"),
            "[[leaflet]]\nmedication_id='drug-a'\ncodice_sis='111'\naic6='222'\n\n[[leaflet]]\nmedication_id='drug-b'\ncodice_sis='333'\naic6='444'\n",
        )
        .expect("riferimenti AIFA iniziali");
        let metadata = CuratedMetadata {
            medications: vec![
                Medication {
                    id: "drug-a".into(),
                    name: "Farmaco sintetico".into(),
                    active_ingredient: None,
                    form: None,
                    strength_per_unit: None,
                },
                Medication {
                    id: "drug-b".into(),
                    name: "Altro farmaco".into(),
                    active_ingredient: None,
                    form: None,
                    strength_per_unit: None,
                },
            ],
            medication_leaflets: vec![
                sanikey_core::metadata::MedicationLeaflet {
                    medication_id: "drug-a".into(),
                    codice_sis: "111".into(),
                    aic6: "222".into(),
                    downloaded_at: None,
                    source_fingerprint: None,
                },
                sanikey_core::metadata::MedicationLeaflet {
                    medication_id: "drug-b".into(),
                    codice_sis: "333".into(),
                    aic6: "444".into(),
                    downloaded_at: None,
                    source_fingerprint: None,
                },
            ],
            ..CuratedMetadata::default()
        };

        let saved = save_aifa_decision_with(
            &medication_directory,
            metadata,
            &Medication {
                id: "drug-a".into(),
                name: "Farmaco sintetico".into(),
                active_ingredient: None,
                form: None,
                strength_per_unit: None,
            },
            AifaDecision::MarkNotApplicable,
            |_| panic!("non AIFA non deve interrogare il servizio"),
        )
        .expect("decisione non AIFA salvata");
        let reloaded = load_curated_metadata(&medication_directory).expect("rilettura");

        assert_eq!(saved.metadata.medication_leaflets.len(), 1);
        assert_eq!(reloaded.medication_leaflets[0].medication_id, "drug-b");
        assert_eq!(reloaded.medication_leaflet_exclusions.len(), 1);
        assert_eq!(
            reloaded.medication_leaflet_exclusions[0].medication_id,
            "drug-a"
        );
        assert_eq!(reloaded.medication_leaflet_exclusions[0].reason, "non_aifa");
    }

    #[test]
    fn aifa_failed_document_probe_does_not_persist_the_candidate() {
        let directory = TestDirectory::new();
        let medication_directory = directory.0.join("metadata");
        fs::create_dir_all(&medication_directory).expect("metadati");
        fs::write(
            medication_directory.join("medications.toml"),
            "[[medication]]\nid='drug-a'\nname='Farmaco sintetico'\n",
        )
        .expect("farmaco sintetico");
        let metadata = CuratedMetadata {
            medications: vec![Medication {
                id: "drug-a".into(),
                name: "Farmaco sintetico".into(),
                active_ingredient: None,
                form: None,
                strength_per_unit: None,
            }],
            ..CuratedMetadata::default()
        };
        let result = save_aifa_decision_with(
            &medication_directory,
            metadata,
            &Medication {
                id: "drug-a".into(),
                name: "Farmaco sintetico".into(),
                active_ingredient: None,
                form: None,
                strength_per_unit: None,
            },
            AifaDecision::Confirm(Box::new(AifaCandidate {
                title: "Farmaco sintetico".into(),
                codice_sis: "123".into(),
                aic6: "456".into(),
                active_ingredients: Vec::new(),
                form: None,
                strength: None,
                company: None,
                atc: Vec::new(),
                routes: Vec::new(),
                packages: Vec::new(),
                mismatches: Vec::new(),
            })),
            |_| {
                vec![LeafletDownloadFailure {
                    medication_id: "drug-a".into(),
                    kind: "FI".into(),
                    url: "https://example.invalid/FI".into(),
                    reason: "fixture sintetica: non disponibile".into(),
                }]
            },
        );

        assert!(result.is_err());
        assert!(
            !medication_directory
                .join("medication_leaflets.toml")
                .exists()
        );
    }
}
