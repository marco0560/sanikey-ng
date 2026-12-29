//! Conversione dei record TOML nei modelli di dominio.

mod clinical;
mod observations;
mod timeline;

use super::value::value_error;
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceOmission, TraceValue, trace_toml_table};
use crate::operation::{LocalizedMessage, OperationError, OperationLocale, OperationMessageId};
use std::fmt::Debug;
use std::path::Path;
use toml::Table;

pub(super) fn parse_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = crate::metadata::localization::translate_message(
        id,
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
    );
    for (name, value) in arguments {
        localized = localized.with_argument(name, value.clone());
    }
    value_error(message).with_localized_message(localized)
}

pub(super) fn trace_parse_call<T: Debug>(
    function: &'static str,
    item: &Table,
    path: &Path,
    index: usize,
    action: impl FnOnce() -> Result<T, OperationError>,
) -> Result<T, OperationError> {
    trace_metadata_call(
        "metadata::trace_parse_call",
        || {
            vec![
                TraceField::new("function", TraceValue::data(function)),
                TraceField::new("raw_item", trace_toml_table(item)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
                TraceField::new(
                    "action",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            trace_metadata_call(
                function,
                || {
                    vec![
                        TraceField::new("raw_item", trace_toml_table(item)),
                        TraceField::new("path", TraceValue::path(path)),
                        TraceField::new("index", TraceValue::data(index as u64)),
                    ]
                },
                action,
                trace_metadata_result,
            )
        },
        trace_metadata_result,
    )
}

pub(super) use clinical::{
    parse_exclusion, parse_leaflet, parse_medication, parse_observation, parse_problem,
    parse_procedure, parse_therapy,
};
pub(super) use observations::{parse_observation_point, parse_observation_series};
pub(super) use timeline::{
    parse_document_tags, parse_document_tags_with_candidate, parse_event, parse_summary,
    parse_summary_with_candidate,
};
