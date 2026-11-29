//! Verifica i confini Trace dalla scoperta fino alla materializzazione delle serie.

use sanikey_core::config::SearchDictionary;
use sanikey_core::logging::{Component, Level, Session, redact_secret_assignments};
use sanikey_core::metadata::DocumentRecord;
use sanikey_core::operation::OperationError;
use sanikey_core::parameter_rules::{
    build_parameter_slices, evaluate_parameter_candidates, load_parameter_rules,
};
use sanikey_core::parameter_slices::{DiscoverySettings, discover_candidates};
use sanikey_core::pdf::ExtractedText;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

struct TestDirectory(PathBuf);

/// Creates a temporary directory for the synthetic pipeline test.
impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sanikey-trace-parameter-rules-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("directory sintetica");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Removes the temporary directory after the test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn records(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect()
}

fn trace_debug(value: &str) -> Value {
    json!({
        "kind": "data",
        "value": {"format": "rust_debug", "value": redact_secret_assignments(value)}
    })
}

fn trace_path(path: &Path) -> Value {
    json!({
        "kind": "data",
        "value": {"encoding": "utf8", "value": path.to_str().expect("path sintetico UTF-8")}
    })
}

fn argument(name: &str, content: Value) -> Value {
    json!({"name": name, "content": content})
}

fn assert_completed_span(
    records: &[Value],
    function: &str,
    expected_arguments: Value,
    result_debug: &str,
) -> u64 {
    let entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["parent_call_id"].is_null()
        })
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "una chiamata a {function}");
    let entry = entries[0];
    assert_eq!(entry["component"], "core");
    assert_eq!(
        entry["arguments"], expected_arguments,
        "ingresso di {function}"
    );
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    let exits = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == call_id
        })
        .collect::<Vec<_>>();
    assert_eq!(
        exits.len(),
        1,
        "una uscita correlata per {function}#{call_id}"
    );
    assert_eq!(exits[0]["outcome"], "returned");
    assert!(exits[0]["duration_ms"].as_u64().is_some());
    assert_eq!(
        exits[0]["result"]["value"]["value"], result_debug,
        "risultato serializzato di {function}"
    );
    call_id
}

fn assert_completed_span_result_contains(
    records: &[Value],
    function: &str,
    result_fragment: &str,
) -> u64 {
    let entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["parent_call_id"].is_null()
        })
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "una chiamata a {function}");
    let call_id = entries[0]["call_id"].as_u64().expect("call_id numerico");
    let exits = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == call_id
        })
        .collect::<Vec<_>>();
    assert_eq!(
        exits.len(),
        1,
        "una uscita correlata per {function}#{call_id}"
    );
    assert_eq!(exits[0]["outcome"], "returned");
    assert!(exits[0]["duration_ms"].as_u64().is_some());
    assert!(
        exits[0]["result"]["value"]["value"]
            .as_str()
            .is_some_and(|result| result.contains(result_fragment)),
        "risultato Trace di {function} contiene {result_fragment:?}: {}",
        exits[0]["result"]
    );
    call_id
}

#[test]
fn trace_covers_discovery_rule_loading_decisions_and_materialized_output() {
    let directory = TestDirectory::new();
    let rules_path = directory.path().join("parameter-rules.toml");
    fs::write(
        &rules_path,
        r#"
[parameters.hemoglobin]
display_name = "Hemoglobin"
term = "hemoglobin"
version = 1
value_type = "scalar"
number_formats = ["decimal-point"]
unit_policy = "required"
enabled = true
units = ["g/dL"]
canonical_unit = "g/dL"
minimum = 0
maximum = 30
"#,
    )
    .expect("regole sintetiche");

    let document = DocumentRecord {
        document_id: "synthetic-doc".to_owned(),
        patient_id: "synthetic-person".to_owned(),
        path: PathBuf::from("/synthetic/lab.txt"),
        title: "Synthetic lab report".to_owned(),
        category: "laboratory".to_owned(),
        kind: "text".to_owned(),
        sha256: "synthetic-digest".to_owned(),
        date: Some("2026-11-01".to_owned()),
        series: None,
        tags: vec!["laboratory".to_owned()],
        origin: "source".to_owned(),
        container_id: None,
        internal_path: None,
    };
    let documents = [document];
    let extractions = [ExtractedText {
        document_id: "synthetic-doc".to_owned(),
        text: "Password = synthetic-parameter-pipeline-secret\nHb: 13.7 g/dL\n".to_owned(),
        warnings: Vec::new(),
        page_spans: Vec::new(),
    }];
    let settings = DiscoverySettings {
        min_occurrences: 1,
        min_distinct_documents: 1,
        min_distinct_dates: 1,
        ..DiscoverySettings::default()
    };
    let mut dictionary = SearchDictionary::default();
    dictionary
        .terms
        .insert("hemoglobin".to_owned(), vec!["Hb".to_owned()]);

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let (discovery, rules, decisions, build) = session.scoped(|| {
        let discovery = discover_candidates(&documents, &extractions, None, &settings, None)
            .expect("scoperta sintetica");
        let rules = load_parameter_rules(&rules_path, &dictionary).expect("regole valide");
        let decisions = evaluate_parameter_candidates(&discovery.candidates, &rules.rules);
        let build = build_parameter_slices(&discovery.candidates, &rules);
        (discovery, rules, decisions, build)
    });
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    assert_eq!(discovery.candidates.len(), 1);
    assert_eq!(discovery.candidates[0].normalized_label, "hb");
    assert_eq!(decisions.len(), 1);
    assert!(decisions[0].accepted);
    assert_eq!(build.decisions, decisions);
    assert_eq!(build.points.len(), 1);
    assert_eq!(build.points[0].numeric_value, Some(13.7));
    assert_eq!(build.series.len(), 1);

    let trace_records = records(&log_path);
    assert!(
        discovery.candidates[0]
            .context
            .contains("synthetic-parameter-pipeline-secret")
    );
    assert_completed_span_result_contains(
        &trace_records,
        "parameter_slices::discover_candidates",
        "Password = [secret_omitted][context_may_be_omitted]",
    );
    for (function, arguments, result) in [
        (
            "parameter_rules::load_parameter_rules",
            json!([
                argument("path", trace_path(&rules_path)),
                argument("dictionary", trace_debug(&format!("{dictionary:#?}"))),
            ]),
            format!("{:#?}", Ok::<_, OperationError>(rules.clone())),
        ),
        (
            "parameter_rules::evaluate_parameter_candidates",
            json!([
                argument(
                    "candidates",
                    trace_debug(&format!("{:#?}", discovery.candidates))
                ),
                argument("rules", trace_debug(&format!("{:#?}", rules.rules))),
            ]),
            format!("{decisions:#?}"),
        ),
        (
            "parameter_rules::build_parameter_slices",
            json!([
                argument(
                    "candidates",
                    trace_debug(&format!("{:#?}", discovery.candidates))
                ),
                argument("rules", trace_debug(&format!("{rules:#?}"))),
            ]),
            format!("{build:#?}"),
        ),
    ] {
        assert_completed_span(&trace_records, function, arguments, &result);
    }

    let entries = trace_records
        .iter()
        .filter(|record| record["type"] == "function_enter")
        .collect::<Vec<_>>();
    let exits = trace_records
        .iter()
        .filter(|record| record["type"] == "function_exit")
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), exits.len(), "ogni span osservata termina");
    for entry in entries {
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        assert_eq!(
            exits
                .iter()
                .filter(|exit| exit["call_id"] == call_id)
                .count(),
            1,
            "una chiusura per call_id {call_id}"
        );
    }
    let trace_text = fs::read_to_string(log_path).expect("log Trace leggibile");
    assert!(trace_text.contains("secret_omitted"));
    assert!(!trace_text.contains("synthetic-parameter-pipeline-secret"));
}

#[test]
fn trace_records_parameter_configuration_validation_errors_without_secret_values() {
    let directory = TestDirectory::new();
    let rules_path = directory.path().join("invalid-parameter-rules.toml");
    fs::write(
        &rules_path,
        "api_key = \"synthetic-parameter-config-secret\"\n",
    )
    .expect("configurazione sintetica");
    let dictionary = SearchDictionary::default();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let error = session
        .scoped(|| load_parameter_rules(&rules_path, &dictionary))
        .expect_err("chiave sconosciuta rifiutata");
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let trace_text = fs::read_to_string(&log_path).expect("log Trace leggibile");
    assert!(trace_text.contains("parameter_rules::load_parameter_rules"));
    assert!(trace_text.contains("parameter_rules::reject_unknown"));
    assert!(trace_text.contains("secret_omitted"));
    assert!(!trace_text.contains("synthetic-parameter-config-secret"));
    let parsed = records(&log_path);
    let entry = parsed
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "parameter_rules::load_parameter_rules"
        })
        .expect("ingresso loader registrato");
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    let exit = parsed
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "parameter_rules::load_parameter_rules"
                && record["call_id"] == call_id
        })
        .expect("uscita loader correlata");
    assert_eq!(exit["outcome"], "returned");
    assert_eq!(exit["result"]["value"]["state"], "error");
    assert_eq!(exit["result"]["value"]["code"], error.code().as_str());
    assert_eq!(
        exit["result"]["value"]["message"],
        error.trace_message_projection().to_json()
    );
}
