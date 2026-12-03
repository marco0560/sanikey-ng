//! Metadati curati e modelli di dominio indipendenti per persona.

mod io;
mod load;
mod models;
mod parse;
mod preflight;
mod validation;
mod value;

use crate::logging::{
    Component, TraceField, TraceOmission, TraceValue, trace_current, trace_sensitive_text,
};
use crate::operation::OperationError;

/// Esegue una chiamata del loader lasciandola registrabile solo al livello Trace.
pub(super) fn trace_metadata_call<T>(
    function: &'static str,
    arguments: impl FnOnce() -> Vec<TraceField>,
    action: impl FnOnce() -> T,
    result: impl FnOnce(&T) -> TraceValue,
) -> T {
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
    let trace = trace_current(Component::Core, function, arguments);
    let value = action();
    match (trace, wrapper) {
        (Some(trace), Some(wrapper)) => {
            let projected = result(&value);
            let _ = trace.finish(projected.clone());
            let _ = wrapper.finish(projected);
        }
        (Some(trace), None) => {
            let _ = trace.finish(result(&value));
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

pub use load::load_curated_metadata;
pub use load::load_curated_metadata_with_current_imports;
pub(crate) use load::observation_import_layouts_match;
pub use models::{
    ClinicalProblem, CuratedMetadata, DocumentRecord, Medication, MedicationLeaflet,
    MedicationLeafletExclusion, Observation, ObservationPoint, ObservationSeries, Procedure,
    Provenance, TherapyEpisode, TimelineEvent,
};
pub(crate) use preflight::prepare_people_metadata_for_build;
pub use preflight::{PersonMetadata, prepare_people_metadata};
