//! Verifiche sintetiche della traccia dei confini metadata.

#[test]
fn metadata_error_projection_keeps_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-METADATA-SECRET";
    let result: Result<(), OperationError> =
        Err(OperationError::new_secret(ErrorCode::Configuration, secret));
    let encoded = crate::metadata::trace_metadata_result(&result)
        .to_json()
        .to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

use super::common::TestDirectory;
use crate::logging::{Component, Level, Session, trace_current};
use crate::metadata::load::{
    load_curated_metadata_with_import_layout, observation_import_layouts_match,
};
use crate::metadata::trace_metadata_result;
use crate::metadata::{
    load_curated_metadata, load_curated_metadata_with_current_imports, prepare_people_metadata,
    validate_metadata_draft,
};
use crate::observation_imports::ObservationImportLayout;
use crate::operation::{ErrorCode, OperationError};
use std::fs;

#[test]
fn trace_level_records_private_metadata_and_native_path_encoding() {
    let directory = TestDirectory::new();
    directory.write(
        "problems.toml",
        r#"[[problem]]
id = "synthetic-problem"
title = "PRIVATE-SYNTHETIC-METADATA"
unmodeled_private = "SYNTHETIC-UNMODELED-VALUE"
unmodeled_note = "nota\napi_key = \"SYNTHETIC-SECRET-IN-TEXT\""
api_key = "SYNTHETIC-SECRET-DO-NOT-LOG"
"#,
    );
    let log_directory = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione trace sintetica");

    let loaded = session
        .scoped(|| load_curated_metadata(directory.path()))
        .expect("metadati sintetici validi");
    assert_eq!(loaded.problems[0].title, "PRIVATE-SYNTHETIC-METADATA");
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log trace sintetico");
    for function in [
        "metadata::load_curated_metadata",
        "metadata::load_toml",
        "metadata::load_items_with_candidate",
        "metadata::parse_problem",
        "metadata::required_string",
        "metadata::validate_curated_metadata",
        "metadata::validate_unique_ids",
    ] {
        assert!(
            log.contains(&format!("\"function\":\"{function}\"")),
            "{function}"
        );
    }
    assert!(log.contains("PRIVATE-SYNTHETIC-METADATA"));
    assert!(log.contains("SYNTHETIC-UNMODELED-VALUE"));
    assert!(!log.contains("SYNTHETIC-SECRET-DO-NOT-LOG"));
    assert!(!log.contains("SYNTHETIC-SECRET-IN-TEXT"));
    assert!(log.contains("\"secret_omitted\""));
    assert!(log.contains("\"encoding\":\"utf8\""));
    assert!(log.contains(&directory.path().display().to_string()));
    let records: Vec<serde_json::Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record Trace sintetico"))
        .collect();
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "metadata::trace_parse_call"
        })
        .expect("ingresso wrapper parser");
    assert!(
        records.iter().any(
            |record| record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
        )
    );
}

#[test]
fn public_metadata_loaders_trace_correlated_outer_boundaries() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("source-documents");
    fs::create_dir(&source_documents).expect("directory documenti sintetica");
    let log_directory = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");

    let (ordinary, current) = session
        .scoped(|| {
            let ordinary = load_curated_metadata(directory.path())?;
            let current =
                load_curated_metadata_with_current_imports(directory.path(), &source_documents)?;
            Ok::<_, crate::operation::OperationError>((ordinary, current))
        })
        .expect("caricamenti sintetici validi");
    assert_eq!(ordinary, current);
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
        .collect::<Vec<_>>();
    for function in [
        "metadata::load_curated_metadata",
        "metadata::load_curated_metadata_with_current_imports",
        "metadata::load_curated_metadata_with_import_layout",
        "metadata::load_curated_metadata_with_candidate",
        "metadata::load_items_with_candidate",
    ] {
        let entries = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect::<Vec<_>>();
        assert!(!entries.is_empty(), "ingresso span mancante: {function}");
        for entry in entries {
            assert!(
                records.iter().any(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                }),
                "uscita correlata mancante: {function}"
            );
        }
    }
}

#[test]
fn load_items_and_candidate_loader_keep_distinct_nested_spans() {
    use crate::metadata::io::load_items;
    use crate::metadata::parse::parse_problem;

    let directory = TestDirectory::new();
    directory.write("problems.toml", "problem = []\n");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let items = session
        .scoped(|| {
            load_items(
                &directory.path().join("problems.toml"),
                "problem",
                parse_problem,
            )
        })
        .expect("caricamento sintetico valido");
    assert!(items.is_empty());
    session.finish(Component::Core).expect("chiusura Trace");

    let records = fs::read_to_string(log_path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record JSON"))
        .collect::<Vec<_>>();
    let load_items = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "metadata::load_items"
        })
        .expect("span load_items");
    let candidate_load = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "metadata::load_items_with_candidate"
        })
        .expect("span load_items_with_candidate");
    assert_ne!(load_items["call_id"], candidate_load["call_id"]);
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit" && record["call_id"] == load_items["call_id"]
    }));
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit" && record["call_id"] == candidate_load["call_id"]
    }));
    let candidate_wrapper = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "metadata::trace_metadata_call"
                && record["arguments"][0]["content"]["value"]
                    == "metadata::load_items_with_candidate"
        })
        .expect("wrapper del caricamento candidato");
    assert_eq!(candidate_wrapper["parent_call_id"], load_items["call_id"]);
}

#[test]
fn events_level_does_not_capture_private_metadata_values() {
    let directory = TestDirectory::new();
    directory.write(
        "problems.toml",
        "[[problem]]\nid = \"synthetic-problem\"\ntitle = \"PRIVATE-SYNTHETIC-METADATA\"\n",
    );
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");

    let loaded = session
        .scoped(|| load_curated_metadata(directory.path()))
        .expect("metadati sintetici validi");
    assert_eq!(loaded.problems[0].id, "synthetic-problem");
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Events sintetico");
    assert!(!log.contains("PRIVATE-SYNTHETIC-METADATA"));
    assert!(!log.contains("synthetic-problem"));
}

#[test]
fn trace_level_records_preflight_person_boundary() {
    let directory = TestDirectory::new();
    directory.write(
        "local-data/patient-a/metadata/problems.toml",
        "[[problem]]\nid = \"synthetic-problem\"\ntitle = \"PRIVATE-PREFLIGHT-METADATA\"\n",
    );
    let config_path = directory.path().join("accounts.toml");
    let source = r#"
[global]
config_version = 1

[[person]]
id = "synthetic-person"
display_name = "Persona sintetica"
source_documents = "local-data/patient-a/documents"
metadata_directory = "local-data/patient-a/metadata"
local_build = "local-data/patient-a/generated"
usb_uuid = "SYNTHETIC-UUID"
"#;
    let value: toml::Value = toml::from_str(source).expect("config TOML sintetica");
    let config =
        crate::config::parse_accounts_data(&value, &config_path).expect("config sintetica valida");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let people = session
        .scoped(|| prepare_people_metadata(&config, directory.path()))
        .expect("preflight sintetico valido");
    assert_eq!(people[0].person_id, "synthetic-person");
    let _build_result = session
        .scoped(|| crate::metadata::prepare_people_metadata_for_build(&config, directory.path()));
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(log.contains("\"function\":\"metadata::prepare_people_metadata\""));
    assert!(log.contains("\"function\":\"metadata::prepare_people_metadata_for_build\""));
    assert!(log.contains("\"function\":\"metadata::prepare_people_metadata_inner\""));
    let records: Vec<serde_json::Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
        .collect();
    for (function, count) in [
        ("metadata::prepare_people_metadata", 1),
        ("metadata::prepare_people_metadata_for_build", 1),
        ("metadata::prepare_people_metadata_inner", 2),
    ] {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        assert_eq!(entries.len(), count, "ingressi {function}");
        for entry in entries {
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == entry["call_id"]
                })
                .collect();
            assert_eq!(exits.len(), 1, "uscita correlata {function}");
            assert!(exits[0]["duration_ms"].is_u64());
        }
    }
    assert!(log.contains("PRIVATE-PREFLIGHT-METADATA"));
    assert!(log.contains("synthetic-person"));
    assert!(log.contains("\"encoding\":\"utf8\""));
}

#[test]
fn trace_redacts_known_secret_assignments_in_errors_without_changing_error_text() {
    let directory = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let message = "errore TOML sintetico:\napi_key = \"SECRET-ERROR-SYNTHETIC\"";
    let error = OperationError::new(ErrorCode::Configuration, message);
    let result: Result<(), OperationError> = Err(error.clone());

    session.scoped(|| {
        let trace = trace_current(Component::Core, "metadata::synthetic_error", Vec::new)
            .expect("trace attiva");
        trace
            .finish(trace_metadata_result(&result))
            .expect("scrittura trace");
    });
    assert_eq!(error.message(), message);
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains("SECRET-ERROR-SYNTHETIC"));
    assert!(log.contains("api_key"));
    assert!(log.contains("secret_omitted"));
}

#[test]
fn malformed_toml_error_text_is_unchanged_and_diagnostic_does_not_leak_secret() {
    let directory = TestDirectory::new();
    let secret = "SECRET-MALFORMED-TOML-SYNTHETIC";
    directory.write(
        "problems.toml",
        &format!(
            "[[problem]]\nid = \"synthetic-problem\"\ntitle = \"Sintetico\"\napi_key = \"{secret}\" trailing\n"
        ),
    );
    let expected = load_curated_metadata(directory.path())
        .expect_err("TOML sintetico malformato")
        .message()
        .to_owned();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let actual = session
        .scoped(|| load_curated_metadata(directory.path()))
        .expect_err("stesso TOML sintetico malformato");
    assert_eq!(actual.message(), expected);
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains(secret));
}

#[test]
fn metadata_draft_trace_omits_unclassifiable_syntax_and_semantic_values() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("source-documents");
    fs::create_dir(&source_documents).expect("directory documenti sintetica");
    let syntax_marker = "SYNTHETIC-METADATA-DRAFT-SYNTAX-PRIVATE";
    let semantic_marker = "SYNTHETIC-METADATA-DRAFT-SEMANTIC-PRIVATE";
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("draft-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let syntax_error = session
        .scoped(|| {
            validate_metadata_draft(
                directory.path(),
                &source_documents,
                directory.path().join("problems.toml"),
                &format!("[[problem]]\nid = \"{syntax_marker}\"\ntitle = \"broken\" trailing\n"),
            )
        })
        .expect_err("TOML candidato malformato");
    assert!(syntax_error.message().contains("TOML non valido"));

    let semantic_error = session
        .scoped(|| {
            validate_metadata_draft(
                directory.path(),
                &source_documents,
                directory.path().join("therapies.toml"),
                &format!("[[therapy]]\nmedication_id = \"{semantic_marker}\"\n"),
            )
        })
        .expect_err("riferimento candidato non valido");
    assert!(semantic_error.message().contains(semantic_marker));
    session.finish(Component::Core).expect("chiusura Trace");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(log.contains("metadata::validate_metadata_draft"));
    assert!(log.contains("\"kind\":\"secret_omitted\""));
    assert!(!log.contains(syntax_marker));
    assert!(!log.contains(semantic_marker));
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record Trace"))
        .collect::<Vec<_>>();
    let candidate_item_load = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "metadata::load_items_with_candidate"
        })
        .expect("span di caricamento candidato metadata");
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit" && record["call_id"] == candidate_item_load["call_id"]
    }));
    let guard_drop = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "metadata::MetadataDraftTraceGuard::drop"
        })
        .expect("span di ripristino del guard draft");
    assert!(records.iter().any(|record| {
        record["type"] == "function_exit"
            && record["call_id"] == guard_drop["call_id"]
            && record["result"]["value"] == "restored"
    }));
}

#[test]
fn coexisting_candidate_layout_validation_redacts_unclassifiable_toml() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("source-documents");
    fs::create_dir(&source_documents).expect("directory documenti sintetica");
    fs::write(
        source_documents.join("input.csv"),
        "Date,Weight\n2026-01-02,70.5\n",
    )
    .expect("fonte sintetica");
    directory.write(
        "observation_imports.toml",
        "[[series]]\nid = \"weight\"\nname = \"Peso\"\nvalue_type = \"numeric\"\nunit = \"kg\"\n\n[[source]]\npath = \"input.csv\"\nseries_id = \"weight\"\n[source.columns]\ndate = \"Date\"\nnumeric_value = \"Weight\"\n",
    );
    crate::observation_imports::import_observations(directory.path(), &source_documents)
        .expect("output Rust isolato sintetico");
    let observations = directory.path().join("observations");
    let imported = observations.join("imported");
    fs::copy(
        imported.join("series.toml"),
        observations.join("series.toml"),
    )
    .expect("serie Python sintetica");
    fs::copy(
        imported.join("points.toml"),
        observations.join("weight.toml"),
    )
    .expect("punti Python sintetici");
    fs::copy(
        imported.join("import_state.toml"),
        observations.join("import_state.toml"),
    )
    .expect("stato Python sintetico");

    let candidate_path = imported.join("series.toml");
    let before = fs::read(&candidate_path).expect("serie Rust attiva");
    let private_marker = "SYNTHETIC-COEXISTING-CANDIDATE-PRIVATE";
    let candidate = format!("api_key = \"{private_marker}\n");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("coexisting-draft-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let error = session
        .scoped(|| {
            validate_metadata_draft(
                directory.path(),
                &source_documents,
                &candidate_path,
                &candidate,
            )
        })
        .expect_err("TOML candidato malformato");
    assert!(error.message().contains("TOML non valido"));
    session.finish(Component::Core).expect("chiusura Trace");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(!log.contains(private_marker));
    assert_eq!(
        fs::read(&candidate_path).expect("serie attiva invariata"),
        before
    );
}

#[cfg(unix)]
#[test]
fn trace_preserves_non_unicode_metadata_path_bytes() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let directory = TestDirectory::new();
    let metadata_path = directory
        .path()
        .join(OsString::from_vec(b"metadata-\xff".to_vec()));
    fs::create_dir(&metadata_path).expect("directory metadata con path sintetico non UTF-8");
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    session
        .scoped(|| load_curated_metadata(&metadata_path))
        .expect("directory metadata vuota valida");
    session.finish(Component::Core).expect("chiusura sessione");

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(log.contains("\"encoding\":\"unix_bytes\""));
    assert!(log.contains("255"));
}

#[test]
fn trace_records_observation_layout_reconciliation_and_merge_outcomes() {
    fn write_layout(directory: &TestDirectory) {
        directory.write(
            "observations/series.toml",
            "[[series]]\nid='weight'\nname='PRIVATE-SYNTHETIC-WEIGHT'\nvalue_type='numeric'\nunit='kg'\n",
        );
        directory.write(
            "observations/points.toml",
            "[[point]]\nid='point-a'\nseries_id='weight'\nobservation_date='2026-01-01'\nsource_type='manual'\nsource_reference='api_key = SECRET-LAYOUT-SYNTHETIC'\nnumeric_value=70.0\n\n[[point]]\nid='point-b'\nseries_id='weight'\nobservation_date='2026-01-02'\nsource_type='manual'\nsource_reference='source-b'\nnumeric_value=80.0\n",
        );
        directory.write(
            "observations/imported/series.toml",
            "[[series]]\nid='weight'\nname='PRIVATE-SYNTHETIC-WEIGHT'\nvalue_type='numeric'\nunit='kg'\n\n[[series]]\nid='pulse'\nname='PRIVATE-SYNTHETIC-PULSE'\nvalue_type='numeric'\nunit='bpm'\n",
        );
        directory.write(
            "observations/imported/points.toml",
            "[[point]]\nid='point-a'\nseries_id='weight'\nobservation_date='2026-01-01'\nsource_type='manual'\nsource_reference='api_key = SECRET-LAYOUT-SYNTHETIC'\nnumeric_value=70.0\n\n[[point]]\nid='point-b'\nseries_id='weight'\nobservation_date='2026-01-02'\nsource_type='manual'\nsource_reference='source-b'\nnumeric_value=80.0\n",
        );
    }

    let directory = TestDirectory::new();
    write_layout(&directory);
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace osservazioni sintetica");

    let merged = session
        .scoped(|| {
            load_curated_metadata_with_import_layout(
                directory.path(),
                Some(ObservationImportLayout::RustIsolated),
            )
        })
        .expect("merge layout osservazioni sintetici");
    assert_eq!(merged.observation_series.len(), 2);
    assert_eq!(merged.observation_points.len(), 2);

    let source_references = vec![
        "api_key = SECRET-LAYOUT-SYNTHETIC".to_owned(),
        "source-b".to_owned(),
    ];
    let common_series = merged
        .observation_series
        .iter()
        .filter(|series| series.id == "weight")
        .cloned()
        .collect::<Vec<_>>();
    assert!(
        session
            .scoped(|| observation_import_layouts_match(
                directory.path(),
                &common_series,
                &source_references,
            ))
            .expect("riconciliazione sintetica")
    );
    let mut mismatched_series = common_series;
    mismatched_series[0].name.push_str("-divergente");
    assert!(
        !session
            .scoped(|| observation_import_layouts_match(
                directory.path(),
                &mismatched_series,
                &source_references,
            ))
            .expect("divergenza sintetica")
    );

    directory.write(
        "observations/imported/series.toml",
        "[[series]]\nid='weight'\nname='PRIVATE-SYNTHETIC-WEIGHT'\napi_key='SECRET-LAYOUT-PARSE-SYNTHETIC' trailing\n",
    );
    assert!(
        session
            .scoped(|| observation_import_layouts_match(
                directory.path(),
                &mismatched_series,
                &source_references,
            ))
            .is_err()
    );
    directory.write(
        "observations/imported/series.toml",
        "[[series]]\nid='weight'\nname='PRIVATE-SYNTHETIC-WEIGHT'\nvalue_type='numeric'\nunit='kg'\n\n[[series]]\nid='pulse'\nname='PRIVATE-SYNTHETIC-PULSE'\nvalue_type='numeric'\nunit='bpm'\n",
    );

    directory.write(
        "observations/imported/points.toml",
        "[[point]]\nid='point-a'\nseries_id='weight'\nobservation_date='2026-01-01'\nsource_type='manual'\nsource_reference='api_key = SECRET-LAYOUT-SYNTHETIC'\nnumeric_value=71.0\n",
    );
    assert!(
        session
            .scoped(|| load_curated_metadata_with_import_layout(
                directory.path(),
                Some(ObservationImportLayout::RustIsolated),
            ))
            .is_err()
    );
    session.finish(Component::Core).expect("chiusura trace");

    let log = fs::read_to_string(log_path).expect("log trace layout sintetico");
    for function in [
        "metadata::observation_import_layouts_match",
        "metadata::merge_imported_series",
        "metadata::merge_imported_points",
    ] {
        assert!(
            log.contains(&format!("\"function\":\"{function}\"")),
            "{function}"
        );
    }
    assert!(log.contains("expected_series"));
    assert!(log.contains("source_references"));
    assert!(log.contains("merged_series"));
    assert!(log.contains("merged_points"));
    assert!(log.contains("PRIVATE-SYNTHETIC-PULSE"));
    assert!(log.contains("false"));
    assert!(log.contains("error"));
    assert!(!log.contains("SECRET-LAYOUT-SYNTHETIC"));
    assert!(!log.contains("SECRET-LAYOUT-PARSE-SYNTHETIC"));
    assert!(log.contains("secret_omitted"));

    let events_directory = TestDirectory::new();
    write_layout(&events_directory);
    let (events_session, events_path) = Session::create_in_directory_with_level(
        &events_directory.path().join("logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events osservazioni sintetica");
    events_session
        .scoped(|| {
            load_curated_metadata_with_import_layout(
                events_directory.path(),
                Some(ObservationImportLayout::RustIsolated),
            )
        })
        .expect("merge in sessione Events");
    events_session
        .finish(Component::Core)
        .expect("chiusura Events");
    let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!events_log.contains("PRIVATE-SYNTHETIC-WEIGHT"));
    assert!(!events_log.contains("SECRET-LAYOUT-SYNTHETIC"));
    assert!(!events_log.contains("metadata::merge_imported_points"));
}
