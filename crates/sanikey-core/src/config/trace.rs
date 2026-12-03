//! Tracing helpers shared by configuration parsing and profile operations.

use super::{AccountsConfig, AccountsProfile, PersonConfig, SearchConfig, UiConfig};
use crate::logging::TraceValue;
use crate::logging::{Component, TraceField, TraceOmission, trace_current};
pub(crate) use crate::logging::{
    trace_optional_toml_value, trace_sensitive_text, trace_toml_table, trace_toml_value,
};
use crate::operation::OperationError;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

macro_rules! trace_config_call {
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_trace $result_trace:expr, $body:expr) => {{
        let trace = $crate::logging::trace_current($crate::logging::Component::Core, $function, || {
            Vec::from([
                $($crate::logging::TraceField::new($name, $crate::config::trace::trace_debug($value)),)*
                $($crate::logging::TraceField::new($path_name, $crate::logging::TraceValue::path($path)),)*
                $($crate::logging::TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = $crate::config::trace::run_config_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish(($result_trace)(&result));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_trace $result_trace:expr, $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_trace $result_trace, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], result_trace $result_trace:expr, $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [], fields [], result_trace $result_trace, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {{
        let trace = $crate::logging::trace_current($crate::logging::Component::Core, $function, || {
            Vec::from([
                $($crate::logging::TraceField::new($name, $crate::config::trace::trace_debug($value)),)*
                $($crate::logging::TraceField::new($path_name, $crate::logging::TraceValue::path($path)),)*
                $($crate::logging::TraceField::new($field_name, $field_value),)*
            ])
        });
        let result = $crate::config::trace::run_config_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish($crate::config::trace::trace_debug_with_projection(
                &result,
                ($result_paths)(&result),
            ));
        }
        result
    }};
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], fields [$($field_name:literal => $field_value:expr),* $(,)?], $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [$($field_name => $field_value),*], result_paths $crate::config::trace::trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], paths [$($path_name:literal => $path:expr),* $(,)?], $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [$($path_name => $path),*], fields [], result_paths $crate::config::trace::trace_no_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], result_paths $result_paths:expr, $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [], fields [], result_paths $result_paths, $body)
    };
    ($function:literal, [$($name:literal => $value:expr),* $(,)?], $body:expr) => {
        $crate::config::trace::trace_config_call!($function, [$($name => $value),*], paths [], fields [], result_paths $crate::config::trace::trace_no_paths, $body)
    };
}

pub(crate) use trace_config_call;

pub(crate) fn run_config_body<R>(body: impl FnOnce() -> R) -> R {
    let trace = trace_current(Component::Core, "config::trace::run_config_body", || {
        vec![TraceField::new(
            "body",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

pub(crate) fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_debug", || {
        vec![TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = TraceValue::Data(json!({
        "format":"rust_debug",
        "value":crate::logging::redact_secret_assignments(&format!("{value:#?}")),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

/// Preserves successful debug details while honoring a classified error projection.
pub(crate) fn trace_debug_with_projection<T: std::fmt::Debug + ?Sized>(
    value: &T,
    projection: TraceValue,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_debug_with_projection",
        || {
            vec![
                TraceField::new("value", TraceValue::Omitted(TraceOmission::UnsupportedType)),
                TraceField::new("projection", projection.clone()),
            ]
        },
    );
    let projected = projection.to_json();
    let result = if projected["value"]["state"] == "error" {
        TraceValue::Data(json!({
            "format":"classified_result",
            "native_paths":projected,
        }))
    } else {
        TraceValue::Data(json!({
            "format":"rust_debug",
            "value":crate::logging::redact_secret_assignments(&format!("{value:#?}")),
            "native_paths":projected,
        }))
    };
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

/// Projects a generic configuration result without formatting an error with Debug.
pub(crate) fn trace_operation_result<T: std::fmt::Debug>(
    result: &Result<T, OperationError>,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_operation_result",
        || {
            let value = match result {
                Ok(_) => TraceValue::Omitted(TraceOmission::UnsupportedType),
                Err(error) => TraceValue::Data(json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                })),
            };
            vec![TraceField::new("result", value)]
        },
    );
    let projected = match result {
        Ok(_) => TraceValue::Data(json!({
            "format":"rust_debug",
            "value":crate::logging::redact_secret_assignments(&format!("{result:#?}")),
            "native_paths":TraceValue::Data(json!([])).to_json(),
        })),
        Err(error) => TraceValue::Data(json!({
            "state":"error",
            "error":trace_operation_error(error),
        })),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_no_paths<T: ?Sized>(_: &T) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_no_paths", || {
        vec![TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = TraceValue::Data(json!([]));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_table_result(result: &Result<toml::Table, OperationError>) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_table_result", || {
        vec![TraceField::new(
            "result",
            match result {
                Ok(table) => crate::logging::trace_toml_table(table),
                Err(error) => TraceValue::Data(
                    json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                ),
            },
        )]
    });
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|table| crate::logging::trace_toml_table(table).to_json())
            .unwrap_or_else(|error| {
                json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()})
            }),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_toml_value_result_ref(
    result: &Result<&toml::Value, OperationError>,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_toml_value_result_ref",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(value) => crate::logging::trace_toml_value(value),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|value| crate::logging::trace_toml_value(value).to_json())
            .unwrap_or_else(|error| {
                json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()})
            }),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_toml_table_result_ref(
    result: &Result<&toml::Table, OperationError>,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_toml_table_result_ref",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(table) => crate::logging::trace_toml_table(table),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|table| crate::logging::trace_toml_table(table).to_json())
            .unwrap_or_else(|error| {
                json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()})
            }),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_person_paths", || {
        vec![
            TraceField::new("person", trace_debug(person)),
            TraceField::new(
                "native_paths",
                TraceValue::Data(json!([
                {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
                ])),
            ),
        ]
    });
    let result = TraceValue::Data(json!([
        {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
        {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
        {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
        {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
        {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
    ]));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_people_paths(people: &[PersonConfig]) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_people_paths", || {
        vec![
            TraceField::new("people", trace_debug(people)),
            TraceField::new("native_paths", TraceValue::Data(Value::Array(people.iter().enumerate().map(|(index, person)| json!({
            "index":index,
            "paths":[
                {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
            ]
            })).collect()))),
        ]
    });
    let result = TraceValue::Data(Value::Array(people.iter().enumerate().map(|(index, person)|json!({"index":index,"paths":TraceValue::Data(json!([
        {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
        {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
        {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
        {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
        {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
    ])).to_json()})).collect()));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_accounts_paths(config: &AccountsConfig) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_accounts_paths",
        || {
            vec![
            TraceField::new("config", trace_debug(config)),
            TraceField::new("config_path", TraceValue::path(&config.path)),
            TraceField::new("people_paths", TraceValue::Data(Value::Array(config.people.iter().enumerate().map(|(index, person)| json!({"index":index,"paths":[
                {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
            ]})).collect()))),
            TraceField::new("ui_paths", TraceValue::Data(json!([{"name":"background_image","path":config.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())}]))),
            TraceField::new("search_paths", TraceValue::Data(json!([{"name":"dictionary","path":config.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}]))),
        ]
        },
    );
    let result = TraceValue::Data(json!({
        "config_path":TraceValue::path(&config.path).to_json(),
        "people":config.people.iter().enumerate().map(|(index, person)| json!({"index":index,"paths":TraceValue::Data(json!([
            {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
            {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
            {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
            {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
            {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
        ])).to_json()})).collect::<Vec<_>>(),
        "ui.background_image":config.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json()),
        "search.dictionary":config.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_ui_paths(config: &UiConfig) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_ui_paths", || {
        vec![
            TraceField::new("config", trace_debug(config)),
            TraceField::new(
                "background_image",
                config
                    .background_image
                    .as_deref()
                    .map(TraceValue::path)
                    .unwrap_or(TraceValue::Data(Value::Null)),
            ),
        ]
    });
    let result = TraceValue::Data(
        json!([{"name":"background_image","path":config.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())}]),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_optional_ui_paths(config: Option<&UiConfig>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_optional_ui_paths",
        || {
            vec![
                TraceField::new(
                    "config",
                    config
                        .map(trace_debug)
                        .unwrap_or(TraceValue::Data(Value::Null)),
                ),
                TraceField::new(
                    "background_image",
                    config
                        .and_then(|config| config.background_image.as_deref())
                        .map(TraceValue::path)
                        .unwrap_or(TraceValue::Data(Value::Null)),
                ),
            ]
        },
    );
    let result = config.map(|config| TraceValue::Data(json!([{"name":"background_image","path":config.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())}]))).unwrap_or(TraceValue::Data(Value::Null));
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_search_paths(config: &SearchConfig) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_search_paths", || {
        vec![
            TraceField::new("config", trace_debug(config)),
            TraceField::new(
                "dictionary",
                config
                    .dictionary
                    .as_deref()
                    .map(TraceValue::path)
                    .unwrap_or(TraceValue::Data(Value::Null)),
            ),
        ]
    });
    let result = TraceValue::Data(
        json!([{"name":"dictionary","path":config.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}]),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_path_result(result: &Result<PathBuf, OperationError>) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_path_result", || {
        vec![TraceField::new(
            "result",
            match result {
                Ok(path) => TraceValue::path(path),
                Err(error) => TraceValue::Data(
                    json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                ),
            },
        )]
    });
    let mut value = json!({
        "state": if result.is_ok() { "complete" } else { "error" },
        "path": result.as_ref().ok().map(|path| TraceValue::path(path).to_json()),
    });
    if let Err(error) = result {
        value["error"] = trace_operation_error(error);
    }
    let projected = TraceValue::Data(value);
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_optional_path_result(
    result: &Result<Option<PathBuf>, OperationError>,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_optional_path_result",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(Some(path)) => TraceValue::path(path),
                    Ok(None) => TraceValue::Data(Value::Null),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let mut value = json!({
        "state": if result.is_err() { "error" } else { "complete" },
        "path": result.as_ref().ok().and_then(|path| path.as_deref()).map(|path| TraceValue::path(path).to_json()),
    });
    if let Err(error) = result {
        value["error"] = trace_operation_error(error);
    }
    let projected = TraceValue::Data(value);
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_accounts_result(result: &Result<AccountsConfig, OperationError>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_accounts_result",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(config) => TraceValue::Data(json!({
                        "config":trace_debug(config).to_json(),
                        "native_paths":{
                            "config_path":TraceValue::path(&config.path).to_json(),
                            "people":config.people.iter().map(|person| json!([
                            {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                            {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                            {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                            {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                            {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
                            ])).collect::<Vec<_>>()
                        }
                    })),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|config| TraceValue::Data(json!({
                "config_path":TraceValue::path(&config.path).to_json(),
                "people":config.people.iter().enumerate().map(|(index, person)| json!({"index":index,"paths":TraceValue::Data(json!([
                    {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                    {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                    {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                    {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                    {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
                ])).to_json()})).collect::<Vec<_>>(),
                "ui.background_image":config.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json()),
                "search.dictionary":config.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())
            })).to_json())
            .unwrap_or_else(
                |error| json!({"state":"error","paths":[],"error":trace_operation_error(error)}),
            ),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_person_result(result: &Result<PersonConfig, OperationError>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_person_result",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(person) => TraceValue::Data(json!({
                        "config":trace_debug(person).to_json(),
                        "native_paths":[
                            {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                            {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                            {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                            {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                            {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
                        ]
                    })),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|person| TraceValue::Data(json!([
                {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
            ])).to_json())
            .unwrap_or_else(
                |error| json!({"state":"error","paths":[],"error":trace_operation_error(error)}),
            ),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_ui_result(result: &Result<UiConfig, OperationError>) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_ui_result", || {
        vec![TraceField::new(
            "result",
            match result {
                Ok(config) => TraceValue::Data(
                    json!({"config":trace_debug(config).to_json(),"native_paths":[{"name":"background_image","path":config.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())}]}),
                ),
                Err(error) => TraceValue::Data(
                    json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                ),
            },
        )]
    });
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|config| TraceValue::Data(json!([{"name":"background_image","path":config.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())}])).to_json())
            .unwrap_or_else(
                |error| json!({"state":"error","paths":[],"error":trace_operation_error(error)}),
            ),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_search_result(result: &Result<SearchConfig, OperationError>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_search_result",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(config) => TraceValue::Data(
                        json!({"config":trace_debug(config).to_json(),"native_paths":[{"name":"dictionary","path":config.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}]}),
                    ),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","code":error.code().as_str(),"message":error.trace_message_projection().to_json()}),
                    ),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|config| TraceValue::Data(json!([{"name":"dictionary","path":config.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}])).to_json())
            .unwrap_or_else(
                |error| json!({"state":"error","paths":[],"error":trace_operation_error(error)}),
            ),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

pub(crate) fn trace_profile_result_paths(
    result: &Result<AccountsProfile, OperationError>,
) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_profile_result_paths",
        || {
            vec![TraceField::new(
                "result",
                match result {
                    Ok(profile) => TraceValue::Data(json!({
                        "source_path":TraceValue::path(&profile.source_path).to_json(),
                        "base_directory":TraceValue::path(&profile.base_directory).to_json(),
                        "accounts":trace_debug(&profile.accounts).to_json(),
                        "source_contents":trace_sensitive_text(&profile.source_contents).to_json(),
                    })),
                    Err(error) => TraceValue::Data(json!({
                        "state":"error",
                        "code":error.code().as_str(),
                        "message":error.trace_message_projection().to_json(),
                    })),
                },
            )]
        },
    );
    let projected = TraceValue::Data(
        result
            .as_ref()
            .map(|profile| {
                json!({
                    "source_path": TraceValue::path(&profile.source_path).to_json(),
                    "base_directory": TraceValue::path(&profile.base_directory).to_json(),
                    "accounts": TraceValue::Data(json!({
                        "config_path":TraceValue::path(&profile.accounts.path).to_json(),
                        "people":profile.accounts.people.iter().enumerate().map(|(index, person)| json!({"index":index,"paths":TraceValue::Data(json!([
                            {"name":"source_documents","path":TraceValue::path(&person.source_documents).to_json()},
                            {"name":"metadata_directory","path":TraceValue::path(&person.metadata_directory).to_json()},
                            {"name":"local_build","path":TraceValue::path(&person.local_build).to_json()},
                            {"name":"ui.background_image","path":person.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json())},
                            {"name":"search.dictionary","path":person.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())}
                        ])).to_json()})).collect::<Vec<_>>(),
                        "ui.background_image":profile.accounts.ui.background_image.as_deref().map(TraceValue::path).map(|path|path.to_json()),
                        "search.dictionary":profile.accounts.search.dictionary.as_deref().map(TraceValue::path).map(|path|path.to_json())
                    })).to_json(),
                })
            })
            .unwrap_or_else(
                |error| json!({"state":"error","paths":[],"error":trace_operation_error(error)}),
            ),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(projected.clone());
    }
    projected
}

fn trace_operation_error(error: &OperationError) -> Value {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_operation_error",
        || {
            vec![TraceField::new(
                "error",
                TraceValue::Data(json!({
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                })),
            )]
        },
    );
    let result = json!({
        "code": error.code().as_str(),
        "message": error.trace_message_projection().to_json(),
    });
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(result.clone()));
    }
    result
}

pub(crate) fn trace_path(path: &Path) -> TraceValue {
    let trace = trace_current(Component::Core, "config::trace::trace_path", || {
        vec![TraceField::new("path", TraceValue::path(path))]
    });
    let result = TraceValue::path(path);
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

pub(crate) fn trace_optional_path(path: Option<&Path>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::trace::trace_optional_path",
        || {
            vec![TraceField::new(
                "path",
                path.map(TraceValue::path)
                    .unwrap_or(TraceValue::Data(Value::Null)),
            )]
        },
    );
    let result = TraceValue::Data(
        path.map(|path| TraceValue::path(path).to_json())
            .unwrap_or(Value::Null),
    );
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}
