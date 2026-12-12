//! Primitive value validation.

use super::super::trace::{trace_config_call, trace_operation_result, trace_toml_table};
use super::error_with_template;
use crate::operation::OperationError;
use toml::{Table, Value};

pub(in crate::config) fn optional_string(
    table: &Table,
    field: &str,
    context: &str,
    default: Option<&str>,
) -> Result<Option<String>, OperationError> {
    trace_config_call!("config::validation::optional_string", ["field" => &field, "context" => &context, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    match table.get(field) {
        None => Ok(default.map(str::to_owned)),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.trim().to_owned())),
        Some(Value::String(_))
        | Some(Value::Datetime(_))
        | Some(Value::Integer(_))
        | Some(Value::Float(_))
        | Some(Value::Boolean(_))
        | Some(Value::Array(_))
        | Some(Value::Table(_)) => Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota"),
            "config.field.string_required",
            "{context} campo {field} deve essere una stringa non vuota",
            "{context} le champ {field} doit être une chaîne non vide",
            [("context", context.to_owned()), ("field", field.to_owned())],
        )),
    }
    })
}

pub(in crate::config) fn optional_nullable_string(
    table: &Table,
    field: &str,
    context: &str,
) -> Result<Option<String>, OperationError> {
    trace_config_call!("config::validation::optional_nullable_string", ["field" => &field, "context" => &context], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    match table.get(field) {
        None => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.trim().to_owned())),
        Some(Value::String(_)) => Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota"),
            "config.field.string_required",
            "{context} campo {field} deve essere una stringa non vuota",
            "{context} le champ {field} doit être une chaîne non vide",
            [("context", context.to_owned()), ("field", field.to_owned())],
        )),
        Some(_) => Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota o nullo"),
            "config.field.string_or_null_required",
            "{context} campo {field} deve essere una stringa non vuota o nullo",
            "{context} le champ {field} doit être une chaîne non vide ou nul",
            [("context", context.to_owned()), ("field", field.to_owned())],
        )),
    }
    })
}

pub(in crate::config) fn optional_bool(
    table: &Table,
    field: &str,
    context: &str,
    default: bool,
) -> Result<bool, OperationError> {
    trace_config_call!("config::validation::optional_bool", ["field" => &field, "context" => &context, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    match table.get(field) {
        None => Ok(default),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(error_with_template(
            format!("{context} campo {field} deve essere booleano"),
            "config.value.boolean",
            "{context} campo {field} deve essere booleano",
            "{context} le champ {field} doit être booléen",
            [("context", context.to_owned()), ("field", field.to_owned())],
        )),
    }
    })
}

pub(in crate::config) fn optional_positive_integer(
    table: &Table,
    field: &str,
    context: &str,
    default: i64,
) -> Result<i64, OperationError> {
    trace_config_call!("config::validation::optional_positive_integer", ["field" => &field, "context" => &context, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    match table.get(field) {
        None => Ok(default),
        Some(Value::Integer(value)) if *value > 0 => Ok(*value),
        Some(_) => Err(error_with_template(
            format!("{context} campo {field} deve essere un intero positivo"),
            "config.value.positive_integer",
            "{context} campo {field} deve essere un intero positivo",
            "{context} le champ {field} doit être un entier positif",
            [("context", context.to_owned()), ("field", field.to_owned())],
        )),
    }
    })
}

pub(in crate::config) fn optional_choice(
    table: &Table,
    field: &str,
    context: &str,
    choices: &[&str],
    default: &str,
) -> Result<String, OperationError> {
    trace_config_call!("config::validation::optional_choice", ["field" => &field, "context" => &context, "choices" => choices, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let Some(value) = table.get(field) else {
        return Ok(default.to_owned());
    };
    let Some(choice) = value.as_str() else {
        let allowed = choices.join(", ");
        return Err(error_with_template(
            format!("{context} campo {field} deve essere uno tra: {allowed}"),
            "config.value.choice",
            "{context} campo {field} deve essere uno tra: {choices}",
            "{context} le champ {field} doit être l'une des valeurs suivantes : {choices}",
            [
                ("context", context.to_owned()),
                ("field", field.to_owned()),
                ("choices", allowed),
            ],
        ));
    };
    if choices.contains(&choice) {
        Ok(choice.to_owned())
    } else {
        let mut sorted = choices.to_vec();
        sorted.sort_unstable();
        let allowed = sorted.join(", ");
        Err(error_with_template(
            format!("{context} campo {field} deve essere uno tra: {allowed}"),
            "config.value.choice",
            "{context} campo {field} deve essere uno tra: {choices}",
            "{context} le champ {field} doit être l'une des valeurs suivantes : {choices}",
            [
                ("context", context.to_owned()),
                ("field", field.to_owned()),
                ("choices", allowed),
            ],
        ))
    }
    })
}

pub(in crate::config) fn optional_color(
    table: &Table,
    field: &str,
    context: &str,
    default: &str,
) -> Result<String, OperationError> {
    trace_config_call!("config::validation::optional_color", ["field" => &field, "context" => &context, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let Some(value) = table.get(field) else {
        return Ok(default.to_owned());
    };
    let Some(color) = value.as_str() else {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere un colore #rrggbb"),
            "config.value.color",
            "{context} campo {field} deve essere un colore #rrggbb",
            "{context} le champ {field} doit être une couleur #rrggbb",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    };
    let bytes = color.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        Ok(color.to_ascii_lowercase())
    } else {
        Err(error_with_template(
            format!("{context} campo {field} deve essere un colore #rrggbb"),
            "config.value.color",
            "{context} campo {field} deve essere un colore #rrggbb",
            "{context} le champ {field} doit être une couleur #rrggbb",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ))
    }
    })
}

pub(in crate::config) fn optional_short_string(
    table: &Table,
    field: &str,
    context: &str,
    default: &str,
) -> Result<String, OperationError> {
    trace_config_call!("config::validation::optional_short_string", ["field" => &field, "context" => &context, "default" => &default], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let Some(value) = table.get(field) else {
        return Ok(default.to_owned());
    };
    let Some(string) = value.as_str() else {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa"),
            "config.value.string",
            "{context} campo {field} deve essere una stringa",
            "{context} le champ {field} doit être une chaîne",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    };
    let rendered = string.trim();
    if rendered.chars().count() > 120 {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere al massimo 120 caratteri"),
            "config.value.max_length",
            "{context} campo {field} deve essere al massimo 120 caratteri",
            "{context} le champ {field} doit contenir au plus 120 caractères",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    }
    Ok(rendered.to_owned())
    })
}

pub(in crate::config) fn optional_float(
    table: &Table,
    field: &str,
    context: &str,
    default: f64,
    minimum: f64,
    maximum: f64,
) -> Result<f64, OperationError> {
    trace_config_call!("config::validation::optional_float", ["field" => &field, "context" => &context, "default" => &default, "minimum" => &minimum, "maximum" => &maximum], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let Some(value) = table.get(field) else {
        return Ok(default);
    };
    let number = match value {
        Value::Integer(integer) => *integer as f64,
        Value::Float(float) => *float,
        _ => {
            return Err(error_with_template(
                format!("{context} campo {field} deve essere un numero"),
                "config.value.number",
                "{context} campo {field} deve essere un numero",
                "{context} le champ {field} doit être un nombre",
                [("context", context.to_owned()), ("field", field.to_owned())],
            ));
        }
    };
    if !number.is_finite() || number < minimum || number > maximum {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere tra {minimum} e {maximum}"),
            "config.value.number_range",
            "{context} campo {field} deve essere tra {minimum} e {maximum}",
            "{context} le champ {field} doit être compris entre {minimum} et {maximum}",
            [
                ("context", context.to_owned()),
                ("field", field.to_owned()),
                ("minimum", minimum.to_string()),
                ("maximum", maximum.to_string()),
            ],
        ));
    }
    Ok(number)
    })
}

pub(in crate::config) fn optional_string_list(
    table: &Table,
    field: &str,
    context: &str,
) -> Result<Vec<String>, OperationError> {
    trace_config_call!("config::validation::optional_string_list", ["field" => &field, "context" => &context], paths [], fields ["table" => trace_toml_table(table)], result_trace trace_operation_result, || {
    let Some(value) = table.get(field) else {
        return Ok(Vec::new());
    };
    let Some(values) = value.as_array() else {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere una lista di stringhe"),
            "config.value.string_list",
            "{context} campo {field} deve essere una lista di stringhe",
            "{context} le champ {field} doit être une liste de chaînes",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    };
    values
        .iter()
        .map(|value| match value.as_str() {
            Some(string) if !string.trim().is_empty() => Ok(string.trim().to_owned()),
            _ => Err(error_with_template(
                format!("{context} campo {field} deve contenere solo stringhe non vuote"),
                "config.value.nonempty_string_list",
                "{context} campo {field} deve contenere solo stringhe non vuote",
                "{context} le champ {field} ne doit contenir que des chaînes non vides",
                [("context", context.to_owned()), ("field", field.to_owned())],
            )),
        })
        .collect()
    })
}
