//! Lettura TOML e array di record dai file curati.

use super::value::{require_table, value_error};
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceOmission, TraceValue, trace_toml_table};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use std::fs;
use std::path::Path;
use toml::{Table, Value};

fn io_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
    secret_trace: bool,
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
    let message = message.into();
    let error = if secret_trace {
        OperationError::new_secret(ErrorCode::Configuration, message)
    } else {
        value_error(message)
    };
    error.with_localized_message(localized)
}

#[derive(Clone, Copy)]
pub(super) struct CandidateFile<'a> {
    pub path: &'a Path,
    pub contents: &'a str,
}

pub(super) fn load_toml_with_candidate(
    path: &Path,
    candidate: Option<CandidateFile<'_>>,
) -> Result<Table, OperationError> {
    trace_metadata_call(
        "metadata::load_toml",
        || vec![TraceField::new("path", TraceValue::path(path))],
        || {
            let candidate_matches = candidate.is_some_and(|candidate| candidate.path == path);
            let source =
                if let Some(candidate) = candidate.filter(|candidate| candidate.path == path) {
                    candidate.contents.to_owned()
                } else if !path.exists() {
                    return Ok(Table::new());
                } else {
                    fs::read_to_string(path).map_err(|cause| {
                        let path = path.display().to_string();
                        let cause = cause.to_string();
                        io_error(
                            format!("impossibile leggere metadati {path}: {cause}"),
                            "metadata.io.read_failed",
                            "impossibile leggere metadati {path}: {cause}",
                            "impossible de lire les métadonnées {path} : {cause}",
                            &[("path", path), ("cause", cause)],
                            false,
                        )
                    })?
                };
            let value: Value = toml::from_str(&source).map_err(|cause| {
                let path = path.display().to_string();
                let cause = cause.to_string();
                io_error(
                    format!("TOML non valido in {path}: {cause}"),
                    "metadata.io.invalid_toml",
                    "TOML non valido in {path}: {cause}",
                    "TOML invalide dans {path} : {cause}",
                    &[("path", path), ("cause", cause)],
                    candidate_matches,
                )
            })?;
            value.as_table().cloned().ok_or_else(|| {
                let path = path.display().to_string();
                io_error(
                    format!("file metadati deve contenere una tabella: {path}"),
                    "metadata.io.root_table_required",
                    "file metadati deve contenere una tabella: {path}",
                    "le fichier de métadonnées doit contenir une table : {path}",
                    &[("path", path)],
                    candidate_matches,
                )
            })
        },
        |result| match result {
            Ok(table) => trace_toml_table(table),
            Err(error) => TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]),
        },
    )
}

#[cfg(test)]
pub(super) fn load_items<T: std::fmt::Debug>(
    path: &Path,
    key: &str,
    parser: fn(&Table, &Path, usize) -> Result<T, OperationError>,
) -> Result<Vec<T>, OperationError> {
    trace_metadata_call(
        "metadata::load_items",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("key", TraceValue::data(key)),
                TraceField::new(
                    "parser",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || load_items_with_candidate(path, key, parser, None),
        trace_metadata_result,
    )
}

pub(super) fn load_items_with_candidate<T: std::fmt::Debug>(
    path: &Path,
    key: &str,
    parser: fn(&Table, &Path, usize) -> Result<T, OperationError>,
    candidate: Option<CandidateFile<'_>>,
) -> Result<Vec<T>, OperationError> {
    trace_metadata_call(
        "metadata::load_items_with_candidate",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("key", TraceValue::data(key)),
                TraceField::new(
                    "parser",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            let candidate_matches = candidate.is_some_and(|candidate| candidate.path == path);
            let table = load_toml_with_candidate(path, candidate)?;
            let Some(raw_items) = table.get(key) else {
                return Ok(Vec::new());
            };
            let Some(items) = raw_items.as_array() else {
                let path = path.display().to_string();
                return Err(io_error(
                    format!("{path}: {key} deve essere un array di tabelle"),
                    "metadata.io.record_list_required",
                    "{path}: {key} deve essere un array di tabelle",
                    "{path} : {key} doit être un tableau de tables",
                    &[("path", path), ("key", key.to_owned())],
                    candidate_matches,
                ));
            };
            items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let item = require_table(item, path, index)?;
                    parser(item, path, index)
                })
                .collect()
        },
        trace_metadata_result,
    )
}
