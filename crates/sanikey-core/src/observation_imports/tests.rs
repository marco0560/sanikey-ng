//! Fixture sintetiche per importazione e aggiornamento delle osservazioni.

use super::{
    Cell, ObservationImportLayout, current_observation_import_layout,
    ensure_observation_imports_current, import_observations, is_python_import_output_candidate,
    sha256, slug, validate_import_draft, validate_import_draft_for_apply,
};
use crate::logging::{Component, Level, Session};
use crate::metadata::{load_curated_metadata, load_curated_metadata_with_current_imports};
use serde_json::{Value as JsonValue, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use toml::{Table, Value as TomlValue};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

/// Gestisce le directory metadata e documenti create dalle fixture.
impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "sanikey-observation-import-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("directory test");
        Self(path)
    }

    fn roots(&self) -> (PathBuf, PathBuf) {
        let metadata = self.0.join("metadata");
        let documents = self.0.join("documents");
        fs::create_dir_all(&metadata).expect("directory metadata");
        fs::create_dir_all(&documents).expect("directory documenti");
        (metadata, documents)
    }
}

/// Rimuove le directory sintetiche dopo i test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn setup(csv: &str, manifest: &str) -> (TestDirectory, PathBuf, PathBuf) {
    let directory = TestDirectory::new();
    let (metadata, documents) = directory.roots();
    fs::write(documents.join("input.csv"), csv).expect("CSV sintetico");
    fs::write(metadata.join("observation_imports.toml"), manifest).expect("manifest sintetico");
    (directory, metadata, documents)
}

#[test]
fn series_slug_matches_python_invalid_run_replacement() {
    assert_eq!(slug("peso / / manuale"), "peso-manuale");
    assert_eq!(slug("///"), "osservazione");
}

#[test]
fn numeric_cell_text_uses_python_float_display_thresholds() {
    assert_eq!(super::python_float_text(70.0, None, None), "70.0");
    assert_eq!(super::python_float_text(0.0001, None, None), "0.0001");
    assert_eq!(super::python_float_text(0.00001, None, None), "1e-05");
    assert_eq!(
        super::python_float_text(1e15, None, None),
        "1000000000000000.0"
    );
    assert_eq!(super::python_float_text(1e16, None, None), "1e+16");
    assert_eq!(super::python_float_text(f64::NAN, None, None), "nan");
    assert_eq!(super::python_float_text(f64::INFINITY, None, None), "inf");
}

fn write_python_observation_outputs(
    metadata: &Path,
    documents: &Path,
    point_value: f64,
    manifest_hash_override: Option<&str>,
) {
    let manifest = fs::read(metadata.join("observation_imports.toml")).unwrap();
    let source = fs::read(documents.join("input.csv")).unwrap();
    let manifest_hash = manifest_hash_override
        .map(str::to_owned)
        .unwrap_or_else(|| sha256(&manifest));
    let observations = metadata.join("observations");
    fs::create_dir_all(&observations).expect("directory output baseline");
    fs::write(
        observations.join("series.toml"),
        "[[series]]\nid = \"peso\"\nname = \"Peso\"\nvalue_type = \"numeric\"\nwarn_duplicate_same_day = true\nunit = \"kg\"\n",
    )
    .expect("serie nel formato baseline");
    fs::write(
        observations.join("peso.toml"),
        format!(
            "[[point]]\nid = \"peso-2026-01-02-1-1-2\"\nseries_id = \"peso\"\nobservation_date = \"2026-01-02\"\nsource_type = \"spreadsheet\"\nsource_reference = \"input.csv\"\nnumeric_value = {point_value}\n"
        ),
    )
    .expect("punti nel formato baseline per serie");
    fs::write(
        observations.join("import_state.toml"),
        format!(
            "manifest_hash = \"{manifest_hash}\"\n\n[source_hashes]\n\"input.csv\" = \"{}\"\n",
            sha256(&source)
        ),
    )
    .expect("stato nel formato baseline");
}

fn traced<R>(operation: impl FnOnce() -> R) -> (R, String, Vec<JsonValue>) {
    let directory = TestDirectory::new();
    let log_directory = directory.0.join("trace");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let result = session.scoped(operation);
    session.finish(Component::Core).expect("chiusura Trace");
    let contents = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = contents
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
        .collect();
    (result, contents, records)
}

fn function_span<'a>(records: &'a [JsonValue], function: &str) -> (&'a JsonValue, &'a JsonValue) {
    let enters: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(enters.len(), 1, "ingresso univoco di {function}");
    let enter = enters[0];
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"] == enter["call_id"]
        })
        .collect();
    assert_eq!(exits.len(), 1, "uscita correlata di {function}");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    (enter, exit)
}

fn assert_any_function_span(records: &[JsonValue], function: &str) {
    let enter = records
        .iter()
        .find(|record| record["type"] == "function_enter" && record["function"] == function)
        .unwrap_or_else(|| panic!("ingresso Trace assente: {function}"));
    let exit = records.iter().find(|record| {
        record["type"] == "function_exit"
            && record["function"] == function
            && record["call_id"] == enter["call_id"]
    });
    assert!(exit.is_some(), "uscita Trace correlata assente: {function}");
}

fn expected_data(value: JsonValue) -> JsonValue {
    json!({"kind":"data", "value":value})
}

fn expected_text(value: &str) -> JsonValue {
    expected_data(json!({
        "format":"text_redacted_known_secret_assignments",
        "value":value
    }))
}

fn expected_omission(reason: &str) -> JsonValue {
    expected_data(json!([
        expected_argument("state", expected_data(json!("omitted"))),
        expected_argument("reason", expected_data(json!(reason)))
    ]))
}

fn expected_argument(name: &str, content: JsonValue) -> JsonValue {
    json!({"name":name, "content":content})
}

fn assert_span(records: &[JsonValue], function: &str, arguments: JsonValue, result: JsonValue) {
    let (enter, exit) = function_span(records, function);
    assert_eq!(enter["arguments"], arguments);
    assert_eq!(exit["result"], result);
}

#[test]
fn imports_normalized_points_without_overwriting_curated_metadata() {
    let (directory, metadata, documents) = setup(
        "Data,Peso,Note\n2026-01-02,70.5,prima misura\n",
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\nnote='Note'\n",
    );
    fs::create_dir_all(metadata.join("observations")).expect("directory osservazioni curate");
    fs::write(
        metadata.join("observations/series.toml"),
        "curated = true\n",
    )
    .expect("metadati curati sintetici");

    let imported = import_observations(&metadata, &documents).expect("importazione riuscita");

    assert_eq!(imported.series[0].name, "Peso");
    assert_eq!(imported.points.len(), 1);
    assert_eq!(imported.points[0].numeric_value, Some(70.5));
    assert_eq!(imported.points[0].note.as_deref(), Some("prima misura"));
    assert_eq!(imported.points[0].source_kind, "observation-import");
    assert_eq!(
        fs::read_to_string(metadata.join("observations/series.toml")).unwrap(),
        "curated = true\n"
    );
    ensure_observation_imports_current(&metadata, &documents).expect("output aggiornato");
    let saved: toml::Value = toml::from_str(
        &fs::read_to_string(metadata.join("observations/imported/points.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["point"][0]["numeric_value"].as_float(), Some(70.5));
    let loaded = load_curated_metadata_with_current_imports(&metadata, &documents)
        .expect("loader include l'importazione Rust");
    assert_eq!(loaded.observation_series.len(), 1);
    assert_eq!(loaded.observation_points.len(), 1);
    drop(directory);
}

#[test]
fn manifest_candidate_validation_reads_sources_without_writing_outputs() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    let candidate = manifest.replace("name='Peso'", "name='Peso aggiornato'");

    validate_import_draft(
        &metadata,
        &documents,
        &metadata.join("observation_imports.toml"),
        &candidate,
    )
    .expect("manifest candidato con fonte valida");
    validate_import_draft_for_apply(
        &metadata,
        &documents,
        &metadata.join("observation_imports.toml"),
        &candidate,
    )
    .expect("verifica completa senza scrittura");

    assert!(!metadata.join("observations/imported").exists());
    assert_eq!(
        fs::read_to_string(metadata.join("observation_imports.toml")).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read_dir(&documents).unwrap().count(),
        1,
        "la validazione non crea artefatti nella directory delle fonti"
    );

    let invalid = candidate.replace("series_id='peso'", "series_id='missing'");
    assert!(
        validate_import_draft(
            &metadata,
            &documents,
            &metadata.join("observation_imports.toml"),
            &invalid,
        )
        .is_err()
    );
    assert!(!metadata.join("observations/imported").exists());
    drop(directory);
}

#[test]
fn manifest_candidate_rejects_series_incompatible_with_curated_series() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    fs::create_dir_all(metadata.join("observations")).expect("directory osservazioni");
    fs::write(
        metadata.join("observations/series.toml"),
        "[[series]]\nid='peso'\nname='Peso curato'\nvalue_type='text'\nunit='kg'\n",
    )
    .expect("serie curata sintetica incompatibile");

    assert!(
        validate_import_draft(
            &metadata,
            &documents,
            &metadata.join("observation_imports.toml"),
            manifest
        )
        .is_err()
    );
    assert!(!metadata.join("observations/imported").exists());
    drop(directory);
}

#[test]
fn live_manifest_validation_skips_source_rows_but_apply_validation_reads_them() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\ndate_policy='exact'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\nnot-a-date,70.5\n", manifest);
    let manifest_path = metadata.join("observation_imports.toml");

    validate_import_draft(&metadata, &documents, &manifest_path, manifest)
        .expect("validazione live del solo schema sorgente");
    assert!(
        validate_import_draft_for_apply(&metadata, &documents, &manifest_path, manifest).is_err()
    );
    assert!(!metadata.join("observations/imported").exists());
    drop(directory);
}

#[test]
fn malformed_candidate_trace_omits_unclassified_private_text() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    let private_text = "Patient Falcon-Delta must never appear in traces";
    let candidate = format!("{private_text}\nunclosed = \"");
    let (result, trace, records) = traced(|| {
        validate_import_draft(
            &metadata,
            &documents,
            &metadata.join("observation_imports.toml"),
            &candidate,
        )
    });

    assert!(result.is_err());
    assert!(!trace.contains(private_text));
    assert_any_function_span(&records, "observation_imports::validate_import_draft");
    assert_any_function_span(&records, "observation_imports::validate_import_draft_mode");
    drop(directory);
}

#[test]
fn state_candidate_checks_manifest_and_source_hashes_without_replacing_active_state() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    import_observations(&metadata, &documents).expect("output sintetico");
    let state_path = metadata.join("observations/imported/import_state.toml");
    let active = fs::read_to_string(&state_path).expect("stato attivo");

    validate_import_draft_for_apply(&metadata, &documents, &state_path, &active)
        .expect("stato candidato aggiornato");
    let stale = active.replace(&sha256(manifest.as_bytes()), &"0".repeat(64));
    assert!(validate_import_draft_for_apply(&metadata, &documents, &state_path, &stale).is_err());
    assert_eq!(fs::read_to_string(&state_path).unwrap(), active);
    drop(directory);
}

#[test]
fn generated_points_candidate_allows_valid_edits_and_rejects_bad_references_without_writes() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    import_observations(&metadata, &documents).expect("output sintetico");
    let points_path = metadata.join("observations/imported/points.toml");
    let active = fs::read_to_string(&points_path).expect("punti attivi");
    let edited = active.replace("numeric_value = 70.5", "numeric_value = 71.5");
    assert_ne!(
        edited, active,
        "la fixture deve contenere il valore previsto"
    );

    validate_import_draft_for_apply(&metadata, &documents, &points_path, &edited)
        .expect("punto modificato con schema e serie validi");
    let invalid = edited.replace("series_id = \"peso\"", "series_id = \"missing\"");
    assert!(
        validate_import_draft_for_apply(&metadata, &documents, &points_path, &invalid).is_err()
    );
    assert_eq!(fs::read_to_string(&points_path).unwrap(), active);

    let series_path = metadata.join("observations/imported/series.toml");
    let active_series = fs::read_to_string(&series_path).expect("serie attive");
    let edited_series = active_series.replace("name = \"Peso\"", "name = \"Peso personale\"");
    assert_ne!(edited_series, active_series);
    validate_import_draft_for_apply(&metadata, &documents, &series_path, &edited_series)
        .expect("serie importata modificata con riferimenti validi");
    assert_eq!(fs::read_to_string(&series_path).unwrap(), active_series);
    drop(directory);
}

#[test]
fn imported_candidates_allow_compatible_curated_series_and_identical_curated_points() {
    let manifest = "[[series]]\nid='peso'\nname='Peso importato'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    fs::create_dir_all(metadata.join("observations")).expect("directory osservazioni");
    fs::write(
        metadata.join("observations/series.toml"),
        "[[series]]\nid='peso'\nname='Peso curato'\nvalue_type='numeric'\nunit='KG'\n",
    )
    .expect("serie curata compatibile");
    import_observations(&metadata, &documents).expect("output Rust sintetico");
    let imported_points = metadata.join("observations/imported/points.toml");
    let point_text = fs::read_to_string(&imported_points).expect("punti importati");
    fs::write(metadata.join("observations/peso.toml"), &point_text)
        .expect("punto curato identico all'importazione");

    validate_import_draft_for_apply(&metadata, &documents, &imported_points, &point_text)
        .expect("serie compatibili e punto importato identico accettati");
    let conflict = point_text.replace("numeric_value = 70.5", "numeric_value = 71.5");
    assert!(
        validate_import_draft_for_apply(&metadata, &documents, &imported_points, &conflict)
            .is_err()
    );
    drop(directory);
}

#[test]
fn candidate_validation_accepts_identical_coexisting_python_and_rust_layouts() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&metadata, &documents, 70.5, None);
    import_observations(&metadata, &documents).expect("output Rust equivalente");
    assert_eq!(
        current_observation_import_layout(&metadata, &documents).expect("layout equivalenti"),
        Some(ObservationImportLayout::PythonBaseline)
    );

    let rust_state = metadata.join("observations/imported/import_state.toml");
    let state_text = fs::read_to_string(&rust_state).expect("stato Rust");
    validate_import_draft_for_apply(&metadata, &documents, &rust_state, &state_text)
        .expect("stato Rust con layout equivalenti");
    let rust_points = metadata.join("observations/imported/points.toml");
    let points_text = fs::read_to_string(&rust_points).expect("punti Rust");
    validate_import_draft_for_apply(&metadata, &documents, &rust_points, &points_text)
        .expect("punti Rust con layout equivalenti");
    drop(directory);
}

#[test]
fn full_import_candidate_must_match_coexisting_layouts_and_can_reconcile_without_writes() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    import_observations(&metadata, &documents).expect("output Rust sintetico");
    write_python_observation_outputs(&metadata, &documents, 70.5, None);

    let imported_series = metadata.join("observations/imported/series.toml");
    let python_series_path = metadata.join("observations/series.toml");
    let rust_before = fs::read(&imported_series).expect("serie Rust attiva");
    let python_series = fs::read_to_string(&python_series_path).expect("serie Python attiva");
    let private_marker = "SYNTHETIC-COEXISTING-IMPORT-PRIVATE";
    let divergent = rust_before
        .windows(b"name = \"Peso\"".len())
        .position(|window| window == b"name = \"Peso\"")
        .map(|index| {
            let mut candidate = String::from_utf8(rust_before.clone()).expect("serie Rust UTF-8");
            candidate.replace_range(
                index..index + b"name = \"Peso\"".len(),
                "name = \"Peso Rust\"",
            );
            candidate.insert_str(
                candidate.find("\nunit =").expect("unità della serie") + 1,
                &format!("api_key = \"{private_marker}\"\n"),
            );
            candidate
        })
        .expect("nome sintetico nella serie Rust");
    assert!(
        validate_import_draft_for_apply(&metadata, &documents, &imported_series, &divergent)
            .is_err(),
        "una bozza Rust divergente deve essere rifiutata dal validator pubblico"
    );
    let (_, trace, _) = traced(|| {
        validate_import_draft_for_apply(&metadata, &documents, &imported_series, &divergent)
    });
    assert!(
        !trace.contains(private_marker),
        "Trace deve redigere chiavi segrete nel candidato respinto"
    );

    validate_import_draft_for_apply(&metadata, &documents, &imported_series, &python_series)
        .expect("il candidato che riallinea il layout deve essere accettato");
    assert_eq!(fs::read(&imported_series).unwrap(), rust_before);
    assert_eq!(
        fs::read_to_string(&python_series_path).unwrap(),
        python_series
    );
    drop(directory);
}

#[test]
fn legacy_generated_point_candidate_uses_the_python_layout_without_writes() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&metadata, &documents, 70.5, None);
    let point_path = metadata.join("observations/peso.toml");
    let active = fs::read_to_string(&point_path).expect("punto Python attivo");
    let edited = active.replace("numeric_value = 70.5", "numeric_value = 71.5");

    validate_import_draft_for_apply(&metadata, &documents, &point_path, &edited)
        .expect("output baseline modificato con schema valido");
    assert_eq!(fs::read_to_string(&point_path).unwrap(), active);
    assert!(!metadata.join("observations/imported").exists());
    drop(directory);
}

#[test]
fn python_output_candidate_requires_python_state_and_manifest_slug() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    let observations = metadata.join("observations");
    fs::create_dir_all(&observations).expect("directory osservazioni sintetica");
    let series = observations.join("series.toml");
    let point = observations.join("peso.toml");
    let curated = observations.join("manual.toml");
    assert!(!is_python_import_output_candidate(&metadata, &series).unwrap());

    write_python_observation_outputs(&metadata, &documents, 70.5, None);

    assert!(is_python_import_output_candidate(&metadata, &series).unwrap());
    assert!(is_python_import_output_candidate(&metadata, &point).unwrap());
    assert!(!is_python_import_output_candidate(&metadata, &curated).unwrap());
    assert!(
        !is_python_import_output_candidate(
            &metadata,
            &metadata.join("observations/imported/points.toml")
        )
        .unwrap()
    );
    drop(directory);
}

#[test]
fn unrelated_curated_candidate_ignores_malformed_python_state() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, metadata, _documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    let observations = metadata.join("observations");
    fs::create_dir_all(&observations).expect("directory osservazioni sintetica");
    fs::write(observations.join("import_state.toml"), "not = [valid").expect("stato malformato");

    assert!(
        !is_python_import_output_candidate(&metadata, &observations.join("manual.toml"))
            .expect("file curato non collegato al manifest")
    );
    assert!(is_python_import_output_candidate(&metadata, &observations.join("peso.toml")).is_err());
    assert!(
        is_python_import_output_candidate(&metadata, &observations.join("series.toml")).is_err()
    );
    drop(directory);
}

#[test]
fn accepts_baseline_python_outputs_and_loads_their_series_and_points() {
    let (directory, metadata, documents) = setup(
        "Data,Peso\n2026-01-02,70.5\n",
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
    );
    write_python_observation_outputs(&metadata, &documents, 70.5, None);

    ensure_observation_imports_current(&metadata, &documents)
        .expect("output baseline aggiornato accettato");
    let loaded = load_curated_metadata(&metadata).expect("metadati baseline caricati");

    assert_eq!(loaded.observation_series.len(), 1);
    assert_eq!(loaded.observation_series[0].id, "peso");
    assert_eq!(loaded.observation_points.len(), 1);
    assert_eq!(loaded.observation_points[0].series_id, "peso");
    assert_eq!(loaded.observation_points[0].source_type, "spreadsheet");
    assert_eq!(loaded.observation_points[0].numeric_value, Some(70.5));

    fs::write(documents.join("input.csv"), "Data,Peso\n2026-01-02,71.0\n")
        .expect("modifica sintetica della fonte");
    let stale = ensure_observation_imports_current(&metadata, &documents)
        .expect_err("una fonte cambiata rende obsoleto l'output baseline");
    assert_eq!(stale.code(), crate::operation::ErrorCode::Configuration);
    assert_eq!(
        load_curated_metadata(&metadata)
            .expect("il preflight legacy non impone freschezza per un singolo layout")
            .observation_points[0]
            .numeric_value,
        Some(70.5)
    );
    drop(directory);
}

#[test]
fn current_layout_traces_source_directory_and_events_hide_private_paths() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (directory, initial_metadata, initial_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    let metadata = directory.0.join("PRIVATE-SYNTHETIC-METADATA-ROOT");
    let documents = directory.0.join("PRIVATE-SYNTHETIC-SOURCE-DOCUMENTS");
    fs::rename(&initial_metadata, &metadata).expect("rinomina metadata sintetici");
    fs::rename(&initial_documents, &documents).expect("rinomina documenti sintetici");
    import_observations(&metadata, &documents).expect("importazione sintetica");

    let (layout, _trace_log, records) =
        traced(|| current_observation_import_layout(&metadata, &documents));
    assert_eq!(
        layout.expect("layout corrente sintetico"),
        Some(ObservationImportLayout::RustIsolated)
    );
    let (enter, exit) = function_span(
        &records,
        "observation_imports::current_observation_import_layout",
    );
    assert_eq!(
        enter["arguments"],
        json!([
            expected_argument(
                "metadata_dir",
                expected_data(json!({
                    "encoding": "utf8",
                    "value": metadata.to_string_lossy().to_string()
                }))
            ),
            expected_argument(
                "source_documents_dir",
                expected_data(json!({
                    "encoding": "utf8",
                    "value": documents.to_string_lossy().to_string()
                }))
            )
        ])
    );
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());

    let event_log_directory = directory.0.join("events");
    let (session, log_path) = Session::create_in_directory_with_level(
        &event_log_directory,
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    assert_eq!(
        session
            .scoped(|| current_observation_import_layout(&metadata, &documents))
            .expect("layout corrente nella sessione Events"),
        Some(ObservationImportLayout::RustIsolated)
    );
    drop(session);

    let event_log = fs::read_to_string(log_path).expect("log Events sintetico");
    assert!(!event_log.contains(&metadata.to_string_lossy().to_string()));
    assert!(!event_log.contains(&documents.to_string_lossy().to_string()));
    assert!(!event_log.contains("PRIVATE-SYNTHETIC-METADATA-ROOT"));
    assert!(!event_log.contains("PRIVATE-SYNTHETIC-SOURCE-DOCUMENTS"));
}

#[test]
fn selects_the_current_layout_when_python_and_rust_outputs_coexist() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";

    let (_python_stale_dir, rust_metadata, rust_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&rust_metadata, &rust_documents, 88.5, Some("stale"));
    import_observations(&rust_metadata, &rust_documents).expect("output Rust aggiornato");
    let ambiguous = current_observation_import_layout(&rust_metadata, &rust_documents)
        .expect_err("output Python obsoleto potenzialmente curato");
    assert!(
        ambiguous
            .message()
            .contains("rieseguire l'importazione Rust")
    );
    assert!(
        ambiguous
            .message()
            .contains("questo controllo non modifica i file")
    );
    assert!(
        ambiguous
            .message()
            .contains("confrontare per serie id, nome")
    );
    assert!(ambiguous.message().contains("voce per voce"));
    assert!(
        ambiguous
            .message()
            .contains("fermarsi senza toccare il file")
    );
    assert!(
        ambiguous
            .message()
            .contains("ripristinare il manifest e le fonti")
    );
    let python_value: toml::Value =
        toml::from_str(&fs::read_to_string(rust_metadata.join("observations/peso.toml")).unwrap())
            .unwrap();
    assert_eq!(
        python_value["point"][0]["numeric_value"].as_float(),
        Some(88.5)
    );
    let rust_value: toml::Value = toml::from_str(
        &fs::read_to_string(rust_metadata.join("observations/imported/points.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        rust_value["point"][0]["numeric_value"].as_float(),
        Some(70.5)
    );

    let (_rust_stale_dir, python_metadata, python_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    import_observations(&python_metadata, &python_documents).expect("output Rust iniziale");
    fs::write(
        python_documents.join("input.csv"),
        "Data,Peso\n2026-01-02,71.5\n",
    )
    .expect("aggiornamento sintetico fonte");
    write_python_observation_outputs(&python_metadata, &python_documents, 72.5, None);
    assert!(
        load_curated_metadata(&python_metadata)
            .expect_err("validate-config deve rifiutare output Python e Rust divergenti")
            .message()
            .contains("divergenti")
    );
    assert_eq!(
        current_observation_import_layout(&python_metadata, &python_documents)
            .expect("selezione layout")
            .expect("layout presente"),
        ObservationImportLayout::PythonBaseline,
        "layout Python aggiornato prevale sul Rust obsoleto"
    );
    let python_loaded =
        load_curated_metadata_with_current_imports(&python_metadata, &python_documents)
            .expect("loader usa layout Python selezionato");
    assert_eq!(python_loaded.observation_points.len(), 1);
    assert_eq!(
        python_loaded.observation_points[0].numeric_value,
        Some(72.5)
    );
}

#[test]
fn current_python_and_rust_outputs_must_be_equivalent_before_selecting_python() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";

    let (_same_dir, same_metadata, same_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&same_metadata, &same_documents, 70.5, None);
    import_observations(&same_metadata, &same_documents).expect("output Rust aggiornato");
    assert_eq!(
        current_observation_import_layout(&same_metadata, &same_documents)
            .expect("confronto output aggiornati"),
        Some(ObservationImportLayout::PythonBaseline),
        "output equivalenti mantengono il layout baseline"
    );

    let (_different_dir, different_metadata, different_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&different_metadata, &different_documents, 88.5, None);
    import_observations(&different_metadata, &different_documents).expect("output Rust aggiornato");
    let python_output_before = fs::read(different_metadata.join("observations/peso.toml"))
        .expect("output Python prima del confronto");
    let rust_output_before = fs::read(different_metadata.join("observations/imported/points.toml"))
        .expect("output Rust prima del confronto");

    let error = current_observation_import_layout(&different_metadata, &different_documents)
        .expect_err("output aggiornati divergenti non vanno scelti silenziosamente");
    assert!(error.message().contains("Python e Rust"));
    assert!(
        error
            .message()
            .contains("questo controllo non modifica i file")
    );
    assert!(error.message().contains("confrontare per serie id, nome"));
    assert!(error.message().contains("observations/imported"));
    assert!(error.message().contains("backup privato"));
    assert!(error.message().contains("voce per voce"));
    assert!(error.message().contains("fermarsi senza toccare il file"));
    assert!(
        different_metadata
            .join("observations/import_state.toml")
            .is_file()
    );
    assert!(
        different_metadata
            .join("observations/imported/import_state.toml")
            .is_file()
    );
    let validation_error = load_curated_metadata(&different_metadata)
        .expect_err("validatore legacy deve rilevare il conflitto");
    assert!(validation_error.message().contains("divergenti"));
    assert!(
        validation_error
            .message()
            .contains("backup privato di observations")
    );
    assert!(
        validation_error
            .message()
            .contains("caricamento dei metadati, anche per la revisione AIFA")
    );
    assert!(validation_error.message().contains("voce per voce"));
    assert!(
        validation_error
            .message()
            .contains("fermarsi senza toccare il file")
    );
    assert_eq!(
        fs::read(different_metadata.join("observations/peso.toml")).unwrap(),
        python_output_before,
        "il confronto non modifica l'output Python"
    );
    assert_eq!(
        fs::read(different_metadata.join("observations/imported/points.toml")).unwrap(),
        rust_output_before,
        "il confronto non modifica l'output Rust"
    );
}

#[test]
fn current_python_and_rust_series_metadata_divergence_is_not_hidden_by_merge() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (_directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&metadata, &documents, 70.5, None);
    import_observations(&metadata, &documents).expect("output Rust aggiornato");

    let rust_series_path = metadata.join("observations/imported/series.toml");
    let rust_series = fs::read_to_string(&rust_series_path).unwrap();
    let divergent_rust_series = rust_series
        .replace("name = \"Peso\"", "name = \"Peso Rust\"")
        .replace(
            "value_type = \"numeric\"",
            "value_type = \"numeric\"\ndescription = \"Descrizione Rust\"",
        );
    fs::write(&rust_series_path, divergent_rust_series).unwrap();
    let rust_series_before = fs::read(&rust_series_path).unwrap();

    let error = current_observation_import_layout(&metadata, &documents)
        .expect_err("nome e descrizione divergenti devono essere segnalati");
    assert!(error.message().contains("Python e Rust"));
    assert_eq!(fs::read(&rust_series_path).unwrap(), rust_series_before);
}

#[test]
fn imported_observations_without_the_manifest_block_build_metadata_loading() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (_directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
    write_python_observation_outputs(&metadata, &documents, 70.5, None);
    import_observations(&metadata, &documents).expect("output Rust aggiornato");
    let rust_points_path = metadata.join("observations/imported/points.toml");
    let rust_points_before = fs::read(&rust_points_path).unwrap();
    fs::remove_file(metadata.join("observation_imports.toml")).unwrap();

    let import_error = ensure_observation_imports_current(&metadata, &documents)
        .expect_err("l'importazione senza manifest deve bloccare il build");
    assert!(import_error.message().contains("manifest assente"));
    let metadata_error = load_curated_metadata_with_current_imports(&metadata, &documents)
        .expect_err("preflight build non deve ignorare gli artefatti importati");
    assert!(metadata_error.message().contains("manifest assente"));
    assert_eq!(fs::read(rust_points_path).unwrap(), rust_points_before);
}

#[test]
fn rust_imports_merge_with_curated_observations_without_overwriting_or_duplicates() {
    let (directory, metadata, documents) = setup(
        "Data,Peso\n2026-01-02,70.5\n",
        "[[series]]\nid='peso'\nname='Peso importato'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
    );
    fs::create_dir_all(metadata.join("observations")).expect("directory curata");
    fs::write(
        metadata.join("observations/series.toml"),
        "[[series]]\nid='peso'\nname='Peso curato'\nvalue_type='numeric'\nunit='kg'\nsynonyms=['massa']\n\n[[series]]\nid='frequenza'\nname='Frequenza'\nvalue_type='numeric'\nunit='bpm'\n",
    )
    .expect("serie curate");
    fs::write(
        metadata.join("observations/curated.toml"),
        "[[point]]\nid='curated-point'\nseries_id='frequenza'\nobservation_date='2026-01-01'\nsource_type='manual'\nsource_reference='diario'\nnumeric_value=72.0\n",
    )
    .expect("punto curato");
    import_observations(&metadata, &documents).expect("importazione Rust sintetica");

    let loaded = load_curated_metadata_with_current_imports(&metadata, &documents)
        .expect("serie e punti curati e importati caricati");

    assert_eq!(loaded.observation_series.len(), 2);
    let weight = loaded
        .observation_series
        .iter()
        .find(|series| series.id == "peso")
        .expect("serie peso curata mantenuta");
    assert_eq!(weight.name, "Peso curato");
    assert_eq!(weight.synonyms, ["massa"]);
    assert_eq!(loaded.observation_points.len(), 2);
    assert!(
        loaded
            .observation_points
            .iter()
            .any(|point| point.id == "curated-point")
    );
    assert_eq!(
        loaded
            .observation_points
            .iter()
            .filter(|point| point.series_id == "peso")
            .count(),
        1
    );
    drop(directory);
}

#[test]
fn duplicate_warning_can_be_disabled() {
    let (directory, metadata, documents) = setup(
        "Data,Sistolica,Diastolica\n2026-01-02,120,80\n2026-01-02,125,82\n",
        "[[series]]\nid='pressione'\nname='Pressione'\nvalue_type='blood_pressure'\n\n[[source]]\npath='input.csv'\nseries_id='pressione'\n[source.columns]\ndate='Data'\nsystolic='Sistolica'\ndiastolic='Diastolica'\n",
    );
    let result = import_observations(&metadata, &documents).expect("importazione riuscita");
    assert_eq!(
        result.warnings,
        ["serie pressione: 2 misurazioni nella stessa data 2026-01-02"]
    );
    let manifest = fs::read_to_string(metadata.join("observation_imports.toml"))
        .unwrap()
        .replace(
            "value_type='blood_pressure'",
            "value_type='blood_pressure'\nwarn_duplicate_same_day=false",
        );
    fs::write(metadata.join("observation_imports.toml"), manifest).unwrap();
    let result = import_observations(&metadata, &documents).expect("reimportazione riuscita");
    assert!(result.warnings.is_empty());
    drop(directory);
}

#[test]
fn stale_source_changes_are_rejected() {
    let (_directory, metadata, documents) = setup(
        "Data,INR\n2026-01-02,2.1\n",
        "[[series]]\nid='inr'\nname='INR'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='inr'\n[source.columns]\ndate='Data'\nnumeric_value='INR'\n",
    );
    import_observations(&metadata, &documents).expect("importazione riuscita");
    fs::write(documents.join("input.csv"), "Data,INR\n2026-01-02,2.4\n").unwrap();
    assert!(
        ensure_observation_imports_current(&metadata, &documents)
            .unwrap_err()
            .to_string()
            .contains("non aggiornate")
    );
}

#[test]
fn supports_dirty_headers_fill_down_and_notes() {
    let (_directory, metadata, documents) = setup(
        "Titolo diario,,,,\nData,Ora,Sistolica,Diastolica,Frequenza\n2026-01-02,08:00,120,80,60\n,21:00,125,82,64\n",
        "[[series]]\nid='pressione'\nname='Pressione'\nvalue_type='blood_pressure'\nwarn_duplicate_same_day=false\n\n[[source]]\npath='input.csv'\nseries_id='pressione'\nheader_row=2\nfill_down=['date']\n[source.columns]\ndate='Data'\nsystolic='Sistolica'\ndiastolic='Diastolica'\npulse='Frequenza'\nnote='Ora'\n",
    );
    let result = import_observations(&metadata, &documents).expect("importazione riuscita");
    assert_eq!(result.points.len(), 2);
    assert!(
        result
            .points
            .iter()
            .all(|point| point.observation_date == "2026-01-02")
    );
    assert_eq!(result.points[1].note.as_deref(), Some("21:00"));
}

#[test]
fn supports_multiple_extracts_and_approximate_year_dates() {
    let (_directory, metadata, documents) = setup(
        "Anno,Peso,BMI,Evento,Farmaci\n2025,141.2,46.58,dimissione,terapia invariata\n",
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[series]]\nid='bmi'\nname='BMI'\nvalue_type='numeric'\nunit='kg/m2'\n\n[[source]]\npath='input.csv'\n[[source.extract]]\nseries_id='peso'\ndate_policy='year_start'\nnote_columns=['Evento','Farmaci']\n[source.extract.columns]\ndate='Anno'\nnumeric_value='Peso'\n[[source.extract]]\nseries_id='bmi'\ndate_policy='year_start'\nstatic_note='BMI da foglio peso'\n[source.extract.columns]\ndate='Anno'\nnumeric_value='BMI'\n",
    );
    let result = import_observations(&metadata, &documents).expect("importazione riuscita");
    assert_eq!(result.series.len(), 2);
    assert_eq!(result.points.len(), 2);
    assert_eq!(result.points[0].observation_date, "2025-01-01");
    assert!(
        result.points.iter().all(|point| point
            .note
            .as_deref()
            .unwrap()
            .contains("data approssimata"))
    );
}

#[test]
fn parses_compound_blood_pressure_values() {
    let (_directory, metadata, documents) = setup(
        "Data,Misura\n2026-01-02,113/65 54\n",
        "[[series]]\nid='pressione'\nname='Pressione'\nvalue_type='blood_pressure'\n\n[[source]]\npath='input.csv'\nseries_id='pressione'\n[source.columns]\ndate='Data'\n[source.compound_value]\ncolumn='Misura'\npattern='^(?P<systolic>\\d+)/(?P<diastolic>\\d+)\\s+(?P<pulse>\\d+)$'\n",
    );
    let (result, _, records) = traced(|| import_observations(&metadata, &documents));
    let result = result.expect("importazione riuscita");
    assert_eq!(result.points[0].systolic, Some(113.0));
    assert_eq!(result.points[0].diastolic, Some(65.0));
    assert_eq!(result.points[0].pulse, Some(54.0));
    assert_any_function_span(&records, "observation_imports::trace_compound_result");
}

#[test]
fn normalizes_repeating_matrix_with_month_rollover() {
    let (_directory, metadata, documents) = setup(
        ",Domenica 28,lunedi 29,martedi 30,mercoledi 1\nmattino,124/84 67,135/82 67,114/68 60,115/73 75\npomeriggio,106/61 67,104/60 57,108/63 62,111/75 93\n",
        "[[series]]\nid='pressione'\nname='Pressione'\nvalue_type='blood_pressure'\nwarn_duplicate_same_day=false\n\n[[source]]\npath='input.csv'\nlayout='repeating_matrix'\n[source.matrix]\nyear=2008\nstart_month=9\nblock_height=3\ndate_column_start=2\nvalue_rows=['mattino','pomeriggio']\ndate_column='Data'\nvalue_column='Misura'\nlabel_column='Fascia'\n[[source.extract]]\nseries_id='pressione'\nnote_columns=['Fascia']\n[source.extract.columns]\ndate='Data'\n[source.extract.compound_value]\ncolumn='Misura'\npattern='^(?P<systolic>\\d+)/(?P<diastolic>\\d+)\\s+(?P<pulse>\\d+)$'\n",
    );
    let result = import_observations(&metadata, &documents).expect("importazione riuscita");
    assert_eq!(result.points.len(), 8);
    assert_eq!(result.points[0].observation_date, "2008-09-28");
    assert_eq!(result.points[7].observation_date, "2008-10-01");
    assert_eq!(result.points[7].note.as_deref(), Some("pomeriggio"));
}

#[test]
fn supports_xlsx_spreadsheets() {
    let directory = TestDirectory::new();
    let (metadata, documents) = directory.roots();
    write_xlsx(&documents.join("input.xlsx"));
    fs::write(metadata.join("observation_imports.toml"), "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[source]]\npath='input.xlsx'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n").unwrap();
    let result = import_observations(&metadata, &documents).expect("lettura XLSX");
    assert_eq!(result.points[0].observation_date, "2026-01-02");
    assert_eq!(result.points[0].numeric_value, Some(70.5));
}

#[test]
fn xlsx_text_values_match_python_float_and_boolean_rendering() {
    let directory = TestDirectory::new();
    let (metadata, documents) = directory.roots();
    write_xlsx_with_sheets(
        &documents.join("input.xlsx"),
        &[(
            "Data",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Data</t></is></c><c r="B1" t="inlineStr"><is><t>Numero</t></is></c><c r="C1" t="inlineStr"><is><t>Flag</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>2026-02-03</t></is></c><c r="B2"><v>70</v></c><c r="C2" t="b"><v>1</v></c></row></sheetData></worksheet>"#,
        )],
    );
    fs::write(
        metadata.join("observation_imports.toml"),
        "[[series]]\nid='numero'\nname='Numero'\nvalue_type='text'\n[[series]]\nid='flag'\nname='Flag'\nvalue_type='text'\n[[source]]\npath='input.xlsx'\n[[source.extract]]\nseries_id='numero'\n[source.extract.columns]\ndate='Data'\ntext_value='Numero'\n[[source.extract]]\nseries_id='flag'\n[source.extract.columns]\ndate='Data'\ntext_value='Flag'\n",
    )
    .unwrap();

    let result = import_observations(&metadata, &documents).expect("importazione XLSX");

    assert_eq!(result.points.len(), 2);
    assert_eq!(result.points[0].text_value.as_deref(), Some("True"));
    assert_eq!(result.points[1].text_value.as_deref(), Some("70.0"));
}

#[test]
fn csv_text_values_keep_quotes_that_python_csv_keeps_literal() {
    let manifest = "[[series]]\nid='testo'\nname='Testo'\nvalue_type='text'\n[[source]]\npath='input.csv'\nseries_id='testo'\n[source.columns]\ndate='Data'\ntext_value='Valore'\n";
    let (_directory, metadata, documents) = setup("Data,Valore\n2026-02-03,ha\"llo\n", manifest);

    let result = import_observations(&metadata, &documents).expect("importazione CSV");

    assert_eq!(result.points.len(), 1);
    assert_eq!(result.points[0].text_value.as_deref(), Some("ha\"llo"));
}

#[test]
fn xlsx_table_indices_include_leading_empty_rows_and_columns_like_python_baseline() {
    let directory = TestDirectory::new();
    let (_metadata, documents) = directory.roots();
    let workbook_path = documents.join("offset.xlsx");
    write_xlsx_with_sheets(
        &workbook_path,
        &[(
            "Data",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3"><c r="C3" t="inlineStr"><is><t>Data</t></is></c><c r="D3" t="inlineStr"><is><t>Peso</t></is></c></row><row r="4"><c r="C4" t="inlineStr"><is><t>2026-01-02</t></is></c><c r="D4"><v>70.5</v></c></row></sheetData></worksheet>"#,
        )],
    );
    let source = super::SourceSpec {
        path: workbook_path,
        raw_path: "offset.xlsx".to_owned(),
        sheet: Some("Data".to_owned()),
        header_rows: vec![3],
        data_start_row: Some(4),
        fill_down: std::collections::HashSet::new(),
        layout: "table".to_owned(),
        matrix: Table::new(),
        extracts: Vec::new(),
    };

    let rows =
        super::read_source(&source).expect("lettura XLSX con righe e colonne iniziali vuote");
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].get("Data"),
        Some(&super::Cell::Text("2026-01-02".to_owned()))
    );
    assert_eq!(rows[0].get("Peso"), Some(&super::Cell::Number(70.5)));
}

#[test]
fn xlsx_absolute_coordinate_expansion_rejects_coordinate_overflow() {
    let error = super::worksheet_rows_with_absolute_coordinates(
        Some((u32::MAX, u32::MAX)),
        Some((u32::MAX, u32::MAX)),
        vec![vec![super::Cell::Number(1.0)]],
    )
    .expect_err("coordinate che eccedono l'indice rappresentabile devono essere rifiutate");
    assert!(
        error
            .message()
            .contains("indice riga worksheet non rappresentabile")
    );
}

#[test]
fn xlsx_trace_records_the_selected_sheet_and_selection_mode() {
    let directory = TestDirectory::new();
    let (_metadata, documents) = directory.roots();
    let workbook_path = documents.join("two-sheets.xlsx");
    write_xlsx_with_sheets(
        &workbook_path,
        &[
            (
                "Riepilogo",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Marker</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>FIRST_SHEET_ONLY</t></is></c></row></sheetData></worksheet>"#,
            ),
            (
                "Misure",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Marker</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>SECOND_SHEET_ONLY</t></is></c></row></sheetData></worksheet>"#,
            ),
        ],
    );
    let source = |sheet: Option<String>| super::SourceSpec {
        path: workbook_path.clone(),
        raw_path: "two-sheets.xlsx".to_owned(),
        sheet,
        header_rows: vec![1],
        data_start_row: None,
        fill_down: std::collections::HashSet::new(),
        layout: "table".to_owned(),
        matrix: Table::new(),
        extracts: Vec::new(),
    };
    let field = |exit: &JsonValue, name: &str| {
        exit["result"]["value"]
            .as_array()
            .expect("Trace record dei risultati")
            .iter()
            .find(|field| field["name"] == name)
            .unwrap_or_else(|| panic!("campo Trace assente: {name}"))
            .clone()
    };

    let (default_rows, _default_log, default_records) =
        traced(|| super::read_source(&source(None)));
    let default_rows = default_rows.expect("lettura foglio predefinito");
    assert_eq!(
        default_rows[0].get("Marker"),
        Some(&super::Cell::Text("FIRST_SHEET_ONLY".to_owned()))
    );
    let (default_entry, default_exit) =
        function_span(&default_records, "observation_imports::read_source");
    let sheet_argument = default_entry["arguments"]
        .as_array()
        .expect("argomenti read_source")
        .iter()
        .find(|argument| argument["name"] == "sheet")
        .expect("argomento sheet");
    assert_eq!(sheet_argument["content"], expected_text("None"));
    assert_eq!(
        field(default_exit, "selected_sheet")["content"],
        expected_text("Riepilogo")
    );
    assert_eq!(
        field(default_exit, "selection_mode")["content"],
        expected_data(json!("defaulted"))
    );
    let default_result = field(default_exit, "result");
    assert!(default_result.to_string().contains("FIRST_SHEET_ONLY"));
    assert!(!default_result.to_string().contains("SECOND_SHEET_ONLY"));

    let (explicit_rows, _explicit_log, explicit_records) =
        traced(|| super::read_source(&source(Some("Misure".to_owned()))));
    let explicit_rows = explicit_rows.expect("lettura foglio esplicito");
    assert_eq!(
        explicit_rows[0].get("Marker"),
        Some(&super::Cell::Text("SECOND_SHEET_ONLY".to_owned()))
    );
    let (explicit_entry, explicit_exit) =
        function_span(&explicit_records, "observation_imports::read_source");
    let explicit_sheet_argument = explicit_entry["arguments"]
        .as_array()
        .expect("argomenti read_source esplicito")
        .iter()
        .find(|argument| argument["name"] == "sheet")
        .expect("argomento sheet esplicito");
    assert_eq!(
        explicit_sheet_argument["content"],
        expected_text("Some(\"Misure\")")
    );
    assert_eq!(
        field(explicit_exit, "selected_sheet")["content"],
        expected_text("Misure")
    );
    assert_eq!(
        field(explicit_exit, "selection_mode")["content"],
        expected_data(json!("explicit"))
    );

    let csv_path = documents.join("input.csv");
    fs::write(&csv_path, "Marker\nCSV_SHEET_NOT_APPLICABLE\n").expect("CSV sintetico");
    let csv_source = super::SourceSpec {
        path: csv_path,
        raw_path: "input.csv".to_owned(),
        sheet: None,
        header_rows: vec![1],
        data_start_row: None,
        fill_down: std::collections::HashSet::new(),
        layout: "table".to_owned(),
        matrix: Table::new(),
        extracts: Vec::new(),
    };
    let (csv_rows, _csv_log, csv_records) = traced(|| super::read_source(&csv_source));
    assert_eq!(csv_rows.expect("lettura CSV").len(), 1);
    let (_, csv_exit) = function_span(&csv_records, "observation_imports::read_source");
    assert_eq!(field(csv_exit, "selected_sheet")["content"]["kind"], "data");
    assert!(field(csv_exit, "selected_sheet")["content"]["value"].is_null());
    assert_eq!(
        field(csv_exit, "selection_mode")["content"],
        expected_data(json!("not_applicable"))
    );

    let event_log_directory = directory.0.join("events");
    let (events, events_path) = Session::create_in_directory_with_level(
        &event_log_directory,
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let event_rows = events.scoped(|| super::read_source(&source(None)));
    assert!(event_rows.is_ok());
    drop(events);
    let event_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!event_log.contains("function_enter"));
    assert!(!event_log.contains("selected_sheet"));
    assert!(!event_log.contains("Riepilogo"));
}

#[test]
fn trace_records_private_import_content_but_redacts_identified_secrets() {
    let secret = "synthetic-secret-observation-9274";
    let private_note = "nota privata sintetica controllo 4821";
    let static_note = "nota statica sintetica controllo 6154";
    let (directory, metadata, documents) = setup(
        &format!("Data,Peso,Nota,api_key\n2026-01-02,70.5,{private_note},{secret}\n"),
        &format!(
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\napi_key='{secret}'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\nnote_columns=['Nota']\nstatic_note='{static_note}'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\nnote='api_key'\n"
        ),
    );
    let log_directory = directory.0.join("trace-log");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");

    let imported = session
        .scoped(|| import_observations(&metadata, &documents))
        .expect("importazione sintetica");
    let expected_note = format!("{private_note}; {secret}; {static_note}");
    assert_eq!(
        imported.points[0].note.as_deref(),
        Some(expected_note.as_str())
    );
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("record Trace sintetico"))
        .collect::<Vec<JsonValue>>();
    let (entry, exit) = function_span(&records, "observation_imports::import_observations");
    assert!(
        entry["arguments"]
            .to_string()
            .contains("source_documents_dir")
    );
    assert!(
        entry["arguments"]
            .to_string()
            .contains(&documents.to_string_lossy().to_string())
    );
    let mut import_fields = exit["result"]["value"]
        .as_array()
        .expect("proiezione risultato importazione")
        .iter();
    let points = import_fields
        .find(|field| field["name"] == "points")
        .expect("proiezione dati dei punti");
    let point = &points["content"]["value"][0];
    assert!(point.to_string().contains(&imported.points[0].id));
    assert!(point.to_string().contains("70.5"));
    assert!(point.to_string().contains(private_note));
    assert!(point.to_string().contains(static_note));
    assert!(point.to_string().contains("secret_omitted"));
    assert!(!point.to_string().contains(secret));
    let (_, point_exit) = function_span(&records, "observation_imports::points_from_rows");
    let helper_points = point_exit["result"]["value"]
        .as_array()
        .expect("risultato helper points_from_rows")
        .iter()
        .find(|field| field["name"] == "points")
        .expect("proiezione punti helper");
    assert!(helper_points.to_string().contains(private_note));
    assert!(helper_points.to_string().contains(static_note));
    assert!(helper_points.to_string().contains("secret_omitted"));
    assert!(!helper_points.to_string().contains(secret));
    assert!(log.contains(private_note));
    assert!(log.contains("secret_omitted"));
    for function in [
        "observation_imports::csv_cell",
        "observation_imports::headers_from_rows",
        "observation_imports::mapped_value",
        "observation_imports::compound_values",
        "observation_imports::cell_text",
        "observation_imports::array",
        "observation_imports::required_string",
        "observation_imports::write_outputs_inner",
        "observation_imports::atomic_write_inner",
        "observation_imports::trace_operation_result",
        "observation_imports::trace_import_summary",
        "observation_imports::trace_points_result",
        "observation_imports::trace_date_result",
        "observation_imports::trace_number_result",
        "observation_imports::trace_named_toml_value",
        "observation_imports::trace_rows",
        "observation_imports::trace_unmapped_cells_omission",
        "observation_imports::trace_omission",
        "observation_imports::trace_cell",
        "observation_imports::trace_source_value",
        "observation_imports::trace_source_value_classified",
        "observation_imports::trace_contains_secret",
        "observation_imports::trace_imported_point",
        "observation_imports::trace_duplicate_warnings",
        "observation_imports::trace_import_warnings",
    ] {
        assert!(log.contains(function), "missing trace span {function}");
        assert_any_function_span(&records, function);
    }
    let (summary_entry, _) = function_span(&records, "observation_imports::trace_import_summary");
    let summary_arguments = summary_entry["arguments"].to_string();
    assert!(summary_arguments.contains("result_details"));
    assert!(summary_arguments.contains("series"));
    assert!(summary_arguments.contains("warnings"));
    let wrapper_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "observation_imports::trace_observation_call"
        })
        .expect("ingresso wrapper Trace dinamico");
    let wrapper_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "observation_imports::trace_observation_call"
                && record["call_id"] == wrapper_entry["call_id"]
        })
        .expect("uscita correlata wrapper Trace dinamico");
    let wrapper_arguments = wrapper_entry["arguments"]
        .as_array()
        .expect("argomenti wrapper");
    let target_function = wrapper_arguments
        .iter()
        .find(|field| field["name"] == "function")
        .expect("nome funzione dinamico")["content"]["value"]["value"]
        .as_str()
        .expect("valore funzione dinamico");
    let target_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == target_function
                && record["parent_call_id"] == wrapper_entry["call_id"]
        })
        .expect("ingresso funzione figlia del wrapper");
    let target_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit" && record["call_id"] == target_entry["call_id"]
        })
        .expect("uscita funzione figlia del wrapper");
    assert!(wrapper_entry["arguments"].to_string().contains("function"));
    assert!(
        wrapper_entry["arguments"]
            .to_string()
            .contains("observation_imports::")
    );
    assert_eq!(wrapper_exit["result"], target_exit["result"]);
    assert!(
        !log.contains(secret),
        "secret escaped through trace record(s): {}",
        log.lines()
            .filter(|line| line.contains(secret))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn trace_import_error_preserves_safe_context_and_omits_secret_source_value() {
    let secret = "synthetic-invalid-api-token-5831";
    let private_note = "nota privata ordinaria nel fallimento 2746";
    let (directory, metadata, documents) = setup(
        &format!("Data,api_key,Nota\n2026-01-02,{secret},{private_note}\n"),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='api_key'\nnote='Nota'\n",
    );

    let (result, log, records) = traced(|| import_observations(&metadata, &documents));
    let error = result.expect_err("colonna numerica segreta non valida");
    assert_eq!(
        error.message(),
        format!("valore numerico osservazione non valido: {secret}")
    );
    assert!(log.contains(private_note));
    assert!(log.contains("secret_omitted"));
    assert_any_function_span(&records, "observation_imports::config_error_from_cell");
    assert!(
        !log.contains(secret),
        "valore segreto presente nel JSONL: {}",
        log.lines()
            .filter(|line| line.contains(secret))
            .collect::<Vec<_>>()
            .join("\n")
    );

    let (_, import_exit) = function_span(&records, "observation_imports::import_observations");
    assert_any_function_span(&records, "observation_imports::trace_error");
    assert_any_function_span(
        &records,
        "observation_imports::trace_error_message_from_cell",
    );
    let import_result = import_exit["result"]["value"].to_string();
    assert!(import_result.contains("valore numerico osservazione non valido"));
    assert!(import_result.contains("secret_omitted"));
    assert!(!import_result.contains(secret));
    drop(directory);
}

#[test]
fn trace_import_points_follow_sorted_result_order_across_series_and_dates() {
    let manifest = "[[series]]\nid='zeta'\nname='Zeta'\nvalue_type='numeric'\n\n[[series]]\nid='alpha'\nname='Alpha'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\n[[source.extract]]\nseries_id='zeta'\n[source.extract.columns]\ndate='Data'\nnumeric_value='Peso A'\n\n[[source.extract]]\nseries_id='alpha'\n[source.extract.columns]\ndate='Data'\nnumeric_value='Peso B'\n";
    let (directory, metadata, documents) = setup(
        "Data,Peso A,Peso B\n2026-01-02,70,80\n2026-01-01,71,81\n",
        manifest,
    );

    let (result, _, records) = traced(|| import_observations(&metadata, &documents));
    let result = result.expect("importazione ordinata sintetica");
    let (_, exit) = function_span(&records, "observation_imports::import_observations");
    let point_traces = exit["result"]["value"]
        .as_array()
        .expect("risultato Trace importazione")
        .iter()
        .find(|field| field["name"] == "points")
        .expect("punti Trace")["content"]["value"]
        .as_array()
        .expect("array punti Trace");
    assert_eq!(point_traces.len(), result.points.len());
    for (trace_point, point) in point_traces.iter().zip(&result.points) {
        assert!(
            trace_point.to_string().contains(&point.id),
            "Trace point {:?} non corrisponde al punto ordinato {:?}",
            trace_point,
            point.id
        );
    }
    assert_eq!(result.points[0].series_id, "alpha");
    assert_eq!(result.points[0].observation_date, "2026-01-01");
    drop(directory);
}

#[test]
fn trace_redacts_secret_date_numeric_values_and_derived_identifier() {
    let secret_date = "2026-02-03";
    let secret_number = "97.6";
    let second_secret_number = "98.1";
    let private_note = "nota privata non classificata 7391";
    let (directory, metadata, documents) = setup(
        &format!(
            "password,api_key,Nota\n{secret_date},{secret_number},{private_note}\n{secret_date},{second_secret_number},{private_note}\n"
        ),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='password'\nnumeric_value='api_key'\nnote='Nota'\n",
    );

    let (result, log, records) = traced(|| import_observations(&metadata, &documents));
    let result = result.expect("importazione con colonne segrete sintetiche");
    assert_eq!(result.points.len(), 2);
    assert_eq!(result.warnings.len(), 1);
    let (_, exit) = function_span(&records, "observation_imports::import_observations");
    let point_trace = exit["result"]["value"]
        .as_array()
        .expect("risultato Trace importazione")
        .iter()
        .find(|field| field["name"] == "points")
        .expect("punti Trace")["content"]["value"][0]
        .to_string();

    assert!(point_trace.contains(private_note));
    assert!(point_trace.contains("secret_omitted"));
    assert!(
        !log.contains(secret_date),
        "data segreta nel Trace: {}",
        log.lines()
            .filter(|line| line.contains(secret_date))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        !log.contains(secret_number),
        "valore numerico segreto nel Trace: {}",
        log.lines()
            .filter(|line| line.contains(secret_number))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(!log.contains(second_secret_number));
    assert!(
        !log.contains(&result.points[0].id),
        "ID derivato dalla data segreta nel Trace: {}",
        log.lines()
            .filter(|line| line.contains(&result.points[0].id))
            .collect::<Vec<_>>()
            .join("\n")
    );
    drop(directory);
}

#[test]
fn events_level_does_not_record_private_import_cells() {
    let private_note = "nota privata sintetica controllo 6382";
    let (_directory, metadata, documents) = setup(
        &format!("Data,Nota\n2026-01-02,{private_note}\n"),
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnote='Nota'\n",
    );
    let log_directory = metadata.join("event-log");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Events)
            .expect("sessione Events sintetica");

    session
        .scoped(|| import_observations(&metadata, &documents))
        .expect("importazione sintetica");
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Events sintetico");
    assert!(!log.contains(private_note));
}

#[test]
fn error_text_is_redacted_in_trace_without_changing_the_returned_error() {
    let secret = "synthetic-secret-error-3817";
    let policy = format!("password={secret}");
    let (directory, metadata, documents) = setup(
        "Anno,Peso\n2025,70.5\n",
        &format!(
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\n[[source.extract]]\nseries_id='peso'\ndate_policy='{policy}'\n[source.extract.columns]\ndate='Anno'\nnumeric_value='Peso'\n"
        ),
    );
    let log_directory = directory.0.join("error-log");
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");

    let error = session
        .scoped(|| import_observations(&metadata, &documents))
        .expect_err("policy data non supportata");
    assert!(error.message().contains(&policy));
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(
        !log.contains(secret),
        "secret escaped through trace record(s): {}",
        log.lines()
            .filter(|line| line.contains(secret))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(log.contains("secret_omitted"));
}

#[test]
fn synthetic_trace_records_complete_observation_import_helper_spans() {
    let slug_input = "Hb / 13.7";
    let (slug, _, slug_records) = traced(|| super::slug(slug_input));
    assert_eq!(slug, "Hb-13.7");
    assert_span(
        &slug_records,
        "observation_imports::slug",
        json!([expected_argument("value", expected_text(slug_input))]),
        expected_text("Hb-13.7"),
    );

    let secret = "synthetic-observation-token-41";
    let key_input = format!("api_key={secret}");
    let expected_key = format!("\"api_key={secret}\"");
    let (key, key_log, key_records) = traced(|| super::toml_key(&key_input));
    assert_eq!(key, expected_key);
    assert!(key_log.contains("secret_omitted"));
    assert!(!key_log.contains(secret));
    assert_span(
        &key_records,
        "observation_imports::toml_key",
        json!([expected_argument(
            "value",
            expected_text("api_key=[secret_omitted]")
        )]),
        expected_text("\"api_key=[secret_omitted]\""),
    );

    let mut extract = Table::new();
    extract.insert(
        "source_reference".into(),
        TomlValue::String("estratto sintetico".into()),
    );
    let mut source = Table::new();
    source.insert("path".into(), TomlValue::String("misure.csv".into()));
    source.insert(
        "source_reference".into(),
        TomlValue::String("riferimento sintetico".into()),
    );
    source.insert(
        "extract".into(),
        TomlValue::Array(vec![TomlValue::Table(extract)]),
    );
    let mut manifest = Table::new();
    manifest.insert(
        "source".into(),
        TomlValue::Array(vec![TomlValue::Table(source)]),
    );
    manifest.insert(
        "api_key".into(),
        TomlValue::String("synthetic-manifest-secret-62".into()),
    );
    let manifest_path = Path::new("/synthetic/observation_imports.toml");
    let (references, manifest_log, manifest_records) =
        traced(|| super::manifest_source_references(&manifest, manifest_path));
    let references = references.expect("riferimento sintetico estratto");
    assert_eq!(references, ["estratto sintetico"]);
    assert!(manifest_log.contains("secret_omitted"));
    assert!(!manifest_log.contains("synthetic-manifest-secret-62"));
    let (manifest_entry, manifest_exit) = function_span(
        &manifest_records,
        "observation_imports::manifest_source_references",
    );
    assert_eq!(
        manifest_entry["arguments"],
        json!([
            expected_argument("root", super::trace_toml_table(&manifest).to_json()),
            expected_argument(
                "manifest_path",
                crate::logging::TraceValue::path(manifest_path).to_json()
            )
        ])
    );
    assert_eq!(
        manifest_exit["result"],
        expected_text(&format!("{references:#?}"))
    );

    let mut malformed_manifest = Table::new();
    malformed_manifest.insert(
        "source".into(),
        TomlValue::Array(vec![TomlValue::String("malformato".into())]),
    );
    let (malformed_result, _, malformed_records) =
        traced(|| super::manifest_source_references(&malformed_manifest, manifest_path));
    let malformed_error = malformed_result.expect_err("riga source sintetica invalida");
    assert_eq!(malformed_error.code().as_str(), "configuration");
    let (_, malformed_exit) = function_span(
        &malformed_records,
        "observation_imports::manifest_source_references",
    );
    assert_eq!(
        malformed_exit["result"],
        super::trace_operation_result(&Err::<Vec<String>, _>(malformed_error)).to_json()
    );

    let date_cell = Cell::Date("2026-05-06".into());
    let (date, _, date_records) = traced(|| super::date_value(&date_cell, Some("Data")));
    assert_eq!(date.as_deref(), Some("2026-05-06"));
    assert_span(
        &date_records,
        "observation_imports::date_value",
        json!([expected_argument(
            "value",
            expected_data(json!([
                expected_argument("source_column", expected_text("Data")),
                expected_argument(
                    "value",
                    expected_data(json!({"Data":{"type":"string", "value":"2026-05-06"}}))
                )
            ]))
        )]),
        expected_data(json!([
            expected_argument("source_column", expected_text("Data")),
            expected_argument(
                "value",
                expected_data(json!({"Data":{"type":"string", "value":"2026-05-06"}}))
            )
        ])),
    );

    let private_cell = Cell::Text("nota sintetica non registrata".into());
    let (cell, _, cell_records) = traced(|| super::cell_text(&private_cell, Some("Peso")));
    assert_eq!(cell.as_deref(), Some("nota sintetica non registrata"));
    assert_span(
        &cell_records,
        "observation_imports::cell_text",
        json!([
            expected_argument("cell_type", expected_data(json!("text"))),
            expected_argument("source_column", expected_text("Peso")),
            expected_argument(
                "cell_value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Peso")),
                    expected_argument(
                        "value",
                        expected_data(
                            json!({"Peso":{"type":"string", "value":"nota sintetica non registrata"}})
                        )
                    )
                ]))
            )
        ]),
        expected_data(json!([
            expected_argument("has_value", expected_data(json!(true))),
            expected_argument(
                "value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Peso")),
                    expected_argument(
                        "value",
                        expected_data(
                            json!({"value":{"type":"string", "value":"nota sintetica non registrata"}})
                        )
                    )
                ]))
            )
        ])),
    );

    let secret_cell = Cell::Text("synthetic-cell-secret-16".into());
    let (secret_text, secret_cell_log, secret_cell_records) =
        traced(|| super::cell_text(&secret_cell, Some("api_key")));
    assert_eq!(secret_text.as_deref(), Some("synthetic-cell-secret-16"));
    assert!(!secret_cell_log.contains("synthetic-cell-secret-16"));
    assert_span(
        &secret_cell_records,
        "observation_imports::cell_text",
        json!([
            expected_argument("cell_type", expected_data(json!("text"))),
            expected_argument("source_column", expected_text("api_key")),
            expected_argument(
                "cell_value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("api_key")),
                    expected_argument(
                        "value",
                        expected_data(json!({"api_key":{"kind":"secret_omitted"}}))
                    )
                ]))
            )
        ]),
        expected_data(json!([
            expected_argument("has_value", expected_data(json!(true))),
            expected_argument(
                "value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("api_key")),
                    expected_argument("value", json!({"kind":"secret_omitted"}))
                ]))
            )
        ])),
    );

    let embedded_secret = Cell::Text("api_key=synthetic-inline-secret-24".into());
    let (embedded_text, embedded_log, embedded_records) =
        traced(|| super::cell_text(&embedded_secret, Some("Nota")));
    assert_eq!(
        embedded_text.as_deref(),
        Some("api_key=synthetic-inline-secret-24")
    );
    assert!(!embedded_log.contains("synthetic-inline-secret-24"));
    assert_span(
        &embedded_records,
        "observation_imports::cell_text",
        json!([
            expected_argument("cell_type", expected_data(json!("text"))),
            expected_argument("source_column", expected_text("Nota")),
            expected_argument(
                "cell_value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Nota")),
                    expected_argument(
                        "value",
                        expected_data(
                            json!({"Nota":{"type":"string", "value":"api_key=[secret_omitted]"}})
                        )
                    )
                ]))
            )
        ]),
        expected_data(json!([
            expected_argument("has_value", expected_data(json!(true))),
            expected_argument(
                "value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Nota")),
                    expected_argument(
                        "value",
                        expected_data(
                            json!({"value":{"type":"string", "value":"api_key=[secret_omitted]"}})
                        )
                    )
                ]))
            )
        ])),
    );
    assert_eq!(
        super::trace_source_value_classified(Some("Peso"), None, Some(false)).to_json(),
        expected_data(json!([
            expected_argument("source_column", expected_text("Peso")),
            expected_argument("value", expected_data(json!(null)))
        ]))
    );

    let mut settings = Table::new();
    settings.insert(
        "api_key".into(),
        TomlValue::String("synthetic-key-58".into()),
    );
    settings.insert("limit".into(), TomlValue::Integer(7));
    let (limit, limit_log, limit_records) = traced(|| super::table_int(&settings, "limit"));
    assert_eq!(limit, Some(7));
    assert!(limit_log.contains("secret_omitted"));
    assert!(!limit_log.contains("synthetic-key-58"));
    assert_span(
        &limit_records,
        "observation_imports::table_int",
        json!([
            expected_argument(
                "table",
                expected_data(json!({
                    "api_key":{"kind":"secret_omitted"},
                    "limit":{"type":"integer", "value":7}
                }))
            ),
            expected_argument("field", expected_text("limit"))
        ]),
        expected_text("Some(\n    7,\n)"),
    );

    let mut labels = Table::new();
    labels.insert(
        "labels".into(),
        TomlValue::Array(vec![
            TomlValue::String("first".into()),
            TomlValue::String("second".into()),
        ]),
    );
    labels.insert(
        "api_key".into(),
        TomlValue::String("synthetic-array-key".into()),
    );
    let path = Path::new("/synthetic/observation-imports.toml");
    let (values, values_log, values_records) = traced(|| super::array(&labels, "labels", path));
    assert_eq!(
        values.expect("array value"),
        [
            TomlValue::String("first".into()),
            TomlValue::String("second".into())
        ]
    );
    assert!(values_log.contains("secret_omitted"));
    assert!(!values_log.contains("synthetic-array-key"));
    assert_span(
        &values_records,
        "observation_imports::array",
        json!([
            expected_argument(
                "table",
                expected_data(json!({
                    "api_key":{"kind":"secret_omitted"},
                    "labels":{"type":"array", "value":[
                        {"type":"string", "value":"first"},
                        {"type":"string", "value":"second"}
                    ]}
                }))
            ),
            expected_argument("key", expected_text("labels")),
            expected_argument(
                "path",
                expected_data(
                    json!({"encoding":"utf8", "value":"/synthetic/observation-imports.toml"})
                )
            )
        ]),
        expected_data(json!({
            "type":"array",
            "value":[
                {"type":"string", "value":"first"},
                {"type":"string", "value":"second"}
            ]
        })),
    );

    let mut text_config = Table::new();
    text_config.insert("title".into(), TomlValue::String("  sintesi  ".into()));
    let (title, _, title_records) = traced(|| super::table_str(&text_config, "title"));
    assert_eq!(title, Some("  sintesi  "));
    assert_span(
        &title_records,
        "observation_imports::table_str",
        json!([
            expected_argument(
                "table",
                expected_data(json!({"title":{"type":"string", "value":"  sintesi  "}}))
            ),
            expected_argument("field", expected_text("title"))
        ]),
        expected_text("Some(\n    \"  sintesi  \",\n)"),
    );

    let mut bool_config = Table::new();
    bool_config.insert("enabled".into(), TomlValue::Boolean(false));
    bool_config.insert(
        "token".into(),
        TomlValue::String("synthetic-bool-token".into()),
    );
    let bool_path = Path::new("/synthetic/observation-imports.toml");
    let (enabled, bool_log, bool_records) =
        traced(|| super::optional_bool(&bool_config, "enabled", true, bool_path, 4));
    assert!(!enabled.expect("boolean setting"));
    assert!(bool_log.contains("secret_omitted"));
    assert!(!bool_log.contains("synthetic-bool-token"));
    assert_span(
        &bool_records,
        "observation_imports::optional_bool",
        json!([
            expected_argument(
                "table",
                expected_data(json!({
                    "enabled":{"type":"boolean", "value":false},
                    "token":{"kind":"secret_omitted"}
                }))
            ),
            expected_argument("field", expected_text("enabled")),
            expected_argument("default", expected_data(json!(true))),
            expected_argument(
                "path",
                expected_data(
                    json!({"encoding":"utf8", "value":"/synthetic/observation-imports.toml"})
                )
            ),
            expected_argument("index", expected_data(json!(4)))
        ]),
        expected_text("false"),
    );

    let private_value = 719284.6;
    let (formatted, float_log, float_records) =
        traced(|| super::python_float_text(private_value, Some("Peso"), None));
    assert_eq!(formatted, "719284.6");
    assert!(float_log.contains("719284.6"));
    assert_span(
        &float_records,
        "observation_imports::python_float_text",
        json!([
            expected_argument("source_column", expected_text("Peso")),
            expected_argument(
                "value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Peso")),
                    expected_argument(
                        "value",
                        expected_data(json!({"Peso":{"type":"float", "value":"719284.6"}}))
                    )
                ]))
            )
        ]),
        expected_data(json!([
            expected_argument("state", expected_data(json!("ok"))),
            expected_argument(
                "formatted_value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("Peso")),
                    expected_argument(
                        "value",
                        expected_data(json!({"value":{"type":"string", "value":"719284.6"}}))
                    )
                ]))
            )
        ])),
    );
    for (value, encoded_value, formatted_value) in [
        (f64::NAN, "NaN", "nan"),
        (f64::INFINITY, "inf", "inf"),
        (f64::NEG_INFINITY, "-inf", "-inf"),
    ] {
        let (formatted, _, records) =
            traced(|| super::python_float_text(value, Some("Peso"), None));
        assert_eq!(formatted, formatted_value);
        assert_span(
            &records,
            "observation_imports::python_float_text",
            json!([
                expected_argument("source_column", expected_text("Peso")),
                expected_argument(
                    "value",
                    expected_data(json!([
                        expected_argument("source_column", expected_text("Peso")),
                        expected_argument(
                            "value",
                            expected_data(json!({"Peso":{"type":"float", "value":encoded_value}}))
                        )
                    ]))
                )
            ]),
            expected_data(json!([
                expected_argument("state", expected_data(json!("ok"))),
                expected_argument(
                    "formatted_value",
                    expected_data(json!([
                        expected_argument("source_column", expected_text("Peso")),
                        expected_argument(
                            "value",
                            expected_data(
                                json!({"value":{"type":"string", "value":formatted_value}})
                            )
                        )
                    ]))
                ),
            ])),
        );
    }
    let (secret_formatted, secret_float_log, secret_float_records) =
        traced(|| super::python_float_text(719284.6, Some("api_key"), None));
    assert_eq!(secret_formatted, "719284.6");
    assert!(!secret_float_log.contains("719284.6"));
    assert_span(
        &secret_float_records,
        "observation_imports::python_float_text",
        json!([
            expected_argument("source_column", expected_text("api_key")),
            expected_argument(
                "value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("api_key")),
                    expected_argument(
                        "value",
                        expected_data(json!({"api_key":{"kind":"secret_omitted"}}))
                    )
                ]))
            )
        ]),
        expected_data(json!([
            expected_argument("state", expected_data(json!("ok"))),
            expected_argument(
                "formatted_value",
                expected_data(json!([
                    expected_argument("source_column", expected_text("api_key")),
                    expected_argument("value", json!({"kind":"secret_omitted"}))
                ]))
            )
        ])),
    );

    let worksheet_value = "synthetic-observation-cell-95";
    let worksheet_secret = "api_key=synthetic-observation-token-95";
    let worksheet_rows = vec![vec![
        Cell::Text(worksheet_value.to_owned()),
        Cell::Text(worksheet_secret.to_owned()),
    ]];
    let (expanded, worksheet_log, worksheet_records) = traced(|| {
        super::worksheet_rows_with_absolute_coordinates(Some((1, 1)), Some((1, 2)), worksheet_rows)
    });
    let expanded = expanded.expect("coordinate sintetiche valide");
    assert_eq!(expanded.len(), 2);
    assert_eq!(expanded[1].len(), 3);
    assert!(!worksheet_log.contains(worksheet_value));
    assert!(!worksheet_log.contains("synthetic-observation-token-95"));
    assert_span(
        &worksheet_records,
        "observation_imports::worksheet_rows_with_absolute_coordinates",
        json!([
            expected_argument("start", expected_data(json!([1, 1]))),
            expected_argument("end", expected_data(json!([1, 2]))),
            expected_argument("row_count", expected_data(json!(1))),
            expected_argument("row_lengths", expected_data(json!([2]))),
            expected_argument(
                "cell_values",
                expected_omission("source_column_provenance_unavailable")
            )
        ]),
        expected_data(json!([
            expected_argument("state", expected_data(json!("ok"))),
            expected_argument("row_count", expected_data(json!(2))),
            expected_argument("row_lengths", expected_data(json!([0, 3]))),
            expected_argument(
                "cell_values",
                expected_omission("source_column_provenance_unavailable")
            )
        ])),
    );
}

fn write_xlsx(path: &Path) {
    write_xlsx_with_sheets(
        path,
        &[(
            "Sheet1",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Data</t></is></c><c r="B1" t="inlineStr"><is><t>Peso</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>2026-01-02</t></is></c><c r="B2"><v>70.5</v></c></row></sheetData></worksheet>"#,
        )],
    );
}

fn write_xlsx_with_sheets(path: &Path, sheets: &[(&str, &str)]) {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let worksheet_content_types = (1..=sheets.len())
        .map(|index| format!("<Override PartName=\"/xl/worksheets/sheet{index}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"))
        .collect::<String>();
    let workbook_sheets = sheets
        .iter()
        .enumerate()
        .map(|(index, (name, _))| {
            format!(
                "<sheet name=\"{name}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                index + 1,
                index + 1
            )
        })
        .collect::<String>();
    let worksheet_relationships = sheets
        .iter()
        .enumerate()
        .map(|(index, _)| {
            format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>",
                index + 1,
                index + 1
            )
        })
        .collect::<String>();
    let mut entries = vec![
        (
            "[Content_Types].xml".to_owned(),
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>{worksheet_content_types}</Types>"),
        ),
        (
            "_rels/.rels".to_owned(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>".to_owned(),
        ),
        (
            "xl/workbook.xml".to_owned(),
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{workbook_sheets}</sheets></workbook>"),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{worksheet_relationships}</Relationships>"),
        ),
    ];
    entries.extend(sheets.iter().enumerate().map(|(index, (_, contents))| {
        (
            format!("xl/worksheets/sheet{}.xml", index + 1),
            (*contents).to_owned(),
        )
    }));

    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, contents) in entries {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}
