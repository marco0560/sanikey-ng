//! Validazione dei tipi primitivi nei metadati TOML.

use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{
    TraceField, TraceValue, trace_sensitive_text, trace_toml_table, trace_toml_value,
};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use std::path::Path;
use toml::{Table, Value};

pub(super) fn require_table<'a>(
    value: &'a Value,
    path: &Path,
    index: usize,
) -> Result<&'a Table, OperationError> {
    trace_metadata_call(
        "metadata::require_table",
        || {
            vec![
                TraceField::new("raw_value", trace_toml_value(value)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            value.as_table().ok_or_else(|| {
                let path = path.display().to_string();
                value_error_with_localized_message(
                    format!("{path}: elemento {index} deve essere una tabella"),
                    value_message(
                        "metadata.value.expected_table",
                        "{path}: elemento {index} deve essere una tabella",
                        "{path} : l’élément {index} doit être une table",
                    )
                    .with_argument("path", path)
                    .with_argument("index", index.to_string()),
                )
            })
        },
        |result| TraceValue::data(result.is_ok()),
    )
}

pub(super) fn required_string(
    item: &Table,
    field: &str,
    path: &Path,
    index: usize,
) -> Result<String, OperationError> {
    trace_metadata_call(
        "metadata::required_string",
        || {
            vec![
                TraceField::new("field", TraceValue::data(field)),
                TraceField::new("value", trace_named_toml_value(field, item.get(field))),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            let value = item.get(field).and_then(Value::as_str).map(str::trim);
            match value {
                Some(value) if !value.is_empty() => Ok(value.to_owned()),
                _ => {
                    let path = path.display().to_string();
                    Err(value_error_with_localized_message(
                        format!(
                            "{path}: elemento {index} campo {field} deve essere una stringa non vuota"
                        ),
                        value_message(
                            "metadata.value.required_string",
                            "{path}: elemento {index} campo {field} deve essere una stringa non vuota",
                            "{path} : l’élément {index}, champ {field}, doit être une chaîne non vide",
                        )
                        .with_argument("path", path)
                        .with_argument("index", index.to_string())
                        .with_argument("field", field.to_owned()),
                    ))
                }
            }
        },
        trace_metadata_result,
    )
}

pub(super) fn optional_string(item: &Table, field: &str) -> Result<Option<String>, OperationError> {
    trace_metadata_call(
        "metadata::optional_string",
        || {
            vec![
                TraceField::new("field", TraceValue::data(field)),
                TraceField::new("value", trace_named_toml_value(field, item.get(field))),
            ]
        },
        || match item.get(field) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.trim().to_owned())),
            Some(_) => Err(value_error_with_localized_message(
                format!("campo {field} deve essere una stringa"),
                value_message(
                    "metadata.value.optional_string",
                    "campo {field} deve essere una stringa",
                    "le champ {field} doit être une chaîne",
                )
                .with_argument("field", field.to_owned()),
            )),
        },
        trace_metadata_result,
    )
}

pub(super) fn optional_bool(
    item: &Table,
    field: &str,
    default: bool,
    path: &Path,
    index: usize,
) -> Result<bool, OperationError> {
    trace_metadata_call(
        "metadata::optional_bool",
        || {
            vec![
                TraceField::new("field", TraceValue::data(field)),
                TraceField::new("default", TraceValue::data(default)),
                TraceField::new("value", trace_named_toml_value(field, item.get(field))),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || match item.get(field) {
            None => Ok(default),
            Some(Value::Boolean(value)) => Ok(*value),
            Some(_) => {
                let path = path.display().to_string();
                Err(value_error_with_localized_message(
                    format!("{path}: elemento {index} campo {field} deve essere booleano"),
                    value_message(
                        "metadata.value.optional_boolean",
                        "{path}: elemento {index} campo {field} deve essere booleano",
                        "{path} : l’élément {index}, champ {field}, doit être un booléen",
                    )
                    .with_argument("path", path)
                    .with_argument("index", index.to_string())
                    .with_argument("field", field.to_owned()),
                ))
            }
        },
        trace_metadata_result,
    )
}

pub(super) fn optional_float(
    item: &Table,
    field: &str,
    path: &Path,
    index: usize,
) -> Result<Option<f64>, OperationError> {
    trace_metadata_call(
        "metadata::optional_float",
        || {
            vec![
                TraceField::new("field", TraceValue::data(field)),
                TraceField::new("value", trace_named_toml_value(field, item.get(field))),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || match item.get(field) {
            None => Ok(None),
            Some(Value::Integer(value)) => Ok(Some(*value as f64)),
            Some(Value::Float(value)) => Ok(Some(*value)),
            Some(_) => {
                let path = path.display().to_string();
                Err(value_error_with_localized_message(
                    format!("{path}: elemento {index} campo {field} deve essere numerico"),
                    value_message(
                        "metadata.value.optional_number",
                        "{path}: elemento {index} campo {field} deve essere numerico",
                        "{path} : l’élément {index}, champ {field}, doit être numérique",
                    )
                    .with_argument("path", path)
                    .with_argument("index", index.to_string())
                    .with_argument("field", field.to_owned()),
                ))
            }
        },
        trace_metadata_result,
    )
}

pub(super) fn string_tuple(
    value: Option<&Value>,
    path: &Path,
    field: &str,
    index: usize,
) -> Result<Vec<String>, OperationError> {
    trace_metadata_call(
        "metadata::string_tuple",
        || {
            vec![
                TraceField::new("field", TraceValue::data(field)),
                TraceField::new("value", trace_named_toml_value(field, value)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            let Some(value) = value else {
                return Ok(Vec::new());
            };
            let Some(values) = value.as_array() else {
                let path = path.display().to_string();
                return Err(value_error_with_localized_message(
                    format!(
                        "{path}: elemento {index} campo {field} deve essere un array di stringhe"
                    ),
                    value_message(
                        "metadata.value.string_array_required",
                        "{path}: elemento {index} campo {field} deve essere un array di stringhe",
                        "{path} : l’élément {index}, champ {field}, doit être un tableau de chaînes",
                    )
                    .with_argument("path", path)
                    .with_argument("index", index.to_string())
                    .with_argument("field", field.to_owned()),
                ));
            };
            let mut result = Vec::with_capacity(values.len());
            for value in values {
                let Some(value) = value.as_str() else {
                    let path = path.display().to_string();
                    return Err(value_error_with_localized_message(
                        format!(
                            "{path}: elemento {index} campo {field} deve contenere solo stringhe"
                        ),
                        value_message(
                            "metadata.value.string_array_element_required",
                            "{path}: elemento {index} campo {field} deve contenere solo stringhe",
                            "{path} : l’élément {index}, champ {field}, ne doit contenir que des chaînes",
                        )
                        .with_argument("path", path)
                        .with_argument("index", index.to_string())
                        .with_argument("field", field.to_owned()),
                    ));
                };
                let value = value.trim();
                if !value.is_empty() {
                    result.push(value.to_owned());
                }
            }
            Ok(result)
        },
        trace_metadata_result,
    )
}

fn trace_named_toml_value(field: &str, value: Option<&Value>) -> TraceValue {
    trace_metadata_call(
        "metadata::trace_named_toml_value",
        || {
            let mut table = Table::new();
            if let Some(value) = value {
                table.insert(field.to_owned(), value.clone());
            }
            vec![
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("value", trace_toml_table(&table)),
            ]
        },
        || {
            let mut table = Table::new();
            if let Some(value) = value {
                table.insert(field.to_owned(), value.clone());
            }
            trace_toml_table(&table)
        },
        TraceValue::clone,
    )
}

pub(super) fn value_error(message: impl Into<String>) -> OperationError {
    value_error_inner(message.into(), None)
}

fn value_error_with_localized_message(
    message: impl Into<String>,
    localized_message: LocalizedMessage,
) -> OperationError {
    value_error_inner(message.into(), Some(localized_message))
}

fn value_error_inner(
    message: String,
    localized_message: Option<LocalizedMessage>,
) -> OperationError {
    trace_metadata_call(
        "metadata::value_error",
        Vec::new,
        || {
            let error = if super::METADATA_DRAFT_TRACE_ACTIVE.with(std::cell::Cell::get) {
                OperationError::new_secret(ErrorCode::Configuration, message)
            } else {
                OperationError::new(ErrorCode::Configuration, message)
            };
            match localized_message {
                Some(localized) => error.with_localized_message(localized),
                None => error,
            }
        },
        |result| {
            TraceValue::record(&[
                TraceField::new("code", TraceValue::data(result.code().as_str())),
                TraceField::new("message", result.trace_message_projection()),
            ])
        },
    )
}

fn value_message(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
) -> LocalizedMessage {
    let message = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let [english, german, spanish, chinese, arabic] = match id {
        "metadata.value.expected_table" => [
            "{path}: item {index} must be a table",
            "{path}: Element {index} muss eine Tabelle sein",
            "{path}: el elemento {index} debe ser una tabla",
            "{path}：项目 {index} 必须是表",
            "{path}: يجب أن يكون العنصر {index} جدولًا",
        ],
        "metadata.value.required_string" => [
            "{path}: item {index} field {field} must be a nonempty string",
            "{path}: Feld {field} von Element {index} muss eine nicht leere Zeichenfolge sein",
            "{path}: el campo {field} del elemento {index} debe ser una cadena no vacía",
            "{path}：项目 {index} 的字段 {field} 必须是非空字符串",
            "{path}: يجب أن يكون الحقل {field} للعنصر {index} سلسلة نصية غير فارغة",
        ],
        "metadata.value.optional_string" => [
            "Field {field} must be a string",
            "Feld {field} muss eine Zeichenfolge sein",
            "El campo {field} debe ser una cadena",
            "字段 {field} 必须是字符串",
            "يجب أن يكون الحقل {field} سلسلة نصية",
        ],
        "metadata.value.optional_boolean" => [
            "{path}: item {index} field {field} must be a boolean",
            "{path}: Feld {field} von Element {index} muss ein boolescher Wert sein",
            "{path}: el campo {field} del elemento {index} debe ser booleano",
            "{path}：项目 {index} 的字段 {field} 必须是布尔值",
            "{path}: يجب أن يكون الحقل {field} للعنصر {index} قيمة منطقية",
        ],
        "metadata.value.optional_number" => [
            "{path}: item {index} field {field} must be numeric",
            "{path}: Feld {field} von Element {index} muss eine Zahl sein",
            "{path}: el campo {field} del elemento {index} debe ser numérico",
            "{path}：项目 {index} 的字段 {field} 必须是数值",
            "{path}: يجب أن يكون الحقل {field} للعنصر {index} قيمة عددية",
        ],
        "metadata.value.string_array_required" => [
            "{path}: item {index} field {field} must be an array of strings",
            "{path}: Feld {field} von Element {index} muss ein Array von Zeichenfolgen sein",
            "{path}: el campo {field} del elemento {index} debe ser una matriz de cadenas",
            "{path}：项目 {index} 的字段 {field} 必须是字符串数组",
            "{path}: يجب أن يكون الحقل {field} للعنصر {index} مصفوفة سلاسل نصية",
        ],
        "metadata.value.string_array_element_required" => [
            "{path}: item {index} field {field} must contain only strings",
            "{path}: Feld {field} von Element {index} darf nur Zeichenfolgen enthalten",
            "{path}: el campo {field} del elemento {index} debe contener solo cadenas",
            "{path}：项目 {index} 的字段 {field} 只能包含字符串",
            "{path}: يجب ألا يحتوي الحقل {field} للعنصر {index} إلا على سلاسل نصية",
        ],
        _ => return message,
    };
    message
        .with_template(OperationLocale::ENGLISH, english)
        .with_template(OperationLocale::GERMAN, german)
        .with_template(OperationLocale::SPANISH, spanish)
        .with_template(OperationLocale::CHINESE, chinese)
        .with_template(OperationLocale::ARABIC, arabic)
}

#[cfg(test)]
mod tests {
    use super::{
        optional_bool, optional_float, optional_string, require_table, required_string,
        string_tuple,
    };
    use crate::operation::{OperationLocale, OperationMessageId};
    use std::path::Path;
    use toml::{Table, Value};

    fn assert_localized_error(
        error: crate::operation::OperationError,
        expected_id: &'static str,
        expected_french: &str,
    ) {
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some(expected_id)
        );
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some(expected_french)
        );
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some(error.message())
        );
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated metadata value");
            assert_ne!(rendered, error.message());
            assert!(!rendered.contains('{'), "{rendered}");
        }
        assert_eq!(error.localized_message(OperationLocale::new("ja")), None);
        assert_eq!(
            error.trace_message_projection().to_json(),
            crate::logging::trace_sensitive_text(error.message()).to_json()
        );
    }

    #[test]
    fn metadata_value_errors_render_structured_french_without_changing_raw_messages() {
        let path = Path::new("/private/metadata.toml");
        let table = "name = 17\nflag = \"true\"\namount = \"1\"\nitems = [\"valid\", 17]\n"
            .parse::<Table>()
            .expect("table TOML synthétique");

        let error = require_table(&Value::String("text".into()), path, 2)
            .expect_err("une valeur non table est refusée");
        assert_localized_error(
            error,
            "metadata.value.expected_table",
            "/private/metadata.toml : l’élément 2 doit être une table",
        );

        let error = required_string(&table, "name", path, 3)
            .expect_err("une chaîne obligatoire de type incorrect est refusée");
        assert_localized_error(
            error,
            "metadata.value.required_string",
            "/private/metadata.toml : l’élément 3, champ name, doit être une chaîne non vide",
        );

        let error = optional_string(&table, "name")
            .expect_err("une chaîne facultative de type incorrect est refusée");
        assert_localized_error(
            error,
            "metadata.value.optional_string",
            "le champ name doit être une chaîne",
        );

        let error = optional_bool(&table, "flag", false, path, 4)
            .expect_err("un booléen facultatif de type incorrect est refusé");
        assert_localized_error(
            error,
            "metadata.value.optional_boolean",
            "/private/metadata.toml : l’élément 4, champ flag, doit être un booléen",
        );

        let error = optional_float(&table, "amount", path, 5)
            .expect_err("un nombre facultatif de type incorrect est refusé");
        assert_localized_error(
            error,
            "metadata.value.optional_number",
            "/private/metadata.toml : l’élément 5, champ amount, doit être numérique",
        );

        let error = string_tuple(Some(&Value::Integer(1)), path, "items", 6)
            .expect_err("une valeur qui n’est pas un tableau est refusée");
        assert_localized_error(
            error,
            "metadata.value.string_array_required",
            "/private/metadata.toml : l’élément 6, champ items, doit être un tableau de chaînes",
        );

        let error = string_tuple(table.get("items"), path, "items", 7)
            .expect_err("un tableau qui contient une valeur non texte est refusé");
        assert_localized_error(
            error,
            "metadata.value.string_array_element_required",
            "/private/metadata.toml : l’élément 7, champ items, ne doit contenir que des chaînes",
        );
    }

    #[test]
    fn localized_metadata_error_keeps_secret_draft_trace_projection() {
        let table = "name = 17"
            .parse::<Table>()
            .expect("table TOML synthétique");
        let previous =
            super::super::METADATA_DRAFT_TRACE_ACTIVE.with(|active| active.replace(true));
        let error = required_string(&table, "name", Path::new("/private/metadata.toml"), 1)
            .expect_err("valore sintetico non valido");
        super::super::METADATA_DRAFT_TRACE_ACTIVE.with(|active| active.set(previous));

        assert_eq!(
            error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("/private/metadata.toml : l’élément 1, champ name, doit être une chaîne non vide")
        );
    }
}
