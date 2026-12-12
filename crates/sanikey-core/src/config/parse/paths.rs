//! Filesystem path expansion and configuration-relative resolution.

use super::super::trace::{trace_config_call, trace_path, trace_path_result, trace_toml_table};
use super::super::validation::{
    error_with_template, expand_user_path, required_string, resolve_path,
};
use crate::operation::OperationError;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn resolve_person_path(
    table: &toml::Table,
    field: &str,
    index: usize,
    base_dir: &Path,
) -> Result<PathBuf, OperationError> {
    trace_config_call!("config::resolve_person_path", ["field" => &field, "index" => &index], paths ["base_dir" => base_dir], fields ["table" => trace_toml_table(table)], result_paths trace_path_result, || {
    let context = format!("voce [[person]] {index}");
    let value = required_string(table, field, &context).map_err(|_| {
        error_with_template(
            format!("{context} campo {field} deve essere una stringa non vuota"),
            "config.person.field.string_required",
            "voce [[person]] {index} campo {field} deve essere una stringa non vuota",
            "personne [[person]] {index} le champ {field} doit être une chaîne non vide",
            [("index", index.to_string()), ("field", field.to_owned())],
        )
    })?;
    Ok(resolve_path(&value, base_dir))
    })
}

pub(in crate::config) fn path_base(config_path: &Path) -> Result<PathBuf, OperationError> {
    trace_config_call!("config::path_base", [], paths ["config_path" => config_path], result_paths trace_path_result, || {
    let resolved = absolute_non_strict(config_path)?;
    let parent = resolved.parent().unwrap_or_else(|| Path::new("."));
    if parent.file_name().is_some_and(|name| name == "config") {
        Ok(parent.parent().unwrap_or(parent).to_path_buf())
    } else {
        Ok(parent.to_path_buf())
    }
    })
}

pub(super) fn expand_path(path: &Path) -> PathBuf {
    trace_config_call!("config::expand_path", [], paths ["path" => path], result_paths trace_path, || {
        path.to_str()
            .map(expand_user_path)
            .unwrap_or_else(|| path.to_path_buf())
    })
}

pub(in crate::config) fn absolute_non_strict(path: &Path) -> Result<PathBuf, OperationError> {
    trace_config_call!("config::absolute_non_strict", [], paths ["path" => path], result_paths trace_path_result, || {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|cause| {
                error_with_template(
                    format!("directory corrente non disponibile: {cause}"),
                    "config.cwd.unavailable",
                    "directory corrente non disponibile: {cause}",
                    "répertoire courant indisponible : {cause}",
                    [("cause", cause.to_string())],
                )
            })?
            .join(path)
    };
    let parent = absolute.parent().unwrap_or_else(|| Path::new("."));
    let filename = absolute.file_name();
    let canonical_parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    Ok(match filename {
        Some(name) => canonical_parent.join(name),
        None => canonical_parent,
    })
    })
}
