//! TOML table validation and configuration errors.

use super::super::trace::{
    trace_config_call, trace_operation_result, trace_optional_toml_value, trace_sensitive_text,
    trace_table_result, trace_toml_table, trace_toml_table_result_ref,
};
use super::optional_string;
use crate::operation::{ErrorCode, LocalizedMessage, OperationError};
use toml::{Table, Value};

pub(in crate::config) fn error(message: impl Into<String>) -> OperationError {
    let message = message.into();
    let localized = super::localized_message(&message);
    error_inner(message, localized)
}

pub(in crate::config) fn error_with_template<const N: usize>(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> OperationError {
    let localized = super::localized_template(id, italian, french, arguments);
    error_inner(message.into(), Some(localized))
}

pub(in crate::config) fn error_with_localized_message(
    message: impl Into<String>,
    localized: LocalizedMessage,
) -> OperationError {
    error_inner(message.into(), Some(localized))
}

fn error_inner(message: String, localized: Option<LocalizedMessage>) -> OperationError {
    trace_config_call!("config::validation::error", [], paths [], fields ["message" => trace_sensitive_text(&message)], || {
        match localized {
            Some(localized) => OperationError::new_with_localized_message(
                ErrorCode::Configuration,
                message,
                localized,
            ),
            None => OperationError::new(ErrorCode::Configuration, message),
        }
    })
}

pub(in crate::config) fn table_or_empty(
    value: Option<&Value>,
    context: &str,
) -> Result<Table, OperationError> {
    trace_config_call!("config::validation::table_or_empty", ["context" => &context], paths [], fields ["value" => trace_optional_toml_value(value)], result_trace trace_table_result, || {
    match value {
        None => Ok(Table::new()),
        Some(Value::Table(table)) => Ok(table.clone()),
        Some(_) => Err(error_with_template(
            format!("{context} deve essere una tabella"),
            "config.value.table",
            "{context} deve essere una tabella",
            "{context} doit être une table",
            [("context", context.to_owned())],
        )),
    }
    })
}

pub(in crate::config) fn require_table<'a>(
    value: &'a Value,
    context: &str,
) -> Result<&'a Table, OperationError> {
    let trace = crate::logging::trace_current(
        crate::logging::Component::Core,
        "config::validation::require_table",
        || {
            Vec::from([
                crate::logging::TraceField::new(
                    "value",
                    crate::config::trace::trace_toml_value(value),
                ),
                crate::logging::TraceField::new(
                    "context",
                    crate::config::trace::trace_debug(&context),
                ),
            ])
        },
    );
    let result = value.as_table().ok_or_else(|| {
        error_with_template(
            format!("{context} deve essere una tabella"),
            "config.value.table",
            "{context} deve essere una tabella",
            "{context} doit être une table",
            [("context", context.to_owned())],
        )
    });
    if let Some(trace) = trace {
        let _ = trace.finish(trace_toml_table_result_ref(&result));
    }
    result
}

pub(in crate::config) fn reject_unknown(
    table: &Table,
    allowed: &[&str],
    context: &str,
) -> Result<(), OperationError> {
    trace_config_call!("config::validation::reject_unknown", ["allowed" => allowed, "context" => &context], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let mut unknown: Vec<_> = table
        .keys()
        .filter(|key| !allowed.contains(&key.as_str()))
        .cloned()
        .collect();
    unknown.sort();
    if unknown.is_empty() {
        Ok(())
    } else {
        let fields = unknown.join(", ");
        Err(error_with_template(
            format!("{context} campi sconosciuti: {fields}"),
            "config.fields.unknown",
            "{context} campi sconosciuti: {fields}",
            "{context} champs inconnus : {fields}",
            [("context", context.to_owned()), ("fields", fields)],
        ))
    }
    })
}

pub(in crate::config) fn required_string(
    table: &Table,
    field: &str,
    context: &str,
) -> Result<String, OperationError> {
    trace_config_call!("config::validation::required_string", ["field" => &field, "context" => &context], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
        optional_string(table, field, context, None)?.ok_or_else(|| {
            error_with_template(
                format!("{context} campo {field} deve essere una stringa non vuota"),
                "config.field.string_required",
                "{context} campo {field} deve essere una stringa non vuota",
                "{context} le champ {field} doit être une chaîne non vide",
                [("context", context.to_owned()), ("field", field.to_owned())],
            )
        })
    })
}
