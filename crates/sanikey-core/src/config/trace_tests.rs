//! Synthetic checks for classified configuration traces.

use super::trace::trace_person_paths;
use super::{IngestionConfig, PersonConfig, SearchConfig, UiConfig};
use crate::logging::{Component, Level, Session};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn trace_directory() -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    std::env::temp_dir().join(format!(
        "sanikey-config-trace-{}-{timestamp}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ))
}

fn config_body_call_id(records: &[Value], parent_call_id: u64) -> Option<u64> {
    records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::trace::run_config_body"
                && record["parent_call_id"].as_u64() == Some(parent_call_id)
        })
        .and_then(|record| record["call_id"].as_u64())
}

fn config_trace_parent_matches(
    records: &[Value],
    entry: &Value,
    expected_parent: Option<u64>,
) -> bool {
    let Some(actual_parent) = entry["parent_call_id"].as_u64() else {
        return expected_parent.is_none() && entry["parent_call_id"].is_null();
    };
    if Some(actual_parent) == expected_parent {
        return true;
    }
    let Some(expected_parent) = expected_parent else {
        return false;
    };
    records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "config::trace::run_config_body"
            && record["call_id"].as_u64() == Some(actual_parent)
            && record["parent_call_id"].as_u64() == Some(expected_parent)
    })
}

fn trace_test_result_paths(
    result: &Result<String, crate::operation::OperationError>,
) -> crate::logging::TraceValue {
    match result {
        Err(error) => crate::logging::TraceValue::Data(json!({
            "state":"error",
            "error":{
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            },
        })),
        Ok(value) => crate::logging::TraceValue::Data(json!({"state":"complete", "value":value})),
    }
}

fn assert_classified_error(result: &Value) {
    let mut projection = result;
    if projection["kind"] == "data" {
        projection = &projection["value"];
    }
    if projection["format"] == "classified_result" {
        projection = &projection["native_paths"];
        if projection["kind"] == "data" {
            projection = &projection["value"];
        }
    }
    assert_eq!(projection["state"], "error");
    let error = projection.get("error").unwrap_or(projection);
    assert_eq!(error["code"], "configuration");
    let message = &error["message"];
    assert!(
        message["kind"] == "data" || message["kind"] == "secret_omitted",
        "messaggio d'errore con classificazione Trace: {message}"
    );
}

#[test]
fn error_projections_preserve_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-CONFIG-SECRET";
    let error = OperationError::new_secret(ErrorCode::Configuration, secret);
    let accounts: Result<super::AccountsConfig, OperationError> = Err(error.clone());
    let table: Result<toml::Table, OperationError> = Err(error);
    for projection in [
        super::trace::trace_accounts_result(&accounts),
        super::trace::trace_table_result(&table),
    ] {
        let value = projection.to_json().to_string();
        assert!(!value.contains(secret));
        assert!(value.contains("secret_omitted"));
    }
}

#[test]
fn config_result_trace_preserves_nested_secret_segments() {
    use crate::logging::TraceValue;
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CONFIG-SEGMENT-SECRET";
    let error = OperationError::new_with_trace_projection(
        ErrorCode::Configuration,
        format!("contesto ordinario {secret}"),
        TraceValue::data(json!({"parts": [
            TraceValue::data("contesto ordinario ").to_json(),
            TraceValue::Secret.to_json(),
        ]})),
    );
    let result: Result<String, OperationError> = Err(error);
    let projection = super::trace::trace_operation_result(&result)
        .to_json()
        .to_string();
    assert!(!projection.contains(secret));
    assert!(projection.contains("contesto ordinario"));
    assert!(projection.contains("secret_omitted"));
}

#[test]
fn generic_config_result_trace_uses_classification_without_changing_errors() {
    use crate::operation::{ErrorCode, OperationError};

    let directory = trace_directory();
    let (session, log_path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let classified_text = "synthetic unmarked private text";
    let assigned_secret = "api_key=synthetic-recognizable-secret";
    let results = session.scoped(|| {
        let classified = super::trace::trace_config_call!(
            "config::test_classified_result",
            [],
            result_trace super::trace::trace_operation_result,
            || Err::<String, _>(OperationError::new_secret(
                ErrorCode::Configuration,
                classified_text,
            ))
        );
        let ordinary = super::trace::trace_config_call!(
            "config::test_ordinary_result",
            [],
            result_trace super::trace::trace_operation_result,
            || Err::<String, _>(OperationError::new(
                ErrorCode::Configuration,
                "campo ordinario non valido",
            ))
        );
        let recognized = super::trace::trace_config_call!(
            "config::test_recognized_result",
            [],
            result_trace super::trace::trace_operation_result,
            || Err::<String, _>(OperationError::new(
                ErrorCode::Configuration,
                assigned_secret,
            ))
        );
        let projected = super::trace::trace_config_call!(
            "config::test_result_paths_projection",
            [],
            result_paths trace_test_result_paths,
            || Err::<String, _>(OperationError::new_secret(
                ErrorCode::Configuration,
                classified_text,
            ))
        );
        (classified, ordinary, recognized, projected)
    });
    assert_eq!(results.0.unwrap_err().message(), classified_text);
    assert_eq!(
        results.1.unwrap_err().message(),
        "campo ordinario non valido"
    );
    assert_eq!(results.2.unwrap_err().message(), assigned_secret);
    assert_eq!(results.3.unwrap_err().message(), classified_text);
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let contents = fs::read_to_string(&log_path).expect("log Trace leggibile");
    assert!(!contents.contains(classified_text));
    assert!(!contents.contains("synthetic-recognizable-secret"));
    assert!(contents.contains("secret_omitted"));
    assert!(contents.contains("campo ordinario non valido"));
    assert!(contents.contains("classified_result"));
    fs::remove_file(log_path).expect("rimozione log");
    fs::remove_dir(directory).expect("rimozione directory log");
}

#[test]
fn parsing_records_private_configuration_only_at_trace_level() {
    let source_path = Path::new("/synthetic/config/accounts.toml");
    let source = r#"
[global]
config_version = 1

[[person]]
id = "patient-synthetic"
display_name = "Persona sintetica"
source_documents = "/synthetic/documents"
metadata_directory = "/synthetic/metadata"
local_build = "/synthetic/build"
usb_uuid = "UUID-SYNTHETIC-1234"
"#;
    let data: toml::Value = toml::from_str(source).expect("TOML sintetico valido");

    for level in [Level::Events, Level::Trace] {
        let directory = trace_directory();
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, level)
                .expect("sessione log sintetica");
        let parsed = session
            .scoped(|| super::parse_accounts_data(&data, source_path))
            .expect("configurazione sintetica valida");
        assert_eq!(parsed.people[0].id, "patient-synthetic");
        session.finish(Component::Core).expect("chiusura log");
        drop(session);

        let contents = fs::read_to_string(&path).expect("log sintetico leggibile");
        if level == Level::Trace {
            assert!(contents.contains("config::parse_accounts_data"));
            assert!(contents.contains("config::parse_ingestion"));
            assert!(contents.contains("config::parse_usb"));
            assert!(contents.contains("Persona sintetica"));
            assert!(contents.contains("UUID-SYNTHETIC-1234"));
            assert!(contents.contains("unix_bytes") || contents.contains("utf8"));
        } else {
            assert!(!contents.contains("config::parse_ingestion"));
            assert!(!contents.contains("config::parse_usb"));
            assert!(!contents.contains("patient-synthetic"));
            assert!(!contents.contains("Persona sintetica"));
            assert!(!contents.contains("UUID-SYNTHETIC-1234"));
        }
        fs::remove_file(path).expect("rimozione log");
        fs::remove_dir(directory).expect("rimozione directory log");
    }
}

#[test]
fn root_section_trace_records_present_and_missing_values() {
    let global: toml::Table =
        toml::from_str("ui = \"synthetic-ui-section\"").expect("tabella TOML sintetica");
    let directory = trace_directory();
    let (session, log_path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");

    let present = session
        .scoped(|| super::parse::root_section(&global, "ui"))
        .expect("sezione ui presente");
    assert_eq!(
        present,
        &toml::Value::String("synthetic-ui-section".to_owned())
    );
    let absent = session
        .scoped(|| super::parse::root_section(&global, "search"))
        .expect("sezione assente sostituita da tabella vuota");
    assert_eq!(absent, &toml::Value::Table(toml::Table::new()));

    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let expected_global = json!({
        "kind":"data",
        "value":{"ui":{"type":"string", "value":"synthetic-ui-section"}},
    });
    let cases = [
        (
            "ui",
            json!({"type":"string", "value":"synthetic-ui-section"}),
        ),
        ("search", json!({})),
    ];
    let mut call_ids = std::collections::BTreeSet::new();

    for (key, expected_value) in cases {
        let expected_arguments = json!([
            {"name":"global", "content":expected_global.clone()},
            {
                "name":"key",
                "content":{
                    "kind":"data",
                    "value":{"format":"rust_debug", "value":format!("{key:?}")},
                },
            },
        ]);
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "config::root_section"
                    && record["arguments"] == expected_arguments
            })
            .collect();
        assert_eq!(entries.len(), 1, "entry root_section univoca per {key}");
        let entry = entries[0];
        assert_eq!(
            entry.get("parent_call_id"),
            Some(&Value::Null),
            "root_section deve essere uno span radice"
        );
        let call_id = entry["call_id"]
            .as_u64()
            .expect("call_id root_section numerico");
        assert!(call_ids.insert(call_id), "call_id root_section univoco");

        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "config::root_section"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata root_section#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        assert_eq!(
            exits[0]["result"],
            json!({
                "kind":"data",
                "value":{"kind":"data", "value":expected_value},
            }),
            "risultato TOML registrato per {key}"
        );
    }

    fs::remove_file(log_path).expect("rimozione log Trace");
    fs::remove_dir(directory).expect("rimozione directory Trace");
}

#[test]
fn default_accounts_path_trace_records_explicit_repository_root() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("directory temporanea sintetica");
    let repo_root = directory.join("synthetic-repository");
    let expected_path = repo_root.join("config/accounts.toml");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let result = session
        .scoped(|| super::default_accounts_path(Some(&repo_root)))
        .expect("percorso account predefinito");
    assert_eq!(result, expected_path);
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::default_accounts_path"
        })
        .collect();
    assert_eq!(entries.len(), 1, "entry default_accounts_path univoca");
    let entry = entries[0];
    assert_eq!(entry["component"], "core");
    assert_eq!(
        entry.get("parent_call_id"),
        Some(&Value::Null),
        "span radice"
    );
    let call_id = entry["call_id"]
        .as_u64()
        .expect("call_id default_accounts_path numerico");
    let arguments = entry["arguments"].as_array().expect("argomenti array");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "repo_root");
    assert_eq!(arguments[0]["content"]["kind"], "data");
    assert_eq!(arguments[0]["content"]["value"]["format"], "rust_debug");
    assert!(
        arguments[0]["content"]["value"]["value"]
            .as_str()
            .is_some_and(|value| value.contains(repo_root.to_str().expect("path UTF-8")))
    );
    assert_eq!(arguments[1]["name"], "repo_root_native_path");
    assert_eq!(arguments[1]["content"]["kind"], "data");
    assert_eq!(arguments[1]["content"]["value"]["kind"], "data");
    assert_eq!(
        arguments[1]["content"]["value"]["value"]["encoding"],
        "utf8"
    );
    assert_eq!(
        arguments[1]["content"]["value"]["value"]["value"],
        repo_root.to_str().expect("path UTF-8")
    );

    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "config::default_accounts_path"
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "exit correlata default_accounts_path");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    assert!(
        exit["result"]["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok(") && value.contains("accounts.toml"))
    );
    assert_eq!(
        exit["result"]["value"]["native_paths"]["value"]["state"],
        "complete"
    );
    assert_eq!(
        exit["result"]["value"]["native_paths"]["value"]["path"],
        json!({
            "kind":"data",
            "value":{"encoding":"utf8", "value":expected_path.to_str().expect("path UTF-8")},
        })
    );

    fs::remove_dir_all(directory).expect("rimozione fixture default_accounts_path");
}

#[test]
fn parse_accounts_data_trace_records_non_table_root_error() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("directory temporanea sintetica");
    let config_path = directory.join("accounts.toml");
    let value = toml::Value::String("synthetic-root".to_owned());
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let error = session
        .scoped(|| super::parse_accounts_data(&value, &config_path))
        .expect_err("root non tabellare rifiutata");
    assert_eq!(error.code(), crate::operation::ErrorCode::Configuration);
    assert_eq!(error.message(), "configurazione deve essere una tabella");
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::parse_accounts_data"
        })
        .collect();
    assert_eq!(entries.len(), 1, "entry parse_accounts_data univoca");
    let entry = entries[0];
    assert_eq!(entry["component"], "core");
    assert_eq!(
        entry.get("parent_call_id"),
        Some(&Value::Null),
        "span radice"
    );
    assert_eq!(
        entry["arguments"],
        json!([
            {
                "name":"path",
                "content":{
                    "kind":"data",
                    "value":{"encoding":"utf8", "value":config_path.to_str().expect("path UTF-8")},
                },
            },
            {
                "name":"data",
                "content":{"kind":"data", "value":{"type":"string", "value":"synthetic-root"}},
            },
        ])
    );
    let call_id = entry["call_id"]
        .as_u64()
        .expect("call_id parse_accounts_data numerico");
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "config::parse_accounts_data"
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "exit correlata parse_accounts_data");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    assert_classified_error(&exit["result"]);
    assert!(
        exit["result"]["value"]["native_paths"]["value"]["error"]["message"]
            .to_string()
            .contains("configurazione deve essere una tabella")
    );
    assert_eq!(
        exit["result"]["value"]["native_paths"]["value"]["state"],
        "error"
    );

    fs::remove_dir_all(directory).expect("rimozione fixture parse_accounts_data");
}

#[test]
fn path_helpers_trace_relative_resolution_and_missing_person_fields() {
    let directory = trace_directory();
    let config_directory = directory.join("config");
    fs::create_dir_all(&config_directory).expect("directory config sintetica");
    let valid_path = config_directory.join("accounts.toml");
    let valid_source = concat!(
        "[global]\nconfig_version = 1\n\n",
        "[[person]]\nid = \"patient-synthetic\"\n",
        "display_name = \"Persona sintetica\"\n",
        "source_documents = \"relative/documents\"\n",
        "metadata_directory = \"relative/metadata\"\n",
        "local_build = \"relative/build\"\n",
        "usb_uuid = \"UUID-SYNTHETIC\"\n",
    );
    fs::write(&valid_path, valid_source).expect("configurazione valida sintetica");

    let missing_field_path = config_directory.join("missing-field.toml");
    let missing_field_source = concat!(
        "[global]\nconfig_version = 1\n\n",
        "[[person]]\nid = \"patient-synthetic\"\n",
        "display_name = \"Persona sintetica\"\n",
        "source_documents = \"relative/documents\"\n",
        "local_build = \"relative/build\"\n",
        "usb_uuid = \"UUID-SYNTHETIC\"\n",
    );
    fs::write(&missing_field_path, missing_field_source)
        .expect("configurazione con percorso assente sintetica");

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let parsed = session
        .scoped(|| super::load_accounts(&valid_path))
        .expect("account con percorsi relativi");
    assert_eq!(parsed.people.len(), 1);
    assert_eq!(
        parsed.people[0].source_documents,
        directory.join("relative/documents")
    );
    assert_eq!(
        parsed.people[0].metadata_directory,
        directory.join("relative/metadata")
    );
    assert_eq!(
        parsed.people[0].local_build,
        directory.join("relative/build")
    );

    let missing_field_result = session.scoped(|| super::load_accounts(&missing_field_path));
    assert!(missing_field_result.is_err());

    let relative_missing_path = Path::new("synthetic-missing/accounts.toml");
    let relative_missing_result = session.scoped(|| super::load_accounts(relative_missing_path));
    assert!(relative_missing_result.is_err());

    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);
    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();

    let assert_span = |function: &str, arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == arguments
                    && config_trace_parent_matches(&records, record, parent)
            })
            .collect();
        assert_eq!(
            entries.len(),
            1,
            "ingresso univoco per {function} con argomenti {arguments}"
        );
        let entry = entries[0];
        assert!(config_trace_parent_matches(&records, entry, parent));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita correlata per {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };
    let path_argument = |name: &str, path: &Path| json!({"name":name, "content":crate::logging::TraceValue::path(path).to_json()});
    let path_result = |path: &Path| {
        json!({
            "kind":"data",
            "value":{
                "state":"complete",
                "path":crate::logging::TraceValue::path(path).to_json(),
            }
        })
    };

    let (load_id, _) = assert_span(
        "config::load_accounts",
        json!([path_argument("path", &valid_path)]),
        None,
    );
    let (_, expanded_path_result) = assert_span(
        "config::expand_path",
        json!([path_argument("path", &valid_path)]),
        Some(load_id),
    );
    assert_eq!(
        expanded_path_result["value"]["native_paths"],
        crate::logging::TraceValue::path(&valid_path).to_json()
    );
    assert_eq!(
        expanded_path_result["value"]["value"],
        format!("{valid_path:#?}")
    );

    let parse_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::parse_accounts_data"
                && config_trace_parent_matches(&records, record, Some(load_id))
        })
        .collect();
    assert_eq!(
        parse_entries.len(),
        1,
        "parse figlio univoco di load_accounts"
    );
    let parse_id = parse_entries[0]["call_id"]
        .as_u64()
        .expect("call_id parse_accounts_data numerico");
    let (_, parse_exit) = assert_span(
        "config::parse_accounts_data",
        parse_entries[0]["arguments"].clone(),
        Some(load_id),
    );
    assert!(
        parse_exit["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok("))
    );
    assert_eq!(
        parse_exit["value"]["native_paths"]["value"]["value"]["people"][0]["paths"]["value"][0]["path"],
        crate::logging::TraceValue::path(&directory.join("relative/documents")).to_json()
    );

    let (base_id, base_exit) = assert_span(
        "config::path_base",
        json!([path_argument("config_path", &valid_path)]),
        Some(parse_id),
    );
    assert!(
        base_exit["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok("))
    );
    assert_eq!(base_exit["value"]["native_paths"], path_result(&directory));
    let (_, absolute_exit) = assert_span(
        "config::absolute_non_strict",
        json!([path_argument("path", &valid_path)]),
        Some(base_id),
    );
    assert!(
        absolute_exit["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok("))
    );
    assert_eq!(
        absolute_exit["value"]["native_paths"],
        path_result(&valid_path)
    );

    let person_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::parse_person"
                && config_trace_parent_matches(&records, record, Some(parse_id))
        })
        .collect();
    assert_eq!(person_entries.len(), 1, "parse_person figlio univoco");
    let person_id = person_entries[0]["call_id"]
        .as_u64()
        .expect("call_id parse_person numerico");
    let person_table: toml::Table = toml::from_str::<toml::Value>(valid_source)
        .expect("TOML persona valido")
        .get("person")
        .and_then(toml::Value::as_array)
        .and_then(|people| people.first())
        .and_then(toml::Value::as_table)
        .expect("tabella persona sintetica")
        .clone();
    let resolve_arguments = |field: &str, base: &Path| {
        json!([
            {"name":"field", "content":super::trace::trace_debug(&field).to_json()},
            {"name":"index", "content":super::trace::trace_debug(&0usize).to_json()},
            path_argument("base_dir", base),
            {"name":"table", "content":crate::logging::trace_toml_table(&person_table).to_json()},
        ])
    };
    for (field, relative_path) in [
        ("source_documents", "relative/documents"),
        ("metadata_directory", "relative/metadata"),
        ("local_build", "relative/build"),
    ] {
        let (_, result) = assert_span(
            "config::resolve_person_path",
            resolve_arguments(field, &directory),
            Some(person_id),
        );
        assert!(
            result["value"]["value"]
                .as_str()
                .is_some_and(|value| value.starts_with("Ok("))
        );
        assert_eq!(
            result["value"]["native_paths"],
            path_result(&directory.join(relative_path))
        );
    }

    let (failed_load_id, _) = assert_span(
        "config::load_accounts",
        json!([path_argument("path", &missing_field_path)]),
        None,
    );
    let failed_parse_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::parse_accounts_data"
                && config_trace_parent_matches(&records, record, Some(failed_load_id))
        })
        .expect("parse_accounts_data del caso campo assente");
    let failed_parse_id = failed_parse_entry["call_id"]
        .as_u64()
        .expect("call_id parse errato numerico");
    let failed_person_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::parse_person"
                && config_trace_parent_matches(&records, record, Some(failed_parse_id))
        })
        .expect("parse_person del caso campo assente");
    let failed_person_id = failed_person_entry["call_id"]
        .as_u64()
        .expect("call_id parse_person errato numerico");
    let traced_person_value = failed_person_entry["arguments"]
        .as_array()
        .and_then(|arguments| {
            arguments
                .iter()
                .find(|argument| argument["name"] == "value")
        })
        .expect("argomento persona di parse_person");
    assert!(
        traced_person_value["content"]["value"]
            .get("metadata_directory")
            .is_none(),
        "il path metadata_directory è assente nell'input rappresentato"
    );
    let (_, failed_person_result) = assert_span(
        "config::parse_person",
        failed_person_entry["arguments"].clone(),
        Some(failed_parse_id),
    );
    assert_classified_error(&failed_person_result["value"]);
    assert!(
        failed_person_result["value"]["native_paths"]["value"]["error"]["message"]
            .to_string()
            .contains("metadata_directory")
    );
    assert_eq!(
        failed_person_result["value"]["native_paths"]["value"]["state"],
        "error"
    );
    assert!(!records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "config::resolve_person_path"
            && config_trace_parent_matches(&records, record, Some(failed_person_id))
    }));

    let relative_current_directory =
        std::env::current_dir().expect("directory corrente disponibile");
    let relative_parse_id = assert_span(
        "config::load_accounts",
        json!([path_argument("path", relative_missing_path)]),
        None,
    )
    .0;
    let (_, relative_expanded_result) = assert_span(
        "config::expand_path",
        json!([path_argument("path", relative_missing_path)]),
        Some(relative_parse_id),
    );
    assert_eq!(
        relative_expanded_result["value"]["native_paths"],
        crate::logging::TraceValue::path(relative_missing_path).to_json()
    );
    assert_eq!(
        relative_expanded_result["value"]["value"],
        format!("{relative_missing_path:#?}")
    );
    let (_, relative_absolute_result) = assert_span(
        "config::absolute_non_strict",
        json!([path_argument("path", relative_missing_path)]),
        Some(relative_parse_id),
    );
    assert_eq!(
        relative_absolute_result["value"]["native_paths"],
        path_result(&relative_current_directory.join(relative_missing_path))
    );

    fs::remove_dir_all(directory).expect("rimozione fixture sintetica");
}

#[test]
fn optional_path_trace_records_defaults_paths_and_validation_errors() {
    let directory = trace_directory();
    let base_dir = directory.join("config");
    fs::create_dir_all(&base_dir).expect("directory config sintetica");
    let default_path = base_dir.join("default.png");
    let valid_path = base_dir.join("valid.png");
    fs::write(&default_path, b"synthetic default image").expect("default sintetico");
    fs::write(&valid_path, b"synthetic valid image").expect("percorso valido sintetico");
    let base = UiConfig {
        background_image: Some(default_path.clone()),
        ..UiConfig::default()
    };
    let cases = [
        (
            "[trace.optional_path.default]",
            toml::from_str::<toml::Value>("").expect("tabella TOML vuota"),
            Some(default_path.as_path()),
            Some(default_path.as_path()),
            None,
        ),
        (
            "[trace.optional_path.valid]",
            toml::from_str::<toml::Value>("background_image = \"valid.png\"")
                .expect("percorso TOML valido"),
            Some(default_path.as_path()),
            Some(valid_path.as_path()),
            None,
        ),
        (
            "[trace.optional_path.type_error]",
            toml::from_str::<toml::Value>("background_image = [\"not-a-path\"]")
                .expect("tipo TOML non stringa"),
            Some(default_path.as_path()),
            None,
            Some("deve essere una stringa non vuota"),
        ),
        (
            "[trace.optional_path.empty]",
            toml::from_str::<toml::Value>("background_image = \"  \"")
                .expect("percorso TOML vuoto"),
            Some(default_path.as_path()),
            None,
            Some("deve essere una stringa non vuota"),
        ),
        (
            "[trace.optional_path.missing]",
            toml::from_str::<toml::Value>("background_image = \"missing.png\"")
                .expect("percorso TOML inesistente"),
            Some(default_path.as_path()),
            None,
            Some("percorso inesistente"),
        ),
    ];

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let results: Vec<_> = cases
        .iter()
        .map(|(context, value, _, expected_path, expected_error)| {
            let result = session
                .scoped(|| super::sections::parse_ui(value, context, &base_dir, Some(&base)));
            match expected_error {
                Some(message) => {
                    let error = result
                        .as_ref()
                        .expect_err("validazione optional_path attesa");
                    assert!(error.message().contains(message));
                }
                None => {
                    let config = result.as_ref().expect("config UI valida");
                    assert_eq!(config.background_image.as_deref(), *expected_path);
                }
            }
            result
        })
        .collect();
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let path_value = |path: &Path| crate::logging::TraceValue::path(path).to_json();
    let arguments = |context: &str, value: &toml::Value, default: Option<&Path>| {
        let table = value.as_table().expect("valore di sezione UI tabellare");
        json!([
            {"name":"field", "content":super::trace::trace_debug(&"background_image").to_json()},
            {"name":"context", "content":super::trace::trace_debug(&context).to_json()},
            {"name":"base_dir", "content":path_value(&base_dir)},
            {"name":"table", "content":super::trace::trace_toml_table(table).to_json()},
            {"name":"default_native_path", "content":super::trace::trace_optional_path(default).to_json()},
        ])
    };
    let mut call_ids = std::collections::BTreeSet::new();

    for ((context, value, default, expected_path, expected_error), result) in
        cases.iter().zip(results.iter())
    {
        let expected_arguments = arguments(context, value, *default);
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "config::optional_path"
                    && record["arguments"] == expected_arguments
            })
            .collect();
        assert_eq!(
            entries.len(),
            1,
            "entry optional_path univoca per {context}"
        );
        let entry = entries[0];
        let immediate_parent = entry["parent_call_id"]
            .as_u64()
            .expect("parent di optional_path");
        let direct_parent = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["call_id"].as_u64() == Some(immediate_parent)
            })
            .expect("span parent di optional_path");
        let parse_ui_id = if direct_parent["function"] == "config::parse_ui" {
            immediate_parent
        } else {
            assert_eq!(direct_parent["function"], "config::trace::run_config_body");
            direct_parent["parent_call_id"]
                .as_u64()
                .expect("parse_ui parent del runner")
        };
        let parent_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "config::parse_ui"
                    && record["call_id"].as_u64() == Some(parse_ui_id)
            })
            .collect();
        assert_eq!(parent_entries.len(), 1, "parent parse_ui per {context}");

        let call_id = entry["call_id"]
            .as_u64()
            .expect("call_id optional_path numerico");
        assert!(call_ids.insert(call_id), "call_id optional_path univoco");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "config::optional_path"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata optional_path#{call_id}");
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());

        if let Some(expected_error) = expected_error {
            assert!(result.is_err());
            assert_eq!(
                exit["result"]["value"]["native_paths"]["value"]["state"],
                "error"
            );
            assert_classified_error(&exit["result"]);
            assert!(
                exit["result"]["value"]["native_paths"]["value"]["error"]["message"]
                    .to_string()
                    .contains(expected_error)
            );
            assert_eq!(
                exit["result"]["value"]["native_paths"]["value"]["path"],
                Value::Null
            );
        } else {
            assert!(result.is_ok());
            assert_eq!(
                exit["result"]["value"]["native_paths"]["value"]["state"],
                "complete"
            );
            assert_eq!(
                exit["result"]["value"]["native_paths"]["value"]["path"],
                expected_path.map(path_value).unwrap_or(Value::Null)
            );
        }
    }

    fs::remove_dir_all(directory).expect("rimozione fixture optional_path");
}

#[test]
fn ui_parser_trace_records_overrides_inheritance_and_validation_error() {
    use crate::operation::OperationError;

    let directory = trace_directory();
    let base_dir = directory.join("config");
    fs::create_dir_all(&base_dir).expect("directory UI sintetica");
    let inherited_image = base_dir.join("inherited.png");
    let overridden_image = base_dir.join("override.png");
    fs::write(&inherited_image, b"synthetic inherited image").expect("immagine ereditata");
    fs::write(&overridden_image, b"synthetic override image").expect("immagine override");

    let base = UiConfig {
        accent_color: "#112233".to_owned(),
        density: "compact".to_owned(),
        default_tab: "timeline".to_owned(),
        timeline_order: "asc".to_owned(),
        document_link_mode: "usb-relative".to_owned(),
        subtitle: "Sottotitolo base sintetico".to_owned(),
        background_image: Some(inherited_image),
        background_opacity: 0.4,
    };
    let context = "[trace.ui.override]";
    let valid_value: toml::Value = toml::from_str(
        r##"accent_color = "#AABBCC"
background_image = "override.png"
background_opacity = 0.75
density = "comfortable"
subtitle = "Sottotitolo override sintetico""##,
    )
    .expect("sezione UI valida sintetica");
    let invalid_context = "[trace.ui.invalid]";
    let invalid_value: toml::Value = toml::from_str("background_opacity = 1.5")
        .expect("sezione UI invalida sintatticamente valida");

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let valid_result =
        session.scoped(|| super::sections::parse_ui(&valid_value, context, &base_dir, Some(&base)));
    let expected = UiConfig {
        accent_color: "#aabbcc".to_owned(),
        density: "comfortable".to_owned(),
        default_tab: "timeline".to_owned(),
        timeline_order: "asc".to_owned(),
        document_link_mode: "usb-relative".to_owned(),
        subtitle: "Sottotitolo override sintetico".to_owned(),
        background_image: Some(overridden_image.clone()),
        background_opacity: 0.75,
    };
    assert_eq!(valid_result.as_ref().expect("UI valida"), &expected);

    let invalid_result = session.scoped(|| {
        super::sections::parse_ui(&invalid_value, invalid_context, &base_dir, Some(&base))
    });
    assert!(invalid_result.is_err());
    assert!(
        invalid_result
            .as_ref()
            .expect_err("opacità oltre il limite")
            .message()
            .contains("deve essere tra 0 e 1")
    );
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let path_value = |path: &Path| crate::logging::TraceValue::path(path).to_json();
    let arguments = |value: &toml::Value, call_context: &str| {
        json!([
            {"name":"context", "content":super::trace::trace_debug(&call_context).to_json()},
            {"name":"base", "content":super::trace::trace_debug(&Some(&base)).to_json()},
            {"name":"base_dir", "content":path_value(&base_dir)},
            {"name":"value", "content":crate::logging::trace_toml_value(value).to_json()},
            {"name":"base_ui_native_paths", "content":super::trace::trace_optional_ui_paths(Some(&base)).to_json()},
        ])
    };
    let assert_span = |expected_arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "config::parse_ui"
                    && record["arguments"] == expected_arguments
                    && config_trace_parent_matches(&records, record, parent)
            })
            .collect();
        assert_eq!(entries.len(), 1, "entry parse_ui univoca");
        let call_id = entries[0]["call_id"]
            .as_u64()
            .expect("call_id parse_ui numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "config::parse_ui"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit parse_ui correlata");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };

    let (valid_id, valid_trace_result) = assert_span(arguments(&valid_value, context), None);
    assert_eq!(
        valid_trace_result["value"]["format"], "rust_debug",
        "success trace result format"
    );
    assert_eq!(
        valid_trace_result["value"]["value"],
        format!("{:#?}", Ok::<_, OperationError>(expected.clone()))
    );
    assert_eq!(
        valid_trace_result["value"]["native_paths"],
        json!({
            "kind":"data",
            "value":{
                "kind":"data",
                "value":[{"name":"background_image", "path":path_value(&overridden_image)}],
            },
        })
    );

    let (invalid_id, invalid_trace_result) =
        assert_span(arguments(&invalid_value, invalid_context), None);
    assert_ne!(valid_id, invalid_id, "call_id distinti");
    assert_classified_error(&invalid_trace_result["value"]);
    assert!(
        invalid_trace_result["value"]["native_paths"]["value"]["error"]["message"]
            .to_string()
            .contains("deve essere tra 0 e 1")
    );
    assert_eq!(
        invalid_trace_result["value"]["native_paths"],
        json!({
            "kind":"data",
            "value":{
                "state":"error",
                "paths":[],
                "error":{
                    "code":"configuration",
                    "message":crate::logging::trace_sensitive_text(
                        "[trace.ui.invalid] campo background_opacity deve essere tra 0 e 1"
                    ).to_json(),
                }
            }
        })
    );

    fs::remove_dir_all(directory).expect("rimozione fixture UI sintetica");
}

#[test]
fn person_validators_trace_ids_duplicates_and_enabled_usb_conflicts() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("fixture config sintetica");
    let config_path = Path::new("/synthetic/config/accounts.toml");
    let config = |people: &[(&str, bool, &str)]| {
        let mut source =
            String::from("[global]\nconfig_version = 1\n\n[global.usb]\nusb_uuid = \"UUID-A\"\n\n");
        for (index, (id, enabled, uuid)) in people.iter().enumerate() {
            source.push_str(&format!(
                "[[person]]\nid = {id:?}\ndisplay_name = {name:?}\nenabled = {enabled}\nsource_documents = {documents:?}\nmetadata_directory = {metadata:?}\nlocal_build = {build:?}\nusb_uuid = {uuid:?}\n\n",
                name = format!("Persona sintetica {index}"),
                documents = format!("/synthetic/documents/{index}"),
                metadata = format!("/synthetic/metadata/{index}"),
                build = format!("/synthetic/build/{index}"),
            ));
        }
        toml::from_str::<toml::Value>(&source).expect("TOML config sintetico valido")
    };
    let cases = [
        (
            "valid",
            config(&[("patient-one", true, "UUID-A")]),
            true,
            vec![("patient-one", true)],
            true,
            true,
        ),
        (
            "invalid_id",
            config(&[("patient_bad", true, "UUID-A")]),
            false,
            vec![("patient_bad", false)],
            false,
            false,
        ),
        (
            "duplicate_ids",
            config(&[
                ("patient-duplicate", true, "UUID-A"),
                ("patient-duplicate", true, "UUID-A"),
            ]),
            false,
            vec![("patient-duplicate", true), ("patient-duplicate", true)],
            true,
            false,
        ),
        (
            "uuid_conflict",
            config(&[
                ("patient-one", true, "UUID-A"),
                ("patient-two", true, "UUID-B"),
            ]),
            false,
            vec![("patient-one", true), ("patient-two", true)],
            true,
            true,
        ),
    ];
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    for (_, data, expected_success, _, _, _) in &cases {
        let result = session.scoped(|| super::parse_accounts_data(data, config_path));
        assert_eq!(result.is_ok(), *expected_success);
    }
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let assert_span = |function: &str, arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == arguments
                    && config_trace_parent_matches(&records, record, parent)
            })
            .collect();
        assert_eq!(entries.len(), 1, "entry univoca {function}");
        let entry = entries[0];
        assert!(config_trace_parent_matches(&records, entry, parent));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };
    let toml_argument = |data: &toml::Value| {
        json!([
            {"name":"path", "content":crate::logging::TraceValue::path(config_path).to_json()},
            {"name":"data", "content":crate::logging::trace_toml_value(data).to_json()},
        ])
    };
    let debug_argument = |name: &str, value: &str| {
        json!([{
            "name":name,
            "content":super::trace::trace_debug(&value).to_json(),
        }])
    };
    let get_call_result = |function: &str, call_id: u64| {
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        exits[0]["result"].clone()
    };
    let child_entries = |function: &str, parent_id: u64| {
        let body_parent = config_body_call_id(&records, parent_id).unwrap_or(parent_id);
        records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && (record["parent_call_id"].as_u64() == Some(parent_id)
                        || record["parent_call_id"].as_u64() == Some(body_parent))
            })
            .collect::<Vec<_>>()
    };

    for (case, data, expected_success, people, has_unique_validator, has_usb_validator) in &cases {
        let (parse_id, parse_result) =
            assert_span("config::parse_accounts_data", toml_argument(data), None);
        if *expected_success {
            assert!(
                parse_result["value"]["value"]
                    .as_str()
                    .is_some_and(|debug| debug.starts_with("Ok(")),
                "caso {case}"
            );
        } else {
            assert_classified_error(&parse_result["value"]);
        }

        let person_entries = child_entries("config::parse_person", parse_id);
        assert_eq!(person_entries.len(), people.len(), "parse_person {case}");
        let mut person_ids = Vec::new();
        for (entry, (person_id, valid_id)) in person_entries.iter().zip(people) {
            let person_call_id = entry["call_id"]
                .as_u64()
                .expect("call_id parse_person numerico");
            let entry_args = entry["arguments"].as_array().expect("argomenti persona");
            assert!(entry_args.iter().any(|argument| {
                argument["name"] == "value"
                    && argument["content"]["value"]["id"]["value"] == *person_id
            }));
            let person_exit = get_call_result("config::parse_person", person_call_id);
            if *valid_id {
                assert!(
                    person_exit["value"]["value"]
                        .as_str()
                        .is_some_and(|debug| debug.starts_with("Ok(")),
                    "persona {person_id}"
                );
            } else {
                assert_classified_error(&person_exit["value"]);
            }

            let (valid_id_call_id, valid_id_result) = assert_span(
                "config::valid_person_id",
                debug_argument("value", person_id),
                Some(person_call_id),
            );
            assert_eq!(
                valid_id_result["value"]["value"],
                if *valid_id { "true" } else { "false" },
                "valid_person_id per {person_id}"
            );
            assert_eq!(valid_id_result["value"]["format"], "rust_debug");

            let character_entries =
                child_entries("config::is_id_letter_or_digit", valid_id_call_id);
            assert!(
                !character_entries.is_empty(),
                "caratteri validati in {person_id}"
            );
            let mut saw_false_character = false;
            for character_entry in character_entries {
                let character_call_id = character_entry["call_id"]
                    .as_u64()
                    .expect("call_id is_id_letter_or_digit numerico");
                let value = character_entry["arguments"][0]["content"]["value"]["value"]
                    .as_str()
                    .expect("input byte rust_debug")
                    .parse::<u8>()
                    .expect("input byte numerico");
                let expected = value.is_ascii_lowercase() || value.is_ascii_digit();
                let result = get_call_result("config::is_id_letter_or_digit", character_call_id);
                assert_eq!(
                    result["value"]["value"],
                    if expected { "true" } else { "false" },
                    "esito per byte {value}"
                );
                assert_eq!(result["value"]["format"], "rust_debug");
                saw_false_character |= !expected;
            }
            if *person_id == "patient_bad" {
                assert!(saw_false_character, "il carattere _ produce false");
            }
            person_ids.push(person_call_id);
        }

        let unique_entries = child_entries("config::validate_unique_ids", parse_id);
        assert_eq!(unique_entries.len(), usize::from(*has_unique_validator));
        if *has_unique_validator {
            let entry = unique_entries[0];
            assert_eq!(entry["arguments"].as_array().unwrap().len(), 2);
            let people_debug = entry["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("people input rust_debug");
            for (person_id, _) in people {
                assert!(people_debug.contains(person_id));
            }
            assert_eq!(entry["arguments"][0]["name"], "people");
            assert_eq!(entry["arguments"][1]["name"], "people_native_paths");
            let call_id = entry["call_id"]
                .as_u64()
                .expect("call_id validate_unique_ids");
            let result = get_call_result("config::validate_unique_ids", call_id);
            if *case == "duplicate_ids" {
                assert_classified_error(&result["value"]);
                assert!(
                    result["value"]["error"]["message"]
                        .to_string()
                        .contains("id paziente duplicato: patient-duplicate")
                );
            } else {
                assert!(
                    result["value"]["value"]
                        .as_str()
                        .is_some_and(|debug| debug.starts_with("Ok("))
                );
            }
        }

        let usb_entries = child_entries("config::validate_enabled_usb_uuid", parse_id);
        assert_eq!(usb_entries.len(), usize::from(*has_usb_validator));
        if *has_usb_validator {
            let entry = usb_entries[0];
            assert_eq!(entry["arguments"].as_array().unwrap().len(), 3);
            let people_debug = entry["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("people USB input rust_debug");
            for (person_id, _) in people {
                assert!(people_debug.contains(person_id));
            }
            assert!(people_debug.contains("UUID-A"));
            if *case == "uuid_conflict" {
                assert!(people_debug.contains("UUID-B"));
            }
            let usb_debug = entry["arguments"][1]["content"]["value"]["value"]
                .as_str()
                .expect("configurazione USB input rust_debug");
            assert!(usb_debug.contains("UUID-A"));
            assert_eq!(entry["arguments"][0]["name"], "people");
            assert_eq!(entry["arguments"][1]["name"], "usb");
            assert_eq!(entry["arguments"][2]["name"], "people_native_paths");
            let call_id = entry["call_id"]
                .as_u64()
                .expect("call_id validate_enabled_usb_uuid");
            let result = get_call_result("config::validate_enabled_usb_uuid", call_id);
            if *case == "uuid_conflict" {
                assert_classified_error(&result["value"]);
                assert!(
                    result["value"]["error"]["message"]
                        .to_string()
                        .contains("in conflitto")
                );
            } else {
                assert!(
                    result["value"]["value"]
                        .as_str()
                        .is_some_and(|debug| debug.starts_with("Ok("))
                );
            }
        }
        assert_eq!(person_ids.len(), people.len());
    }

    fs::remove_dir_all(directory).expect("rimozione fixture Trace");
}

#[test]
fn ingestion_and_usb_parsers_trace_representable_arguments_results_ids_and_durations() {
    let directory = trace_directory();
    let (session, path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione log sintetica");

    let ingestion_value: toml::Value = toml::from_str(
        r#"exclude_patterns = ["**/Help/**"]
include_patterns = ["**/Help/keep.txt"]"#,
    )
    .expect("ingestione TOML sintetica");
    let ingestion_base = IngestionConfig {
        exclude_patterns: vec!["*.tmp".to_owned()],
        include_patterns: Vec::new(),
    };
    let ingestion_result = session.scoped(|| {
        super::sections::parse_ingestion(
            &ingestion_value,
            "[global.ingestion]",
            Some(&ingestion_base),
        )
    });
    assert_eq!(
        ingestion_result.as_ref().expect("config ingestione valida"),
        &IngestionConfig {
            exclude_patterns: vec!["*.tmp".to_owned(), "**/Help/**".to_owned()],
            include_patterns: vec!["**/Help/keep.txt".to_owned()],
        }
    );

    let usb_value: toml::Value = toml::from_str(
        r#"usb_uuid = "UUID-SYNTHETIC-1234"
require_exfat = true
min_free_space_mb = 512
copy_strategy = "portable""#,
    )
    .expect("sezione USB TOML sintetica");
    let usb_result = session.scoped(|| super::sections::parse_usb(&usb_value, "[global.usb]"));
    assert_eq!(
        usb_result.as_ref().expect("config USB valida"),
        &super::UsbConfig {
            usb_uuid: Some("UUID-SYNTHETIC-1234".to_owned()),
            require_exfat: true,
            min_free_space_mb: 512,
            copy_strategy: "portable".to_owned(),
        }
    );

    let invalid_ingestion: toml::Value = toml::from_str(r#"exclude_patterns = [""]"#)
        .expect("sezione ingestione non valida ma TOML valido");
    let ingestion_error = session.scoped(|| {
        super::sections::parse_ingestion(&invalid_ingestion, "[global.ingestion]", None)
    });
    assert!(ingestion_error.is_err());

    let invalid_usb: toml::Value =
        toml::from_str("min_free_space_mb = 0").expect("sezione USB non valida ma TOML valido");
    let usb_error = session.scoped(|| super::sections::parse_usb(&invalid_usb, "[global.usb]"));
    assert!(usb_error.is_err());

    session.finish(Component::Core).expect("chiusura log");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&path)
        .expect("log Trace sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let assert_span = |function: &str,
                       expected_context: &str,
                       expected_base_debug: Option<String>,
                       expected_value: &toml::Value,
                       expected_result: String| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"].as_array().is_some_and(|arguments| {
                        arguments.iter().any(|argument| {
                            argument["name"] == "value"
                                && argument["content"]
                                    == super::trace::trace_toml_value(expected_value).to_json()
                        })
                    })
            })
            .collect();
        assert_eq!(entries.len(), 1, "una entrata per {function}");
        let entry = entries[0];
        assert_eq!(entry["component"], "core");
        assert_eq!(entry["parent_call_id"], Value::Null);
        let mut expected_arguments = vec![json!({
            "name":"context",
            "content":{
                "kind":"data",
                "value":{"format":"rust_debug", "value":format!("{expected_context:?}")}
            }
        })];
        if let Some(base_debug) = expected_base_debug {
            expected_arguments.push(json!({
                "name":"base",
                "content":{
                    "kind":"data",
                    "value":{"format":"rust_debug", "value":base_debug}
                }
            }));
        }
        expected_arguments.push(json!({
            "name":"value",
            "content":super::trace::trace_toml_value(expected_value).to_json()
        }));
        assert_eq!(entry["arguments"], Value::Array(expected_arguments));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(
            exits.len(),
            1,
            "una uscita correlata per {function}#{call_id}"
        );
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        assert_eq!(
            exits[0]["result"],
            json!({
                "kind":"data",
                "value":{
                    "format":"rust_debug",
                    "value":expected_result,
                    "native_paths":{"kind":"data", "value":[]}
                }
            })
        );
        call_id
    };

    let ingestion_id = assert_span(
        "config::parse_ingestion",
        "[global.ingestion]",
        Some(format!("{:#?}", Some(&ingestion_base))),
        &ingestion_value,
        format!(
            "{:#?}",
            Ok::<_, crate::operation::OperationError>(IngestionConfig {
                exclude_patterns: vec!["*.tmp".to_owned(), "**/Help/**".to_owned()],
                include_patterns: vec!["**/Help/keep.txt".to_owned()],
            })
        ),
    );
    let usb_id = assert_span(
        "config::parse_usb",
        "[global.usb]",
        None,
        &usb_value,
        format!(
            "{:#?}",
            Ok::<_, crate::operation::OperationError>(super::UsbConfig {
                usb_uuid: Some("UUID-SYNTHETIC-1234".to_owned()),
                require_exfat: true,
                min_free_space_mb: 512,
                copy_strategy: "portable".to_owned(),
            })
        ),
    );
    assert_ne!(ingestion_id, usb_id, "call_id distinti per le due span");

    for (function, context, value) in [
        (
            "config::parse_ingestion",
            "[global.ingestion]",
            &invalid_ingestion,
        ),
        ("config::parse_usb", "[global.usb]", &invalid_usb),
    ] {
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"].as_array().is_some_and(|arguments| {
                        arguments.iter().any(|argument| {
                            argument["name"] == "value"
                                && argument["content"]
                                    == super::trace::trace_toml_value(value).to_json()
                        })
                    })
            })
            .expect("entrata per input non valido");
        assert!(entry["arguments"].as_array().is_some_and(|arguments| {
            arguments.iter().any(|argument| {
                argument["name"] == "context"
                    && argument["content"]
                        == json!({
                            "kind":"data",
                            "value":{
                                "format":"rust_debug",
                                "value":format!("{context:?}")
                            }
                        })
            })
        }));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .expect("uscita correlata per input non valido");
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        assert_eq!(exit["result"]["kind"], "data");
        assert_classified_error(&exit["result"]);
    }

    fs::remove_file(path).expect("rimozione log");
    fs::remove_dir(directory).expect("rimozione directory log");
}

#[test]
fn search_dictionary_parsing_traces_nested_success_and_error_spans_only_at_trace_level() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("directory sintetica");
    let valid_dictionary = directory.join("dictionary.toml");
    fs::write(
        &valid_dictionary,
        "[terms]\nrx = [\" radiografia \", \"raggi x\"]\n[months]\ngennaio = [\"01\", \"1\"]\n",
    )
    .expect("dizionario sintetico valido");
    let invalid_dictionary = directory.join("invalid-dictionary.toml");
    fs::write(&invalid_dictionary, "[terms]\nrx = []\n").expect("dizionario sintetico invalido");
    let base_dir = directory.as_path();
    let valid_context = "[global.search.valid]";
    let invalid_context = "[global.search.invalid]";
    let value_for = |path: &Path| {
        toml::Value::try_from(serde_json::json!({
            "dictionary":path.display().to_string(),
            "advanced_index_warning_mb":64
        }))
        .expect("sezione ricerca sintetica")
    };
    let valid_value = value_for(&valid_dictionary);
    let invalid_value = value_for(&invalid_dictionary);
    let (session, trace_path) = Session::create_in_directory_with_level(
        &directory.join("trace"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let valid_result = session
        .scoped(|| super::sections::parse_search(&valid_value, valid_context, base_dir, None));
    let expected_config = SearchConfig {
        dictionary: Some(valid_dictionary.clone()),
        dictionary_data: super::SearchDictionary {
            terms: indexmap::IndexMap::from([(
                "rx".to_owned(),
                vec!["radiografia".to_owned(), "raggi x".to_owned()],
            )]),
            months: indexmap::IndexMap::from([(
                "gennaio".to_owned(),
                vec!["01".to_owned(), "1".to_owned()],
            )]),
        },
        advanced_index_warning_mb: 64,
    };
    assert_eq!(
        valid_result.as_ref().expect("ricerca valida"),
        &expected_config
    );

    let invalid_result = session
        .scoped(|| super::sections::parse_search(&invalid_value, invalid_context, base_dir, None));
    assert!(invalid_result.is_err());
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let trace_records: Vec<Value> = fs::read_to_string(&trace_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let assert_span = |function: &str,
                       expected_arguments: Value,
                       expected_parent: Option<u64>,
                       expected_result: Option<String>| {
        let entries: Vec<_> = trace_records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == expected_arguments
            })
            .collect();
        assert_eq!(entries.len(), 1, "ingresso univoco per {function}");
        let entry = entries[0];
        assert_eq!(entry["component"], "core");
        assert!(config_trace_parent_matches(
            &trace_records,
            entry,
            expected_parent
        ));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = trace_records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita correlata per {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        if let Some(expected_result) = expected_result {
            let result = exits[0]["result"]["value"]["value"]
                .as_str()
                .expect("risultato rust_debug");
            assert_eq!(result, expected_result);
        } else {
            assert_classified_error(&exits[0]["result"]);
        }
        (call_id, exits[0]["result"].clone())
    };
    let debug_context = |context: &str| super::trace::trace_debug(&context).to_json();
    let debug_value =
        |name: &str, context: &str| json!({"name":name, "content":debug_context(context)});
    let path_value = |path: &Path| crate::logging::TraceValue::path(path).to_json();

    let valid_parse_id = assert_span(
        "config::parse_search",
        json!([
            debug_value("context", valid_context),
            {"name":"base", "content":super::trace::trace_debug(&None::<&SearchConfig>).to_json()},
            {"name":"base_dir", "content":path_value(base_dir)},
            {"name":"value", "content":super::trace::trace_toml_value(&valid_value).to_json()},
            {"name":"base_dictionary_path", "content":super::trace::trace_optional_path(None).to_json()},
        ]),
        None,
        Some(format!(
            "{:#?}",
            Ok::<_, crate::operation::OperationError>(expected_config.clone())
        )),
    );
    assert_eq!(
        valid_parse_id.1["value"]["native_paths"]["value"]["value"][0]["path"],
        path_value(&valid_dictionary)
    );

    let valid_load_id = assert_span(
        "config::load_search_dictionary",
        json!([
            debug_value("context", valid_context),
            {"name":"path_native", "content":super::trace::trace_optional_path(Some(valid_dictionary.as_path())).to_json()},
        ]),
        Some(valid_parse_id.0),
        Some(format!("{:#?}", Ok::<_, crate::operation::OperationError>(expected_config.dictionary_data.clone()))),
    )
    .0;
    let valid_terms_value =
        toml::Value::try_from(serde_json::json!({"rx":[" radiografia ","raggi x"]}))
            .expect("sezione terms valida");
    let valid_months_value = toml::Value::try_from(serde_json::json!({"gennaio":["01","1"]}))
        .expect("sezione months valida");
    let valid_dictionary_value: toml::Value = toml::from_str(
        "[terms]\nrx = [\" radiografia \", \"raggi x\"]\n[months]\ngennaio = [\"01\", \"1\"]\n",
    )
    .expect("dizionario valido per il parser condiviso");
    let valid_dictionary_data_id = assert_span(
        "config::parse_search_dictionary_data",
        json!([
            debug_value("context", valid_context),
            {"name":"value", "content":super::trace::trace_toml_value(&valid_dictionary_value).to_json()},
        ]),
        Some(valid_load_id),
        Some(format!(
            "{:#?}",
            Ok::<_, crate::operation::OperationError>(expected_config.dictionary_data.clone())
        )),
    )
    .0;
    for (section, value, expected) in [
        (
            "terms",
            valid_terms_value,
            indexmap::IndexMap::from([(
                "rx".to_owned(),
                vec!["radiografia".to_owned(), "raggi x".to_owned()],
            )]),
        ),
        (
            "months",
            valid_months_value,
            indexmap::IndexMap::from([(
                "gennaio".to_owned(),
                vec!["01".to_owned(), "1".to_owned()],
            )]),
        ),
    ] {
        assert_span(
            "config::parse_dictionary_section",
            json!([
                debug_value("context", &format!("{valid_context}.{section}")),
                {"name":"value", "content":super::trace::trace_optional_toml_value(Some(&value)).to_json()},
            ]),
            Some(valid_dictionary_data_id),
            Some(format!(
                "{:#?}",
                Ok::<_, crate::operation::OperationError>(expected)
            )),
        );
    }

    let invalid_parse_id = assert_span(
        "config::parse_search",
        json!([
            debug_value("context", invalid_context),
            {"name":"base", "content":super::trace::trace_debug(&None::<&SearchConfig>).to_json()},
            {"name":"base_dir", "content":path_value(base_dir)},
            {"name":"value", "content":super::trace::trace_toml_value(&invalid_value).to_json()},
            {"name":"base_dictionary_path", "content":super::trace::trace_optional_path(None).to_json()},
        ]),
        None,
        None,
    );
    let invalid_load_id = assert_span(
        "config::load_search_dictionary",
        json!([
            debug_value("context", invalid_context),
            {"name":"path_native", "content":super::trace::trace_optional_path(Some(invalid_dictionary.as_path())).to_json()},
        ]),
        Some(invalid_parse_id.0),
        None,
    )
    .0;
    let invalid_dictionary_value: toml::Value =
        toml::from_str("[terms]\nrx = []\n").expect("dizionario invalido per il parser condiviso");
    let invalid_dictionary_data_id = assert_span(
        "config::parse_search_dictionary_data",
        json!([
            debug_value("context", invalid_context),
            {"name":"value", "content":super::trace::trace_toml_value(&invalid_dictionary_value).to_json()},
        ]),
        Some(invalid_load_id),
        None,
    )
    .0;
    assert_span(
        "config::parse_dictionary_section",
        json!([
            debug_value("context", &format!("{invalid_context}.terms")),
            {"name":"value", "content":super::trace::trace_optional_toml_value(Some(&toml::Value::try_from(serde_json::json!({"rx":[]})).expect("sezione terms invalida"))).to_json()},
        ]),
        Some(invalid_dictionary_data_id),
        None,
    );

    let (events, events_path) = Session::create_in_directory_with_level(
        &directory.join("events"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let event_result = events
        .scoped(|| super::sections::parse_search(&valid_value, valid_context, base_dir, None));
    assert_eq!(
        event_result.expect("ricerca valida a Events"),
        expected_config
    );
    events
        .finish(Component::Core)
        .expect("chiusura sessione Events");
    drop(events);
    let event_log = fs::read_to_string(events_path).expect("log Events leggibile");
    assert!(!event_log.contains("function_enter"));
    assert!(!event_log.contains("radiografia"));

    fs::remove_dir_all(directory).expect("rimozione fixture Trace");
}

#[test]
fn validation_primitives_trace_inputs_successes_errors_ids_and_durations() {
    use super::validation::{
        optional_bool, optional_choice, optional_color, optional_float, optional_nullable_string,
        optional_positive_integer, optional_short_string, optional_string, optional_string_list,
    };
    use crate::operation::OperationError;

    let directory = trace_directory();
    let (session, path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let table_with =
        |field: &str, value: toml::Value| toml::Table::from_iter([(field.to_owned(), value)]);
    let string_table =
        |field: &str, value: &str| table_with(field, toml::Value::String(value.to_owned()));
    let valid_tables = [
        string_table("text", "  dato sintetico  "),
        string_table("nullable", " UUID-SYNTHETIC "),
        table_with("flag", toml::Value::Boolean(true)),
        table_with("limit", toml::Value::Integer(12)),
        string_table("mode", "compact"),
        string_table("color", "#aB12cD"),
        string_table("subtitle", "  Titolo sintetico  "),
        table_with("opacity", toml::Value::Float(0.75)),
        table_with(
            "patterns",
            toml::Value::Array(vec![
                toml::Value::String("  **/*.pdf  ".to_owned()),
                toml::Value::String(" referti ".to_owned()),
            ]),
        ),
    ];
    let invalid_tables = [
        string_table("text", "  "),
        table_with("nullable", toml::Value::Integer(7)),
        string_table("flag", "true"),
        table_with("limit", toml::Value::Integer(0)),
        string_table("mode", "unsupported"),
        string_table("color", "#12"),
        string_table("subtitle", &"x".repeat(121)),
        table_with("opacity", toml::Value::Float(1.5)),
        table_with(
            "patterns",
            toml::Value::Array(vec![
                toml::Value::String("valido".to_owned()),
                toml::Value::String(String::new()),
            ]),
        ),
    ];

    session.scoped(|| {
        assert_eq!(
            optional_string(
                &valid_tables[0],
                "text",
                "[trace.validation.string]",
                Some("fallback")
            ),
            Ok(Some("dato sintetico".to_owned()))
        );
        assert!(
            optional_string(
                &invalid_tables[0],
                "text",
                "[trace.validation.string.invalid]",
                None
            )
            .is_err()
        );
        assert_eq!(
            optional_nullable_string(&valid_tables[1], "nullable", "[trace.validation.nullable]"),
            Ok(Some("UUID-SYNTHETIC".to_owned()))
        );
        assert!(
            optional_nullable_string(
                &invalid_tables[1],
                "nullable",
                "[trace.validation.nullable.invalid]"
            )
            .is_err()
        );
        assert_eq!(
            optional_bool(&valid_tables[2], "flag", "[trace.validation.bool]", false),
            Ok(true)
        );
        assert!(
            optional_bool(
                &invalid_tables[2],
                "flag",
                "[trace.validation.bool.invalid]",
                false
            )
            .is_err()
        );
        assert_eq!(
            optional_positive_integer(&valid_tables[3], "limit", "[trace.validation.integer]", 1),
            Ok(12)
        );
        assert!(
            optional_positive_integer(
                &invalid_tables[3],
                "limit",
                "[trace.validation.integer.invalid]",
                1
            )
            .is_err()
        );
        assert_eq!(
            optional_choice(
                &valid_tables[4],
                "mode",
                "[trace.validation.choice]",
                &["compact", "comfortable"],
                "comfortable"
            ),
            Ok("compact".to_owned())
        );
        assert!(
            optional_choice(
                &invalid_tables[4],
                "mode",
                "[trace.validation.choice.invalid]",
                &["compact", "comfortable"],
                "comfortable"
            )
            .is_err()
        );
        assert_eq!(
            optional_color(
                &valid_tables[5],
                "color",
                "[trace.validation.color]",
                "#ffffff"
            ),
            Ok("#ab12cd".to_owned())
        );
        assert!(
            optional_color(
                &invalid_tables[5],
                "color",
                "[trace.validation.color.invalid]",
                "#ffffff"
            )
            .is_err()
        );
        assert_eq!(
            optional_short_string(
                &valid_tables[6],
                "subtitle",
                "[trace.validation.short]",
                "default"
            ),
            Ok("Titolo sintetico".to_owned())
        );
        assert!(
            optional_short_string(
                &invalid_tables[6],
                "subtitle",
                "[trace.validation.short.invalid]",
                "default"
            )
            .is_err()
        );
        assert_eq!(
            optional_float(
                &valid_tables[7],
                "opacity",
                "[trace.validation.float]",
                0.5,
                0.0,
                1.0
            ),
            Ok(0.75)
        );
        assert!(
            optional_float(
                &invalid_tables[7],
                "opacity",
                "[trace.validation.float.invalid]",
                0.5,
                0.0,
                1.0
            )
            .is_err()
        );
        assert_eq!(
            optional_string_list(&valid_tables[8], "patterns", "[trace.validation.list]"),
            Ok(vec!["**/*.pdf".to_owned(), "referti".to_owned()])
        );
        assert!(
            optional_string_list(
                &invalid_tables[8],
                "patterns",
                "[trace.validation.list.invalid]"
            )
            .is_err()
        );
    });
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let debug_argument = |name: &str, value: String| {
        json!({
            "name":name,
            "content":{"kind":"data", "value":{"format":"rust_debug", "value":value}}
        })
    };
    let table_argument = |table: &toml::Table| json!({"name":"table", "content":super::trace::trace_toml_table(table).to_json()});
    let assert_span = |function: &str,
                       context: &str,
                       table: &toml::Table,
                       expected_prefix: &[Value],
                       expected_success: Option<String>,
                       expected_error: Option<&str>| {
        let mut expected_arguments = expected_prefix.to_vec();
        expected_arguments.push(table_argument(table));
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == Value::Array(expected_arguments.clone())
            })
            .collect();
        assert_eq!(entries.len(), 1, "una span per {function} {context}");
        let entry = entries[0];
        assert_eq!(entry["parent_call_id"], Value::Null);
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(
            exits.len(),
            1,
            "una uscita correlata per {function}#{call_id}"
        );
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        if let Some(expected_success) = expected_success {
            let result = exits[0]["result"]["value"]["value"]
                .as_str()
                .expect("risultato rust_debug");
            assert_eq!(result, expected_success, "risultato {function}");
            assert!(result.starts_with("Ok("));
            assert_eq!(
                exits[0]["result"]["value"]["native_paths"],
                json!({"kind":"data", "value":[]})
            );
        } else {
            assert_classified_error(&exits[0]["result"]);
            assert!(
                exits[0]["result"]["value"]["error"]["message"]
                    .to_string()
                    .contains(expected_error.expect("errore atteso")),
                "messaggio classificato {function}"
            );
        }
        call_id
    };
    let expected_prefix = |field: &str, context: &str, tail: Vec<Value>| {
        let mut arguments = vec![
            debug_argument("field", format!("{field:#?}")),
            debug_argument("context", format!("{context:#?}")),
        ];
        arguments.extend(tail);
        arguments
    };
    let no_tail = Vec::new();
    let default_string = Some("fallback");
    let choices = ["compact", "comfortable"];
    let mut ids = Vec::new();

    for (table, context, default_debug, result, error) in [
        (
            &valid_tables[0],
            "[trace.validation.string]",
            format!("{default_string:#?}"),
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>(Some("dato sintetico".to_owned()))
            )),
            None,
        ),
        (
            &invalid_tables[0],
            "[trace.validation.string.invalid]",
            format!("{:#?}", None::<&str>),
            None,
            Some("stringa non vuota"),
        ),
    ] {
        let tail = vec![debug_argument("default", default_debug)];
        ids.push(assert_span(
            "config::validation::optional_string",
            context,
            table,
            &expected_prefix("text", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[1],
            "[trace.validation.nullable]",
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>(Some("UUID-SYNTHETIC".to_owned()))
            )),
            None,
        ),
        (
            &invalid_tables[1],
            "[trace.validation.nullable.invalid]",
            None,
            Some("stringa non vuota o nullo"),
        ),
    ] {
        ids.push(assert_span(
            "config::validation::optional_nullable_string",
            context,
            table,
            &expected_prefix("nullable", context, no_tail.clone()),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[2],
            "[trace.validation.bool]",
            Some(format!("{:#?}", Ok::<_, OperationError>(true))),
            None,
        ),
        (
            &invalid_tables[2],
            "[trace.validation.bool.invalid]",
            None,
            Some("deve essere booleano"),
        ),
    ] {
        let tail = vec![debug_argument("default", format!("{:#?}", false))];
        ids.push(assert_span(
            "config::validation::optional_bool",
            context,
            table,
            &expected_prefix("flag", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[3],
            "[trace.validation.integer]",
            Some(format!("{:#?}", Ok::<_, OperationError>(12_i64))),
            None,
        ),
        (
            &invalid_tables[3],
            "[trace.validation.integer.invalid]",
            None,
            Some("intero positivo"),
        ),
    ] {
        let tail = vec![debug_argument("default", format!("{:#?}", 1_i64))];
        ids.push(assert_span(
            "config::validation::optional_positive_integer",
            context,
            table,
            &expected_prefix("limit", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[4],
            "[trace.validation.choice]",
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>("compact".to_owned())
            )),
            None,
        ),
        (
            &invalid_tables[4],
            "[trace.validation.choice.invalid]",
            None,
            Some("uno tra"),
        ),
    ] {
        let tail = vec![
            debug_argument("choices", format!("{choices:#?}")),
            debug_argument("default", format!("{:#?}", "comfortable")),
        ];
        ids.push(assert_span(
            "config::validation::optional_choice",
            context,
            table,
            &expected_prefix("mode", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[5],
            "[trace.validation.color]",
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>("#ab12cd".to_owned())
            )),
            None,
        ),
        (
            &invalid_tables[5],
            "[trace.validation.color.invalid]",
            None,
            Some("colore #rrggbb"),
        ),
    ] {
        let tail = vec![debug_argument("default", format!("{:#?}", "#ffffff"))];
        ids.push(assert_span(
            "config::validation::optional_color",
            context,
            table,
            &expected_prefix("color", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[6],
            "[trace.validation.short]",
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>("Titolo sintetico".to_owned())
            )),
            None,
        ),
        (
            &invalid_tables[6],
            "[trace.validation.short.invalid]",
            None,
            Some("al massimo 120"),
        ),
    ] {
        let tail = vec![debug_argument("default", format!("{:#?}", "default"))];
        ids.push(assert_span(
            "config::validation::optional_short_string",
            context,
            table,
            &expected_prefix("subtitle", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[7],
            "[trace.validation.float]",
            Some(format!("{:#?}", Ok::<_, OperationError>(0.75_f64))),
            None,
        ),
        (
            &invalid_tables[7],
            "[trace.validation.float.invalid]",
            None,
            Some("tra 0 e 1"),
        ),
    ] {
        let tail = vec![
            debug_argument("default", format!("{:#?}", 0.5_f64)),
            debug_argument("minimum", format!("{:#?}", 0.0_f64)),
            debug_argument("maximum", format!("{:#?}", 1.0_f64)),
        ];
        ids.push(assert_span(
            "config::validation::optional_float",
            context,
            table,
            &expected_prefix("opacity", context, tail),
            result,
            error,
        ));
    }
    for (table, context, result, error) in [
        (
            &valid_tables[8],
            "[trace.validation.list]",
            Some(format!(
                "{:#?}",
                Ok::<_, OperationError>(vec!["**/*.pdf".to_owned(), "referti".to_owned()])
            )),
            None,
        ),
        (
            &invalid_tables[8],
            "[trace.validation.list.invalid]",
            None,
            Some("solo stringhe non vuote"),
        ),
    ] {
        ids.push(assert_span(
            "config::validation::optional_string_list",
            context,
            table,
            &expected_prefix("patterns", context, no_tail.clone()),
            result,
            error,
        ));
    }

    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 18, "call_id distinti per tutte le span");
    fs::remove_file(path).expect("rimozione log Trace");
    fs::remove_dir(directory).expect("rimozione directory Trace");
}

#[test]
fn rejected_secret_like_toml_fields_are_redacted_without_losing_other_values() {
    let directory = trace_directory();
    let (session, path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione log sintetica");
    let source = r#"
[global]
config_version = 1
ordinary = "dato privato sintetico"
password = "secret-config-value"
"#;
    let data: toml::Value = toml::from_str(source).expect("TOML sintetico valido");
    let result = session
        .scoped(|| super::parse_accounts_data(&data, Path::new("/synthetic/config/accounts.toml")));
    assert!(result.is_err());
    session.finish(Component::Core).expect("chiusura log");
    drop(session);

    let contents = fs::read_to_string(&path).expect("log sintetico leggibile");
    assert!(contents.contains("dato privato sintetico"));
    assert!(contents.contains("secret_omitted"));
    assert!(!contents.contains("secret-config-value"));
    fs::remove_file(path).expect("rimozione log");
    fs::remove_dir(directory).expect("rimozione directory log");
}

#[test]
fn enabled_people_redacts_secret_assignments_in_debug_paths_and_keeps_private_fields() {
    let directory = trace_directory();
    let (session, path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione log sintetica");
    let source = r#"
[global]
config_version = 1

[[person]]
id = "patient-synthetic"
display_name = "Persona privata sintetica"
source_documents = "/synthetic/documents"
metadata_directory = "/synthetic/metadata"
local_build = "/synthetic/generated/api_key=synthetic-config-path-secret"
usb_uuid = "UUID-SYNTHETIC"
"#;
    let data: toml::Value = toml::from_str(source).expect("TOML sintetico valido");
    let config = super::parse_accounts_data(&data, Path::new("/synthetic/accounts.toml"))
        .expect("configurazione sintetica valida");

    let count = session.scoped(|| config.enabled_people().count());
    assert_eq!(count, 1);
    session.finish(Component::Core).expect("chiusura log");
    drop(session);

    let contents = fs::read_to_string(&path).expect("log sintetico leggibile");
    assert!(contents.contains("Persona privata sintetica"));
    assert!(contents.contains("secret_omitted"));
    assert!(!contents.contains("synthetic-config-path-secret"));
    fs::remove_file(path).expect("rimozione log");
    fs::remove_dir(directory).expect("rimozione directory log");
}

#[test]
fn imported_profile_keeps_redacted_source_contents_in_trace() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("directory sintetica");
    let source_path = directory.join("accounts.toml");
    let source = format!(
        r#"
# nota sintetica conservata
# password = "secret-profile-comment"
[global]
config_version = 1

[[person]]
id = "patient-synthetic"
display_name = "Persona sintetica"
source_documents = {:?}
metadata_directory = {:?}
local_build = {:?}
usb_uuid = "UUID-SYNTHETIC-1234"
"#,
        directory.join("documents"),
        directory.join("metadata"),
        directory.join("build"),
    );
    fs::write(&source_path, source).expect("profilo sintetico");
    let log_directory = trace_directory();
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione log sintetica");
    let profile = session
        .scoped(|| super::AccountsProfile::import(&source_path))
        .expect("profilo sintetico valido");
    assert_eq!(profile.accounts().people[0].id, "patient-synthetic");
    session.finish(Component::Core).expect("chiusura log");
    drop(session);

    let contents = fs::read_to_string(&log_path).expect("log sintetico leggibile");
    assert!(contents.contains("nota sintetica conservata"));
    assert!(contents.contains("secret_omitted"));
    assert!(!contents.contains("secret-profile-comment"));
    let records: Vec<serde_json::Value> = contents
        .lines()
        .map(|line| serde_json::from_str(line).expect("record sintetico"))
        .collect();
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "config::trace::trace_profile_result_paths"
        })
        .expect("ingresso proiezione profilo");
    let source_projection =
        entry["arguments"][0]["content"]["value"]["source_contents"].to_string();
    assert!(source_projection.contains("nota sintetica conservata"));
    assert!(source_projection.contains("secret_omitted"));
    assert!(
        records.iter().any(
            |record| record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
        )
    );
    fs::remove_file(log_path).expect("rimozione log");
    fs::remove_dir(log_directory).expect("rimozione directory log");
    fs::remove_dir_all(directory).expect("rimozione fixture");
}

#[test]
fn profile_import_accessors_export_and_errors_trace_calls_and_results() {
    use crate::logging::TraceValue;
    use crate::operation::OperationError;

    let directory = trace_directory().join(format!(
        "profile-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("orologio successivo all'epoch")
            .as_nanos()
    ));
    let config_directory = directory.join("config");
    fs::create_dir_all(&config_directory).expect("directory config sintetica");
    for path in ["source", "metadata", "generated"] {
        fs::create_dir_all(directory.join(path)).expect("directory account sintetica");
    }
    let source_path = config_directory.join("accounts.toml");
    let source_contents = concat!(
        "# commento di profilo sintetico\n",
        "# password = \"synthetic-profile-secret\"\n",
        "[global]\nconfig_version = 1\n\n",
        "[[person]]\nid = \"patient-synthetic\"\n",
        "display_name = \"Persona sintetica\"\n",
        "source_documents = \"source\"\n",
        "metadata_directory = \"metadata\"\n",
        "local_build = \"generated\"\n",
        "usb_uuid = \"UUID-SYNTHETIC\"\n",
    );
    fs::write(&source_path, source_contents).expect("profilo sintetico");
    let destination = config_directory.join("accounts-copy.toml");
    let existing_destination = config_directory.join("existing.toml");
    fs::write(&existing_destination, "contenuto preesistente sintetico")
        .expect("destinazione preesistente sintetica");

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let profile = session
        .scoped(|| super::AccountsProfile::import(&source_path))
        .expect("importazione profilo sintetico");
    assert_eq!(profile.accounts().people[0].id, "patient-synthetic");
    let (base_directory, imported_source_path) = session.scoped(|| {
        (
            profile.base_directory().to_path_buf(),
            profile.source_path().to_path_buf(),
        )
    });
    assert_eq!(base_directory, directory);
    assert_eq!(imported_source_path, source_path);

    let exported = session
        .scoped(|| profile.export_copy(&destination))
        .expect("esportazione sintetica verificata");
    assert_eq!(
        exported,
        destination.canonicalize().expect("export assoluto")
    );
    assert_eq!(
        fs::read_to_string(&exported).expect("copia esportata leggibile"),
        source_contents
    );

    let relative_import =
        session.scoped(|| super::AccountsProfile::import("relative-profile.toml"));
    assert!(relative_import.is_err());
    let missing_source = config_directory.join("missing-accounts.toml");
    let missing_import = session.scoped(|| super::AccountsProfile::import(&missing_source));
    assert!(missing_import.is_err());
    let export_error = session.scoped(|| profile.export_copy(&existing_destination));
    assert!(export_error.is_err());
    assert_eq!(
        fs::read_to_string(&existing_destination).expect("file preesistente conservato"),
        "contenuto preesistente sintetico"
    );
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let assert_span = |function: &str, arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == arguments
            })
            .collect();
        assert_eq!(entries.len(), 1, "ingresso univoco per {function}");
        let entry = entries[0];
        assert_eq!(entry["component"], "core");
        assert!(
            config_trace_parent_matches(&records, entry, parent),
            "parent di {function}"
        );
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(exits.len(), 1, "uscita correlata per {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };
    let path_value = |path: &Path| TraceValue::path(path).to_json();
    let debug_argument = |name: &str, value: &str| {
        json!({
            "name":name,
            "content":{"kind":"data", "value":{"format":"rust_debug", "value":value}}
        })
    };
    let mut ids = Vec::new();

    let (import_id, import_result) = assert_span(
        "config::AccountsProfile::import",
        json!([{"name":"requested_path", "content":path_value(&source_path)}]),
        None,
    );
    ids.push(import_id);
    assert_eq!(import_result["kind"], "data");
    assert_eq!(import_result["value"]["format"], "rust_debug_redacted");
    assert!(
        import_result["value"]["source_contents"]
            .to_string()
            .contains("secret_omitted")
    );
    assert!(
        !import_result
            .to_string()
            .contains("synthetic-profile-secret")
    );
    assert_eq!(
        import_result["value"]["native_paths"]["value"]["source_path"],
        path_value(&source_path)
    );

    let (profile_trace_id, profile_trace_result) = assert_span(
        "config::trace_profile",
        json!([
            {"name":"state", "content":{"kind":"data", "value":"success"}},
            {"name":"accounts", "content":super::trace::trace_debug(profile.accounts()).to_json()},
            {"name":"source_contents", "content":crate::logging::trace_sensitive_text(source_contents).to_json()},
            {"name":"source_path", "content":path_value(&source_path)},
            {"name":"base_directory", "content":path_value(&directory)},
            {"name":"native_paths", "content":super::trace::trace_accounts_paths(profile.accounts()).to_json()},
        ]),
        Some(import_id),
    );
    ids.push(profile_trace_id);
    assert_eq!(profile_trace_result["value"], import_result["value"]);

    let (base_id, base_result) = assert_span(
        "config::AccountsProfile::base_directory",
        json!([{"name":"source_path", "content":path_value(&source_path)}]),
        None,
    );
    ids.push(base_id);
    assert_eq!(base_result, path_value(&directory));

    let (source_id, source_result) = assert_span(
        "config::AccountsProfile::source_path",
        json!([{"name":"base_directory", "content":path_value(&directory)}]),
        None,
    );
    ids.push(source_id);
    assert_eq!(source_result, path_value(&source_path));

    let (export_id, export_result) = assert_span(
        "config::AccountsProfile::export_copy",
        json!([
            {"name":"destination", "content":path_value(&destination)},
            {"name":"source_path", "content":path_value(&source_path)},
            {"name":"base_directory", "content":path_value(&directory)},
        ]),
        None,
    );
    ids.push(export_id);
    assert_eq!(
        export_result["value"]["value"],
        format!("{:#?}", Ok::<_, OperationError>(destination.clone()))
    );
    assert_eq!(
        export_result["value"]["native_paths"]["value"]["state"],
        "complete"
    );
    assert_eq!(
        export_result["value"]["native_paths"]["value"]["path"],
        path_value(&destination)
    );

    let (verify_id, verify_result) = assert_span(
        "config::verify_export",
        json!([
            debug_argument("expected", super::trace::trace_debug(profile.accounts()).to_json()["value"]["value"].as_str().expect("config debug")),
            debug_argument("expected_contents", super::trace::trace_debug(&source_contents).to_json()["value"]["value"].as_str().expect("contenuto debug")),
            {"name":"destination", "content":path_value(&destination)},
        ]),
        Some(export_id),
    );
    ids.push(verify_id);
    assert_eq!(
        verify_result["value"]["value"],
        format!("{:#?}", Ok::<_, OperationError>(()))
    );

    let (relative_import_id, relative_import_result) = assert_span(
        "config::AccountsProfile::import",
        json!([{"name":"requested_path", "content":path_value(Path::new("relative-profile.toml"))}]),
        None,
    );
    ids.push(relative_import_id);
    assert_eq!(relative_import_result["value"]["state"], "error");
    assert_eq!(relative_import_result["value"]["code"], "configuration");
    assert!(
        relative_import_result["value"]["message"]
            .to_string()
            .contains("assoluto")
    );

    let (missing_import_id, missing_import_result) = assert_span(
        "config::AccountsProfile::import",
        json!([{"name":"requested_path", "content":path_value(&missing_source)}]),
        None,
    );
    ids.push(missing_import_id);
    assert_eq!(missing_import_result["value"]["state"], "error");
    assert_eq!(missing_import_result["value"]["code"], "configuration");
    assert!(
        missing_import_result["value"]["message"]
            .to_string()
            .contains("impossibile individuare il profilo account")
    );

    let relative_import_error = relative_import
        .as_ref()
        .expect_err("errore import relativo sintetico");
    let (failed_profile_trace_id, failed_profile_trace_result) = assert_span(
        "config::trace_profile",
        json!([
            {"name":"state", "content":{"kind":"data", "value":"error"}},
            {"name":"error_code", "content":{"kind":"data", "value":relative_import_error.code().as_str()}},
            {"name":"message", "content":crate::logging::trace_sensitive_text(relative_import_error.message()).to_json()},
        ]),
        Some(relative_import_id),
    );
    ids.push(failed_profile_trace_id);
    assert_eq!(
        failed_profile_trace_result["value"],
        relative_import_result["value"]
    );

    let (failed_export_id, failed_export_result) = assert_span(
        "config::AccountsProfile::export_copy",
        json!([
            {"name":"destination", "content":path_value(&existing_destination)},
            {"name":"source_path", "content":path_value(&source_path)},
            {"name":"base_directory", "content":path_value(&directory)},
        ]),
        None,
    );
    ids.push(failed_export_id);
    assert_classified_error(&failed_export_result["value"]);
    assert!(
        failed_export_result["value"]["native_paths"]["value"]["error"]["message"]
            .to_string()
            .contains("impossibile creare il profilo esportato")
    );
    assert_eq!(
        failed_export_result["value"]["native_paths"]["value"]["state"],
        "error"
    );

    let relative_import_message = "il percorso del profilo da importare deve essere assoluto";
    let (import_error_id, import_error_result) = assert_span(
        "config::configuration_error",
        json!([debug_argument(
            "message",
            &format!("{relative_import_message:#?}")
        )]),
        Some(relative_import_id),
    );
    ids.push(import_error_id);
    assert!(
        import_error_result["value"]["value"]
            .as_str()
            .is_some_and(|value| value.contains(relative_import_message))
    );

    let failed_message = export_error
        .expect_err("export su file esistente")
        .message()
        .to_owned();
    let (export_error_id, export_error_result) = assert_span(
        "config::configuration_error",
        json!([debug_argument("message", &format!("{failed_message:#?}"))]),
        Some(failed_export_id),
    );
    ids.push(export_error_id);
    assert!(
        export_error_result["value"]["value"]
            .as_str()
            .is_some_and(|value| value.contains("impossibile creare il profilo esportato"))
    );
    assert!(
        !export_error_result
            .to_string()
            .contains("synthetic-profile-secret")
    );

    let mut unique_ids = ids.clone();
    unique_ids.sort_unstable();
    unique_ids.dedup();
    assert_eq!(
        unique_ids.len(),
        ids.len(),
        "call_id distinti per span verificate"
    );

    let (events_session, events_log_path) = Session::create_in_directory_with_level(
        &directory.join("events-logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let events_profile = events_session
        .scoped(|| super::AccountsProfile::import(&source_path))
        .expect("importazione invariata al livello Events");
    assert_eq!(events_profile.accounts().people[0].id, "patient-synthetic");
    let events_error = events_session
        .scoped(|| super::AccountsProfile::import("relative-profile.toml"))
        .expect_err("errore invariato al livello Events");
    assert_eq!(events_error.code().as_str(), "configuration");
    events_session
        .finish(Component::Core)
        .expect("chiusura sessione Events");
    drop(events_session);
    let events_contents = fs::read_to_string(&events_log_path).expect("log Events leggibile");
    assert!(!events_contents.contains("function_enter"));
    assert!(!events_contents.contains("function_exit"));
    assert!(!events_contents.contains("patient-synthetic"));
    assert!(!events_contents.contains("Persona sintetica"));
    assert!(!events_contents.contains("synthetic-profile-secret"));

    assert!(
        !fs::read_to_string(&log_path)
            .expect("log Trace rileggibile")
            .contains("synthetic-profile-secret")
    );

    fs::remove_dir_all(directory).expect("rimozione fixture profilo");
}

#[test]
fn malformed_toml_errors_and_debug_results_do_not_reproduce_secret_values() {
    let directory = trace_directory();
    fs::create_dir_all(&directory).expect("directory sintetica");
    let source_path = directory.join("accounts.toml");
    fs::write(
        &source_path,
        r#"[global]
config_version = 1
password = """unclosed-secret-parse-value
"#,
    )
    .expect("TOML malformato sintetico");
    let log_directory = trace_directory();
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione log sintetica");
    let result = session.scoped(|| super::load_accounts(&source_path));
    assert!(result.is_err());
    session.finish(Component::Core).expect("chiusura log");
    drop(session);

    let contents = fs::read_to_string(&log_path).expect("log sintetico leggibile");
    assert!(!contents.contains("unclosed-secret-parse-value"));
    assert!(contents.contains("TOML non valido"));
    fs::remove_file(log_path).expect("rimozione log");
    fs::remove_dir(log_directory).expect("rimozione directory log");
    fs::remove_dir_all(directory).expect("rimozione fixture");
}

#[cfg(unix)]
#[test]
fn nested_person_paths_preserve_non_unicode_native_bytes() {
    use std::os::unix::ffi::OsStringExt;

    let non_unicode = PathBuf::from(std::ffi::OsString::from_vec(
        b"/synthetic/doc\xffs".to_vec(),
    ));
    let person = PersonConfig {
        id: "patient-synthetic".to_owned(),
        display_name: "Persona sintetica".to_owned(),
        source_documents: non_unicode,
        metadata_directory: PathBuf::from("/synthetic/metadata"),
        local_build: PathBuf::from("/synthetic/build"),
        usb_uuid: "UUID-SYNTHETIC-1234".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    };

    let encoded = trace_person_paths(&person).to_json();
    assert_eq!(
        encoded["value"][0]["path"]["value"]["encoding"],
        "unix_bytes"
    );
    assert_eq!(
        encoded["value"][0]["path"]["value"]["value"],
        serde_json::json!(b"/synthetic/doc\xffs")
    );
}

#[test]
fn trace_projection_helpers_keep_classification_correlation_and_laziness() {
    use crate::logging::{TraceValue, trace_current};
    use crate::operation::{ErrorCode, OperationError};

    let directory = trace_directory();
    let (session, log_path) =
        Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let secret = "SYNTHETIC-CONFIG-TRACE-SECRET";
    let person = PersonConfig {
        id: "patient-synthetic".to_owned(),
        display_name: "Persona sintetica".to_owned(),
        source_documents: PathBuf::from("/synthetic/documents"),
        metadata_directory: PathBuf::from("/synthetic/metadata"),
        local_build: PathBuf::from("/synthetic/build"),
        usb_uuid: "UUID-SYNTHETIC".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    };

    session.scoped(|| {
        let parent = trace_current(Component::Core, "config::trace::synthetic_parent", Vec::new)
            .expect("parent Trace");
        let error = OperationError::new_secret(ErrorCode::Configuration, secret);
        let projected = super::trace::trace_path_result(&Err(error));
        assert!(projected.to_json().to_string().contains("secret_omitted"));
        let debug = super::trace::trace_debug(&format!("api_token = \"{secret}\""));
        assert!(!debug.to_json().to_string().contains(secret));
        let paths = super::trace::trace_person_paths(&person);
        assert!(paths.to_json().to_string().contains("/synthetic/documents"));
        let _ = parent.finish(TraceValue::Data(json!({"state":"complete"})));
    });
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entry = |function: &str| {
        records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .expect("ingresso funzione Trace")
    };
    let exit = |function: &str| {
        let call_id = entry(function)["call_id"].as_u64().expect("ID chiamata");
        records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .expect("uscita correlata della funzione Trace")
    };
    let parent_id = entry("config::trace::synthetic_parent")["call_id"]
        .as_u64()
        .expect("ID parent");
    let path_id = entry("config::trace::trace_path_result")["call_id"]
        .as_u64()
        .expect("ID proiettore path");
    assert_eq!(
        entry("config::trace::trace_path_result")["parent_call_id"].as_u64(),
        Some(parent_id)
    );
    assert_eq!(
        entry("config::trace::trace_operation_error")["parent_call_id"].as_u64(),
        Some(path_id)
    );
    assert_eq!(
        entry("config::trace::trace_person_paths")["parent_call_id"].as_u64(),
        Some(parent_id)
    );
    assert_eq!(
        exit("config::trace::trace_path_result")["outcome"],
        "returned"
    );
    assert_eq!(
        exit("config::trace::trace_operation_error")["result"]["value"]["message"]["kind"],
        "secret_omitted"
    );
    assert_eq!(exit("config::trace::trace_debug")["outcome"], "returned");
    assert_eq!(
        exit("config::trace::trace_person_paths")["outcome"],
        "returned"
    );
    assert!(
        !fs::read_to_string(&log_path)
            .expect("log Trace leggibile")
            .contains(secret)
    );

    let (events, events_path) = Session::create_in_directory_with_level(
        &directory.join("events"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let projector_calls = AtomicUsize::new(0);
    let body_calls = AtomicUsize::new(0);
    let value = events.scoped(|| {
        super::trace::trace_config_call!(
            "config::trace::disabled_projector",
            [],
            result_paths |value: &usize| {
                projector_calls.fetch_add(1, Ordering::SeqCst);
                TraceValue::Data(json!(value))
            },
            || {
                body_calls.fetch_add(1, Ordering::SeqCst);
                17usize
            }
        )
    });
    assert_eq!(value, 17);
    assert_eq!(body_calls.load(Ordering::SeqCst), 1);
    assert_eq!(projector_calls.load(Ordering::SeqCst), 0);
    events
        .finish(Component::Core)
        .expect("chiusura sessione Events");
    drop(events);
    let event_log = fs::read_to_string(events_path).expect("log Events leggibile");
    assert!(!event_log.contains("disabled_projector"));

    fs::remove_dir_all(directory).expect("rimozione fixture Trace");
}

#[test]
fn table_validation_helpers_trace_arguments_results_and_error_parents() {
    use super::validation::{
        error, reject_unknown, require_table, required_string, table_or_empty,
    };

    let directory = trace_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let table_value: toml::Value =
        toml::from_str("name = \"synthetic\"").expect("tabella sintetica valida");
    let table = table_value.as_table().expect("tabella TOML");
    let wrong_value = toml::Value::Integer(7);
    let empty_table = toml::Table::new();

    let direct_error = session.scoped(|| error("errore tabella sintetico"));
    assert_eq!(direct_error.message(), "errore tabella sintetico");

    let empty_result = session.scoped(|| table_or_empty(None, "[trace.tables.empty]"));
    assert_eq!(
        empty_result.expect("tabella assente diventa vuota"),
        empty_table
    );
    let cloned_result =
        session.scoped(|| table_or_empty(Some(&table_value), "[trace.tables.valid]"));
    assert_eq!(cloned_result.expect("tabella presente"), *table);
    let invalid_table_result =
        session.scoped(|| table_or_empty(Some(&wrong_value), "[trace.tables.invalid]"));
    assert!(invalid_table_result.is_err());

    let required_table_result =
        session.scoped(|| require_table(&table_value, "[trace.tables.required]"));
    assert_eq!(required_table_result.expect("tabella richiesta"), table);
    let required_table_error =
        session.scoped(|| require_table(&wrong_value, "[trace.tables.required-invalid]"));
    assert!(required_table_error.is_err());

    let reject_ok = session.scoped(|| reject_unknown(table, &["name"], "[trace.tables.allowed]"));
    assert!(reject_ok.is_ok());
    let reject_error = session.scoped(|| reject_unknown(table, &[], "[trace.tables.unknown]"));
    assert!(reject_error.is_err());

    let required_string_result =
        session.scoped(|| required_string(table, "name", "[trace.tables.string]"));
    assert_eq!(
        required_string_result.expect("stringa richiesta"),
        "synthetic"
    );
    let required_string_error =
        session.scoped(|| required_string(table, "missing", "[trace.tables.missing]"));
    assert!(required_string_error.is_err());

    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let debug_content = |value: &dyn std::fmt::Debug| {
        json!({
            "kind":"data",
            "value":{"format":"rust_debug", "value":format!("{value:#?}")},
        })
    };
    let data_content = |value: Value| json!({"kind":"data", "value":value});
    let table_content = || {
        json!({
            "kind":"data",
            "value":{"name":{"type":"string", "value":"synthetic"}},
        })
    };
    let assert_span = |function: &str, arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == arguments
            })
            .collect();
        assert_eq!(entries.len(), 1, "entry univoca {function}");
        let entry = entries[0];
        assert!(config_trace_parent_matches(&records, entry, parent));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata {function}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };
    let message_argument = |message: &str| {
        json!([{
            "name":"message",
            "content":{
                "kind":"data",
                "value":{"format":"text_redacted_known_secret_assignments", "value":message},
            },
        }])
    };
    let (direct_error_id, direct_error_trace) = assert_span(
        "config::validation::error",
        message_argument("errore tabella sintetico"),
        None,
    );
    let direct_error_debug = direct_error_trace["value"]["value"]
        .as_str()
        .expect("risultato error serializzato");
    assert!(direct_error_debug.contains("Configuration"));
    assert!(direct_error_debug.contains("errore tabella sintetico"));

    let context = "[trace.tables.empty]";
    let (empty_id, empty_trace) = assert_span(
        "config::validation::table_or_empty",
        json!([
            {"name":"context", "content":debug_content(&context)},
            {"name":"value", "content":data_content(Value::Null)},
        ]),
        None,
    );
    assert_eq!(
        empty_trace,
        data_content(json!({"kind":"data", "value":{}}))
    );

    let context = "[trace.tables.valid]";
    let (valid_id, valid_trace) = assert_span(
        "config::validation::table_or_empty",
        json!([
            {"name":"context", "content":debug_content(&context)},
            {"name":"value", "content":table_content()},
        ]),
        None,
    );
    assert_eq!(
        valid_trace,
        data_content(
            json!({"kind":"data", "value":{"name":{"type":"string", "value":"synthetic"}}})
        )
    );

    let context = "[trace.tables.invalid]";
    let (invalid_id, invalid_trace) = assert_span(
        "config::validation::table_or_empty",
        json!([
            {"name":"context", "content":debug_content(&context)},
            {"name":"value", "content":data_content(json!({"type":"integer", "value":7}))},
        ]),
        None,
    );
    assert_eq!(invalid_trace["value"]["state"], "error");
    assert_eq!(invalid_trace["value"]["code"], "configuration");
    assert_eq!(
        invalid_trace["value"]["message"]["value"]["value"],
        "[trace.tables.invalid] deve essere una tabella"
    );
    let (invalid_error_id, _) = assert_span(
        "config::validation::error",
        message_argument("[trace.tables.invalid] deve essere una tabella"),
        Some(invalid_id),
    );

    let context = "[trace.tables.required]";
    let (required_id, required_trace) = assert_span(
        "config::validation::require_table",
        json!([
            {"name":"value", "content":table_content()},
            {"name":"context", "content":debug_content(&context)},
        ]),
        None,
    );
    assert_eq!(
        required_trace,
        data_content(json!({
            "kind":"data",
            "value":{"name":{"type":"string", "value":"synthetic"}},
        }))
    );

    let context = "[trace.tables.required-invalid]";
    let (required_invalid_id, required_invalid_trace) = assert_span(
        "config::validation::require_table",
        json!([
            {"name":"value", "content":data_content(json!({"type":"integer", "value":7}))},
            {"name":"context", "content":debug_content(&context)},
        ]),
        None,
    );
    assert_eq!(required_invalid_trace["value"]["state"], "error");
    assert_eq!(required_invalid_trace["value"]["code"], "configuration");
    let (required_error_id, _) = assert_span(
        "config::validation::error",
        message_argument("[trace.tables.required-invalid] deve essere una tabella"),
        Some(required_invalid_id),
    );

    let (reject_ok_id, reject_ok_trace) = assert_span(
        "config::validation::reject_unknown",
        json!([
            {"name":"allowed", "content":debug_content(&["name"])},
            {"name":"context", "content":debug_content(&"[trace.tables.allowed]")},
            {"name":"table", "content":table_content()},
        ]),
        None,
    );
    assert!(
        reject_ok_trace["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok("))
    );

    let no_allowed_fields: [&str; 0] = [];
    let (reject_error_id, reject_error_trace) = assert_span(
        "config::validation::reject_unknown",
        json!([
            {"name":"allowed", "content":debug_content(&no_allowed_fields)},
            {"name":"context", "content":debug_content(&"[trace.tables.unknown]")},
            {"name":"table", "content":table_content()},
        ]),
        None,
    );
    assert_classified_error(&reject_error_trace["value"]);
    assert!(
        reject_error_trace["value"]["error"]["message"]
            .to_string()
            .contains("campi sconosciuti: name")
    );
    let (reject_nested_error_id, _) = assert_span(
        "config::validation::error",
        message_argument("[trace.tables.unknown] campi sconosciuti: name"),
        Some(reject_error_id),
    );

    let (string_id, string_trace) = assert_span(
        "config::validation::required_string",
        json!([
            {"name":"field", "content":debug_content(&"name")},
            {"name":"context", "content":debug_content(&"[trace.tables.string]")},
            {"name":"table", "content":table_content()},
        ]),
        None,
    );
    assert!(
        string_trace["value"]["value"]
            .as_str()
            .is_some_and(|value| value.starts_with("Ok(") && value.contains("synthetic"))
    );

    let (missing_id, missing_trace) = assert_span(
        "config::validation::required_string",
        json!([
            {"name":"field", "content":debug_content(&"missing")},
            {"name":"context", "content":debug_content(&"[trace.tables.missing]")},
            {"name":"table", "content":table_content()},
        ]),
        None,
    );
    assert_classified_error(&missing_trace["value"]);
    assert!(
        missing_trace["value"]["error"]["message"]
            .to_string()
            .contains("campo missing deve essere una stringa non vuota")
    );
    let (missing_nested_error_id, _) = assert_span(
        "config::validation::error",
        message_argument("[trace.tables.missing] campo missing deve essere una stringa non vuota"),
        Some(missing_id),
    );

    let call_ids = [
        direct_error_id,
        empty_id,
        valid_id,
        invalid_id,
        invalid_error_id,
        required_id,
        required_invalid_id,
        required_error_id,
        reject_ok_id,
        reject_error_id,
        reject_nested_error_id,
        string_id,
        missing_id,
        missing_nested_error_id,
    ];
    assert_eq!(
        call_ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        call_ids.len(),
        "call_id distinti per helper e errori annidati"
    );
    fs::remove_dir_all(directory).expect("rimozione fixture di validazione");
}

#[test]
fn validation_path_helpers_trace_synthetic_inputs_results_and_parent_calls() {
    let directory = trace_directory();
    let base_dir = directory.join("config");
    let relative_value = "synthetic/relative.txt";
    let absolute_path = directory.join("synthetic-absolute.txt");
    let absolute_value = absolute_path
        .to_str()
        .expect("percorso fixture sintetica UTF-8");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let expanded_path = session.scoped(|| super::validation::expand_user_path(relative_value));
    assert_eq!(expanded_path, PathBuf::from(relative_value));
    let resolved_relative =
        session.scoped(|| super::validation::resolve_path(relative_value, &base_dir));
    assert_eq!(resolved_relative, base_dir.join(relative_value));
    let resolved_absolute =
        session.scoped(|| super::validation::resolve_path(absolute_value, &base_dir));
    assert_eq!(resolved_absolute, absolute_path);

    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);
    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let path_argument = |name: &str, path: &Path| json!({"name":name, "content":crate::logging::TraceValue::path(path).to_json()});
    let input_arguments = |value: &str| {
        json!([
            {
                "name":"value",
                "content":super::trace::trace_debug(&value).to_json(),
            },
            path_argument("input_path_text", Path::new(value)),
        ])
    };
    let assert_span = |function: &str, arguments: Value, parent: Option<u64>| {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["arguments"] == arguments
                    && config_trace_parent_matches(&records, record, parent)
            })
            .collect();
        assert_eq!(entries.len(), 1, "entry univoca {function}");
        let entry = entries[0];
        assert!(config_trace_parent_matches(&records, entry, parent));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata {function}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        (call_id, exits[0]["result"].clone())
    };
    let assert_path_result = |result: &Value, expected: &Path| {
        assert_eq!(
            result["value"]["native_paths"],
            crate::logging::TraceValue::path(expected).to_json()
        );
        assert_eq!(
            result["value"]["value"],
            format!("{:#?}", expected.to_path_buf())
        );
    };

    let (expanded_id, expanded_result) = assert_span(
        "config::validation::expand_user_path",
        input_arguments(relative_value),
        None,
    );
    assert_path_result(&expanded_result, Path::new(relative_value));

    let (relative_id, relative_result) = assert_span(
        "config::validation::resolve_path",
        json!([
            {
                "name":"value",
                "content":super::trace::trace_debug(&relative_value).to_json(),
            },
            {"name":"base_dir", "content":crate::logging::TraceValue::path(&base_dir).to_json()},
            path_argument("input_path_text", Path::new(relative_value)),
        ]),
        None,
    );
    assert_path_result(&relative_result, &base_dir.join(relative_value));
    let (relative_child_id, relative_child_result) = assert_span(
        "config::validation::expand_user_path",
        input_arguments(relative_value),
        Some(relative_id),
    );
    assert_path_result(&relative_child_result, Path::new(relative_value));

    let (absolute_id, absolute_result) = assert_span(
        "config::validation::resolve_path",
        json!([
            {
                "name":"value",
                "content":super::trace::trace_debug(&absolute_value).to_json(),
            },
            {"name":"base_dir", "content":crate::logging::TraceValue::path(&base_dir).to_json()},
            path_argument("input_path_text", Path::new(absolute_value)),
        ]),
        None,
    );
    assert_path_result(&absolute_result, &absolute_path);
    let (absolute_child_id, absolute_child_result) = assert_span(
        "config::validation::expand_user_path",
        input_arguments(absolute_value),
        Some(absolute_id),
    );
    assert_path_result(&absolute_child_result, &absolute_path);

    let call_ids = [
        expanded_id,
        relative_id,
        relative_child_id,
        absolute_id,
        absolute_child_id,
    ];
    assert_eq!(
        call_ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        call_ids.len(),
        "call_id distinti per le due funzioni e i figli annidati"
    );
    fs::remove_dir_all(directory).expect("rimozione fixture sintetica");
}
