//! Metadati curati e modelli di dominio indipendenti per persona.

mod io;
mod load;
mod localization;
mod models;
mod parse;
mod preflight;
mod validation;
mod value;

use crate::logging::{
    Component, TraceField, TraceOmission, TraceValue, trace_current, trace_sensitive_text,
};
use crate::operation::{OperationError, SecretOperationTraceGuard};
use std::cell::Cell;

thread_local! {
    pub(super) static METADATA_DRAFT_TRACE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(super) struct MetadataDraftTraceGuard {
    was_active: bool,
    _operation_trace: SecretOperationTraceGuard,
}

/// Enables private-draft redaction while metadata candidates are validated.
impl MetadataDraftTraceGuard {
    pub(super) fn enter() -> Self {
        trace_metadata_call(
            "metadata::MetadataDraftTraceGuard::enter",
            Vec::new,
            || {
                let was_active = METADATA_DRAFT_TRACE_ACTIVE.with(|active| active.replace(true));
                Self {
                    was_active,
                    _operation_trace: SecretOperationTraceGuard::enter(),
                }
            },
            |_| TraceValue::data("active"),
        )
    }
}

/// Restores the prior draft-tracing state when validation leaves its scope.
impl Drop for MetadataDraftTraceGuard {
    fn drop(&mut self) {
        let trace = trace_current(
            Component::Core,
            "metadata::MetadataDraftTraceGuard::drop",
            || {
                vec![TraceField::new(
                    "previously_active",
                    TraceValue::data(self.was_active),
                )]
            },
        );
        METADATA_DRAFT_TRACE_ACTIVE.with(|active| active.set(self.was_active));
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::data("restored"));
        }
    }
}

/// Esegue una chiamata del loader lasciandola registrabile solo al livello Trace.
pub(super) fn trace_metadata_call<T>(
    function: &'static str,
    arguments: impl FnOnce() -> Vec<TraceField>,
    action: impl FnOnce() -> T,
    result: impl FnOnce(&T) -> TraceValue,
) -> T {
    let redact_draft = METADATA_DRAFT_TRACE_ACTIVE.with(Cell::get);
    let wrapper = trace_current(Component::Core, "metadata::trace_metadata_call", || {
        vec![
            TraceField::new("function", TraceValue::data(function)),
            TraceField::new(
                "arguments",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "action",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "result_projector",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ]
    });
    let trace_arguments = if redact_draft {
        vec![TraceField::new("arguments", TraceValue::Secret)]
    } else {
        arguments()
    };
    let trace = trace_current(Component::Core, function, || trace_arguments);
    let value = action();
    match (trace, wrapper) {
        (Some(trace), Some(wrapper)) => {
            let projected = if redact_draft {
                TraceValue::Secret
            } else {
                result(&value)
            };
            let _ = trace.finish(projected.clone());
            let _ = wrapper.finish(projected);
        }
        (Some(trace), None) => {
            let projected = if redact_draft {
                TraceValue::Secret
            } else {
                result(&value)
            };
            let _ = trace.finish(projected);
        }
        (None, Some(wrapper)) => {
            let _ = wrapper.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
        }
        (None, None) => {}
    }
    value
}

pub(super) fn trace_metadata_result<T: std::fmt::Debug>(
    result: &Result<T, OperationError>,
) -> TraceValue {
    let trace = trace_current(Component::Core, "metadata::trace_metadata_result", || {
        vec![TraceField::new(
            "result",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let projected = match result {
        Ok(value) => trace_sensitive_text(&format!("{value:#?}")),
        Err(error) => TraceValue::record(&[
            TraceField::new("code", TraceValue::data(error.code().as_str())),
            TraceField::new("message", error.trace_message_projection()),
        ]),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

#[cfg(test)]
mod tests;

pub use load::{
    ObservationConflict, load_aifa_metadata, load_curated_metadata,
    load_curated_metadata_for_build_with_exclusions, load_curated_metadata_with_current_imports,
    observation_conflicts_for_build, validate_medications_draft, validate_metadata_draft,
    validate_metadata_draft_live,
};
pub use models::{
    ClinicalProblem, CuratedMetadata, DocumentRecord, Medication, MedicationLeaflet,
    MedicationLeafletExclusion, Observation, ObservationPoint, ObservationSeries, Procedure,
    Provenance, TherapyEpisode, TimelineEvent, validate_observation_time,
};
pub(crate) use preflight::prepare_people_metadata_for_build;
pub use preflight::{
    PersonMetadata, prepare_people_metadata, prepare_people_metadata_with_observation_exclusions,
};
