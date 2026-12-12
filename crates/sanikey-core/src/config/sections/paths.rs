//! Shared optional path validation for configuration sections.

use super::super::trace::{trace_config_call, trace_optional_path_result, trace_toml_table};
use super::super::validation::{error_with_template, resolve_path};
use crate::operation::OperationError;
use std::path::{Path, PathBuf};
use toml::Table;

pub(in crate::config) fn optional_path(
    table: &Table,
    field: &str,
    context: &str,
    base_dir: &Path,
    default: Option<&Path>,
) -> Result<Option<PathBuf>, OperationError> {
    trace_config_call!("config::optional_path", ["field" => &field, "context" => &context], paths ["base_dir" => base_dir], fields ["table" => trace_toml_table(table), "default_native_path" => super::super::trace::trace_optional_path(default)], result_paths trace_optional_path_result, || {
    let Some(value) = table.get(field) else {
        return Ok(default.map(Path::to_path_buf));
    };
    let Some(value) = value.as_str() else {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota"),
            "config.field.string_required",
            "{context} campo {field} deve essere una stringa non vuota",
            "{context} le champ {field} doit être une chaîne non vide",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    };
    if value.trim().is_empty() {
        return Err(error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota"),
            "config.field.string_required",
            "{context} campo {field} deve essere una stringa non vuota",
            "{context} le champ {field} doit être une chaîne non vide",
            [("context", context.to_owned()), ("field", field.to_owned())],
        ));
    }
    let path = resolve_path(value.trim(), base_dir);
    if !path.exists() {
        let displayed_path = path.display().to_string();
        return Err(error_with_template(
            format!("{context} campo {field} percorso inesistente: {displayed_path}"),
            "config.path.not_found",
            "{context} campo {field} percorso inesistente: {path}",
            "{context} le chemin du champ {field} est introuvable : {path}",
            [
                ("context", context.to_owned()),
                ("field", field.to_owned()),
                ("path", displayed_path),
            ],
        ));
    }
    Ok(Some(path))
    })
}
