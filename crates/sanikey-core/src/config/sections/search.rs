//! Search section and ordered dictionary parsing.

use super::super::trace::{
    trace_config_call, trace_operation_result, trace_optional_path, trace_optional_toml_value,
    trace_search_result, trace_toml_value,
};
use super::super::validation::{
    error_with_template, optional_positive_integer, reject_unknown, table_or_empty,
};
use super::super::{SearchConfig, SearchDictionary};
use super::paths::optional_path;
use crate::operation::OperationError;
use indexmap::IndexMap;
use std::fs;
use std::path::Path;
use toml::Value;

const SEARCH_FIELDS: &[&str] = &["advanced_index_warning_mb", "dictionary"];
pub(in crate::config) fn parse_search(
    value: &Value,
    context: &str,
    base_dir: &Path,
    base: Option<&SearchConfig>,
) -> Result<SearchConfig, OperationError> {
    trace_config_call!(
        "config::parse_search",
        ["context" => &context, "base" => &base],
        paths ["base_dir" => base_dir],
        fields ["value" => trace_toml_value(value), "base_dictionary_path" => trace_optional_path(base.and_then(|config| config.dictionary.as_deref()))],
        result_paths trace_search_result,
        || {
    let table = table_or_empty(Some(value), context)?;
    reject_unknown(&table, SEARCH_FIELDS, context)?;
    let defaults = base.cloned().unwrap_or_default();
    let dictionary = optional_path(
        &table,
        "dictionary",
        context,
        base_dir,
        defaults.dictionary.as_deref(),
    )?;
    let dictionary_data = if dictionary == defaults.dictionary {
        defaults.dictionary_data
    } else {
        load_search_dictionary(dictionary.as_deref(), context)?
    };
    Ok(SearchConfig {
        dictionary,
        dictionary_data,
        advanced_index_warning_mb: optional_positive_integer(
            &table,
            "advanced_index_warning_mb",
            context,
            defaults.advanced_index_warning_mb,
        )?,
    })
        }
    )
}

fn load_search_dictionary(
    path: Option<&Path>,
    context: &str,
) -> Result<SearchDictionary, OperationError> {
    trace_config_call!(
        "config::load_search_dictionary",
        ["context" => &context],
        paths [],
        fields ["path_native" => trace_optional_path(path)],
        result_trace trace_operation_result,
        || {
    let Some(path) = path else {
        return Ok(SearchDictionary::default());
    };
    let source = fs::read_to_string(path).map_err(|cause| {
        let displayed_path = path.display().to_string();
        error_with_template(
            format!("impossibile leggere dizionario {context} in {displayed_path}: {cause}"),
            "config.dictionary.read_failed",
            "impossibile leggere dizionario {context} in {path}: {cause}",
            "impossible de lire le dictionnaire {context} dans {path} : {cause}",
            [
                ("context", context.to_owned()),
                ("path", displayed_path),
                ("cause", cause.to_string()),
            ],
        )
    })?;
    let value: Value = toml::from_str(&source).map_err(|cause| {
        let displayed_path = path.display().to_string();
        error_with_template(
            format!("TOML non valido in {displayed_path}: {cause}"),
            "config.toml.invalid",
            "TOML non valido in {path}: {cause}",
            "TOML invalide dans {path} : {cause}",
            [("path", displayed_path), ("cause", cause.to_string())],
        )
    })?;
    parse_search_dictionary_data(&value, context)
        }
    )
}

pub(in crate::config) fn parse_search_dictionary_data(
    value: &Value,
    context: &str,
) -> Result<SearchDictionary, OperationError> {
    trace_config_call!(
        "config::parse_search_dictionary_data",
        ["context" => &context],
        paths [],
        fields ["value" => trace_toml_value(value)],
        result_trace trace_operation_result,
        || {
    let table = value.as_table().ok_or_else(|| {
        error_with_template(
            format!("{context} dizionario deve essere una tabella"),
            "config.dictionary.table",
            "{context} dizionario deve essere una tabella",
            "{context} le dictionnaire doit être une table",
            [("context", context.to_owned())],
        )
    })?;
    let mut unknown: Vec<_> = table
        .keys()
        .filter(|key| !["terms", "months"].contains(&key.as_str()))
        .cloned()
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        let sections = unknown.join(", ");
        return Err(error_with_template(
            format!("{context} dizionario sezioni sconosciute: {sections}"),
            "config.dictionary.sections_unknown",
            "{context} dizionario sezioni sconosciute: {sections}",
            "{context} dictionnaire : sections inconnues : {sections}",
            [("context", context.to_owned()), ("sections", sections)],
        ));
    }
    let terms = parse_dictionary_section(table.get("terms"), &format!("{context}.terms"))?;
    let months = parse_dictionary_section(table.get("months"), &format!("{context}.months"))?;
    Ok(SearchDictionary { terms, months })
        }
    )
}

fn parse_dictionary_section(
    value: Option<&Value>,
    context: &str,
) -> Result<IndexMap<String, Vec<String>>, OperationError> {
    trace_config_call!("config::parse_dictionary_section", ["context" => &context], paths [], fields ["value" => trace_optional_toml_value(value)], result_trace trace_operation_result, || {
    let Some(value) = value else {
        return Ok(IndexMap::new());
    };
    let table = value.as_table().ok_or_else(|| {
        error_with_template(
            format!("{context} deve essere una tabella"),
            "config.value.table",
            "{context} deve essere una tabella",
            "{context} doit être une table",
            [("context", context.to_owned())],
        )
    })?;
    let mut parsed = IndexMap::new();
    for (key, raw_values) in table {
        if key.trim().is_empty() {
            return Err(error_with_template(
                format!("{context} chiavi devono essere stringhe non vuote"),
                "config.dictionary.keys.nonempty_strings",
                "{context} chiavi devono essere stringhe non vuote",
                "{context} les clés doivent être des chaînes non vides",
                [("context", context.to_owned())],
            ));
        }
        let values = raw_values
            .as_array()
            .filter(|values| !values.is_empty())
            .ok_or_else(|| {
                let key_context = format!("{context}.{key}");
                error_with_template(
                    format!("{key_context} deve essere una lista non vuota di stringhe"),
                    "config.dictionary.values.nonempty_string_list",
                    "{key_context} deve essere una lista non vuota di stringhe",
                    "{key_context} doit être une liste non vide de chaînes",
                    [("key_context", key_context)],
                )
            })?;
        let mut expanded = Vec::with_capacity(values.len());
        for value in values {
            let Some(value) = value.as_str().filter(|value| !value.trim().is_empty()) else {
                let key_context = format!("{context}.{key}");
                return Err(error_with_template(
                    format!("{key_context} deve contenere solo stringhe non vuote"),
                    "config.dictionary.values.nonempty_strings",
                    "{key_context} deve contenere solo stringhe non vuote",
                    "{key_context} ne doit contenir que des chaînes non vides",
                    [("key_context", key_context)],
                ));
            };
            expanded.push(value.trim().to_owned());
        }
        parsed.insert(key.trim().to_owned(), expanded);
    }
    Ok(parsed)
    })
}
