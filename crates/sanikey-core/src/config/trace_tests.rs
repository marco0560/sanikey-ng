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
    std::env::temp_dir().join(format!(
        "sanikey-config-trace-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ))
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
copy_strategy = "python""#,
    )
    .expect("sezione USB TOML sintetica");
    let usb_result = session.scoped(|| super::sections::parse_usb(&usb_value, "[global.usb]"));
    assert_eq!(
        usb_result.as_ref().expect("config USB valida"),
        &super::UsbConfig {
            usb_uuid: Some("UUID-SYNTHETIC-1234".to_owned()),
            require_exfat: true,
            min_free_space_mb: 512,
            copy_strategy: "python".to_owned(),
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
                copy_strategy: "python".to_owned(),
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
        assert_eq!(exit["result"]["value"]["format"], "rust_debug");
        assert!(
            exit["result"]["value"]["value"]
                .as_str()
                .is_some_and(|result| result.starts_with("Err("))
        );
    }

    fs::remove_file(path).expect("rimozione log");
    fs::remove_dir(directory).expect("rimozione directory log");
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
    fs::remove_file(log_path).expect("rimozione log");
    fs::remove_dir(log_directory).expect("rimozione directory log");
    fs::remove_dir_all(directory).expect("rimozione fixture");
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
