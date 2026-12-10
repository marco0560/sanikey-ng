//! Import tabellare delle osservazioni longitudinali.

use crate::logging::{
    Component, TraceField, TraceValue, redact_secret_assignments, trace_current, trace_json_value,
    trace_sensitive_text, trace_toml_table, trace_toml_value,
};
use crate::metadata::{ObservationPoint, ObservationSeries};
use crate::operation::{ErrorCode, OperationError};
use calamine::{Data, Reader, open_workbook_auto};
use chrono::NaiveDate;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

const MANIFEST_FILE: &str = "observation_imports.toml";
const OUTPUT_DIR: &str = "observations/imported";
const DIVERGENT_LAYOUT_GUIDANCE: &str = "questo controllo non modifica i file. Fare prima un backup privato di observations e confrontare per serie id, nome, tipo, unità e descrizione; confrontare i punti per id, data, fonte e valore. Per mantenere Python, verificare gli hash nel suo import_state.toml, conservare observations/series.toml e i punti Python, archiviare observations/imported e poi validare. Per mantenere Rust, riportare nel manifest o nelle fonti correnti i dati Python da conservare e rieseguire l'importazione Rust. Poi riconciliare observations/series.toml voce per voce: mantenere nel file le serie curate; copiare nel backup e rimuovere solo le voci generate di cui è verificata l'origine. Se una voce è dubbia, fermarsi senza toccare il file. Spostare nel backup i file punto Python e import_state.toml, validare e ricaricare i metadati.";
const STALE_PYTHON_LAYOUT_GUIDANCE: &str = "questo controllo non modifica i file. Fare prima un backup privato di observations e confrontare per serie id, nome, tipo, unità e descrizione; confrontare i punti per id, data, fonte e valore. Per mantenere Python, ripristinare il manifest e le fonti che corrispondono agli hash nel suo import_state.toml; se non sono disponibili, fermarsi. Per mantenere Rust, riportare nel manifest o nelle fonti correnti i dati Python da conservare e rieseguire l'importazione Rust. Poi riconciliare observations/series.toml voce per voce: mantenere nel file le serie curate; copiare nel backup e rimuovere solo le voci generate di cui è verificata l'origine. Se una voce è dubbia, fermarsi senza toccare il file. Spostare nel backup i file punto Python e import_state.toml, poi validare e ricaricare i metadati.";
const UNCOMPARABLE_LAYOUT_GUIDANCE: &str = "questo controllo non modifica i file. Fare un backup privato di observations, verificare manualmente entrambi i layout e gli hash in import_state.toml, poi applicare la procedura di riconciliazione per singola serie; se la provenienza di una serie non è chiara, fermarsi senza archiviare.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObservationImportLayout {
    PythonBaseline,
    RustIsolated,
}

fn trace_observation_call<T>(
    function: &'static str,
    arguments: impl FnOnce() -> Vec<TraceField>,
    action: impl FnOnce() -> T,
    result: impl FnOnce(&T) -> TraceValue,
) -> T {
    let wrapper_trace = trace_current(
        Component::Core,
        "observation_imports::trace_observation_call",
        || {
            // These FnOnce adapters contain arbitrary behavior and have no value projection.
            vec![
                TraceField::new("function", trace_sensitive_text(function)),
                TraceField::new(
                    "arguments_callback",
                    TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "action_callback",
                    TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "result_callback",
                    TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
                ),
            ]
        },
    );
    let trace = trace_current(Component::Core, function, arguments);
    let value = action();
    let projected_result = trace.as_ref().map(|_| result(&value));
    if let (Some(trace), Some(projected_result)) = (trace, &projected_result) {
        let _ = trace.finish(projected_result.clone());
    }
    if let Some(trace) = wrapper_trace {
        // The child's projector is available only when its span was opened.
        let _ = trace.finish(projected_result.unwrap_or(TraceValue::Omitted(
            crate::logging::TraceOmission::UnsupportedType,
        )));
    }
    value
}

fn trace_operation_result<T: std::fmt::Debug>(result: &Result<T, OperationError>) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_operation_result",
        || {
            vec![TraceField::new(
                "result",
                // Generic Debug values cannot be classified until their projection runs.
                TraceValue::Omitted(crate::logging::TraceOmission::UnsupportedType),
            )]
        },
        || match result {
            Ok(value) => trace_sensitive_text(&format!("{value:#?}")),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_import_summary(
    result: &Result<ObservationImportResult, OperationError>,
    points: &[TracePointProjection],
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_import_summary",
        || {
            vec![
                TraceField::new(
                    "result_state",
                    TraceValue::data(if result.is_ok() { "ok" } else { "error" }),
                ),
                TraceField::new(
                    "error",
                    result
                        .as_ref()
                        .err()
                        .map(trace_error)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "series_count",
                    TraceValue::data(result.as_ref().map_or(0, |value| value.series.len())),
                ),
                TraceField::new(
                    "warning_count",
                    TraceValue::data(result.as_ref().map_or(0, |value| value.warnings.len())),
                ),
                TraceField::new(
                    "result_details",
                    match result {
                        Ok(value) => {
                            let optional_text = |text: Option<&str>| {
                                text.map(trace_sensitive_text)
                                    .map(|value| value.to_json())
                                    .unwrap_or(serde_json::Value::Null)
                            };
                            TraceValue::record(&[
                            TraceField::new(
                                "series",
                                TraceValue::Data(serde_json::Value::Array(
                                    value
                                        .series
                                        .iter()
                                        .map(|series| {
                                            serde_json::json!({
                                                "id": trace_sensitive_text(&series.id).to_json(),
                                                "name": trace_sensitive_text(&series.name).to_json(),
                                                "value_type": trace_sensitive_text(&series.value_type).to_json(),
                                                "unit": optional_text(series.unit.as_deref()),
                                                "description": optional_text(series.description.as_deref()),
                                                "warn_duplicate_same_day": series.warn_duplicate_same_day,
                                                "synonyms": series.synonyms.iter().map(|value| trace_sensitive_text(value).to_json()).collect::<Vec<_>>(),
                                                "parameter_rule_id": optional_text(series.parameter_rule_id.as_deref()),
                                                "parameter_rule_version": series.parameter_rule_version,
                                                "parameter_rule_digest": optional_text(series.parameter_rule_digest.as_deref()),
                                                "unit_variant": optional_text(series.unit_variant.as_deref()),
                                            })
                                        })
                                        .collect(),
                                )),
                            ),
                            TraceField::new(
                                "warnings",
                                trace_import_warnings(
                                    &value.warnings,
                                    value.points.as_slice(),
                                    points,
                                ),
                            ),
                        ])
                        }
                        Err(error) => trace_error(error),
                    },
                ),
                TraceField::new("point_count", TraceValue::data(points.len())),
                TraceField::new(
                    "points",
                    TraceValue::Data(serde_json::Value::Array(
                        points.iter().map(|point| point.value.to_json()).collect(),
                    )),
                ),
            ]
        },
        || match result {
            Ok(value) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new(
                    "series",
                    trace_sensitive_text(&format!("{:#?}", value.series)),
                ),
                TraceField::new(
                    "points",
                    TraceValue::Data(serde_json::Value::Array(
                        points.iter().map(|point| point.value.to_json()).collect(),
                    )),
                ),
                TraceField::new(
                    "warnings",
                    trace_import_warnings(&value.warnings, value.points.as_slice(), points),
                ),
            ]),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_points_result(
    result: &Result<Vec<ObservationPoint>, OperationError>,
    points: &[TracePointProjection],
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_points_result",
        || {
            vec![
                TraceField::new(
                    "result_state",
                    TraceValue::data(if result.is_ok() { "ok" } else { "error" }),
                ),
                TraceField::new(
                    "error",
                    result
                        .as_ref()
                        .err()
                        .map(trace_error)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new("point_count", TraceValue::data(points.len())),
                TraceField::new(
                    "points",
                    TraceValue::Data(serde_json::Value::Array(
                        points.iter().map(|point| point.value.to_json()).collect(),
                    )),
                ),
            ]
        },
        || match result {
            Ok(_) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new(
                    "points",
                    TraceValue::Data(serde_json::Value::Array(
                        points.iter().map(|point| point.value.to_json()).collect(),
                    )),
                ),
            ]),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_error(error: &OperationError) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_error",
        || {
            vec![
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ]
        },
        || {
            TraceValue::record(&[
                TraceField::new("code", TraceValue::data(error.code().as_str())),
                TraceField::new("message", error.trace_message_projection()),
            ])
        },
        TraceValue::clone,
    )
}

fn trace_error_message_from_cell(
    message: &str,
    source_column: Option<&str>,
    source_cell: &Cell,
) -> TraceValue {
    let project_message = || {
        let Some(column) = source_column else {
            return trace_sensitive_text(message);
        };
        let source_projection = trace_cell(column, Some(source_cell));
        if !trace_contains_secret(&source_projection.to_json()) {
            return trace_sensitive_text(message);
        }
        let Some(secret_text) =
            cell_text(source_cell, source_column).filter(|value| !value.is_empty())
        else {
            return TraceValue::Secret;
        };
        let mut parts = Vec::new();
        let mut remainder = message;
        while let Some((prefix, suffix)) = remainder.split_once(&secret_text) {
            parts.push(trace_sensitive_text(prefix).to_json());
            parts.push(TraceValue::Secret.to_json());
            remainder = suffix;
        }
        if parts.is_empty() {
            return TraceValue::Secret;
        }
        parts.push(trace_sensitive_text(remainder).to_json());
        TraceValue::data(serde_json::json!({"parts": parts}))
    };
    trace_observation_call(
        "observation_imports::trace_error_message_from_cell",
        || {
            vec![
                TraceField::new("message", project_message()),
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "source_cell",
                    trace_source_value(source_column, Some(source_cell)),
                ),
            ]
        },
        project_message,
        TraceValue::clone,
    )
}

fn config_error_from_cell(
    message: impl Into<String>,
    source_column: Option<&str>,
    source_cell: &Cell,
) -> OperationError {
    let message = message.into();
    let trace_message = trace_error_message_from_cell(&message, source_column, source_cell);
    let error =
        OperationError::new_with_trace_projection(ErrorCode::Configuration, message, trace_message);
    let trace = trace_current(
        Component::Core,
        "observation_imports::config_error_from_cell",
        || {
            vec![
                TraceField::new("message", error.trace_message_projection()),
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| trace_omission("source_column_provenance_unavailable")),
                ),
                TraceField::new(
                    "source_cell",
                    trace_source_value(source_column, Some(source_cell)),
                ),
            ]
        },
    );
    if let Some(trace) = trace {
        let _ = trace.finish(trace_error(&error));
    }
    if let Some(trace) = trace_current(Component::Core, "observation_imports::config_error", || {
        vec![TraceField::new("message", error.trace_message_projection())]
    }) {
        let _ = trace.finish(trace_error(&error));
    }
    error
}

fn trace_date_result(
    result: &Result<(Option<String>, Option<String>), OperationError>,
    source_column: Option<&str>,
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_date_result",
        || {
            vec![
                TraceField::new(
                    "result",
                    match result {
                        Ok((date, note)) => TraceValue::record(&[
                            TraceField::new(
                                "date",
                                trace_source_value(
                                    source_column,
                                    date.as_ref()
                                        .map(|value| Cell::Date(value.clone()))
                                        .as_ref(),
                                ),
                            ),
                            TraceField::new(
                                "note",
                                trace_source_value(
                                    source_column,
                                    note.as_ref()
                                        .map(|value| Cell::Text(value.clone()))
                                        .as_ref(),
                                ),
                            ),
                        ]),
                        Err(error) => trace_error(error),
                    },
                ),
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
            ]
        },
        || match result {
            Ok((date, note)) => TraceValue::record(&[
                TraceField::new(
                    "date",
                    trace_source_value(
                        source_column,
                        date.as_ref()
                            .map(|value| Cell::Date(value.clone()))
                            .as_ref(),
                    ),
                ),
                TraceField::new(
                    "note",
                    trace_source_value(
                        source_column,
                        note.as_ref()
                            .map(|value| Cell::Text(value.clone()))
                            .as_ref(),
                    ),
                ),
            ]),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_number_result(
    result: &Result<Option<f64>, OperationError>,
    source_column: Option<&str>,
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_number_result",
        || {
            vec![
                TraceField::new(
                    "result",
                    match result {
                        Ok(value) => TraceValue::record(&[TraceField::new(
                            "value",
                            trace_source_value(source_column, value.map(Cell::Number).as_ref()),
                        )]),
                        Err(error) => trace_error(error),
                    },
                ),
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
            ]
        },
        || match result {
            Ok(value) => TraceValue::record(&[TraceField::new(
                "value",
                trace_source_value(source_column, value.map(Cell::Number).as_ref()),
            )]),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_compound_result(
    result: &Result<HashMap<String, Cell>, OperationError>,
    source_column: Option<&str>,
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_compound_result",
        || {
            vec![
            TraceField::new(
                "result",
                match result {
                    Ok(values) => TraceValue::record(&[TraceField::new(
                        "values",
                        TraceValue::Data(serde_json::Value::Array(
                            values
                                .iter()
                                .map(|(field, value)| {
                                    serde_json::json!({
                                        "field": trace_sensitive_text(field).to_json(),
                                        "value": trace_source_value(source_column, Some(value)).to_json(),
                                    })
                                })
                                .collect(),
                        )),
                    )]),
                    Err(error) => trace_error(error),
                },
            ),
            TraceField::new("source_column", source_column.map(trace_sensitive_text).unwrap_or_else(|| TraceValue::data(serde_json::Value::Null))),
            TraceField::new("field_count", TraceValue::data(result.as_ref().map_or(0, HashMap::len))),
        ]
        },
        || match result {
            Ok(values) => TraceValue::record(&[TraceField::new(
                "values",
                TraceValue::Data(serde_json::Value::Array(
                    values
                        .iter()
                        .map(|(field, value)| {
                            serde_json::json!({
                                "field": trace_sensitive_text(field).to_json(),
                                "value": trace_source_value(source_column, Some(value)).to_json(),
                            })
                        })
                        .collect(),
                )),
            )]),
            Err(error) => trace_error(error),
        },
        TraceValue::clone,
    )
}

fn trace_named_toml_value(field: &str, value: Option<&Value>) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_named_toml_value",
        || {
            vec![
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("value", {
                    let mut table = Table::new();
                    if let Some(value) = value {
                        table.insert(field.to_owned(), value.clone());
                    }
                    trace_toml_table(&table)
                }),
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

fn trace_rows(rows: &[Row]) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_rows",
        || {
            vec![
                TraceField::new("row_count", TraceValue::data(rows.len())),
                TraceField::new(
                    "column_counts",
                    TraceValue::Data(serde_json::Value::Array(
                        rows.iter()
                            .map(|row| serde_json::Value::from(row.len()))
                            .collect(),
                    )),
                ),
                TraceField::new("cell_values", {
                    let values = rows
                        .iter()
                        .map(|row| {
                            let mut table = Table::new();
                            for (name, cell) in row {
                                let value = match cell {
                                    Cell::Empty => Value::String(String::new()),
                                    Cell::Text(value) | Cell::Date(value) => {
                                        Value::String(value.clone())
                                    }
                                    Cell::Number(value) => Value::Float(*value),
                                    Cell::Boolean(value) => Value::Boolean(*value),
                                };
                                table.insert(name.clone(), value);
                            }
                            Value::Table(table)
                        })
                        .collect();
                    trace_toml_value(&Value::Array(values))
                }),
            ]
        },
        || {
            let values = rows
                .iter()
                .map(|row| {
                    let mut table = Table::new();
                    for (name, cell) in row {
                        let value = match cell {
                            Cell::Empty => Value::String(String::new()),
                            Cell::Text(value) | Cell::Date(value) => Value::String(value.clone()),
                            Cell::Number(value) => Value::Float(*value),
                            Cell::Boolean(value) => Value::Boolean(*value),
                        };
                        table.insert(name.clone(), value);
                    }
                    Value::Table(table)
                })
                .collect();
            trace_toml_value(&Value::Array(values))
        },
        TraceValue::clone,
    )
}

fn trace_unmapped_cells_omission() -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_unmapped_cells_omission",
        Vec::new,
        || trace_omission("source_column_provenance_unavailable"),
        TraceValue::clone,
    )
}

fn trace_omission(reason: &'static str) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_omission",
        || vec![TraceField::new("reason", trace_sensitive_text(reason))],
        || {
            TraceValue::record(&[
                TraceField::new("state", TraceValue::data("omitted")),
                TraceField::new("reason", TraceValue::data(reason)),
            ])
        },
        TraceValue::clone,
    )
}

fn trace_cell(field: &str, cell: Option<&Cell>) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_cell",
        || {
            vec![
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new(
                    "cell_type",
                    TraceValue::data(cell.map_or("missing", |value| match value {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new("cell_value", {
                    let value = match cell {
                        None | Some(Cell::Empty) => Value::String(String::new()),
                        Some(Cell::Text(value) | Cell::Date(value)) => {
                            Value::String(redact_secret_assignments(value))
                        }
                        Some(Cell::Number(value)) => Value::Float(*value),
                        Some(Cell::Boolean(value)) => Value::Boolean(*value),
                    };
                    trace_named_toml_value(field, Some(&value))
                }),
            ]
        },
        || {
            let value = match cell {
                None | Some(Cell::Empty) => Value::String(String::new()),
                Some(Cell::Text(value) | Cell::Date(value)) => {
                    Value::String(redact_secret_assignments(value))
                }
                Some(Cell::Number(value)) => Value::Float(*value),
                Some(Cell::Boolean(value)) => Value::Boolean(*value),
            };
            trace_named_toml_value(field, Some(&value))
        },
        TraceValue::clone,
    )
}

fn trace_source_value(source_column: Option<&str>, cell: Option<&Cell>) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_source_value",
        || {
            vec![
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "cell_type",
                    TraceValue::data(cell.map_or("missing", |value| match value {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new(
                    "cell_value",
                    match (source_column, cell) {
                        (Some(column), Some(cell)) => TraceValue::record(&[
                            TraceField::new("source_column", trace_sensitive_text(column)),
                            TraceField::new("value", trace_cell(column, Some(cell))),
                        ]),
                        (None, _) => trace_unmapped_cells_omission(),
                        (Some(_), None) => TraceValue::data(serde_json::Value::Null),
                    },
                ),
            ]
        },
        || match (source_column, cell) {
            (Some(column), Some(cell)) => TraceValue::record(&[
                TraceField::new("source_column", trace_sensitive_text(column)),
                TraceField::new("value", trace_cell(column, Some(cell))),
            ]),
            (None, _) => trace_unmapped_cells_omission(),
            (Some(_), None) => TraceValue::data(serde_json::Value::Null),
        },
        TraceValue::clone,
    )
}

fn trace_source_value_classified(
    source_column: Option<&str>,
    cell: Option<&Cell>,
    column_is_secret: Option<bool>,
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_source_value_classified",
        || {
            vec![
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "cell_type",
                    TraceValue::data(cell.map_or("missing", |value| match value {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new(
                    "column_is_secret",
                    column_is_secret
                        .map(TraceValue::data)
                        .unwrap_or_else(|| trace_omission("secret_classification_unavailable")),
                ),
            ]
        },
        || {
            let (Some(column), Some(column_is_secret)) = (source_column, column_is_secret) else {
                return trace_unmapped_cells_omission();
            };
            TraceValue::record(&[
                TraceField::new("source_column", trace_sensitive_text(column)),
                TraceField::new(
                    "value",
                    if cell.is_none() {
                        TraceValue::data(serde_json::Value::Null)
                    } else if column_is_secret {
                        TraceValue::Secret
                    } else {
                        trace_cell("value", cell)
                    },
                ),
            ])
        },
        TraceValue::clone,
    )
}

fn trace_contains_secret(value: &serde_json::Value) -> bool {
    trace_observation_call(
        "observation_imports::trace_contains_secret",
        || vec![TraceField::new("classified_value", trace_json_value(value))],
        || match value {
            serde_json::Value::Array(values) => values.iter().any(trace_contains_secret),
            serde_json::Value::Object(fields) => {
                fields.get("kind").and_then(serde_json::Value::as_str) == Some("secret_omitted")
                    || fields.values().any(trace_contains_secret)
            }
            _ => false,
        },
        |contains_secret| TraceValue::data(*contains_secret),
    )
}

fn trace_imported_point(
    point: &ObservationPoint,
    extract: &ExtractSpec,
    compound: &HashMap<String, Cell>,
    date_source: Option<&str>,
    text_source: Option<&str>,
    text_cell: Option<&Cell>,
    note_parts: &[TraceValue],
) -> TracePointProjection {
    let project_point = || {
        let number_origin = |field: &str| {
            extract.columns.get(field).map(String::as_str).or_else(|| {
                compound
                    .contains_key(field)
                    .then_some(extract.compound_column.as_deref())
                    .flatten()
            })
        };
        let date_value = trace_source_value(
            date_source,
            Some(&Cell::Date(point.observation_date.clone())),
        );
        let date_is_secret = trace_contains_secret(&date_value.to_json());
        TracePointProjection {
            id: point.id.clone(),
            series_id: point.series_id.clone(),
            observation_date: point.observation_date.clone(),
            date_value,
            date_is_secret,
            value: TraceValue::record(&[
                TraceField::new(
                    "id",
                    trace_source_value(date_source, Some(&Cell::Text(point.id.clone()))),
                ),
                TraceField::new("series_id", trace_sensitive_text(&point.series_id)),
                TraceField::new(
                    "observation_date",
                    trace_source_value(
                        date_source,
                        Some(&Cell::Date(point.observation_date.clone())),
                    ),
                ),
                TraceField::new("source_type", trace_sensitive_text(&point.source_type)),
                TraceField::new(
                    "source_reference",
                    trace_sensitive_text(&point.source_reference),
                ),
                TraceField::new(
                    "numeric_value",
                    trace_source_value(
                        number_origin("numeric_value"),
                        point.numeric_value.map(Cell::Number).as_ref(),
                    ),
                ),
                TraceField::new(
                    "systolic",
                    trace_source_value(
                        number_origin("systolic"),
                        point.systolic.map(Cell::Number).as_ref(),
                    ),
                ),
                TraceField::new(
                    "diastolic",
                    trace_source_value(
                        number_origin("diastolic"),
                        point.diastolic.map(Cell::Number).as_ref(),
                    ),
                ),
                TraceField::new(
                    "pulse",
                    trace_source_value(
                        number_origin("pulse"),
                        point.pulse.map(Cell::Number).as_ref(),
                    ),
                ),
                TraceField::new(
                    "text_value",
                    trace_source_value(
                        text_source,
                        point
                            .text_value
                            .as_ref()
                            .map(|value| Cell::Text(value.clone()))
                            .as_ref()
                            .or(text_cell),
                    ),
                ),
                TraceField::new(
                    "note",
                    TraceValue::record(&[
                        TraceField::new("join", trace_sensitive_text(&extract.note_join)),
                        TraceField::new(
                            "parts",
                            TraceValue::Data(serde_json::Value::Array(
                                note_parts.iter().map(TraceValue::to_json).collect(),
                            )),
                        ),
                    ]),
                ),
                TraceField::new("source_kind", trace_sensitive_text(&point.source_kind)),
            ]),
        }
    };
    trace_observation_call(
        "observation_imports::trace_imported_point",
        || {
            vec![
                TraceField::new("series_id", trace_sensitive_text(&point.series_id)),
                TraceField::new("source_type", trace_sensitive_text(&point.source_type)),
                TraceField::new(
                    "date_source",
                    date_source
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "text_source",
                    text_source
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "extract",
                    TraceValue::record(&[
                        TraceField::new("series_id", trace_sensitive_text(&extract.series_id)),
                        TraceField::new(
                            "source_reference",
                            trace_sensitive_text(&extract.source_reference),
                        ),
                        TraceField::new(
                            "columns",
                            TraceValue::Data(serde_json::Value::Array(
                                extract
                                    .columns
                                    .iter()
                                    .map(|(field, column)| {
                                        serde_json::json!({
                                            "field": trace_sensitive_text(field).to_json(),
                                            "source_column": trace_sensitive_text(column).to_json(),
                                        })
                                    })
                                    .collect(),
                            )),
                        ),
                        TraceField::new(
                            "note_columns",
                            TraceValue::Data(serde_json::Value::Array(
                                extract
                                    .note_columns
                                    .iter()
                                    .map(|column| trace_sensitive_text(column).to_json())
                                    .collect(),
                            )),
                        ),
                        TraceField::new("note_join", trace_sensitive_text(&extract.note_join)),
                        TraceField::new(
                            "static_note",
                            extract
                                .static_note
                                .as_deref()
                                .map(trace_sensitive_text)
                                .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                        ),
                        TraceField::new("date_policy", trace_sensitive_text(&extract.date_policy)),
                        TraceField::new(
                            "skip_invalid_dates",
                            TraceValue::data(extract.skip_invalid_dates),
                        ),
                        TraceField::new(
                            "compound_column",
                            extract
                                .compound_column
                                .as_deref()
                                .map(trace_sensitive_text)
                                .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                        ),
                        TraceField::new(
                            "compound_pattern",
                            extract
                                .compound_pattern
                                .as_ref()
                                .map(|pattern| trace_sensitive_text(pattern.as_str()))
                                .unwrap_or_else(|| TraceValue::data(serde_json::Value::Null)),
                        ),
                    ]),
                ),
                TraceField::new(
                    "compound_fields",
                    TraceValue::Data(serde_json::Value::Array(
                        compound
                            .keys()
                            .map(|field| trace_sensitive_text(field).to_json())
                            .collect(),
                    )),
                ),
                TraceField::new("text_cell", trace_source_value(text_source, text_cell)),
                TraceField::new("point_values", project_point().value),
                TraceField::new(
                    "note_parts",
                    TraceValue::Data(serde_json::Value::Array(
                        note_parts.iter().map(TraceValue::to_json).collect(),
                    )),
                ),
            ]
        },
        project_point,
        |projection| projection.value.clone(),
    )
}

/// Risultato normalizzato di un'importazione di osservazioni.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationImportResult {
    /// Serie dichiarate nel manifest.
    pub series: Vec<ObservationSeries>,
    /// Punti prodotti dalle fonti tabellari.
    pub points: Vec<ObservationPoint>,
    /// Avvisi non bloccanti, inclusi i duplicati giornalieri.
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
struct SeriesSpec {
    series: ObservationSeries,
}

#[derive(Clone, Debug)]
struct ExtractSpec {
    series_id: String,
    columns: HashMap<String, String>,
    source_reference: String,
    note_columns: Vec<String>,
    note_join: String,
    static_note: Option<String>,
    date_policy: String,
    skip_invalid_dates: bool,
    compound_column: Option<String>,
    compound_pattern: Option<Regex>,
}

#[derive(Clone, Debug)]
struct SourceSpec {
    path: PathBuf,
    raw_path: String,
    sheet: Option<String>,
    header_rows: Vec<usize>,
    data_start_row: Option<usize>,
    fill_down: HashSet<String>,
    layout: String,
    matrix: Table,
    extracts: Vec<ExtractSpec>,
}

struct ImportContext {
    manifest_hash: String,
    series: Vec<SeriesSpec>,
    source_hashes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Date(String),
    Boolean(bool),
}

type Row = HashMap<String, Cell>;

struct TracePointProjection {
    id: String,
    series_id: String,
    observation_date: String,
    date_value: TraceValue,
    date_is_secret: bool,
    value: TraceValue,
}

/// Importa manifest e fonti e salva gli artefatti in una directory separata dai metadati curati.
///
/// I file generati si trovano in `metadata/observations/imported/`; l'importazione non
/// modifica `observations/series.toml` né gli altri file curati.
///
/// # Errors
///
/// Restituisce un errore `configuration` se il manifest, una fonte o l'output non è valido.
pub fn import_observations(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
) -> Result<ObservationImportResult, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let trace_points = std::cell::RefCell::new(Vec::<TracePointProjection>::new());
    trace_observation_call(
        "observation_imports::import_observations",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir.as_ref()),
                ),
            ]
        },
        || {
            let manifest_path = metadata_dir.join(MANIFEST_FILE);
            if !manifest_path.exists() {
                return Ok(ObservationImportResult::default());
            }
            let manifest_text = read_text(&manifest_path)?;
            let manifest = parse_manifest(&manifest_text, &manifest_path)?;
            let root = manifest
                .as_table()
                .ok_or_else(|| config_error("il manifest osservazioni deve essere una tabella"))?;
            let series = parse_series(root, &manifest_path)?;
            let source_documents_dir = source_documents_dir.as_ref();
            let sources = parse_sources(root, &manifest_path, source_documents_dir)?;
            let series_by_id: HashMap<_, _> = series
                .iter()
                .map(|item| (item.series.id.as_str(), &item.series))
                .collect();
            for source in &sources {
                for extract in &source.extracts {
                    if !series_by_id.contains_key(extract.series_id.as_str()) {
                        return Err(config_error(format!(
                            "{}: source {} referenzia series_id sconosciuto {}",
                            manifest_path.display(),
                            source.raw_path,
                            extract.series_id
                        )));
                    }
                }
            }
            let source_hashes = hash_sources(&sources)?;
            let mut result = ObservationImportResult {
                series: series.iter().map(|item| item.series.clone()).collect(),
                ..ObservationImportResult::default()
            };
            for (source_index, source) in sources.iter().enumerate() {
                let rows = read_source(source)?;
                let (points, point_trace) = points_from_rows(source, &rows, source_index)?;
                result.points.extend(points);
                trace_points.borrow_mut().extend(point_trace);
            }
            result.points.sort_by(|left, right| {
                (&left.series_id, &left.observation_date, &left.id).cmp(&(
                    &right.series_id,
                    &right.observation_date,
                    &right.id,
                ))
            });
            trace_points.borrow_mut().sort_by(|left, right| {
                (&left.series_id, &left.observation_date, &left.id).cmp(&(
                    &right.series_id,
                    &right.observation_date,
                    &right.id,
                ))
            });
            for item in &series {
                if item.series.warn_duplicate_same_day {
                    result.warnings.extend(duplicate_warnings(
                        &item.series,
                        &result.points,
                        &trace_points.borrow(),
                    ));
                }
            }
            write_outputs(metadata_dir, &result, &manifest_text, &source_hashes)?;
            Ok(result)
        },
        |result| trace_import_summary(result, &trace_points.borrow()),
    )
}

/// Interrompe l'uso delle osservazioni importate quando manifest o fonti sono cambiati.
///
/// # Errors
///
/// Restituisce un errore `configuration` se gli artefatti mancano, non sono validi o sono obsoleti.
pub fn ensure_observation_imports_current(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_observation_call(
        "observation_imports::ensure_observation_imports_current",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
            ]
        },
        || current_observation_import_layout(metadata_dir, source_documents_dir).map(|_| ()),
        trace_operation_result,
    )
}

/// Valida in memoria una bozza del manifest, dello stato o di un output importato.
///
/// Il contenuto candidato non viene scritto. Questa validazione live controlla
/// sintassi e struttura senza leggere le celle delle fonti o calcolare hash di
/// file di grandi dimensioni; usare [`validate_import_draft_for_apply`] prima
/// di applicare per verificare la freschezza e trasformabilità delle fonti.
pub fn validate_import_draft(
    metadata_dir: &Path,
    source_documents_dir: &Path,
    target: &Path,
    draft: &str,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_import_draft",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate_length", TraceValue::data(draft.len() as u64)),
                TraceField::new("validation_depth", TraceValue::data("live")),
            ]
        },
        || validate_import_draft_mode(metadata_dir, source_documents_dir, target, draft, false),
        trace_operation_result,
    )
}

/// Esegue la validazione completa prima dell'applicazione di una bozza import.
///
/// Questa variante può leggere e trasformare le fonti tabellari per individuare
/// errori nei dati. Non scrive il manifest né gli output generati.
pub fn validate_import_draft_for_apply(
    metadata_dir: &Path,
    source_documents_dir: &Path,
    target: &Path,
    draft: &str,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_import_draft_for_apply",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate_length", TraceValue::data(draft.len() as u64)),
                TraceField::new("validation_depth", TraceValue::data("full")),
            ]
        },
        || validate_import_draft_mode(metadata_dir, source_documents_dir, target, draft, true),
        trace_operation_result,
    )
}

/// Indica se un output Python è associato a uno stato d'importazione attivo.
///
/// La funzione serve a instradare la validazione di un file che può anche
/// essere curato manualmente: riconosce solo `observations/series.toml` e i
/// file slug dichiarati dal manifest, e solo quando `import_state.toml`
/// contiene uno stato Python strutturalmente valido. Non controlla la
/// freschezza rispetto alle fonti; la validazione dell'output resta a
/// [`validate_import_draft`].
pub fn is_python_import_output_candidate(
    metadata_dir: &Path,
    target: &Path,
) -> Result<bool, OperationError> {
    trace_observation_call(
        "observation_imports::is_python_import_output_candidate",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("target", TraceValue::path(target)),
            ]
        },
        || {
            let observations_dir = metadata_dir.join("observations");
            let Some(relative) = target.strip_prefix(&observations_dir).ok() else {
                return Ok(false);
            };
            let Some(file_name) = relative.file_name().and_then(|name| name.to_str()) else {
                return Ok(false);
            };
            if relative.components().count() != 1 || !file_name.ends_with(".toml") {
                return Ok(false);
            }
            if file_name == "import_state.toml" {
                return Ok(false);
            }

            let is_manifest_output = if file_name == "series.toml" {
                true
            } else {
                let manifest_path = metadata_dir.join(MANIFEST_FILE);
                let manifest_text = match read_text(&manifest_path) {
                    Ok(text) => text,
                    Err(_) => return Ok(false),
                };
                let manifest = match parse_manifest(&manifest_text, &manifest_path) {
                    Ok(manifest) => manifest,
                    Err(_) => return Ok(false),
                };
                let Some(root) = manifest.as_table() else {
                    return Ok(false);
                };
                let series = match parse_series(root, &manifest_path) {
                    Ok(series) => series,
                    Err(_) => return Ok(false),
                };
                series
                    .iter()
                    .any(|item| file_name == format!("{}.toml", slug(&item.series.id)))
            };
            if !is_manifest_output {
                return Ok(false);
            }

            let state_path = observations_dir.join("import_state.toml");
            if !state_path.is_file() {
                return Ok(false);
            }
            let state_text = read_text(&state_path)?;
            let state: Value = toml::from_str(&state_text)
                .map_err(|_| config_error("lo stato importazioni Python non è TOML valido"))?;
            let Some(state) = state.as_table() else {
                return Err(config_error(
                    "lo stato importazioni Python deve essere una tabella",
                ));
            };
            let has_manifest_hash = state
                .get("manifest_hash")
                .and_then(Value::as_str)
                .is_some_and(|value| !value.is_empty());
            let has_source_hashes = state
                .get("source_hashes")
                .and_then(Value::as_table)
                .is_some_and(|hashes| {
                    hashes
                        .iter()
                        .all(|(_, value)| value.as_str().is_some_and(|hash| !hash.is_empty()))
                });
            if !has_manifest_hash || !has_source_hashes {
                return Err(config_error(
                    "lo stato importazioni Python non identifica manifest e fonti",
                ));
            }
            Ok(true)
        },
        trace_operation_result,
    )
}

fn validate_import_draft_mode(
    metadata_dir: &Path,
    source_documents_dir: &Path,
    target: &Path,
    draft: &str,
    full_validation: bool,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_import_draft_mode",
        || {
            let content = toml::from_str::<Value>(draft)
                .map(|value| trace_toml_value(&value))
                .unwrap_or(TraceValue::Secret);
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate", content),
                TraceField::new("full_validation", TraceValue::data(full_validation)),
            ]
        },
        || {
            let manifest_path = metadata_dir.join(MANIFEST_FILE);
            if target == manifest_path {
                return validate_manifest_candidate(
                    draft,
                    &manifest_path,
                    source_documents_dir,
                    full_validation,
                );
            }

            let active_manifest = read_text(&manifest_path).map_err(|_| {
                config_error(format!(
                    "impossibile validare {} senza un manifest attivo; ripristinare o creare prima {}",
                    target.display(),
                    manifest_path.display()
                ))
            })?;
            let context = active_import_context(
                &active_manifest,
                &manifest_path,
                source_documents_dir,
                full_validation,
            )?;

            let python_dir = metadata_dir.join("observations");
            let rust_dir = metadata_dir.join(OUTPUT_DIR);
            if target == python_dir.join("import_state.toml")
                || target == rust_dir.join("import_state.toml")
            {
                return validate_state_candidate(
                    draft,
                    target,
                    &context.manifest_hash,
                    &context.source_hashes,
                    &context.series,
                    metadata_dir,
                    full_validation,
                );
            }

            let supported_output = target == python_dir.join("series.toml")
                || target == rust_dir.join("series.toml")
                || target == rust_dir.join("points.toml")
                || context.series.iter().any(|item| {
                    target == python_dir.join(format!("{}.toml", slug(&item.series.id)))
                });
            if !supported_output {
                return Err(config_error(format!(
                    "percorso output osservazioni non riconosciuto: {}",
                    target.display()
                )));
            }
            validate_generated_output_candidate(
                draft,
                target,
                metadata_dir,
                &context.manifest_hash,
                &context.series,
                &context.source_hashes,
                full_validation,
            )
        },
        trace_operation_result,
    )
}

fn validate_manifest_candidate(
    draft: &str,
    manifest_path: &Path,
    source_documents_dir: &Path,
    full_validation: bool,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_manifest_candidate",
        || {
            vec![
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
                TraceField::new("candidate", trace_candidate_toml(draft)),
                TraceField::new("full_validation", TraceValue::data(full_validation)),
            ]
        },
        || {
            let manifest = parse_manifest(draft, manifest_path)?;
            let root = manifest
                .as_table()
                .ok_or_else(|| config_error("il manifest osservazioni deve essere una tabella"))?;
            let series = parse_series(root, manifest_path)?;
            let sources = parse_sources(root, manifest_path, source_documents_dir)?;
            validate_extract_series_references(&sources, &series, manifest_path)?;
            validate_manifest_series_compatibility(&series, manifest_path)?;
            if full_validation {
                hash_sources(&sources)?;
                for (index, source) in sources.iter().enumerate() {
                    let rows = read_source(source)?;
                    let _ = points_from_rows(source, &rows, index)?;
                }
            }
            Ok(())
        },
        trace_operation_result,
    )
}

fn active_import_context(
    manifest_text: &str,
    manifest_path: &Path,
    source_documents_dir: &Path,
    full_validation: bool,
) -> Result<ImportContext, OperationError> {
    trace_observation_call(
        "observation_imports::active_import_context",
        || {
            vec![
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
                TraceField::new("manifest", trace_candidate_toml(manifest_text)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
                TraceField::new("full_validation", TraceValue::data(full_validation)),
            ]
        },
        || {
            let manifest = parse_manifest(manifest_text, manifest_path)?;
            let root = manifest
                .as_table()
                .ok_or_else(|| config_error("il manifest osservazioni deve essere una tabella"))?;
            let series = parse_series(root, manifest_path)?;
            let sources = parse_sources(root, manifest_path, source_documents_dir)?;
            validate_extract_series_references(&sources, &series, manifest_path)?;
            let hashes = if full_validation {
                hash_sources(&sources)?
            } else {
                BTreeMap::new()
            };
            Ok(ImportContext {
                manifest_hash: sha256(manifest_text.as_bytes()),
                series,
                source_hashes: hashes,
            })
        },
        |result| match result {
            Ok(context) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new(
                    "series_count",
                    TraceValue::data(context.series.len() as u64),
                ),
                TraceField::new(
                    "source_hash_count",
                    TraceValue::data(context.source_hashes.len() as u64),
                ),
            ]),
            Err(error) => trace_error(error),
        },
    )
}

fn validate_extract_series_references(
    sources: &[SourceSpec],
    series: &[SeriesSpec],
    manifest_path: &Path,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_extract_series_references",
        || {
            vec![
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
                TraceField::new("source_count", TraceValue::data(sources.len() as u64)),
                TraceField::new("series_count", TraceValue::data(series.len() as u64)),
            ]
        },
        || {
            let ids = series
                .iter()
                .map(|item| item.series.id.as_str())
                .collect::<HashSet<_>>();
            for source in sources {
                for extract in &source.extracts {
                    if !ids.contains(extract.series_id.as_str()) {
                        return Err(config_error(format!(
                            "{}: source {} referenzia series_id sconosciuto {}",
                            manifest_path.display(),
                            source.raw_path,
                            extract.series_id
                        )));
                    }
                }
            }
            Ok(())
        },
        trace_operation_result,
    )
}

fn validate_manifest_series_compatibility(
    imported: &[SeriesSpec],
    manifest_path: &Path,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_manifest_series_compatibility",
        || {
            vec![
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
                TraceField::new(
                    "imported_series_count",
                    TraceValue::data(imported.len() as u64),
                ),
            ]
        },
        || {
            let curated_path = manifest_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("observations/series.toml");
            if !curated_path.is_file() {
                return Ok(());
            }
            let text = read_text(&curated_path)?;
            let value = parse_manifest(&text, &curated_path)?;
            let Some(root) = value.as_table() else {
                return Err(config_error(format!(
                    "{}: il documento deve essere una tabella",
                    curated_path.display()
                )));
            };
            let curated = if root.contains_key("series") {
                parse_series(root, &curated_path)?
                    .into_iter()
                    .map(|item| item.series)
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            for candidate in imported {
                if let Some(existing) = curated
                    .iter()
                    .find(|series| series.id == candidate.series.id)
                    && !import_series_compatible(existing, &candidate.series)
                {
                    return Err(config_error(format!(
                        "{}: serie curata {} incompatibile con l'importazione",
                        curated_path.display(),
                        candidate.series.id
                    )));
                }
            }
            Ok(())
        },
        trace_operation_result,
    )
}

fn import_series_compatible(curated: &ObservationSeries, imported: &ObservationSeries) -> bool {
    trace_observation_call(
        "observation_imports::import_series_compatible",
        || {
            vec![
                TraceField::new("series_id", TraceValue::Secret),
                TraceField::new(
                    "same_value_type",
                    TraceValue::data(curated.value_type == imported.value_type),
                ),
                TraceField::new(
                    "same_unit",
                    TraceValue::data(match (&curated.unit, &imported.unit) {
                        (None, None) => true,
                        (Some(left), Some(right)) => left.trim().eq_ignore_ascii_case(right.trim()),
                        _ => false,
                    }),
                ),
            ]
        },
        || {
            curated.value_type == imported.value_type
                && match (&curated.unit, &imported.unit) {
                    (None, None) => true,
                    (Some(left), Some(right)) => left.trim().eq_ignore_ascii_case(right.trim()),
                    _ => false,
                }
        },
        |compatible| TraceValue::data(*compatible),
    )
}

fn validate_state_candidate(
    draft: &str,
    target: &Path,
    manifest_hash: &str,
    source_hashes: &BTreeMap<String, String>,
    expected_series: &[SeriesSpec],
    metadata_dir: &Path,
    full_validation: bool,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_state_candidate",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate", trace_candidate_toml(draft)),
                TraceField::new(
                    "series_count",
                    TraceValue::data(expected_series.len() as u64),
                ),
                TraceField::new("full_validation", TraceValue::data(full_validation)),
            ]
        },
        || {
            let value = parse_manifest(draft, target)?;
            let state = value.as_table().ok_or_else(|| {
                config_error(format!(
                    "{}: lo stato deve essere una tabella",
                    target.display()
                ))
            })?;
            if state.get("manifest_hash").and_then(Value::as_str) != Some(manifest_hash) {
                return Err(stale_import_error(target));
            }
            let actual_sources = state
                .get("source_hashes")
                .and_then(Value::as_table)
                .ok_or_else(|| {
                    config_error(format!(
                        "{}: source_hashes deve essere una tabella",
                        target.display()
                    ))
                })?
                .iter()
                .map(|(key, value)| value.as_str().map(|hash| (key.clone(), hash.to_owned())))
                .collect::<Option<BTreeMap<_, _>>>()
                .ok_or_else(|| {
                    config_error(format!(
                        "{}: ogni hash sorgente deve essere una stringa",
                        target.display()
                    ))
                })?;
            if full_validation && &actual_sources != source_hashes {
                return Err(stale_import_error(target));
            }
            ensure_layout_outputs_exist(target, expected_series, metadata_dir)?;
            if full_validation {
                validate_observation_output_references(metadata_dir, target, draft)
            } else {
                Ok(())
            }
        },
        trace_operation_result,
    )
}

fn validate_generated_output_candidate(
    draft: &str,
    target: &Path,
    metadata_dir: &Path,
    manifest_hash: &str,
    expected_series: &[SeriesSpec],
    source_hashes: &BTreeMap<String, String>,
    full_validation: bool,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_generated_output_candidate",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate", trace_candidate_toml(draft)),
                TraceField::new(
                    "series_count",
                    TraceValue::data(expected_series.len() as u64),
                ),
                TraceField::new("full_validation", TraceValue::data(full_validation)),
            ]
        },
        || {
            let observations = metadata_dir.join("observations");
            let imported = metadata_dir.join(OUTPUT_DIR);
            let rust_target = target.starts_with(&imported);
            let expected_layout = if rust_target {
                ObservationImportLayout::RustIsolated
            } else {
                ObservationImportLayout::PythonBaseline
            };
            let state_path = target
                .parent()
                .ok_or_else(|| config_error("percorso output osservazioni non valido"))?
                .join("import_state.toml");
            let current = if full_validation {
                observation_output_is_current(
                    target.parent().unwrap_or(&observations),
                    expected_layout,
                    expected_series,
                    manifest_hash,
                    source_hashes,
                )?
            } else {
                state_path.is_file()
            };
            if !current {
                return Err(stale_import_error(&state_path));
            }

            validate_candidate_output_toml(draft, target)?;
            if full_validation {
                validate_observation_output_references(metadata_dir, target, draft)?;
                validate_coexisting_observation_layouts_with_candidate_inner(
                    metadata_dir,
                    Some((target, draft)),
                )
            } else {
                Ok(())
            }
        },
        trace_operation_result,
    )
}

fn validate_candidate_output_toml(draft: &str, target: &Path) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_candidate_output_toml",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("candidate", trace_candidate_toml(draft)),
            ]
        },
        || {
            let is_series_file =
                target.file_name().and_then(|name| name.to_str()) == Some("series.toml");
            if is_series_file {
                let value = parse_manifest(draft, target)?;
                let root = value.as_table().ok_or_else(|| {
                    config_error(format!(
                        "{}: il documento deve essere una tabella",
                        target.display()
                    ))
                })?;
                let _ = parse_series(root, target)?;
                return Ok(());
            }

            if target.file_name().and_then(|name| name.to_str()) == Some("import_state.toml") {
                return Err(config_error(
                    "il file import_state.toml richiede la validazione dedicata",
                ));
            }

            let value = parse_manifest(draft, target)?;
            let root = value.as_table().ok_or_else(|| {
                config_error(format!(
                    "{}: il documento deve essere una tabella",
                    target.display()
                ))
            })?;
            let _ = parse_candidate_points(root, target)?;
            Ok(())
        },
        |result| match result {
            Ok(()) => TraceValue::data("valid"),
            Err(error) => trace_error(error),
        },
    )
}

fn parse_candidate_points(
    root: &Table,
    path: &Path,
) -> Result<Vec<ObservationPoint>, OperationError> {
    trace_observation_call(
        "observation_imports::parse_candidate_points",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("root", trace_toml_table(root)),
            ]
        },
        || {
            let values = array(root, "point", path)?;
            let mut points = Vec::with_capacity(values.len());
            for (index, value) in values.iter().enumerate() {
                let item = table(value, path, "point", index)?;
                let mut point = ObservationPoint {
                    id: required_string(item, "id", path, index)?,
                    series_id: required_string(item, "series_id", path, index)?,
                    observation_date: required_string(item, "observation_date", path, index)?,
                    source_type: required_string(item, "source_type", path, index)?,
                    source_reference: required_string(item, "source_reference", path, index)?,
                    numeric_value: candidate_optional_float(item, "numeric_value", path)?,
                    text_value: optional_string(item, "text_value", path)?,
                    systolic: candidate_optional_float(item, "systolic", path)?,
                    diastolic: candidate_optional_float(item, "diastolic", path)?,
                    pulse: candidate_optional_float(item, "pulse", path)?,
                    note: optional_string(item, "note", path)?,
                    source_kind: "curated-observation".to_owned(),
                    document_id: None,
                    document_href: None,
                    document_title: None,
                    document_category: None,
                    source_text_digest: None,
                    original_line: None,
                    line_number: None,
                    page_number: None,
                    character_start: None,
                    character_end: None,
                    matched_label: None,
                    raw_value: None,
                    parsed_value: None,
                    raw_unit: None,
                    normalized_unit: None,
                    qualifier: None,
                    rule_id: None,
                    rule_version: None,
                    rule_digest: None,
                    reason_code: None,
                };
                point.source_type = point.source_type.trim().to_owned();
                points.push(point);
            }
            Ok(points)
        },
        trace_operation_result,
    )
}

fn candidate_optional_float(
    table: &Table,
    key: &str,
    path: &Path,
) -> Result<Option<f64>, OperationError> {
    trace_observation_call(
        "observation_imports::candidate_optional_float",
        || {
            vec![
                TraceField::new("key", TraceValue::data(key)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new(
                    "value",
                    table
                        .get(key)
                        .map(trace_toml_value)
                        .unwrap_or(TraceValue::data(serde_json::Value::Null)),
                ),
            ]
        },
        || match table.get(key) {
            None => Ok(None),
            Some(Value::Integer(number)) => Ok(Some(*number as f64)),
            Some(Value::Float(number)) => Ok(Some(*number)),
            Some(_) => Err(config_error(format!(
                "{}: campo {key} deve essere numerico",
                path.display()
            ))),
        },
        trace_operation_result,
    )
}

fn validate_observation_output_references(
    metadata_dir: &Path,
    candidate_path: &Path,
    candidate_text: &str,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_observation_output_references",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("candidate_path", TraceValue::path(candidate_path)),
                TraceField::new(
                    "candidate_bytes",
                    TraceValue::data(candidate_text.len() as u64),
                ),
            ]
        },
        || {
            let observations = metadata_dir.join("observations");
            let imported = metadata_dir.join(OUTPUT_DIR);
            let rust_layout = candidate_path.starts_with(&imported);
            let mut series_by_id = HashMap::<String, ObservationSeries>::new();
            let mut series_paths = vec![observations.join("series.toml")];
            if rust_layout {
                series_paths.push(imported.join("series.toml"));
            }
            for path in series_paths {
                if path != candidate_path && !path.is_file() {
                    continue;
                }
                let text = if path == candidate_path {
                    candidate_text.to_owned()
                } else {
                    read_text(&path)?
                };
                let value = parse_manifest(&text, &path)?;
                let root = value.as_table().ok_or_else(|| {
                    config_error(format!(
                        "{}: il documento deve essere una tabella",
                        path.display()
                    ))
                })?;
                if root.contains_key("series") {
                    for item in parse_series(root, &path)? {
                        if let Some(curated) = series_by_id.get(&item.series.id) {
                            if !import_series_compatible(curated, &item.series) {
                                return Err(config_error(format!(
                                    "{}: serie curata {} incompatibile con l'importazione",
                                    path.display(),
                                    item.series.id
                                )));
                            }
                        } else {
                            series_by_id.insert(item.series.id.clone(), item.series);
                        }
                    }
                }
            }
            let mut curated_paths = Vec::new();
            if observations.is_dir() {
                for entry in fs::read_dir(&observations).map_err(|error| {
                    config_error(format!("directory osservazioni non leggibile: {error}"))
                })? {
                    let path = entry
                        .map_err(|error| {
                            config_error(format!("directory osservazioni non leggibile: {error}"))
                        })?
                        .path();
                    if path.extension().is_some_and(|ext| ext == "toml")
                        && !matches!(
                            path.file_name().and_then(|value| value.to_str()),
                            Some("series.toml" | "import_state.toml")
                        )
                    {
                        curated_paths.push(path);
                    }
                }
            }
            curated_paths.sort();
            if candidate_path != observations.join("series.toml")
                && candidate_path.parent() == Some(observations.as_path())
                && candidate_path.extension().is_some_and(|ext| ext == "toml")
                && !matches!(
                    candidate_path.file_name().and_then(|value| value.to_str()),
                    Some("import_state.toml")
                )
                && !curated_paths.iter().any(|path| path == candidate_path)
            {
                curated_paths.push(candidate_path.to_path_buf());
                curated_paths.sort();
            }
            let mut points_by_id = HashMap::<String, ObservationPoint>::new();
            for path in curated_paths {
                let text = if path == candidate_path {
                    candidate_text.to_owned()
                } else {
                    read_text(&path)?
                };
                let value = parse_manifest(&text, &path)?;
                let root = value.as_table().ok_or_else(|| {
                    config_error(format!(
                        "{}: il documento deve essere una tabella",
                        path.display()
                    ))
                })?;
                for point in parse_candidate_points(root, &path)? {
                    if points_by_id
                        .insert(point.id.clone(), point.clone())
                        .is_some()
                    {
                        return Err(config_error(format!(
                            "{}: id observation_point duplicato {}",
                            path.display(),
                            point.id
                        )));
                    }
                }
            }

            if rust_layout {
                let imported_points = imported.join("points.toml");
                if imported_points == candidate_path || imported_points.is_file() {
                    let text = if imported_points == candidate_path {
                        candidate_text.to_owned()
                    } else {
                        read_text(&imported_points)?
                    };
                    let value = parse_manifest(&text, &imported_points)?;
                    let root = value.as_table().ok_or_else(|| {
                        config_error(format!(
                            "{}: il documento deve essere una tabella",
                            imported_points.display()
                        ))
                    })?;
                    for point in parse_candidate_points(root, &imported_points)? {
                        if let Some(curated) = points_by_id.get(&point.id) {
                            if curated != &point {
                                return Err(config_error(format!(
                                    "{}: punto curato {} in conflitto con l'importazione",
                                    observations.display(),
                                    point.id
                                )));
                            }
                        } else {
                            points_by_id.insert(point.id.clone(), point);
                        }
                    }
                }
            }

            for point in points_by_id.values() {
                if !series_by_id.contains_key(&point.series_id) {
                    return Err(config_error(format!(
                        "{}: observation point {} referenzia series_id sconosciuto {}",
                        observations.display(),
                        point.id,
                        point.series_id
                    )));
                }
            }
            Ok(())
        },
        trace_operation_result,
    )
}

fn ensure_layout_outputs_exist(
    state_path: &Path,
    expected_series: &[SeriesSpec],
    metadata_dir: &Path,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::ensure_layout_outputs_exist",
        || {
            vec![
                TraceField::new("state_path", TraceValue::path(state_path)),
                TraceField::new(
                    "series_count",
                    TraceValue::data(expected_series.len() as u64),
                ),
            ]
        },
        || {
            let directory = state_path
                .parent()
                .ok_or_else(|| config_error("percorso import_state non valido"))?;
            let rust_layout = directory == metadata_dir.join(OUTPUT_DIR);
            let required = if rust_layout {
                vec![directory.join("series.toml"), directory.join("points.toml")]
            } else {
                vec![directory.join("series.toml")]
            };
            if required.iter().any(|path| !path.is_file()) {
                return Err(stale_import_error(state_path));
            }
            Ok(())
        },
        trace_operation_result,
    )
}

fn stale_import_error(path: &Path) -> OperationError {
    trace_observation_call(
        "observation_imports::stale_import_error",
        || vec![TraceField::new("path", TraceValue::path(path))],
        || {
            config_error(format!(
                "artefatti osservazioni obsoleti o non coerenti in {}; rieseguire l'importazione prima di modificare gli output",
                path.display()
            ))
        },
        trace_error,
    )
}

fn trace_candidate_toml(text: &str) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_candidate_toml",
        || {
            vec![TraceField::new(
                "text_length",
                TraceValue::data(text.len() as u64),
            )]
        },
        || {
            toml::from_str::<Value>(text)
                .map(|value| trace_toml_value(&value))
                .unwrap_or(TraceValue::Secret)
        },
        TraceValue::clone,
    )
}

/// Rifiuta layout Python e Rust coesistenti quando i loro output generati divergono.
///
/// Non verifica la freschezza rispetto ai documenti sorgente: serve al loader
/// legacy usato dal preflight di configurazione, che non richiede tale controllo.
pub(crate) fn validate_coexisting_observation_layouts(
    metadata_dir: impl AsRef<Path>,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_observation_call(
        "observation_imports::validate_coexisting_observation_layouts",
        || {
            vec![TraceField::new(
                "metadata_dir",
                TraceValue::path(metadata_dir),
            )]
        },
        || validate_coexisting_observation_layouts_with_candidate_inner(metadata_dir, None),
        trace_operation_result,
    )
}

pub(crate) fn validate_coexisting_observation_layouts_with_candidate(
    metadata_dir: impl AsRef<Path>,
    candidate_path: &Path,
    candidate_contents: &str,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_observation_call(
        "observation_imports::validate_coexisting_observation_layouts_with_candidate",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("candidate_path", TraceValue::path(candidate_path)),
                TraceField::new(
                    "candidate_bytes",
                    TraceValue::data(candidate_contents.len() as u64),
                ),
            ]
        },
        || {
            validate_coexisting_observation_layouts_with_candidate_inner(
                metadata_dir,
                Some((candidate_path, candidate_contents)),
            )
        },
        trace_operation_result,
    )
}

fn validate_coexisting_observation_layouts_with_candidate_inner(
    metadata_dir: &Path,
    candidate: Option<(&Path, &str)>,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::validate_coexisting_observation_layouts_with_candidate_inner",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("candidate_present", TraceValue::data(candidate.is_some())),
            ]
        },
        || {
            let observations_dir = metadata_dir.join("observations");
            let python_state = observations_dir.join("import_state.toml");
            let rust_state = metadata_dir.join(OUTPUT_DIR).join("import_state.toml");
            if !python_state.is_file() || !rust_state.is_file() {
                return Ok(());
            }

            let manifest_path = metadata_dir.join(MANIFEST_FILE);
            if !manifest_path.is_file() {
                return Err(config_error(format!(
                    "layout Python e Rust coesistono senza manifest in {}; impossibile verificarne la coerenza",
                    observations_dir.display()
                )));
            }
            let manifest_text = read_text(&manifest_path)?;
            let manifest = parse_manifest(&manifest_text, &manifest_path)?;
            let root = manifest
                .as_table()
                .ok_or_else(|| config_error("il manifest osservazioni deve essere una tabella"))?;
            let expected_series = parse_series(root, &manifest_path)?
                .into_iter()
                .map(|series| series.series)
                .collect::<Vec<_>>();
            let source_references = manifest_source_references(root, &manifest_path)?;
            let layouts_match = match candidate {
                Some((candidate_path, candidate_contents)) => {
                    crate::metadata::observation_import_layouts_match_with_candidate(
                        metadata_dir,
                        &expected_series,
                        &source_references,
                        Some((candidate_path, candidate_contents)),
                    )
                }
                None => crate::metadata::observation_import_layouts_match(
                    metadata_dir,
                    &expected_series,
                    &source_references,
                ),
            };
            match layouts_match {
                Ok(true) => Ok(()),
                Ok(false) => Err(config_error(format!(
                    "output osservazioni Python e Rust divergenti in {}; il caricamento dei metadati, anche per la revisione AIFA, è bloccato. {DIVERGENT_LAYOUT_GUIDANCE}",
                    observations_dir.display()
                ))),
                Err(error) => Err(config_error(format!(
                    "non è possibile confrontare gli output osservazioni Python e Rust in {}: {}. Il caricamento dei metadati, anche per la revisione AIFA, è bloccato. {UNCOMPARABLE_LAYOUT_GUIDANCE}",
                    observations_dir.display(),
                    error.message()
                ))),
            }
        },
        trace_operation_result,
    )
}

fn manifest_source_references(
    root: &Table,
    manifest_path: &Path,
) -> Result<Vec<String>, OperationError> {
    trace_observation_call(
        "observation_imports::manifest_source_references",
        || {
            vec![
                TraceField::new("root", trace_toml_table(root)),
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
            ]
        },
        || {
            let mut references = Vec::new();
            for (index, source_value) in array(root, "source", manifest_path)?.iter().enumerate() {
                let source = table(source_value, manifest_path, "source", index)?;
                let source_path = required_string(source, "path", manifest_path, index)?;
                let default_reference = optional_string(source, "source_reference", manifest_path)?
                    .unwrap_or(source_path);
                match source.get("extract") {
                    None => references.push(default_reference),
                    Some(Value::Array(extracts)) => {
                        for extract in extracts {
                            let extract = table(extract, manifest_path, "source.extract", index)?;
                            references.push(
                                optional_string(extract, "source_reference", manifest_path)?
                                    .unwrap_or_else(|| default_reference.clone()),
                            );
                        }
                    }
                    Some(_) => {
                        return Err(config_error(format!(
                            "{}: source {index} campo extract deve essere un array",
                            manifest_path.display()
                        )));
                    }
                }
            }
            Ok(references)
        },
        trace_operation_result,
    )
}

pub(crate) fn current_observation_import_layout(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
) -> Result<Option<ObservationImportLayout>, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_observation_call(
        "observation_imports::current_observation_import_layout",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
            ]
        },
        || current_observation_import_layout_inner(metadata_dir, source_documents_dir, None),
        trace_operation_result,
    )
}

pub(crate) fn current_observation_import_layout_with_candidate(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
    candidate_path: &Path,
    candidate_contents: &str,
) -> Result<Option<ObservationImportLayout>, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_observation_call(
        "observation_imports::current_observation_import_layout_with_candidate",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
                TraceField::new("candidate_path", TraceValue::path(candidate_path)),
                TraceField::new(
                    "candidate_bytes",
                    TraceValue::data(candidate_contents.len() as u64),
                ),
            ]
        },
        || {
            current_observation_import_layout_inner(
                metadata_dir,
                source_documents_dir,
                Some((candidate_path, candidate_contents)),
            )
        },
        trace_operation_result,
    )
}

fn current_observation_import_layout_inner(
    metadata_dir: &Path,
    source_documents_dir: &Path,
    candidate: Option<(&Path, &str)>,
) -> Result<Option<ObservationImportLayout>, OperationError> {
    trace_observation_call(
        "observation_imports::current_observation_import_layout_inner",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
                TraceField::new("candidate_present", TraceValue::data(candidate.is_some())),
            ]
        },
        || {
            let manifest_path = metadata_dir.join(MANIFEST_FILE);
            if !manifest_path.exists() {
                let observations_dir = metadata_dir.join("observations");
                if observations_dir.join("import_state.toml").is_file()
                    || metadata_dir
                        .join(OUTPUT_DIR)
                        .join("import_state.toml")
                        .is_file()
                {
                    return Err(config_error(format!(
                        "artefatti di importazione osservazioni presenti ma manifest assente: {}; ripristinare il manifest o riconciliare gli output prima della build",
                        manifest_path.display()
                    )));
                }
                return Ok(None);
            }
            let manifest_text = read_text(&manifest_path)?;
            let manifest = parse_manifest(&manifest_text, &manifest_path)?;
            let root = manifest
                .as_table()
                .ok_or_else(|| config_error("il manifest osservazioni deve essere una tabella"))?;
            let sources = parse_sources(root, &manifest_path, source_documents_dir)?;
            let expected_sources = hash_sources(&sources)?;
            let observations_dir = metadata_dir.join("observations");
            let stale = || {
                config_error(format!(
                    "osservazioni importate non aggiornate: eseguire nuovamente l'importazione (`{}`)",
                    manifest_path.display()
                ))
            };
            let manifest_hash = sha256(manifest_text.as_bytes());
            let expected_series = parse_series(root, &manifest_path)?;
            let python_output = &observations_dir;
            let rust_output = metadata_dir.join(OUTPUT_DIR);
            let python_current = observation_output_is_current(
                python_output,
                ObservationImportLayout::PythonBaseline,
                &expected_series,
                &manifest_hash,
                &expected_sources,
            )?;
            let rust_current = observation_output_is_current(
                &rust_output,
                ObservationImportLayout::RustIsolated,
                &expected_series,
                &manifest_hash,
                &expected_sources,
            )?;
            if python_current && rust_current {
                let source_references = sources
                    .iter()
                    .flat_map(|source| {
                        source
                            .extracts
                            .iter()
                            .map(|extract| extract.source_reference.clone())
                    })
                    .collect::<Vec<_>>();
                let expected_series = expected_series
                    .iter()
                    .map(|series| series.series.clone())
                    .collect::<Vec<_>>();
                let layouts_match = match candidate {
                    Some((candidate_path, candidate_contents)) => {
                        crate::metadata::observation_import_layouts_match_with_candidate(
                            metadata_dir,
                            &expected_series,
                            &source_references,
                            Some((candidate_path, candidate_contents)),
                        )
                    }
                    None => crate::metadata::observation_import_layouts_match(
                        metadata_dir,
                        &expected_series,
                        &source_references,
                    ),
                };
                match layouts_match {
                    Ok(true) => Ok(Some(ObservationImportLayout::PythonBaseline)),
                    Ok(false) => Err(config_error(format!(
                        "output osservazioni Python e Rust aggiornati ma divergenti in {}; {DIVERGENT_LAYOUT_GUIDANCE}",
                        observations_dir.display()
                    ))),
                    Err(error) => Err(config_error(format!(
                        "non è possibile confrontare gli output osservazioni Python e Rust in {}: {}. {UNCOMPARABLE_LAYOUT_GUIDANCE}",
                        observations_dir.display(),
                        error.message()
                    ))),
                }
            } else if python_current {
                Ok(Some(ObservationImportLayout::PythonBaseline))
            } else if rust_current && python_output.join("import_state.toml").is_file() {
                Err(config_error(format!(
                    "output osservazioni Python obsoleto e output Rust aggiornato coesistono in {}; {STALE_PYTHON_LAYOUT_GUIDANCE}",
                    observations_dir.display()
                )))
            } else if rust_current {
                Ok(Some(ObservationImportLayout::RustIsolated))
            } else {
                Err(stale())
            }
        },
        trace_operation_result,
    )
}

fn observation_output_is_current(
    directory: &Path,
    layout: ObservationImportLayout,
    expected_series: &[SeriesSpec],
    manifest_hash: &str,
    expected_sources: &BTreeMap<String, String>,
) -> Result<bool, OperationError> {
    trace_observation_call(
        "observation_imports::observation_output_is_current",
        || {
            vec![
                TraceField::new("directory", TraceValue::path(directory)),
                TraceField::new("layout", trace_sensitive_text(&format!("{layout:?}"))),
            ]
        },
        || {
            let state_path = directory.join("import_state.toml");
            let outputs_present = match layout {
                ObservationImportLayout::PythonBaseline => {
                    directory.join("series.toml").is_file()
                        && expected_series.iter().all(|item| {
                            directory
                                .join(format!("{}.toml", slug(&item.series.id)))
                                .is_file()
                        })
                }
                ObservationImportLayout::RustIsolated => {
                    directory.join("series.toml").is_file()
                        && directory.join("points.toml").is_file()
                }
            };
            if !directory.is_dir() || !state_path.is_file() || !outputs_present {
                return Ok(false);
            }
            let state_text = read_text(&state_path)?;
            let state: Value = match toml::from_str(&state_text) {
                Ok(state) => state,
                Err(_) => return Ok(false),
            };
            let Some(state) = state.as_table() else {
                return Ok(false);
            };
            if state.get("manifest_hash").and_then(Value::as_str) != Some(manifest_hash) {
                return Ok(false);
            }
            let Some(actual_sources) = state.get("source_hashes").and_then(Value::as_table) else {
                return Ok(false);
            };
            let actual_sources = actual_sources
                .iter()
                .map(|(key, value)| value.as_str().map(|hash| (key.clone(), hash.to_owned())))
                .collect::<Option<BTreeMap<_, _>>>();
            Ok(actual_sources.as_ref() == Some(expected_sources))
        },
        trace_operation_result,
    )
}

fn parse_series(root: &Table, path: &Path) -> Result<Vec<SeriesSpec>, OperationError> {
    trace_observation_call(
        "observation_imports::parse_series",
        || {
            vec![
                TraceField::new("manifest", trace_toml_table(root)),
                TraceField::new("path", TraceValue::path(path)),
            ]
        },
        || {
            let values = array(root, "series", path)?;
            let mut seen = HashSet::new();
            let mut series = Vec::with_capacity(values.len());
            for (index, value) in values.iter().enumerate() {
                let item = table(value, path, "series", index)?;
                let id = required_string(item, "id", path, index)?;
                if !seen.insert(id.clone()) {
                    return Err(config_error(format!(
                        "{}: id serie osservazioni duplicato: {id}",
                        path.display()
                    )));
                }
                series.push(SeriesSpec {
                    series: ObservationSeries {
                        id,
                        name: required_string(item, "name", path, index)?,
                        value_type: required_string(item, "value_type", path, index)?,
                        unit: optional_string(item, "unit", path)?,
                        description: optional_string(item, "description", path)?,
                        warn_duplicate_same_day: optional_bool(
                            item,
                            "warn_duplicate_same_day",
                            true,
                            path,
                            index,
                        )?,
                        synonyms: Vec::new(),
                        parameter_rule_id: None,
                        parameter_rule_version: None,
                        parameter_rule_digest: None,
                        unit_variant: None,
                    },
                });
            }
            Ok(series)
        },
        trace_operation_result,
    )
}

fn parse_manifest(text: &str, path: &Path) -> Result<Value, OperationError> {
    trace_observation_call(
        "observation_imports::parse_manifest",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new(
                    "raw_toml",
                    toml::from_str::<Value>(text)
                        .map(|value| trace_toml_value(&value))
                        .unwrap_or(TraceValue::Secret),
                ),
            ]
        },
        || {
            toml::from_str(text).map_err(|error| {
                OperationError::new_with_trace_projection(
                    ErrorCode::Configuration,
                    format!("TOML non valido in {}: {error}", path.display()),
                    TraceValue::Secret,
                )
            })
        },
        |result| match result {
            Ok(value) => trace_toml_value(value),
            Err(error) => trace_error(error),
        },
    )
}

fn parse_sources(
    root: &Table,
    manifest_path: &Path,
    documents: &Path,
) -> Result<Vec<SourceSpec>, OperationError> {
    trace_observation_call(
        "observation_imports::parse_sources",
        || {
            vec![
                TraceField::new("manifest", trace_toml_table(root)),
                TraceField::new("manifest_path", TraceValue::path(manifest_path)),
                TraceField::new("documents_dir", TraceValue::path(documents)),
            ]
        },
        || {
            let values = array(root, "source", manifest_path)?;
            let mut sources = Vec::with_capacity(values.len());
            for (index, value) in values.iter().enumerate() {
                let item = table(value, manifest_path, "source", index)?;
                let raw_path = required_string(item, "path", manifest_path, index)?;
                let relative = Path::new(&raw_path);
                let source_path = if relative.is_absolute() {
                    relative.to_path_buf()
                } else {
                    documents.join(relative)
                };
                if !source_path.is_file() {
                    return Err(config_error(format!(
                        "{}: sorgente osservazioni non trovata: {}",
                        manifest_path.display(),
                        source_path.display()
                    )));
                }
                let extracts = parse_extracts(item, manifest_path, index)?;
                let header_rows = match item.get("header_rows") {
                    Some(Value::Array(rows)) if !rows.is_empty() => rows
                        .iter()
                        .map(|value| positive_usize(value, manifest_path, "header_rows", index))
                        .collect::<Result<Vec<_>, _>>()?,
                    Some(_) => {
                        return Err(config_error(format!(
                            "{}: source {index} campo header_rows non valido",
                            manifest_path.display()
                        )));
                    }
                    None => vec![optional_usize(item, "header_row", 1, manifest_path, index)?],
                };
                let fill_down =
                    string_array(item.get("fill_down"), manifest_path, "fill_down", index)?
                        .into_iter()
                        .collect();
                let matrix = match item.get("matrix") {
                    None => Table::new(),
                    Some(Value::Table(value)) => value.clone(),
                    Some(_) => {
                        return Err(config_error(format!(
                            "{}: source {index} campo matrix deve essere una tabella",
                            manifest_path.display()
                        )));
                    }
                };
                sources.push(SourceSpec {
                    path: source_path,
                    raw_path,
                    sheet: optional_string(item, "sheet", manifest_path)?,
                    header_rows,
                    data_start_row: optional_usize_opt(
                        item,
                        "data_start_row",
                        manifest_path,
                        index,
                    )?,
                    fill_down,
                    layout: optional_string(item, "layout", manifest_path)?
                        .unwrap_or_else(|| "table".into()),
                    matrix,
                    extracts,
                });
            }
            Ok(sources)
        },
        trace_operation_result,
    )
}

fn parse_extracts(
    item: &Table,
    path: &Path,
    index: usize,
) -> Result<Vec<ExtractSpec>, OperationError> {
    trace_observation_call(
        "observation_imports::parse_extracts",
        || {
            vec![
                TraceField::new("source", trace_toml_table(item)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || match item.get("extract") {
            None => Ok(vec![parse_extract(item, item, path, index)?]),
            Some(Value::Array(values)) => values
                .iter()
                .enumerate()
                .map(|(offset, value)| {
                    let extract = table(value, path, "source.extract", offset)?;
                    parse_extract(extract, item, path, index)
                })
                .collect(),
            Some(_) => Err(config_error(format!(
                "{}: source {index} campo extract deve essere un array",
                path.display()
            ))),
        },
        trace_operation_result,
    )
}

fn parse_extract(
    item: &Table,
    parent: &Table,
    path: &Path,
    index: usize,
) -> Result<ExtractSpec, OperationError> {
    trace_observation_call(
        "observation_imports::parse_extract",
        || {
            vec![
                TraceField::new("extract", trace_toml_table(item)),
                TraceField::new("source", trace_toml_table(parent)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            let columns = item
                .get("columns")
                .and_then(Value::as_table)
                .ok_or_else(|| {
                    config_error(format!(
                        "{}: source {index} deve contenere [source.columns]",
                        path.display()
                    ))
                })?;
            let columns = columns
                .iter()
                .map(|(key, value)| {
                    value
                        .as_str()
                        .map(|name| (key.clone(), name.to_owned()))
                        .ok_or_else(|| {
                            config_error(format!(
                                "{}: mappatura colonna {key} deve essere una stringa",
                                path.display()
                            ))
                        })
                })
                .collect::<Result<HashMap<_, _>, _>>()?;
            let source_reference = optional_string(item, "source_reference", path)?
                .or(optional_string(parent, "source_reference", path)?)
                .unwrap_or(required_string(parent, "path", path, index)?);
            let compound = match item.get("compound_value") {
                None => None,
                Some(Value::Table(table)) => Some(table),
                Some(_) => {
                    return Err(config_error(format!(
                        "{}: source {index} campo compound_value deve essere una tabella",
                        path.display()
                    )));
                }
            };
            let compound_column = compound
                .and_then(|table| table.get("column"))
                .map(|_| {
                    required_string(
                        compound.expect("tabella composta presente"),
                        "column",
                        path,
                        index,
                    )
                })
                .transpose()?;
            let compound_pattern = compound
                .and_then(|table| table.get("pattern"))
                .map(|_| {
                    required_string(
                        compound.expect("tabella composta presente"),
                        "pattern",
                        path,
                        index,
                    )
                })
                .transpose()?
                .map(|pattern| {
                    Regex::new(&pattern).map_err(|error| {
                        config_error(format!(
                            "{}: regex composto non valido: {error}",
                            path.display()
                        ))
                    })
                })
                .transpose()?;
            Ok(ExtractSpec {
                series_id: required_string(item, "series_id", path, index)?,
                columns,
                source_reference,
                note_columns: string_array(item.get("note_columns"), path, "note_columns", index)?,
                note_join: optional_string(item, "note_join", path)?.unwrap_or_else(|| "; ".into()),
                static_note: optional_string(item, "static_note", path)?,
                date_policy: optional_string(item, "date_policy", path)?
                    .unwrap_or_else(|| "exact".into()),
                skip_invalid_dates: optional_bool(item, "skip_invalid_dates", false, path, index)?,
                compound_column,
                compound_pattern,
            })
        },
        trace_operation_result,
    )
}

fn read_source(source: &SourceSpec) -> Result<Vec<Row>, OperationError> {
    let selection_mode = std::cell::Cell::new("not_applicable");
    let selected_sheet = std::cell::RefCell::new(None::<String>);
    trace_observation_call(
        "observation_imports::read_source",
        || {
            vec![
                TraceField::new("path", TraceValue::path(&source.path)),
                TraceField::new("raw_path", trace_sensitive_text(&source.raw_path)),
                TraceField::new("layout", TraceValue::data(source.layout.as_str())),
                TraceField::new(
                    "sheet",
                    trace_sensitive_text(&format!("{:?}", source.sheet)),
                ),
                TraceField::new("matrix", trace_toml_table(&source.matrix)),
                TraceField::new("header_rows", TraceValue::data(source.header_rows.clone())),
            ]
        },
        || {
            let suffix = source
                .path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let raw_rows = if suffix == "csv" {
                parse_csv(&read_text(&source.path)?)?
            } else if ["ods", "xls", "xlsb", "xlsm", "xlsx"].contains(&suffix.as_str()) {
                selection_mode.set(if source.sheet.is_some() {
                    "explicit"
                } else {
                    "defaulted"
                });
                let mut workbook = open_workbook_auto(&source.path).map_err(|error| {
                    config_error(format!(
                        "lettura osservazioni non riuscita per {}: {error}",
                        source.path.display()
                    ))
                })?;
                let sheet_name = source
                    .sheet
                    .clone()
                    .or_else(|| workbook.sheet_names().first().cloned())
                    .ok_or_else(|| {
                        config_error(format!(
                            "{}: il foglio di calcolo non contiene worksheet",
                            source.path.display()
                        ))
                    })?;
                *selected_sheet.borrow_mut() = Some(sheet_name.clone());
                let range = workbook.worksheet_range(&sheet_name).map_err(|error| {
                    config_error(format!(
                        "lettura osservazioni non riuscita per {}: {error}",
                        source.path.display()
                    ))
                })?;
                let start = range.start();
                let end = range.end();
                let rows = range
                    .rows()
                    .map(|row| row.iter().map(cell_from_calamine).collect())
                    .collect();
                worksheet_rows_with_absolute_coordinates(start, end, rows)?
            } else {
                return Err(config_error(format!(
                    "formato osservazioni non supportato: {}",
                    source.path.display()
                )));
            };
            if source.layout == "repeating_matrix" {
                return read_repeating_matrix(source, &raw_rows);
            }
            if source.layout != "table" {
                return Err(config_error(format!(
                    "layout osservazioni non supportato: {}",
                    source.layout
                )));
            }
            let headers = headers_from_rows(&raw_rows, &source.header_rows);
            let start = source
                .data_start_row
                .unwrap_or_else(|| source.header_rows.iter().copied().max().unwrap_or(1) + 1);
            Ok(raw_rows
                .into_iter()
                .skip(start.saturating_sub(1))
                .map(|values| {
                    headers
                        .iter()
                        .enumerate()
                        .filter(|(_, header)| !header.is_empty())
                        .map(|(index, header)| {
                            (
                                header.clone(),
                                values.get(index).cloned().unwrap_or(Cell::Empty),
                            )
                        })
                        .collect()
                })
                .collect())
        },
        |result| {
            TraceValue::record(&[
                TraceField::new(
                    "result",
                    match result {
                        Ok(rows) => trace_rows(rows),
                        Err(error) => trace_error(error),
                    },
                ),
                TraceField::new(
                    "selected_sheet",
                    selected_sheet
                        .borrow()
                        .as_deref()
                        .map(trace_sensitive_text)
                        .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
                ),
                TraceField::new("selection_mode", TraceValue::data(selection_mode.get())),
            ])
        },
    )
}

/// Ricostruisce gli indici assoluti del foglio, come `to_python(skip_empty_area=False)`.
///
/// Le coordinate vengono validate con aritmetica controllata e le allocazioni
/// aggiuntive sono fallibili, senza introdurre una soglia dimensionale arbitraria.
fn worksheet_rows_with_absolute_coordinates(
    start: Option<(u32, u32)>,
    end: Option<(u32, u32)>,
    rows: Vec<Vec<Cell>>,
) -> Result<Vec<Vec<Cell>>, OperationError> {
    let rows = std::cell::RefCell::new(Some(rows));
    trace_observation_call(
        "observation_imports::worksheet_rows_with_absolute_coordinates",
        || {
            let rows = rows.borrow();
            let rows = rows
                .as_ref()
                .expect("righe disponibili prima della lettura");
            vec![
                TraceField::new("start", TraceValue::data(serde_json::json!(start))),
                TraceField::new("end", TraceValue::data(serde_json::json!(end))),
                TraceField::new("row_count", TraceValue::data(rows.len() as u64)),
                TraceField::new(
                    "row_lengths",
                    TraceValue::data(rows.iter().map(Vec::len).collect::<Vec<_>>()),
                ),
                TraceField::new(
                    "cell_values",
                    trace_omission("source_column_provenance_unavailable"),
                ),
            ]
        },
        || {
            let rows = rows
                .borrow_mut()
                .take()
                .expect("righe disponibili per la ricostruzione");
            let (Some((start_row, start_column)), Some((end_row, end_column))) = (start, end)
            else {
                if start.is_none() && end.is_none() && rows.is_empty() {
                    return Ok(rows);
                }
                return Err(config_error("coordinate worksheet incoerenti"));
            };
            if start_row > end_row || start_column > end_column {
                return Err(config_error("coordinate worksheet incoerenti"));
            }

            let row_extent = end_row
                .checked_sub(start_row)
                .and_then(|extent| extent.checked_add(1))
                .ok_or_else(|| config_error("altezza worksheet non rappresentabile"))?;
            let column_extent = end_column
                .checked_sub(start_column)
                .and_then(|extent| extent.checked_add(1))
                .ok_or_else(|| config_error("larghezza worksheet non rappresentabile"))?;
            let row_count = usize::try_from(row_extent)
                .map_err(|_| config_error("altezza worksheet non rappresentabile"))?;
            let column_count = usize::try_from(column_extent)
                .map_err(|_| config_error("larghezza worksheet non rappresentabile"))?;
            let total_rows = usize::try_from(
                end_row
                    .checked_add(1)
                    .ok_or_else(|| config_error("indice riga worksheet non rappresentabile"))?,
            )
            .map_err(|_| config_error("indice riga worksheet non rappresentabile"))?;
            let total_columns = usize::try_from(
                end_column
                    .checked_add(1)
                    .ok_or_else(|| config_error("indice colonna worksheet non rappresentabile"))?,
            )
            .map_err(|_| config_error("indice colonna worksheet non rappresentabile"))?;
            total_rows
                .checked_mul(total_columns)
                .ok_or_else(|| config_error("dimensione worksheet non rappresentabile"))?;
            if rows.len() != row_count || rows.iter().any(|row| row.len() != column_count) {
                return Err(config_error(
                    "dimensioni worksheet incoerenti con le coordinate",
                ));
            }

            let start_row = usize::try_from(start_row)
                .map_err(|_| config_error("indice riga worksheet non rappresentabile"))?;
            let start_column = usize::try_from(start_column)
                .map_err(|_| config_error("indice colonna worksheet non rappresentabile"))?;
            let mut expanded = Vec::new();
            expanded.try_reserve_exact(total_rows).map_err(|_| {
                config_error("memoria insufficiente per ricostruire le righe worksheet")
            })?;
            expanded.extend(std::iter::repeat_with(Vec::new).take(start_row));
            for mut row in rows {
                let mut absolute_row = Vec::new();
                absolute_row.try_reserve_exact(start_column).map_err(|_| {
                    config_error("memoria insufficiente per ricostruire le colonne worksheet")
                })?;
                absolute_row.resize(start_column, Cell::Empty);
                absolute_row.append(&mut row);
                expanded.push(absolute_row);
            }
            Ok(expanded)
        },
        |result| match result {
            Ok(rows) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("row_count", TraceValue::data(rows.len() as u64)),
                TraceField::new(
                    "row_lengths",
                    TraceValue::data(rows.iter().map(Vec::len).collect::<Vec<_>>()),
                ),
                TraceField::new(
                    "cell_values",
                    trace_omission("source_column_provenance_unavailable"),
                ),
            ]),
            Err(error) => trace_error(error),
        },
    )
}

fn cell_from_calamine(value: &Data) -> Cell {
    trace_observation_call(
        "observation_imports::cell_from_calamine",
        || {
            vec![TraceField::new(
                "source_cell",
                trace_unmapped_cells_omission(),
            )]
        },
        || match value {
            Data::Empty => Cell::Empty,
            Data::String(value) => Cell::Text(value.trim().to_owned()),
            Data::Int(value) => Cell::Number(*value as f64),
            Data::Float(value) => Cell::Number(*value),
            Data::Bool(value) => Cell::Boolean(*value),
            Data::DateTime(value) => {
                let (year, month, day, _, _, _, _) = value.to_ymd_hms_milli();
                Cell::Date(format!("{year:04}-{month:02}-{day:02}"))
            }
            Data::DateTimeIso(value) => Cell::Text(value.clone()),
            Data::DurationIso(value) => Cell::Text(value.clone()),
            Data::Error(value) => Cell::Text(value.to_string()),
        },
        |cell| {
            TraceValue::record(&[
                TraceField::new(
                    "cell_type",
                    TraceValue::data(match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    }),
                ),
                TraceField::new("cell_value", trace_unmapped_cells_omission()),
                TraceField::new("source_column", trace_unmapped_cells_omission()),
            ])
        },
    )
}

fn parse_csv(text: &str) -> Result<Vec<Vec<Cell>>, OperationError> {
    trace_observation_call(
        "observation_imports::parse_csv",
        || {
            vec![
                TraceField::new("raw_csv", trace_unmapped_cells_omission()),
                TraceField::new("byte_length", TraceValue::data(text.len() as u64)),
            ]
        },
        || {
            let mut rows = Vec::new();
            let mut row = Vec::new();
            let mut field = String::new();
            let mut chars = text.chars().peekable();
            let mut quoted = false;
            while let Some(ch) = chars.next() {
                match ch {
                    '"' if quoted && chars.peek() == Some(&'"') => {
                        field.push('"');
                        chars.next();
                    }
                    '"' if quoted => quoted = false,
                    '"' if field.is_empty() => quoted = true,
                    '"' => field.push('"'),
                    ',' if !quoted => {
                        row.push(csv_cell(std::mem::take(&mut field)));
                    }
                    '\n' if !quoted => {
                        row.push(csv_cell(std::mem::take(&mut field)));
                        rows.push(std::mem::take(&mut row));
                    }
                    '\r' if !quoted => {
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        row.push(csv_cell(std::mem::take(&mut field)));
                        rows.push(std::mem::take(&mut row));
                    }
                    _ => field.push(ch),
                }
            }
            if !field.is_empty() || !row.is_empty() {
                row.push(csv_cell(field));
                rows.push(row);
            }
            Ok(rows)
        },
        |result| match result {
            Ok(rows) => TraceValue::record(&[
                TraceField::new("row_count", TraceValue::data(rows.len() as u64)),
                TraceField::new("raw_cells", trace_unmapped_cells_omission()),
            ]),
            Err(error) => trace_error(error),
        },
    )
}

fn csv_cell(value: String) -> Cell {
    let trace = trace_current(Component::Core, "observation_imports::csv_cell", || {
        vec![TraceField::new(
            "cell_value_without_header",
            trace_unmapped_cells_omission(),
        )]
    });
    let cell = if value.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(value)
    };
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new(
                "cell_type",
                TraceValue::data(match &cell {
                    Cell::Empty => "empty",
                    Cell::Text(_) => "text",
                    Cell::Number(_) => "number",
                    Cell::Date(_) => "date",
                    Cell::Boolean(_) => "boolean",
                }),
            ),
            TraceField::new("cell_value", trace_unmapped_cells_omission()),
            TraceField::new("source_column", trace_unmapped_cells_omission()),
        ]));
    }
    cell
}

fn headers_from_rows(rows: &[Vec<Cell>], header_rows: &[usize]) -> Vec<String> {
    trace_observation_call(
        "observation_imports::headers_from_rows",
        || {
            vec![
                TraceField::new("header_rows", TraceValue::data(header_rows.to_vec())),
                TraceField::new("header_cells", {
                    let values = header_rows
                        .iter()
                        .filter_map(|number| rows.get(number.saturating_sub(1)))
                        .map(|row| {
                            serde_json::Value::Array(
                                row.iter()
                                    .map(|cell| trace_cell("header", Some(cell)).to_json())
                                    .collect(),
                            )
                        })
                        .collect();
                    TraceValue::Data(serde_json::Value::Array(values))
                }),
                TraceField::new("source_column_provenance", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let width = header_rows
                .iter()
                .filter_map(|number| rows.get(number.saturating_sub(1)))
                .map(Vec::len)
                .max()
                .unwrap_or(0);
            let mut carried_rows = Vec::new();
            for number in header_rows {
                let raw = rows.get(number.saturating_sub(1));
                let mut previous = String::new();
                let carried = (0..width)
                    .map(|column| {
                        let value = raw
                            .and_then(|row| row.get(column))
                            .and_then(|cell| cell_text(cell, Some("header")))
                            .unwrap_or_default();
                        if !value.is_empty() {
                            previous = value;
                        }
                        previous.clone()
                    })
                    .collect::<Vec<_>>();
                carried_rows.push(carried);
            }
            (0..width)
                .map(|column| {
                    let mut parts = Vec::new();
                    for row in &carried_rows {
                        if let Some(value) = row.get(column).filter(|value| !value.is_empty())
                            && !parts.contains(value)
                        {
                            parts.push(value.clone());
                        }
                    }
                    if parts.is_empty() {
                        format!("column_{}", column + 1)
                    } else {
                        parts.join(" ")
                    }
                })
                .collect()
        },
        |headers: &Vec<String>| trace_sensitive_text(&format!("{headers:#?}")),
    )
}

fn read_repeating_matrix(
    source: &SourceSpec,
    rows: &[Vec<Cell>],
) -> Result<Vec<Row>, OperationError> {
    trace_observation_call(
        "observation_imports::read_repeating_matrix",
        || {
            vec![
                TraceField::new("path", TraceValue::path(&source.path)),
                TraceField::new("matrix", trace_toml_table(&source.matrix)),
                TraceField::new("raw_cells_without_header", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let Some(year) = table_int(&source.matrix, "year") else {
                return Err(config_error(format!(
                    "{}: matrix.year mancante o non valido",
                    source.raw_path
                )));
            };
            let mut month = table_int(&source.matrix, "start_month").ok_or_else(|| {
                config_error(format!(
                    "{}: matrix.start_month mancante o non valido",
                    source.raw_path
                ))
            })?;
            let value_rows = string_array(
                source.matrix.get("value_rows"),
                Path::new(&source.raw_path),
                "value_rows",
                0,
            )?;
            if value_rows.is_empty() {
                return Err(config_error(format!(
                    "{}: matrix.value_rows deve contenere almeno una riga",
                    source.raw_path
                )));
            }
            let block_height =
                table_int(&source.matrix, "block_height").unwrap_or(value_rows.len() + 1);
            let date_start = table_int(&source.matrix, "date_column_start").ok_or_else(|| {
                config_error(format!(
                    "{}: matrix.date_column_start mancante o non valido",
                    source.raw_path
                ))
            })?;
            let value_column = table_str(&source.matrix, "value_column").unwrap_or("value");
            let date_column = table_str(&source.matrix, "date_column").unwrap_or("Data");
            let label_column = table_str(&source.matrix, "label_column").unwrap_or("label");
            let mut previous_day = None;
            let mut output = Vec::new();
            let day_pattern = Regex::new(r"\b(\d{1,2})\b").expect("regex costante");
            for block_start in (0..rows.len()).step_by(block_height.max(1)) {
                let header = &rows[block_start];
                let mut dates = Vec::new();
                for (column, cell) in header.iter().enumerate().skip(date_start.saturating_sub(1)) {
                    let Some(day) = cell_text(cell, Some("header")).and_then(|value| {
                        day_pattern
                            .captures(&value)?
                            .get(1)?
                            .as_str()
                            .parse::<u32>()
                            .ok()
                    }) else {
                        continue;
                    };
                    if !(1..=31).contains(&day) {
                        continue;
                    }
                    if previous_day.is_some_and(|previous| day < previous) {
                        month += 1;
                    }
                    previous_day = Some(day);
                    let date = NaiveDate::from_ymd_opt(year as i32, month as u32, day).ok_or_else(
                        || {
                            config_error(format!(
                                "{}: data matrice non valida: {year}-{month}-{day}",
                                source.raw_path
                            ))
                        },
                    )?;
                    dates.push((column, date));
                }
                for (offset, label) in value_rows.iter().enumerate() {
                    let values = rows.get(block_start + offset + 1);
                    for (column, date) in &dates {
                        let mut row = Row::new();
                        row.insert(date_column.to_owned(), Cell::Date(date.to_string()));
                        row.insert(label_column.to_owned(), Cell::Text(label.clone()));
                        row.insert(
                            value_column.to_owned(),
                            values
                                .and_then(|row| row.get(*column))
                                .cloned()
                                .unwrap_or(Cell::Empty),
                        );
                        output.push(row);
                    }
                }
            }
            Ok(output)
        },
        trace_operation_result,
    )
}

fn points_from_rows(
    source: &SourceSpec,
    rows: &[Row],
    source_index: usize,
) -> Result<(Vec<ObservationPoint>, Vec<TracePointProjection>), OperationError> {
    let trace = trace_current(
        Component::Core,
        "observation_imports::points_from_rows",
        || {
            vec![
                TraceField::new("source_path", TraceValue::path(&source.path)),
                TraceField::new("source", trace_sensitive_text(&format!("{source:#?}"))),
                TraceField::new("rows", trace_rows(rows)),
                TraceField::new("source_index", TraceValue::data(source_index as u64)),
            ]
        },
    );
    let mut point_trace = Vec::<TracePointProjection>::new();
    let result = (|| {
        let mut output = Vec::new();
        let mut previous_values: HashMap<(usize, String), Cell> = HashMap::new();
        for (row_index, row) in rows.iter().enumerate() {
            for (extract_index, extract) in source.extracts.iter().enumerate() {
                let raw_date = mapped_value(
                    source,
                    extract,
                    row,
                    "date",
                    extract_index,
                    &mut previous_values,
                );
                let date_source = extract.columns.get("date").map(String::as_str);
                let (date, date_note) =
                    match normalize_date(raw_date.as_ref(), &extract.date_policy, date_source) {
                        Ok(value) => value,
                        Err(_) if extract.skip_invalid_dates => continue,
                        Err(error) => return Err(error),
                    };
                let Some(observation_date) = date else {
                    continue;
                };
                let compound = compound_values(source, extract, row)?;
                let mut numeric_value = None;
                let mut systolic = None;
                let mut diastolic = None;
                let mut pulse = None;
                for (field, target) in [
                    ("numeric_value", &mut numeric_value),
                    ("systolic", &mut systolic),
                    ("diastolic", &mut diastolic),
                    ("pulse", &mut pulse),
                ] {
                    let raw = mapped_value(
                        source,
                        extract,
                        row,
                        field,
                        extract_index,
                        &mut previous_values,
                    );
                    let source_column =
                        extract.columns.get(field).map(String::as_str).or_else(|| {
                            compound
                                .contains_key(field)
                                .then_some(extract.compound_column.as_deref())
                                .flatten()
                        });
                    *target =
                        number_value(raw.as_ref().or_else(|| compound.get(field)), source_column)?;
                }
                let text_source = extract
                    .columns
                    .get("text_value")
                    .or_else(|| extract.columns.get("value"))
                    .map(String::as_str)
                    .or_else(|| {
                        (compound.contains_key("text_value") || compound.contains_key("value"))
                            .then_some(extract.compound_column.as_deref())
                            .flatten()
                    });
                let text_cell = mapped_value(
                    source,
                    extract,
                    row,
                    "text_value",
                    extract_index,
                    &mut previous_values,
                )
                .or_else(|| {
                    mapped_value(
                        source,
                        extract,
                        row,
                        "value",
                        extract_index,
                        &mut previous_values,
                    )
                })
                .or_else(|| compound.get("text_value").cloned())
                .or_else(|| compound.get("value").cloned());
                let text_value = text_cell
                    .as_ref()
                    .and_then(|cell| cell_text(cell, text_source))
                    .filter(|value| !value.is_empty());
                if numeric_value.is_none()
                    && systolic.is_none()
                    && diastolic.is_none()
                    && text_value.is_none()
                {
                    continue;
                }
                let mut notes = Vec::new();
                let mut note_trace = Vec::new();
                for column in &extract.note_columns {
                    if let Some(cell) = row.get(column)
                        && let Some(value) =
                            cell_text(cell, Some(column)).filter(|value| !value.is_empty())
                    {
                        if trace.is_some() {
                            note_trace.push(trace_source_value(
                                Some(column),
                                Some(&Cell::Text(value.clone())),
                            ));
                        }
                        notes.push(value);
                    }
                }
                if let Some(column) = extract.columns.get("note")
                    && let Some(cell) = row.get(column)
                    && let Some(value) =
                        cell_text(cell, Some(column)).filter(|value| !value.is_empty())
                {
                    if trace.is_some() {
                        note_trace.push(trace_source_value(
                            Some(column),
                            Some(&Cell::Text(value.clone())),
                        ));
                    }
                    notes.push(value);
                }
                if let Some(note) = &extract.static_note {
                    notes.push(note.clone());
                    if trace.is_some() {
                        note_trace.push(TraceValue::record(&[
                            TraceField::new("source", TraceValue::data("static_note")),
                            TraceField::new("value", trace_sensitive_text(note)),
                        ]));
                    }
                }
                if let Some(note) = date_note {
                    if trace.is_some() {
                        note_trace.push(trace_source_value(
                            date_source,
                            Some(&Cell::Text(note.clone())),
                        ));
                    }
                    notes.push(note);
                }
                let series_slug = slug(&extract.series_id);
                let series_slug = if series_slug.is_empty() {
                    "osservazione"
                } else {
                    &series_slug
                };
                let id = format!(
                    "{}-{}-{}-{}-{}",
                    series_slug,
                    observation_date,
                    source_index + 1,
                    extract_index + 1,
                    row_index + 2
                );
                let point = ObservationPoint {
                    id,
                    series_id: extract.series_id.clone(),
                    observation_date,
                    source_type: "spreadsheet".into(),
                    source_reference: extract.source_reference.clone(),
                    numeric_value,
                    text_value,
                    systolic,
                    diastolic,
                    pulse,
                    note: (!notes.is_empty()).then(|| notes.join(&extract.note_join)),
                    source_kind: "observation-import".into(),
                    document_id: None,
                    document_href: None,
                    document_title: None,
                    document_category: None,
                    source_text_digest: None,
                    original_line: None,
                    line_number: None,
                    page_number: None,
                    character_start: None,
                    character_end: None,
                    matched_label: None,
                    raw_value: None,
                    parsed_value: None,
                    raw_unit: None,
                    normalized_unit: None,
                    qualifier: None,
                    rule_id: None,
                    rule_version: None,
                    rule_digest: None,
                    reason_code: None,
                };
                if trace.is_some() {
                    point_trace.push(trace_imported_point(
                        &point,
                        extract,
                        &compound,
                        date_source,
                        text_source,
                        text_cell.as_ref(),
                        &note_trace,
                    ));
                }
                output.push(point);
            }
        }
        Ok(output)
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(trace_points_result(&result, &point_trace));
    }
    result.map(|points| (points, point_trace))
}

fn mapped_value(
    source: &SourceSpec,
    extract: &ExtractSpec,
    row: &Row,
    field: &str,
    extract_index: usize,
    previous: &mut HashMap<(usize, String), Cell>,
) -> Option<Cell> {
    trace_observation_call(
        "observation_imports::mapped_value",
        || {
            vec![
                TraceField::new("source_path", TraceValue::path(&source.path)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("extract_index", TraceValue::data(extract_index as u64)),
                TraceField::new("row", trace_rows(std::slice::from_ref(row))),
            ]
        },
        || {
            let column = extract.columns.get(field)?;
            let value = row.get(column).cloned().unwrap_or(Cell::Empty);
            let key = (extract_index, field.to_owned());
            if value == Cell::Empty && source.fill_down.contains(field) {
                return previous.get(&key).cloned();
            }
            if value != Cell::Empty {
                previous.insert(key, value.clone());
            }
            Some(value)
        },
        |result| {
            let source_column = extract.columns.get(field).map_or(field, String::as_str);
            trace_cell(source_column, result.as_ref())
        },
    )
}

fn compound_values(
    source: &SourceSpec,
    extract: &ExtractSpec,
    row: &Row,
) -> Result<HashMap<String, Cell>, OperationError> {
    trace_observation_call(
        "observation_imports::compound_values",
        || {
            let mut fields = vec![
                TraceField::new("source_path", TraceValue::path(&source.path)),
                TraceField::new("row", trace_rows(std::slice::from_ref(row))),
            ];
            if let Some(column) = &extract.compound_column {
                fields.push(TraceField::new(
                    "compound_column",
                    trace_sensitive_text(column.as_str()),
                ));
            }
            fields
        },
        || {
            let (Some(column), Some(pattern)) =
                (&extract.compound_column, &extract.compound_pattern)
            else {
                return Ok(HashMap::new());
            };
            let Some(raw) = row
                .get(column)
                .and_then(|cell| cell_text(cell, Some(column)))
                .filter(|value| !value.is_empty())
            else {
                return Ok(HashMap::new());
            };
            let Some(captures) = pattern.captures(&raw) else {
                return Err(config_error_from_cell(
                    format!(
                        "{}: valore composto non valido per {column}: {raw}",
                        source.raw_path
                    ),
                    Some(column),
                    &Cell::Text(raw),
                ));
            };
            Ok(pattern
                .capture_names()
                .flatten()
                .filter_map(|name| {
                    captures
                        .name(name)
                        .map(|value| (name.to_owned(), Cell::Text(value.as_str().to_owned())))
                })
                .collect())
        },
        |result| trace_compound_result(result, extract.compound_column.as_deref()),
    )
}

fn normalize_date(
    value: Option<&Cell>,
    policy: &str,
    source_column: Option<&str>,
) -> Result<(Option<String>, Option<String>), OperationError> {
    trace_observation_call(
        "observation_imports::normalize_date",
        || {
            vec![
                TraceField::new(
                    "value_type",
                    TraceValue::data(value.map_or("missing", |cell| match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new(
                    "source_cell_value",
                    trace_source_value(source_column, value),
                ),
                TraceField::new("policy", trace_sensitive_text(policy)),
            ]
        },
        || normalize_date_inner(value, policy, source_column),
        |result| trace_date_result(result, source_column),
    )
}

fn normalize_date_inner(
    value: Option<&Cell>,
    policy: &str,
    source_column: Option<&str>,
) -> Result<(Option<String>, Option<String>), OperationError> {
    trace_observation_call(
        "observation_imports::normalize_date_inner",
        || {
            vec![
                TraceField::new(
                    "value_type",
                    TraceValue::data(value.map_or("missing", |cell| match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new(
                    "source_cell_value",
                    trace_source_value(source_column, value),
                ),
                TraceField::new("policy", trace_sensitive_text(policy)),
            ]
        },
        || {
            if policy == "exact" {
                let Some(value) = value.filter(|value| *value != &Cell::Empty) else {
                    return Ok((None, None));
                };
                return date_value(value, source_column)
                    .map(|date| (Some(date), None))
                    .ok_or_else(|| {
                        config_error_from_cell(
                            format!(
                                "data osservazione non valida: {}",
                                cell_text(value, source_column).unwrap_or_default()
                            ),
                            source_column,
                            value,
                        )
                    });
            }
            let Some(text) = value
                .and_then(|cell| cell_text(cell, source_column))
                .filter(|value| !value.is_empty())
            else {
                return Ok((None, None));
            };
            let year = Regex::new(r"\b(19\d{2}|20\d{2})\b")
                .expect("regex costante")
                .captures(&text)
                .and_then(|captures| captures.get(1))
                .and_then(|value| value.as_str().parse::<i32>().ok())
                .ok_or_else(|| {
                    config_error_from_cell(
                        format!("anno osservazione non valido: {text}"),
                        source_column,
                        value.expect("testo derivato da cella sorgente"),
                    )
                })?;
            let note = match policy {
                "year_start" => format!("data approssimata: solo anno nel foglio ({text})"),
                "period_start" => format!("data approssimata: inizio periodo nel foglio ({text})"),
                _ => {
                    return Err(config_error(format!(
                        "politica data osservazione non supportata: {policy}"
                    )));
                }
            };
            Ok((Some(format!("{year:04}-01-01")), Some(note)))
        },
        |result| trace_date_result(result, source_column),
    )
}

fn date_value(value: &Cell, source_column: Option<&str>) -> Option<String> {
    trace_observation_call(
        "observation_imports::date_value",
        || {
            vec![TraceField::new(
                "value",
                trace_source_value(source_column, Some(value)),
            )]
        },
        || match value {
            Cell::Date(value) => Some(value.clone()),
            Cell::Text(value) => {
                let value = value.trim();
                ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"]
                    .iter()
                    .find_map(|format| {
                        NaiveDate::parse_from_str(value, format)
                            .ok()
                            .map(|date| date.to_string())
                    })
            }
            _ => None,
        },
        |result| {
            trace_source_value(
                source_column,
                result
                    .as_ref()
                    .map(|date| Cell::Date(date.clone()))
                    .as_ref(),
            )
        },
    )
}

fn number_value(
    value: Option<&Cell>,
    source_column: Option<&str>,
) -> Result<Option<f64>, OperationError> {
    trace_observation_call(
        "observation_imports::number_value",
        || {
            vec![
                TraceField::new(
                    "cell_type",
                    TraceValue::data(value.map_or("missing", |cell| match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new("source_cell_value", trace_unmapped_cells_omission()),
            ]
        },
        || number_value_inner(value, source_column),
        |result| trace_number_result(result, source_column),
    )
}

fn number_value_inner(
    value: Option<&Cell>,
    source_column: Option<&str>,
) -> Result<Option<f64>, OperationError> {
    trace_observation_call(
        "observation_imports::number_value_inner",
        || {
            vec![
                TraceField::new(
                    "cell_type",
                    TraceValue::data(value.map_or("missing", |cell| match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    })),
                ),
                TraceField::new("source_cell_value", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let Some(value) = value else {
                return Ok(None);
            };
            match value {
                Cell::Empty | Cell::Boolean(_) => Ok(None),
                Cell::Number(value) if value.is_finite() => Ok(Some(*value)),
                Cell::Number(value) => Err(config_error_from_cell(
                    format!("valore numerico osservazione non finito: {value}"),
                    source_column,
                    &Cell::Number(*value),
                )),
                Cell::Text(value) => {
                    let normalized = value.trim().replace(',', ".");
                    if normalized.is_empty() {
                        return Ok(None);
                    }
                    normalized.parse::<f64>().map(Some).map_err(|_| {
                        config_error_from_cell(
                            format!("valore numerico osservazione non valido: {value}"),
                            source_column,
                            &Cell::Text(value.clone()),
                        )
                    })
                }
                Cell::Date(value) => value.parse::<f64>().map(Some).map_err(|_| {
                    config_error_from_cell(
                        format!("valore numerico osservazione non valido: {value}"),
                        source_column,
                        &Cell::Date(value.clone()),
                    )
                }),
            }
        },
        |result| trace_number_result(result, source_column),
    )
}

fn duplicate_warnings(
    series: &ObservationSeries,
    points: &[ObservationPoint],
    trace_points: &[TracePointProjection],
) -> Vec<String> {
    trace_observation_call(
        "observation_imports::duplicate_warnings",
        || {
            let point_dates = points
                .iter()
                .filter(|point| point.series_id == series.id)
                .map(|point| {
                    trace_points
                        .iter()
                        .find(|projection| projection.id == point.id)
                        .map(|projection| projection.date_value.to_json())
                        .unwrap_or_else(|| trace_unmapped_cells_omission().to_json())
                })
                .collect();
            vec![
                TraceField::new("series_id", trace_sensitive_text(series.id.as_str())),
                TraceField::new(
                    "point_dates",
                    TraceValue::Data(serde_json::Value::Array(point_dates)),
                ),
                TraceField::new("point_content", trace_unmapped_cells_omission()),
            ]
        },
        || duplicate_warnings_inner(series, points, trace_points),
        |warnings: &Vec<String>| {
            trace_duplicate_warnings(warnings.as_slice(), series, points, trace_points)
        },
    )
}

fn duplicate_warnings_inner(
    series: &ObservationSeries,
    points: &[ObservationPoint],
    trace_points: &[TracePointProjection],
) -> Vec<String> {
    trace_observation_call(
        "observation_imports::duplicate_warnings_inner",
        || {
            vec![
                TraceField::new("series", trace_sensitive_text(&format!("{series:#?}"))),
                TraceField::new("point_count", TraceValue::data(points.len() as u64)),
                TraceField::new("point_content", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let mut counts = BTreeMap::<&str, usize>::new();
            for point in points.iter().filter(|point| point.series_id == series.id) {
                *counts.entry(&point.observation_date).or_default() += 1;
            }
            counts
                .into_iter()
                .filter(|(_, count)| *count > 1)
                .map(|(day, count)| {
                    format!(
                        "serie {}: {count} misurazioni nella stessa data {day}",
                        series.id
                    )
                })
                .collect()
        },
        |warnings: &Vec<String>| {
            trace_duplicate_warnings(warnings.as_slice(), series, points, trace_points)
        },
    )
}

fn trace_duplicate_warnings(
    warnings: &[String],
    series: &ObservationSeries,
    points: &[ObservationPoint],
    trace_points: &[TracePointProjection],
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_duplicate_warnings",
        || {
            vec![
                TraceField::new("series_id", trace_sensitive_text(series.id.as_str())),
                TraceField::new("warning_count", TraceValue::data(warnings.len())),
                TraceField::new("point_count", TraceValue::data(points.len())),
                TraceField::new("trace_point_count", TraceValue::data(trace_points.len())),
                TraceField::new(
                    "point_context",
                    TraceValue::Data(serde_json::Value::Array(
                        points
                            .iter()
                            .map(|point| {
                                let projection = trace_points
                                    .iter()
                                    .find(|projection| projection.id == point.id);
                                let date_is_secret =
                                    projection.is_some_and(|projection| projection.date_is_secret);
                                TraceValue::record(&[
                                    TraceField::new(
                                        "id",
                                        if date_is_secret {
                                            TraceValue::Secret
                                        } else {
                                            trace_sensitive_text(&point.id)
                                        },
                                    ),
                                    TraceField::new(
                                        "series_id",
                                        trace_sensitive_text(&point.series_id),
                                    ),
                                    TraceField::new(
                                        "observation_date",
                                        projection
                                            .map(|projection| projection.date_value.clone())
                                            .unwrap_or(TraceValue::Omitted(
                                                crate::logging::TraceOmission::UnsupportedType,
                                            )),
                                    ),
                                    TraceField::new(
                                        "date_is_secret",
                                        projection
                                            .map(|projection| {
                                                TraceValue::data(projection.date_is_secret)
                                            })
                                            .unwrap_or(TraceValue::Omitted(
                                                crate::logging::TraceOmission::UnsupportedType,
                                            )),
                                    ),
                                ])
                                .to_json()
                            })
                            .collect(),
                    )),
                ),
                TraceField::new(
                    "trace_point_context",
                    TraceValue::Data(serde_json::Value::Array(
                        trace_points
                            .iter()
                            .map(|projection| {
                                TraceValue::record(&[
                                    TraceField::new(
                                        "id",
                                        if projection.date_is_secret {
                                            TraceValue::Secret
                                        } else {
                                            trace_sensitive_text(&projection.id)
                                        },
                                    ),
                                    TraceField::new(
                                        "series_id",
                                        trace_sensitive_text(&projection.series_id),
                                    ),
                                    TraceField::new(
                                        "observation_date",
                                        projection.date_value.clone(),
                                    ),
                                    TraceField::new(
                                        "date_is_secret",
                                        TraceValue::data(projection.date_is_secret),
                                    ),
                                ])
                                .to_json()
                            })
                            .collect(),
                    )),
                ),
                TraceField::new(
                    "warning_text",
                    TraceValue::Data(serde_json::Value::Array(
                        warnings
                            .iter()
                            .map(|warning| {
                                let contains_secret_date = points.iter().any(|point| {
                                    point.series_id == series.id
                                        && warning.ends_with(&point.observation_date)
                                        && trace_points.iter().any(|projection| {
                                            projection.id == point.id && projection.date_is_secret
                                        })
                                });
                                if contains_secret_date {
                                    TraceValue::Secret.to_json()
                                } else {
                                    trace_sensitive_text(warning).to_json()
                                }
                            })
                            .collect(),
                    )),
                ),
            ]
        },
        || {
            TraceValue::Data(serde_json::Value::Array(
                warnings
                    .iter()
                    .map(|warning| {
                        let contains_secret_date = points.iter().any(|point| {
                            point.series_id == series.id
                                && warning.ends_with(&point.observation_date)
                                && trace_points.iter().any(|projection| {
                                    projection.id == point.id && projection.date_is_secret
                                })
                        });
                        if contains_secret_date {
                            TraceValue::Secret.to_json()
                        } else {
                            trace_sensitive_text(warning).to_json()
                        }
                    })
                    .collect(),
            ))
        },
        TraceValue::clone,
    )
}

fn trace_import_warnings(
    warnings: &[String],
    points: &[ObservationPoint],
    trace_points: &[TracePointProjection],
) -> TraceValue {
    trace_observation_call(
        "observation_imports::trace_import_warnings",
        || {
            vec![
                TraceField::new("warning_count", TraceValue::data(warnings.len())),
                TraceField::new("point_count", TraceValue::data(points.len())),
                TraceField::new("trace_point_count", TraceValue::data(trace_points.len())),
                TraceField::new(
                    "point_context",
                    TraceValue::Data(serde_json::Value::Array(
                        points
                            .iter()
                            .map(|point| {
                                let projection = trace_points
                                    .iter()
                                    .find(|projection| projection.id == point.id);
                                let date_is_secret =
                                    projection.is_some_and(|projection| projection.date_is_secret);
                                TraceValue::record(&[
                                    TraceField::new(
                                        "id",
                                        if date_is_secret {
                                            TraceValue::Secret
                                        } else {
                                            trace_sensitive_text(&point.id)
                                        },
                                    ),
                                    TraceField::new(
                                        "series_id",
                                        trace_sensitive_text(&point.series_id),
                                    ),
                                    TraceField::new(
                                        "observation_date",
                                        projection
                                            .map(|projection| projection.date_value.clone())
                                            .unwrap_or(TraceValue::Omitted(
                                                crate::logging::TraceOmission::UnsupportedType,
                                            )),
                                    ),
                                    TraceField::new(
                                        "date_is_secret",
                                        projection
                                            .map(|projection| {
                                                TraceValue::data(projection.date_is_secret)
                                            })
                                            .unwrap_or(TraceValue::Omitted(
                                                crate::logging::TraceOmission::UnsupportedType,
                                            )),
                                    ),
                                ])
                                .to_json()
                            })
                            .collect(),
                    )),
                ),
                TraceField::new(
                    "trace_point_context",
                    TraceValue::Data(serde_json::Value::Array(
                        trace_points
                            .iter()
                            .map(|projection| {
                                TraceValue::record(&[
                                    TraceField::new(
                                        "id",
                                        if projection.date_is_secret {
                                            TraceValue::Secret
                                        } else {
                                            trace_sensitive_text(&projection.id)
                                        },
                                    ),
                                    TraceField::new(
                                        "series_id",
                                        trace_sensitive_text(&projection.series_id),
                                    ),
                                    TraceField::new(
                                        "observation_date",
                                        projection.date_value.clone(),
                                    ),
                                    TraceField::new(
                                        "date_is_secret",
                                        TraceValue::data(projection.date_is_secret),
                                    ),
                                ])
                                .to_json()
                            })
                            .collect(),
                    )),
                ),
                TraceField::new(
                    "warning_text",
                    TraceValue::Data(serde_json::Value::Array(
                        warnings
                            .iter()
                            .map(|warning| {
                                let contains_secret_date = points.iter().any(|point| {
                                    warning.ends_with(&point.observation_date)
                                        && trace_points.iter().any(|projection| {
                                            projection.id == point.id && projection.date_is_secret
                                        })
                                });
                                if contains_secret_date {
                                    TraceValue::Secret.to_json()
                                } else {
                                    trace_sensitive_text(warning).to_json()
                                }
                            })
                            .collect(),
                    )),
                ),
            ]
        },
        || {
            TraceValue::Data(serde_json::Value::Array(
                warnings
                    .iter()
                    .map(|warning| {
                        let contains_secret_date = points.iter().any(|point| {
                            warning.ends_with(&point.observation_date)
                                && trace_points.iter().any(|projection| {
                                    projection.id == point.id && projection.date_is_secret
                                })
                        });
                        if contains_secret_date {
                            TraceValue::Secret.to_json()
                        } else {
                            trace_sensitive_text(warning).to_json()
                        }
                    })
                    .collect(),
            ))
        },
        TraceValue::clone,
    )
}

fn write_outputs(
    metadata: &Path,
    result: &ObservationImportResult,
    manifest_text: &str,
    hashes: &BTreeMap<String, String>,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::write_outputs",
        || {
            let manifest = toml::from_str::<Value>(manifest_text)
                .map(|value| trace_toml_value(&value))
                .unwrap_or_else(|_| trace_omission("manifest_not_parseable"));
            vec![
                TraceField::new("metadata_path", TraceValue::path(metadata)),
                TraceField::new("manifest", manifest),
                TraceField::new(
                    "result",
                    TraceValue::record(&[
                        TraceField::new(
                            "series_count",
                            TraceValue::data(result.series.len() as u64),
                        ),
                        TraceField::new(
                            "point_count",
                            TraceValue::data(result.points.len() as u64),
                        ),
                    ]),
                ),
                TraceField::new(
                    "source_hashes",
                    trace_sensitive_text(&format!("{hashes:#?}")),
                ),
            ]
        },
        || write_outputs_inner(metadata, result, manifest_text, hashes),
        trace_operation_result,
    )
}

fn write_outputs_inner(
    metadata: &Path,
    result: &ObservationImportResult,
    manifest_text: &str,
    hashes: &BTreeMap<String, String>,
) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::write_outputs_inner",
        || {
            let manifest = toml::from_str::<Value>(manifest_text)
                .map(|value| trace_toml_value(&value))
                .unwrap_or_else(|_| trace_omission("manifest_not_parseable"));
            vec![
                TraceField::new("metadata_path", TraceValue::path(metadata)),
                TraceField::new("manifest", manifest),
                TraceField::new("series_count", TraceValue::data(result.series.len() as u64)),
                TraceField::new("point_count", TraceValue::data(result.points.len() as u64)),
                TraceField::new(
                    "source_hashes",
                    trace_sensitive_text(&format!("{hashes:#?}")),
                ),
            ]
        },
        || {
            let observations_dir = metadata.join("observations");
            if fs::symlink_metadata(&observations_dir)
                .is_ok_and(|entry| entry.file_type().is_symlink())
            {
                return Err(config_error(format!(
                    "la directory osservazioni non può essere un collegamento simbolico: {}",
                    observations_dir.display()
                )));
            }
            let directory = metadata.join(OUTPUT_DIR);
            if fs::symlink_metadata(&directory).is_ok_and(|entry| entry.file_type().is_symlink()) {
                return Err(config_error(format!(
                    "la directory di output importato non può essere un collegamento simbolico: {}",
                    directory.display()
                )));
            }
            if directory.exists() && !directory.is_dir() {
                return Err(config_error(format!(
                    "output import osservazioni non è una directory: {}",
                    directory.display()
                )));
            }
            fs::create_dir_all(&directory).map_err(|error| {
                config_error(format!(
                    "impossibile creare {}: {error}",
                    directory.display()
                ))
            })?;
            let series = series_value(&result.series);
            let points = points_value(&result.points);
            let series_text = toml::to_string(&series).map_err(|error| {
                config_error(format!(
                    "serializzazione serie osservazioni non riuscita: {error}"
                ))
            })?;
            let points_text = toml::to_string(&points).map_err(|error| {
                config_error(format!(
                    "serializzazione punti osservazioni non riuscita: {error}"
                ))
            })?;
            atomic_write(&directory.join("series.toml"), &series_text)?;
            atomic_write(&directory.join("points.toml"), &points_text)?;
            let mut state = format!(
                "manifest_hash = \"{}\"\n\n[source_hashes]\n",
                sha256(manifest_text.as_bytes())
            );
            for (path, hash) in hashes {
                state.push_str(&format!("{} = \"{}\"\n", toml_key(path), hash));
            }
            atomic_write(&directory.join("import_state.toml"), &state)
        },
        trace_operation_result,
    )
}

fn series_value(series: &[ObservationSeries]) -> Value {
    trace_observation_call(
        "observation_imports::series_value",
        || {
            vec![TraceField::new(
                "series",
                trace_sensitive_text(&format!("{series:#?}")),
            )]
        },
        || series_value_inner(series),
        trace_toml_value,
    )
}

fn series_value_inner(series: &[ObservationSeries]) -> Value {
    trace_observation_call(
        "observation_imports::series_value_inner",
        || {
            vec![TraceField::new(
                "series",
                trace_sensitive_text(&format!("{series:#?}")),
            )]
        },
        || {
            let values = series
                .iter()
                .map(|series| {
                    let mut table = Table::new();
                    table.insert("id".into(), Value::String(series.id.clone()));
                    table.insert("name".into(), Value::String(series.name.clone()));
                    table.insert(
                        "value_type".into(),
                        Value::String(series.value_type.clone()),
                    );
                    table.insert(
                        "warn_duplicate_same_day".into(),
                        Value::Boolean(series.warn_duplicate_same_day),
                    );
                    if let Some(value) = &series.unit {
                        table.insert("unit".into(), Value::String(value.clone()));
                    }
                    if let Some(value) = &series.description {
                        table.insert("description".into(), Value::String(value.clone()));
                    }
                    Value::Table(table)
                })
                .collect();
            let mut root = Table::new();
            root.insert("series".into(), Value::Array(values));
            Value::Table(root)
        },
        trace_toml_value,
    )
}

fn points_value(points: &[ObservationPoint]) -> Value {
    trace_observation_call(
        "observation_imports::points_value",
        || {
            vec![
                TraceField::new("point_count", TraceValue::data(points.len() as u64)),
                // A point no longer retains its originating column name for redaction.
                TraceField::new("content", trace_unmapped_cells_omission()),
            ]
        },
        || points_value_inner(points),
        |value| {
            let count = value
                .get("point")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            TraceValue::record(&[
                TraceField::new("point_count", TraceValue::data(count as u64)),
                TraceField::new("content", trace_unmapped_cells_omission()),
            ])
        },
    )
}

fn points_value_inner(points: &[ObservationPoint]) -> Value {
    trace_observation_call(
        "observation_imports::points_value_inner",
        || {
            vec![
                TraceField::new("point_count", TraceValue::data(points.len() as u64)),
                TraceField::new("content", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let values = points
                .iter()
                .map(|point| {
                    let mut table = Table::new();
                    for (key, value) in [
                        ("id", &point.id),
                        ("series_id", &point.series_id),
                        ("observation_date", &point.observation_date),
                        ("source_type", &point.source_type),
                        ("source_reference", &point.source_reference),
                    ] {
                        table.insert(key.into(), Value::String(value.clone()));
                    }
                    for (key, value) in [
                        ("numeric_value", point.numeric_value),
                        ("systolic", point.systolic),
                        ("diastolic", point.diastolic),
                        ("pulse", point.pulse),
                    ] {
                        if let Some(value) = value {
                            table.insert(key.into(), Value::Float(value));
                        }
                    }
                    if let Some(value) = &point.text_value {
                        table.insert("text_value".into(), Value::String(value.clone()));
                    }
                    if let Some(value) = &point.note {
                        table.insert("note".into(), Value::String(value.clone()));
                    }
                    Value::Table(table)
                })
                .collect();
            let mut root = Table::new();
            root.insert("point".into(), Value::Array(values));
            Value::Table(root)
        },
        |value| {
            let count = value
                .get("point")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            TraceValue::record(&[
                TraceField::new("point_count", TraceValue::data(count as u64)),
                TraceField::new("content", trace_unmapped_cells_omission()),
            ])
        },
    )
}

fn atomic_write(path: &Path, content: &str) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::atomic_write",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                // Source column provenance has been lost at this serialized boundary.
                TraceField::new("content", trace_unmapped_cells_omission()),
            ]
        },
        || atomic_write_inner(path, content),
        trace_operation_result,
    )
}

fn atomic_write_inner(path: &Path, content: &str) -> Result<(), OperationError> {
    trace_observation_call(
        "observation_imports::atomic_write_inner",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("content", trace_unmapped_cells_omission()),
            ]
        },
        || {
            let temp = path.with_extension(format!("tmp-{}", std::process::id()));
            fs::write(&temp, content).map_err(|error| {
                config_error(format!(
                    "scrittura {} non riuscita: {error}",
                    temp.display()
                ))
            })?;
            fs::rename(&temp, path).map_err(|error| {
                config_error(format!(
                    "aggiornamento {} non riuscito: {error}",
                    path.display()
                ))
            })
        },
        trace_operation_result,
    )
}

fn hash_sources(sources: &[SourceSpec]) -> Result<BTreeMap<String, String>, OperationError> {
    trace_observation_call(
        "observation_imports::hash_sources",
        || {
            vec![TraceField::new(
                "sources",
                trace_sensitive_text(&format!("{sources:#?}")),
            )]
        },
        || hash_sources_inner(sources),
        trace_operation_result,
    )
}

fn hash_sources_inner(sources: &[SourceSpec]) -> Result<BTreeMap<String, String>, OperationError> {
    trace_observation_call(
        "observation_imports::hash_sources_inner",
        || {
            vec![
                TraceField::new("sources", trace_sensitive_text(&format!("{sources:#?}"))),
                TraceField::new(
                    "source_bytes",
                    trace_omission("raw_source_bytes_not_recorded"),
                ),
            ]
        },
        || {
            sources
                .iter()
                .map(|source| {
                    fs::read(&source.path)
                        .map(|bytes| (source.raw_path.clone(), sha256(&bytes)))
                        .map_err(|error| {
                            config_error(format!(
                                "lettura sorgente {} non riuscita: {error}",
                                source.path.display()
                            ))
                        })
                })
                .collect()
        },
        |result| match result {
            Ok(hashes) => trace_sensitive_text(&format!("{hashes:#?}")),
            Err(error) => error.trace_message_projection(),
        },
    )
}

fn sha256(value: &[u8]) -> String {
    trace_observation_call(
        "observation_imports::sha256",
        || {
            vec![
                TraceField::new("byte_length", TraceValue::data(value.len() as u64)),
                TraceField::new("raw_bytes", trace_omission("raw_source_bytes_not_recorded")),
            ]
        },
        || format!("{:x}", Sha256::digest(value)),
        |digest| TraceValue::data(digest.as_str()),
    )
}

fn read_text(path: &Path) -> Result<String, OperationError> {
    trace_observation_call(
        "observation_imports::read_text",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new(
                    "raw_text",
                    trace_omission("text_is_recorded_after_structured_parsing"),
                ),
            ]
        },
        || {
            fs::read_to_string(path).map_err(|error| {
                config_error(format!("lettura {} non riuscita: {error}", path.display()))
            })
        },
        |result| match result {
            Ok(text) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("byte_length", TraceValue::data(text.len() as u64)),
            ]),
            Err(error) => trace_error(error),
        },
    )
}

fn cell_text(cell: &Cell, source_column: Option<&str>) -> Option<String> {
    let column_is_secret = std::cell::Cell::new(None);
    trace_observation_call(
        "observation_imports::cell_text",
        || {
            let cell_value = trace_source_value(source_column, Some(cell));
            column_is_secret.set(Some(trace_contains_secret(&cell_value.to_json())));
            vec![
                TraceField::new(
                    "cell_type",
                    TraceValue::data(match cell {
                        Cell::Empty => "empty",
                        Cell::Text(_) => "text",
                        Cell::Number(_) => "number",
                        Cell::Date(_) => "date",
                        Cell::Boolean(_) => "boolean",
                    }),
                ),
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| trace_omission("source_column_provenance_unavailable")),
                ),
                TraceField::new("cell_value", cell_value),
            ]
        },
        || match cell {
            Cell::Empty => None,
            Cell::Text(value) => Some(value.trim().to_owned()),
            Cell::Number(value) => Some(python_float_text(
                *value,
                source_column,
                column_is_secret.get(),
            )),
            Cell::Date(value) => Some(value.clone()),
            Cell::Boolean(value) => Some(if *value { "True" } else { "False" }.to_owned()),
        },
        |result| {
            let output = result.as_ref().map(|value| Cell::Text(value.clone()));
            TraceValue::record(&[
                TraceField::new("has_value", TraceValue::data(result.is_some())),
                TraceField::new(
                    "value",
                    trace_source_value_classified(
                        source_column,
                        output.as_ref(),
                        column_is_secret.get(),
                    ),
                ),
            ])
        },
    )
}

fn python_float_text(
    value: f64,
    source_column: Option<&str>,
    classified_column_is_secret: Option<bool>,
) -> String {
    let column_is_secret = std::cell::Cell::new(classified_column_is_secret);
    trace_observation_call(
        "observation_imports::python_float_text",
        || {
            let value = Cell::Number(value);
            let value_projection = if let Some(is_secret) = classified_column_is_secret {
                trace_source_value_classified(source_column, Some(&value), Some(is_secret))
            } else {
                let projection = trace_source_value(source_column, Some(&value));
                column_is_secret.set(Some(trace_contains_secret(&projection.to_json())));
                projection
            };
            vec![
                TraceField::new(
                    "source_column",
                    source_column
                        .map(trace_sensitive_text)
                        .unwrap_or_else(|| trace_omission("source_column_provenance_unavailable")),
                ),
                TraceField::new("value", value_projection),
            ]
        },
        || {
            if value.is_nan() {
                return "nan".to_owned();
            }
            if value == f64::INFINITY {
                return "inf".to_owned();
            }
            if value == f64::NEG_INFINITY {
                return "-inf".to_owned();
            }
            let absolute = value.abs();
            if value != 0.0 && (absolute < 1e-4 || absolute >= 1e16) {
                let scientific = format!("{value:e}");
                let (mantissa, exponent) = scientific
                    .split_once('e')
                    .expect("formattazione scientifica contiene e");
                let exponent = exponent
                    .parse::<i32>()
                    .expect("esponente scientifico valido");
                let sign = if exponent < 0 { '-' } else { '+' };
                return format!("{mantissa}e{sign}{:02}", exponent.unsigned_abs());
            }
            let text = value.to_string();
            if value.fract() == 0.0 {
                format!("{text}.0")
            } else {
                text
            }
        },
        |result| {
            let output = Cell::Text(result.clone());
            TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new(
                    "formatted_value",
                    trace_source_value_classified(
                        source_column,
                        Some(&output),
                        column_is_secret.get(),
                    ),
                ),
            ])
        },
    )
}
fn slug(value: &str) -> String {
    trace_observation_call(
        "observation_imports::slug",
        || vec![TraceField::new("value", trace_sensitive_text(value))],
        || {
            let mut slug = String::new();
            let mut in_invalid_run = false;
            for ch in value.chars() {
                if ch.is_ascii_alphanumeric() || "_.-".contains(ch) {
                    slug.push(ch);
                    in_invalid_run = false;
                } else if !in_invalid_run {
                    slug.push('-');
                    in_invalid_run = true;
                }
            }
            let slug = slug.trim_matches('-').to_owned();
            if slug.is_empty() {
                "osservazione".to_owned()
            } else {
                slug
            }
        },
        |result| trace_sensitive_text(result),
    )
}
fn toml_key(value: &str) -> String {
    trace_observation_call(
        "observation_imports::toml_key",
        || vec![TraceField::new("value", trace_sensitive_text(value))],
        || format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")),
        |result| trace_sensitive_text(result),
    )
}

fn array<'a>(table: &'a Table, key: &str, path: &Path) -> Result<&'a [Value], OperationError> {
    trace_observation_call(
        "observation_imports::array",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("key", trace_sensitive_text(key)),
                TraceField::new("path", TraceValue::path(path)),
            ]
        },
        || match table.get(key) {
            None => Ok(&[] as &[Value]),
            Some(Value::Array(values)) => Ok(values.as_slice()),
            Some(_) => Err(config_error(format!(
                "{}: campo {key} deve essere un array di tabelle",
                path.display()
            ))),
        },
        |result| match result {
            Ok(values) => trace_toml_value(&Value::Array(values.to_vec())),
            Err(error) => trace_error(error),
        },
    )
}
fn table<'a>(
    value: &'a Value,
    path: &Path,
    key: &str,
    index: usize,
) -> Result<&'a Table, OperationError> {
    trace_observation_call(
        "observation_imports::table",
        || {
            vec![
                TraceField::new("value", trace_toml_value(value)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("key", trace_sensitive_text(key)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            value.as_table().ok_or_else(|| {
                config_error(format!(
                    "{}: elemento {index} di {key} deve essere una tabella",
                    path.display()
                ))
            })
        },
        |result| match result {
            Ok(table) => trace_toml_table(table),
            Err(error) => trace_error(error),
        },
    )
}
fn required_string(
    table: &Table,
    field: &str,
    path: &Path,
    index: usize,
) -> Result<String, OperationError> {
    trace_observation_call(
        "observation_imports::required_string",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            table
                .get(field)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| {
                    config_error(format!(
                        "{}: elemento {index} campo {field} deve essere una stringa non vuota",
                        path.display()
                    ))
                })
        },
        |result| match result {
            Ok(value) => trace_sensitive_text(value),
            Err(error) => trace_error(error),
        },
    )
}
fn optional_string(
    table: &Table,
    field: &str,
    path: &Path,
) -> Result<Option<String>, OperationError> {
    trace_observation_call(
        "observation_imports::optional_string",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("path", TraceValue::path(path)),
            ]
        },
        || match table.get(field) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.trim().to_owned())),
            Some(_) => Err(config_error(format!(
                "{}: campo {field} deve essere una stringa",
                path.display()
            ))),
        },
        |result| match result {
            Ok(value) => trace_sensitive_text(&format!("{value:#?}")),
            Err(error) => trace_error(error),
        },
    )
}
fn optional_bool(
    table: &Table,
    field: &str,
    default: bool,
    path: &Path,
    index: usize,
) -> Result<bool, OperationError> {
    trace_observation_call(
        "observation_imports::optional_bool",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("default", TraceValue::data(default)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || match table.get(field) {
            None => Ok(default),
            Some(Value::Boolean(value)) => Ok(*value),
            Some(_) => Err(config_error(format!(
                "{}: elemento {index} campo {field} deve essere booleano",
                path.display()
            ))),
        },
        trace_operation_result,
    )
}
fn optional_usize(
    table: &Table,
    field: &str,
    default: usize,
    path: &Path,
    index: usize,
) -> Result<usize, OperationError> {
    trace_observation_call(
        "observation_imports::optional_usize",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("default", TraceValue::data(default as u64)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || match table.get(field) {
            None => Ok(default),
            Some(value) => positive_usize(value, path, field, index),
        },
        trace_operation_result,
    )
}
fn optional_usize_opt(
    table: &Table,
    field: &str,
    path: &Path,
    index: usize,
) -> Result<Option<usize>, OperationError> {
    trace_observation_call(
        "observation_imports::optional_usize_opt",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            table
                .get(field)
                .map(|value| positive_usize(value, path, field, index))
                .transpose()
        },
        trace_operation_result,
    )
}
fn positive_usize(
    value: &Value,
    path: &Path,
    field: &str,
    index: usize,
) -> Result<usize, OperationError> {
    trace_observation_call(
        "observation_imports::positive_usize",
        || {
            vec![
                TraceField::new("value", trace_toml_value(value)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            value
                .as_integer()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| {
                    config_error(format!(
                        "{}: elemento {index} campo {field} deve essere un intero positivo",
                        path.display()
                    ))
                })
        },
        trace_operation_result,
    )
}
fn table_int(table: &Table, field: &str) -> Option<usize> {
    trace_observation_call(
        "observation_imports::table_int",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
            ]
        },
        || {
            table
                .get(field)?
                .as_integer()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value > 0)
        },
        |value| trace_sensitive_text(&format!("{value:#?}")),
    )
}
fn table_str<'a>(table: &'a Table, field: &str) -> Option<&'a str> {
    trace_observation_call(
        "observation_imports::table_str",
        || {
            vec![
                TraceField::new("table", trace_toml_table(table)),
                TraceField::new("field", trace_sensitive_text(field)),
            ]
        },
        || table.get(field)?.as_str(),
        |value| trace_sensitive_text(&format!("{value:#?}")),
    )
}
fn string_array(
    value: Option<&Value>,
    path: &Path,
    field: &str,
    index: usize,
) -> Result<Vec<String>, OperationError> {
    trace_observation_call(
        "observation_imports::string_array",
        || {
            vec![
                TraceField::new("value", trace_named_toml_value(field, value)),
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new("field", trace_sensitive_text(field)),
                TraceField::new("index", TraceValue::data(index as u64)),
            ]
        },
        || {
            let Some(value) = value else {
                return Ok(Vec::new());
            };
            let values = value.as_array().ok_or_else(|| {
                config_error(format!(
                    "{}: elemento {index} campo {field} deve essere un array di stringhe",
                    path.display()
                ))
            })?;
            values
                .iter()
                .map(|value| {
                    value.as_str().map(str::to_owned).ok_or_else(|| {
                        config_error(format!(
                            "{}: elemento {index} campo {field} deve contenere solo stringhe",
                            path.display()
                        ))
                    })
                })
                .collect()
        },
        |result| match result {
            Ok(values) => trace_sensitive_text(&format!("{values:#?}")),
            Err(error) => trace_error(error),
        },
    )
}
fn config_error(message: impl Into<String>) -> OperationError {
    let message = message.into();
    let trace = trace_current(Component::Core, "observation_imports::config_error", || {
        vec![TraceField::new("message", trace_sensitive_text(&message))]
    });
    let error = OperationError::new(ErrorCode::Configuration, message);
    if let Some(trace) = trace {
        let _ = trace.finish(trace_error(&error));
    }
    error
}

#[cfg(test)]
mod tests;
