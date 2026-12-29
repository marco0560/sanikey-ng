//! Fixture sintetiche per importazione e aggiornamento delle osservazioni.

use super::{
    Cell, ObservationImportLayout, current_observation_import_layout,
    ensure_observation_imports_current, import_observations, parse_manifest, required_string,
    sha256, slug, split_explicit_date_time, validate_import_draft, validate_import_draft_for_apply,
};
use crate::logging::{Component, Level, Session};
use crate::metadata::load_curated_metadata_with_current_imports;
use serde_json::{Value as JsonValue, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use toml::{Table, Value as TomlValue};

#[test]
fn explicit_datetime_cell_preserves_only_valid_local_time() {
    assert_eq!(
        split_explicit_date_time("2026-03-04 08:15:00"),
        Some(("2026-03-04".into(), "08:15:00".into()))
    );
    assert_eq!(split_explicit_date_time("2026-03-04"), None);
    assert_eq!(split_explicit_date_time("2026-03-04 24:00"), None);
}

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
fn observation_manifest_schema_errors_localize_without_changing_trace_or_diagnostic() {
    use crate::operation::OperationLocale;

    let path = Path::new("metadata/observation_imports.toml");
    let error = required_string(&Table::new(), "series_id", path, 2)
        .expect_err("campo series_id sintetico mancante");
    let italian = format!(
        "{}: elemento 2 campo series_id deve essere una stringa non vuota",
        path.display()
    );
    let french = format!(
        "{} : le champ series_id de l’élément 2 doit être une chaîne non vide",
        path.display()
    );

    assert_eq!(error.message(), italian);
    assert_eq!(
        error.localized_message(OperationLocale::ITALIAN).as_deref(),
        Some(italian.as_str())
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some(french.as_str())
    );
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("observations.field.string_required")
    );
    assert_eq!(
        error.trace_message_projection().to_json(),
        crate::logging::trace_sensitive_text(&italian).to_json()
    );
}

#[test]
fn invalid_observation_manifest_keeps_secret_trace_with_localized_template() {
    use crate::operation::OperationLocale;

    let path = Path::new("metadata/observation_imports.toml");
    let error = parse_manifest("series = [", path).expect_err("TOML sintetico non valido");

    assert!(
        error
            .message()
            .starts_with("TOML non valido in metadata/observation_imports.toml:")
    );
    assert!(
        error
            .localized_message(OperationLocale::FRENCH)
            .is_some_and(|message| message
                .starts_with("TOML invalide dans metadata/observation_imports.toml : "))
    );
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("observations.manifest.toml_invalid")
    );
    assert_eq!(
        error.trace_message_projection().to_json(),
        crate::logging::TraceValue::Secret.to_json()
    );
}

#[test]
fn observation_catalog_covers_every_message_and_preserves_all_arguments() {
    use crate::operation::OperationLocale;
    use regex::Regex;
    use std::collections::BTreeSet;

    let source = include_str!("../observation_imports.rs");
    let messages = Regex::new(
        r#"(?s)(?:observation_message|worksheet_error)\(\s*"([^"]+)"\s*,\s*"((?:\\.|[^"\\])*)"\s*,\s*"((?:\\.|[^"\\])*)""#,
    )
    .expect("message declarations");
    let placeholders = Regex::new(r"\{([a-z_]+)\}").expect("named placeholders");
    let mut ids = BTreeSet::new();
    for declaration in messages.captures_iter(source) {
        let id = declaration.get(1).unwrap().as_str();
        let italian = declaration.get(2).unwrap().as_str();
        let french = declaration.get(3).unwrap().as_str();
        ids.insert(id);
        let names = |template: &str| {
            placeholders
                .captures_iter(template)
                .map(|capture| capture[1].to_owned())
                .collect::<BTreeSet<_>>()
        };
        let expected = names(italian);
        let arguments = placeholders
            .captures_iter(italian)
            .map(|capture| {
                let name = capture.get(1).unwrap().as_str();
                // Braces in opaque arguments must survive without recursive substitution.
                (name, format!("fixture-{name}-{{opaque}}"))
            })
            .collect::<Vec<_>>();
        let message = super::observation_message(id, italian, french, &arguments);
        assert_eq!(message.id().as_str(), id);
        for locale in [
            OperationLocale::ITALIAN,
            OperationLocale::FRENCH,
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let template = super::observation_message(id, italian, french, &[])
                .render_for(locale)
                .unwrap_or_else(|| panic!("missing locale {locale:?} for {id}"));
            assert_eq!(names(&template), expected, "{id}, {locale:?}");
            if locale != OperationLocale::ITALIAN {
                assert_ne!(template, italian, "Italian fallback for {id}, {locale:?}");
            }
            let rendered = message.render_for(locale).unwrap();
            let mut independently_rendered = template;
            for (name, value) in &arguments {
                independently_rendered =
                    independently_rendered.replace(&format!("{{{name}}}"), value);
                assert!(rendered.contains(value), "lost {name} for {id}, {locale:?}");
            }
            assert_eq!(rendered, independently_rendered, "{id}, {locale:?}");
        }
    }
    assert_eq!(ids.len(), 73, "review the observation message inventory");
    let catalog_ids = Regex::new(r#""(observations\.[^"]+)""#)
        .unwrap()
        .captures_iter(include_str!("localization.rs"))
        .map(|capture| capture.get(1).unwrap().as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids, catalog_ids, "catalog and production IDs must agree");
}

#[test]
fn observation_localization_preserves_nested_errors_in_all_locales() {
    use crate::operation::{ErrorCode, OperationError, OperationLocale};

    let path = Path::new("metadata/observations.toml");
    let child = required_string(&Table::new(), "series_id", path, 2).unwrap_err();
    let parent = OperationError::new_with_localized_message(
        ErrorCode::Configuration,
        "diagnostica italiana originale",
        super::observation_message(
            "observations.storage.write_failed",
            "scrittura {path} non riuscita: {reason}",
            "écriture de {path} impossible : {reason}",
            &[("path", "output/{literal}.toml".into())],
        ),
    )
    .with_nested_error("reason", child.clone());
    let original_trace = parent.trace_message_projection().to_json();
    for locale in [
        OperationLocale::ITALIAN,
        OperationLocale::FRENCH,
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let rendered = parent.localized_message(locale).unwrap();
        assert!(rendered.contains(&child.localized_message(locale).unwrap()));
        assert!(rendered.contains("output/{literal}.toml"));
        assert!(!rendered.contains("{reason}"));
        assert_eq!(parent.message(), "diagnostica italiana originale");
        assert_eq!(parent.trace_message_projection().to_json(), original_trace);
    }
}

#[test]
fn invalid_observation_toml_localizes_only_the_wrapper_and_keeps_secret_trace() {
    use crate::operation::OperationLocale;

    let path = Path::new("metadata/observation_imports.toml");
    let input = "password = \"synthetic-private-value\"\nseries = [";
    let reason = toml::from_str::<TomlValue>(input).unwrap_err().to_string();
    let error = parse_manifest(input, path).unwrap_err();
    assert_eq!(
        error.message(),
        format!("TOML non valido in {}: {reason}", path.display())
    );
    assert_eq!(
        error.localized_message(OperationLocale::ITALIAN).unwrap(),
        error.message()
    );
    for (locale, prefix) in [
        (OperationLocale::ENGLISH, "invalid TOML in"),
        (OperationLocale::GERMAN, "ungültiges TOML in"),
        (OperationLocale::SPANISH, "TOML no válido en"),
        (
            OperationLocale::CHINESE,
            "metadata/observation_imports.toml 中的 TOML 无效",
        ),
        (OperationLocale::ARABIC, "TOML غير صالح في"),
    ] {
        let rendered = error.localized_message(locale).unwrap();
        assert!(rendered.starts_with(prefix), "{locale:?}: {rendered}");
        assert!(rendered.ends_with(&reason));
        assert!(!rendered.contains("TOML non valido in"));
    }
    assert_eq!(
        error.trace_message_projection().to_json(),
        crate::logging::TraceValue::Secret.to_json()
    );
}

#[test]
fn series_slug_matches_invalid_run_replacement() {
    assert_eq!(slug("peso / / manuale"), "peso-manuale");
    assert_eq!(slug("///"), "osservazione");
}

#[test]
fn numeric_cell_text_uses_expected_float_display_thresholds() {
    assert_eq!(super::spreadsheet_float_text(70.0, None, None), "70.0");
    assert_eq!(super::spreadsheet_float_text(0.0001, None, None), "0.0001");
    assert_eq!(super::spreadsheet_float_text(0.00001, None, None), "1e-05");
    assert_eq!(
        super::spreadsheet_float_text(1e15, None, None),
        "1000000000000000.0"
    );
    assert_eq!(super::spreadsheet_float_text(1e16, None, None), "1e+16");
    assert_eq!(super::spreadsheet_float_text(f64::NAN, None, None), "nan");
    assert_eq!(
        super::spreadsheet_float_text(f64::INFINITY, None, None),
        "inf"
    );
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
fn imported_time_and_period_survive_file_reload_and_export() {
    let (directory, metadata, documents) = setup(
        "Data,Ora,Fascia,Peso\n2026-03-04,08:15:00,mattina,70.5\n",
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nlocal_time='Ora'\ntime_of_day='Fascia'\nnumeric_value='Peso'\n",
    );
    let imported = import_observations(&metadata, &documents).expect("import sintetico");
    assert_eq!(imported.points[0].local_time.as_deref(), Some("08:15:00"));
    assert_eq!(imported.points[0].time_of_day.as_deref(), Some("morning"));

    let saved: toml::Value = toml::from_str(
        &fs::read_to_string(metadata.join("observations/imported/points.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["point"][0]["local_time"].as_str(), Some("08:15:00"));
    assert_eq!(saved["point"][0]["time_of_day"].as_str(), Some("morning"));

    let loaded = load_curated_metadata_with_current_imports(&metadata, &documents)
        .expect("reload importato");
    assert_eq!(
        loaded.observation_points[0].local_time.as_deref(),
        Some("08:15:00")
    );
    assert_eq!(
        loaded.observation_points[0].time_of_day.as_deref(),
        Some("morning")
    );
    drop(directory);
}

#[test]
fn equivalent_date_and_time_columns_are_accepted_but_real_conflicts_are_rejected() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nlocal_time='Ora'\nnumeric_value='Peso'\n";
    let (directory, metadata, documents) =
        setup("Data,Ora,Peso\n2026-03-04 08:15:00,08:15,70.5\n", manifest);
    let imported = import_observations(&metadata, &documents).expect("orari equivalenti");
    assert_eq!(imported.points[0].local_time.as_deref(), Some("08:15"));
    drop(directory);

    let (directory, metadata, documents) =
        setup("Data,Ora,Peso\n2026-03-04 08:15:00,08:16,70.5\n", manifest);
    let error = import_observations(&metadata, &documents).expect_err("orari discordanti");
    assert!(error.message().contains("orari discordanti"));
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
    let point_id = point_text
        .lines()
        .find_map(|line| line.strip_prefix("id = \""))
        .and_then(|line| line.strip_suffix('"'))
        .expect("ID punto importato")
        .to_owned();
    fs::write(metadata.join("observations/peso.toml"), &point_text)
        .expect("punto curato identico all'importazione");

    validate_import_draft_for_apply(&metadata, &documents, &imported_points, &point_text)
        .expect("serie compatibili e punto importato identico accettati");
    let conflict = point_text.replace("numeric_value = 70.5", "numeric_value = 71.5");
    let error = validate_import_draft_for_apply(&metadata, &documents, &imported_points, &conflict)
        .expect_err("conflitto tra punto curato e importazione");
    let observations_path = metadata.join("observations").display().to_string();
    let expected_italian =
        format!("{observations_path}: punto curato {point_id} in conflitto con l'importazione");
    let expected_french =
        format!("{observations_path} : le point géré {point_id} est en conflit avec l’importation");
    assert_eq!(error.message(), expected_italian);
    assert_eq!(
        error
            .localized_message(crate::operation::OperationLocale::ITALIAN)
            .as_deref(),
        Some(expected_italian.as_str())
    );
    assert_eq!(
        error
            .localized_message(crate::operation::OperationLocale::FRENCH)
            .as_deref(),
        Some(expected_french.as_str())
    );
    assert_eq!(
        error
            .localized_message_id()
            .map(|message_id| message_id.as_str()),
        Some("observations.curated_point_import_conflict")
    );
    assert_eq!(
        error.trace_message_projection().to_json(),
        crate::logging::trace_sensitive_text(error.message()).to_json()
    );
    drop(directory);
}

#[test]
fn explicit_conflict_exclusions_are_person_scoped_and_reject_stale_choices() {
    use crate::metadata::{
        load_curated_metadata_for_build_with_exclusions, observation_conflicts_for_build,
    };
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (_directory, metadata, documents) =
        setup("Data,Peso\n2026-01-02,70.5\n2026-01-03,71.5\n", manifest);
    import_observations(&metadata, &documents).unwrap();
    let imported_path = metadata.join("observations/imported/points.toml");
    let curated_path = metadata.join("observations/peso.toml");
    let imported = fs::read_to_string(&imported_path).unwrap();
    let curated = imported
        .replace("numeric_value = 70.5", "numeric_value = 70.6")
        .replace("numeric_value = 71.5", "numeric_value = 71.6");
    fs::write(&curated_path, &curated).unwrap();
    let conflicts = observation_conflicts_for_build(&metadata, &documents).unwrap();
    assert_eq!(conflicts.len(), 2);
    assert_ne!(conflicts[0].point_id(), conflicts[1].point_id());
    assert!(load_curated_metadata_with_current_imports(&metadata, &documents).is_err());
    assert!(
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts[..1])
            .is_err()
    );
    let loaded =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts).unwrap();
    assert!(loaded.observation_points.is_empty());
    assert_eq!(fs::read_to_string(&curated_path).unwrap(), curated);
    assert_eq!(fs::read_to_string(&imported_path).unwrap(), imported);
    let (_other_directory, other_metadata, other_documents) =
        setup("Data,Peso\n2026-01-02,70.5\n2026-01-03,71.5\n", manifest);
    import_observations(&other_metadata, &other_documents).unwrap();
    fs::write(other_metadata.join("observations/peso.toml"), &curated).unwrap();
    let foreign = load_curated_metadata_for_build_with_exclusions(
        &other_metadata,
        &other_documents,
        &conflicts,
    )
    .unwrap_err();
    assert_eq!(
        foreign.localized_message_id().map(|id| id.as_str()),
        Some("observations.exclusion.stale")
    );
    let mut duplicates = conflicts.clone();
    duplicates.push(conflicts[0].clone());
    assert!(
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &duplicates)
            .is_err()
    );
    fs::write(&curated_path, format!("{curated}\n{curated}")).unwrap();
    let duplicate_curated =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts)
            .unwrap_err();
    assert_eq!(
        duplicate_curated
            .localized_message_id()
            .map(|id| id.as_str()),
        Some("metadata.validation.duplicate_id")
    );
    assert!(load_curated_metadata_with_current_imports(&metadata, &documents).is_err());
    assert!(observation_conflicts_for_build(&metadata, &documents).is_err());
    fs::write(&curated_path, &curated).unwrap();
    fs::write(&imported_path, format!("{imported}\n{imported}")).unwrap();
    let duplicate_imported =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts)
            .unwrap_err();
    assert_eq!(
        duplicate_imported
            .localized_message_id()
            .map(|id| id.as_str()),
        Some("metadata.validation.duplicate_id")
    );
    assert!(load_curated_metadata_with_current_imports(&metadata, &documents).is_err());
    assert!(observation_conflicts_for_build(&metadata, &documents).is_err());
    fs::write(&imported_path, &imported).unwrap();
    let curated_nan = curated.replace("numeric_value = 70.6", "numeric_value = nan");
    let imported_nan = imported.replace("numeric_value = 70.5", "numeric_value = nan");
    fs::write(&curated_path, &curated_nan).unwrap();
    fs::write(&imported_path, &imported_nan).unwrap();
    let equal_nan = observation_conflicts_for_build(&metadata, &documents).unwrap();
    assert_eq!(
        equal_nan.len(),
        1,
        "NaN identici non devono generare un falso conflitto"
    );
    let retained_nan =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &equal_nan).unwrap();
    assert_eq!(retained_nan.observation_points.len(), 1);
    assert!(
        retained_nan.observation_points[0]
            .numeric_value
            .unwrap()
            .is_nan()
    );
    let curated_nan_conflict = curated_nan.replace(
        "numeric_value = nan",
        "numeric_value = nan\nnote = 'nota sintetica'",
    );
    fs::write(&curated_path, &curated_nan_conflict).unwrap();
    let nan_conflicts = observation_conflicts_for_build(&metadata, &documents).unwrap();
    assert_eq!(nan_conflicts.len(), 2);
    assert_eq!(nan_conflicts, nan_conflicts.clone());
    let without_nan =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &nan_conflicts)
            .unwrap();
    assert!(without_nan.observation_points.is_empty());
    fs::write(
        &curated_path,
        curated_nan_conflict.replace("numeric_value = nan", "numeric_value = -nan"),
    )
    .unwrap();
    let changed_nan =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &nan_conflicts)
            .unwrap_err();
    assert_eq!(
        changed_nan.localized_message_id().map(|id| id.as_str()),
        Some("observations.exclusion.stale")
    );
    fs::write(&curated_path, &curated).unwrap();
    fs::write(&imported_path, &imported).unwrap();
    let changed = curated.replace("numeric_value = 70.6", "numeric_value = 70.7");
    fs::write(&curated_path, changed).unwrap();
    let error = load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts)
        .unwrap_err();
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("observations.exclusion.stale")
    );
    fs::write(&curated_path, &curated).unwrap();
    fs::write(
        &imported_path,
        imported.replace("numeric_value = 70.5", "numeric_value = 70.8"),
    )
    .unwrap();
    let error = load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts)
        .unwrap_err();
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("observations.exclusion.stale")
    );
    fs::write(&imported_path, &imported).unwrap();
    fs::write(documents.join("input.csv"), "Data,Peso\n2026-01-02,69\n").unwrap();
    let error = load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts)
        .unwrap_err();
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("observations.import.stale")
    );
}

#[test]
fn excluding_one_point_preserves_another_imported_point_on_the_same_day() {
    use crate::metadata::{
        load_curated_metadata_for_build_with_exclusions, observation_conflicts_for_build,
    };
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (_directory, metadata, documents) =
        setup("Data,Peso\n2026-01-02,70.5\n2026-01-02,71.5\n", manifest);
    import_observations(&metadata, &documents).unwrap();
    let imported = fs::read_to_string(metadata.join("observations/imported/points.toml")).unwrap();
    let second_point = imported.match_indices("[[point]]").nth(1).unwrap().0;
    let curated = imported[..second_point].replace("numeric_value = 70.5", "numeric_value = 70.6");
    fs::write(metadata.join("observations/peso.toml"), curated).unwrap();
    let conflicts = observation_conflicts_for_build(&metadata, &documents).unwrap();
    assert_eq!(conflicts.len(), 1);
    let loaded =
        load_curated_metadata_for_build_with_exclusions(&metadata, &documents, &conflicts).unwrap();
    assert_eq!(loaded.observation_points.len(), 1);
    assert_eq!(loaded.observation_points[0].numeric_value, Some(71.5));
    assert_eq!(loaded.observation_points[0].observation_date, "2026-01-02");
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
fn imported_observations_without_the_manifest_block_build_metadata_loading() {
    let manifest = "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n";
    let (_directory, metadata, documents) = setup("Data,Peso\n2026-01-02,70.5\n", manifest);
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
    use crate::operation::OperationLocale;

    let (directory, metadata, documents) = setup(
        "Data,Sistolica,Diastolica\n2026-01-02,120,80\n2026-01-02,125,82\n",
        "[[series]]\nid='pressione'\nname='Pressione'\nvalue_type='blood_pressure'\n\n[[source]]\npath='input.csv'\nseries_id='pressione'\n[source.columns]\ndate='Data'\nsystolic='Sistolica'\ndiastolic='Diastolica'\n",
    );
    let result = import_observations(&metadata, &documents).expect("importazione riuscita");
    assert_eq!(
        result.warnings,
        ["serie pressione: 2 misurazioni nella stessa data 2026-01-02"]
    );
    assert_eq!(result.localized_warnings.len(), 1);
    assert_eq!(result.warning_trace_projections.len(), 1);
    assert_eq!(
        result.localized_warnings[0].render_for(OperationLocale::ITALIAN),
        Some(result.warnings[0].clone())
    );
    let french_warning = result.localized_warnings[0]
        .render_for(OperationLocale::FRENCH)
        .expect("template francese duplicati");
    assert_eq!(
        french_warning.as_bytes(),
        "série pressione : 2 mesures à la même date 2026-01-02".as_bytes()
    );
    assert_eq!(
        result.localized_warnings[0].id().as_str(),
        "observations.duplicate_measurements_same_day"
    );
    assert_eq!(
        result.warning_trace_projections[0],
        crate::logging::trace_sensitive_text(&result.warnings[0]).to_json()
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
fn duplicate_warning_trace_projections_follow_series_order_and_privacy() {
    let manifest = "[[series]]\nid='public_series'\nname='Public series'\nvalue_type='numeric'\n\n[[series]]\nid='secret_series'\nname='Secret series'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\n[[source.extract]]\nseries_id='public_series'\n[source.extract.columns]\ndate='Data'\nnumeric_value='Public'\n\n[[source.extract]]\nseries_id='secret_series'\n[source.extract.columns]\ndate='password'\nnumeric_value='Secret'\n";
    let (directory, metadata, documents) = setup(
        "Data,password,Public,Secret\n2026-03-04,2026-03-04,10,20\n2026-03-04,2026-03-04,11,21\n",
        manifest,
    );

    let (result, _, records) = traced(|| import_observations(&metadata, &documents));
    let result = result.expect("importazione sintetica di due serie duplicate");
    assert_eq!(
        result.warnings,
        [
            "serie public_series: 2 misurazioni nella stessa data 2026-03-04",
            "serie secret_series: 2 misurazioni nella stessa data 2026-03-04",
        ]
    );
    assert_eq!(result.localized_warnings.len(), 2);
    assert_eq!(result.warning_trace_projections.len(), 2);
    assert_eq!(
        result.warning_trace_projections[0],
        crate::logging::trace_sensitive_text(&result.warnings[0]).to_json(),
        "la warning della serie con data pubblica resta diagnosticabile"
    );
    assert_eq!(
        result.warning_trace_projections[1],
        crate::logging::TraceValue::Secret.to_json(),
        "la warning della serie con data segreta è omessa"
    );

    let (_, exit) = function_span(&records, "observation_imports::import_observations");
    let result_fields = exit["result"]["value"]
        .as_array()
        .expect("risultato Trace importazione");
    let warning_trace = result_fields
        .iter()
        .find(|field| field["name"] == "warnings")
        .expect("campo warnings del riepilogo Trace")["content"]["value"]
        .as_array()
        .expect("array proiezioni warning Trace");
    assert_eq!(warning_trace, &result.warning_trace_projections);
    assert_eq!(
        warning_trace[0],
        crate::logging::trace_sensitive_text(&result.warnings[0]).to_json()
    );
    assert_eq!(
        warning_trace[1],
        crate::logging::TraceValue::Secret.to_json()
    );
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
fn excel_temporal_cells_preserve_python_text_and_dates() {
    use calamine::{Data, ExcelDateTime, ExcelDateTimeType};

    let datetime = |serial, kind| Data::DateTime(ExcelDateTime::new(serial, kind, false));
    let cases = [
        (0.5, ExcelDateTimeType::DateTime, "12:00:00", None),
        (
            0.500_005_787_037_037,
            ExcelDateTimeType::DateTime,
            "12:00:00.500000",
            None,
        ),
        (
            46_000.0,
            ExcelDateTimeType::DateTime,
            "2025-12-09",
            Some("2025-12-09"),
        ),
        (
            46_000.5,
            ExcelDateTimeType::DateTime,
            "2025-12-09 12:00:00",
            Some("2025-12-09"),
        ),
        (1.5, ExcelDateTimeType::TimeDelta, "1 day, 12:00:00", None),
        (-0.5, ExcelDateTimeType::TimeDelta, "-1 day, 12:00:00", None),
        (1.0, ExcelDateTimeType::TimeDelta, "1 day, 0:00:00", None),
        (
            0.500_005_787_037_037,
            ExcelDateTimeType::TimeDelta,
            "12:00:00.500000",
            None,
        ),
    ];
    for (serial, kind, expected_text, expected_date) in cases {
        let cell = super::cell_from_calamine(&datetime(serial, kind));
        assert_eq!(
            super::cell_text(&cell, None).as_deref(),
            Some(expected_text)
        );
        assert_eq!(super::date_value(&cell, None).as_deref(), expected_date);
    }
}

#[test]
fn xlsx_time_note_matches_curated_point_without_conflict() {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let directory = TestDirectory::new();
    let (metadata, documents) = directory.roots();
    let workbook = documents.join("input.xlsx");
    write_xlsx_with_sheets(
        &workbook,
        &[(
            "Sheet1",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Data</t></is></c><c r="B1" t="inlineStr"><is><t>Peso</t></is></c><c r="C1" t="inlineStr"><is><t>Ora</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>2026-01-02</t></is></c><c r="B2"><v>70.5</v></c><c r="C2" s="1"><v>0.5</v></c></row></sheetData></worksheet>"#,
        )],
    );
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&workbook)
        .unwrap();
    let mut zip = zip::ZipWriter::new_append(file).unwrap();
    zip.start_file("xl/styles.xml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(br#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="21"/></cellXfs></styleSheet>"#).unwrap();
    zip.finish().unwrap();
    fs::write(metadata.join("observation_imports.toml"), "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n[[source]]\npath='input.xlsx'\nseries_id='peso'\nnote_columns=['Ora']\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n").unwrap();
    let imported = import_observations(&metadata, &documents).expect("importazione XLSX sintetica");
    assert_eq!(imported.points[0].note.as_deref(), Some("12:00:00"));
    let points_path = metadata.join("observations/imported/points.toml");
    let generated = fs::read_to_string(&points_path).unwrap();
    assert!(generated.contains("note = \"12:00:00\""));
    fs::write(metadata.join("observations/peso.toml"), &generated).unwrap();
    let merged = load_curated_metadata_with_current_imports(&metadata, &documents)
        .expect("punto curato e punto importato identici");
    assert_eq!(merged.observation_points.len(), 1);
    assert_eq!(
        merged.observation_points[0].note.as_deref(),
        Some("12:00:00")
    );
}

#[test]
fn xlsx_text_values_match_expected_float_and_boolean_rendering() {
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
fn csv_text_values_keep_quotes_that_csv_rules_keeps_literal() {
    let manifest = "[[series]]\nid='testo'\nname='Testo'\nvalue_type='text'\n[[source]]\npath='input.csv'\nseries_id='testo'\n[source.columns]\ndate='Data'\ntext_value='Valore'\n";
    let (_directory, metadata, documents) = setup("Data,Valore\n2026-02-03,ha\"llo\n", manifest);

    let result = import_observations(&metadata, &documents).expect("importazione CSV");

    assert_eq!(result.points.len(), 1);
    assert_eq!(result.points[0].text_value.as_deref(), Some("ha\"llo"));
}

#[test]
fn xlsx_table_indices_include_leading_empty_rows_and_columns_like_reference_fixture() {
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
    assert_eq!(
        result.warning_trace_projections[0],
        crate::logging::TraceValue::Secret.to_json(),
        "la proiezione GUI della data segreta deve restare omessa"
    );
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
        traced(|| super::spreadsheet_float_text(private_value, Some("Peso"), None));
    assert_eq!(formatted, "719284.6");
    assert!(float_log.contains("719284.6"));
    assert_span(
        &float_records,
        "observation_imports::spreadsheet_float_text",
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
            traced(|| super::spreadsheet_float_text(value, Some("Peso"), None));
        assert_eq!(formatted, formatted_value);
        assert_span(
            &records,
            "observation_imports::spreadsheet_float_text",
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
        traced(|| super::spreadsheet_float_text(719284.6, Some("api_key"), None));
    assert_eq!(secret_formatted, "719284.6");
    assert!(!secret_float_log.contains("719284.6"));
    assert_span(
        &secret_float_records,
        "observation_imports::spreadsheet_float_text",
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
