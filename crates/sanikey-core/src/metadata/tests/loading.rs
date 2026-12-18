//! Casi di caricamento e isolamento delle directory metadata.

use super::common::{TestDirectory, metadata};
use crate::metadata::{
    load_aifa_metadata, load_curated_metadata, load_curated_metadata_with_current_imports,
    validate_metadata_draft, validate_metadata_draft_live,
};
use crate::operation::OperationLocale;

#[test]
fn load_curated_metadata_reads_supported_files() {
    let directory = TestDirectory::new();
    directory.write(
        "problems.toml",
        r#"[[problem]]
id = "hypertension"
title = "Hypertension"
status = "active"
"#,
    );
    directory.write(
        "medications.toml",
        r#"[[medication]]
id = "drug-a"
name = "Drug A"
active_ingredient = "Ingredient A"
form = "compresse"
strength_per_unit = "100 mg"

[[medication]]
id = "supplement-a"
name = "Supplement A"
"#,
    );
    directory.write(
        "therapies.toml",
        r#"[[therapy]]
medication_id = "drug-a"
start_date = "2026-01-01"
dosage = "1 tablet"
schedule = ["risveglio", "cena"]
instructions = "dopo il pasto"
"#,
    );
    directory.write(
        "medication_leaflets.toml",
        r#"[[leaflet]]
medication_id = "drug-a"
codice_sis = "123"
aic6 = "456"
source_fingerprint = "a"

[[unavailable]]
medication_id = "supplement-a"
reason = "non_aifa"
"#,
    );
    directory.write(
        "procedures.toml",
        r#"[[procedure]]
id = "procedure-a"
title = "Procedure A"
date = "2026-01-02"
status = "completed"
"#,
    );
    directory.write(
        "observations.toml",
        r#"[[observation]]
id = "observation-a"
kind = "weight"
value = "70 kg"
date = "2026-01-03"
"#,
    );
    directory.write(
        "observations/series.toml",
        r#"[[series]]
id = "weight"
name = "Peso"
value_type = "numeric"
unit = "kg"
synonyms = ["peso", "massa"]
"#,
    );
    directory.write(
        "observations/points.toml",
        r#"[[point]]
id = "point-a"
series_id = "weight"
observation_date = "2026-01-03"
source_type = "manual"
source_reference = "diario"
numeric_value = 70.5
"#,
    );
    directory.write(
        "timeline_events.toml",
        r#"[[event]]
id = "event-a"
title = "Event A"
start_date = "2026-01-04"
links = ["procedure-a"]
"#,
    );
    directory.write(
        "document_tags.toml",
        r#"[tags]
"20260101 Report.pdf" = ["report", "test"]
"#,
    );
    directory.write(
        "clinical_summary.toml",
        "summary = \"\"\"Synthetic summary.\\nSecond line.\"\"\"\n",
    );

    let loaded = metadata(directory.path());

    assert_eq!(loaded.problems[0].id, "hypertension");
    assert_eq!(loaded.medications[0].name, "Drug A");
    assert_eq!(loaded.medications[0].form.as_deref(), Some("compresse"));
    assert_eq!(loaded.medication_leaflets[0].aic6, "456");
    assert_eq!(
        loaded.medication_leaflet_exclusions[0].medication_id,
        "supplement-a"
    );
    assert_eq!(loaded.therapies[0].id, "therapy-drug-a-1");
    assert_eq!(loaded.therapies[0].schedule, ["risveglio", "cena"]);
    assert_eq!(loaded.procedures[0].status, "completed");
    assert_eq!(loaded.observations[0].value, "70 kg");
    assert_eq!(loaded.observation_series[0].synonyms, ["peso", "massa"]);
    assert_eq!(loaded.observation_points[0].numeric_value, Some(70.5));
    assert_eq!(loaded.timeline_events[0].links, ["procedure-a"]);
    assert_eq!(
        loaded.document_tags["20260101 Report.pdf"],
        ["report", "test"]
    );
    assert_eq!(
        loaded.clinical_summary.as_deref(),
        Some("Synthetic summary.\nSecond line.")
    );
}

#[test]
fn load_aifa_metadata_ignores_invalid_observation_metadata() {
    let directory = TestDirectory::new();
    directory.write(
        "medications.toml",
        "[[medication]]\nid = 'drug-a'\nname = 'Farmaco sintetico'\n",
    );
    directory.write("observations.toml", "questo non è TOML valido = [\n");
    directory.write("observations/series.toml", "serie = 'non valida'\n");

    let metadata = load_aifa_metadata(directory.path())
        .expect("revisione AIFA indipendente dai metadati osservazioni");

    assert_eq!(metadata.medications.len(), 1);
    assert!(metadata.observations.is_empty());
    assert!(metadata.observation_series.is_empty());
}

#[test]
fn load_curated_metadata_allows_missing_directory() {
    let directory = TestDirectory::new();
    let loaded = load_curated_metadata(directory.path().join("missing"))
        .expect("directory metadata assente è facoltativa");
    assert!(loaded.problems.is_empty());
    assert_eq!(loaded.clinical_summary, None);
}

#[test]
fn load_curated_metadata_keeps_people_isolated() {
    let directory = TestDirectory::new();
    let first = directory.path().join("patient-a/metadata");
    let second = directory.path().join("patient-b/metadata");
    std::fs::create_dir_all(&first).expect("directory paziente A");
    std::fs::create_dir_all(&second).expect("directory paziente B");
    std::fs::write(
        first.join("problems.toml"),
        "[[problem]]\nid='a'\ntitle='Patient A only'\n",
    )
    .expect("metadati paziente A");
    std::fs::write(
        second.join("problems.toml"),
        "[[problem]]\nid='b'\ntitle='Patient B only'\n",
    )
    .expect("metadati paziente B");
    let metadata_a = load_curated_metadata(first).expect("metadati A validi");
    let metadata_b = load_curated_metadata(second).expect("metadati B validi");
    assert_eq!(metadata_a.problems[0].id, "a");
    assert_eq!(metadata_b.problems[0].id, "b");
}

#[test]
fn imported_point_conflict_has_localized_message_and_keeps_raw_detail() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory sorgenti sintetica");
    std::fs::write(
        source_documents.join("input.csv"),
        "Data,Peso\n2026-01-02,70.5\n",
    )
    .expect("CSV sintetico");
    directory.write(
        "observation_imports.toml",
        "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
    );
    crate::observation_imports::import_observations(directory.path(), &source_documents)
        .expect("importazione sintetica");

    let imported_points =
        std::fs::read_to_string(directory.path().join("observations/imported/points.toml"))
            .expect("punti importati sintetici");
    let point_id = imported_points
        .lines()
        .find_map(|line| line.strip_prefix("id = \""))
        .and_then(|line| line.strip_suffix('"'))
        .expect("ID punto importato")
        .to_owned();
    let curated_points = imported_points.replace("numeric_value = 70.5", "numeric_value = 71.5");
    assert_ne!(curated_points, imported_points, "valore curato divergente");
    directory.write("observations/curated_points.toml", &curated_points);

    let medications = "[[medication]]\nid='drug-a'\nname='Drug A'\n";
    directory.write("medications.toml", medications);
    directory.write(
        "therapies.toml",
        "[[therapy]]\nmedication_id='drug-a'\nstart_date='2026-01-01'\ndosage='1 tablet'\n",
    );
    let target = directory.path().join("medications.toml");
    crate::metadata::validate_medications_draft(directory.path(), &target, medications)
        .expect("conflitto osservazioni indipendente dal farmaco");
    assert!(
        crate::metadata::validate_medications_draft(directory.path(), &target, "").is_err(),
        "terapia senza farmaco"
    );
    assert!(
        crate::metadata::validate_medications_draft(
            directory.path(),
            &target,
            &format!("{medications}{medications}")
        )
        .is_err(),
        "farmaco duplicato"
    );
    directory.write("therapies.toml", "");
    directory.write(
        "medication_leaflets.toml",
        "[[unavailable]]\nmedication_id='drug-a'\nreason='non_aifa'\n",
    );
    assert!(
        crate::metadata::validate_medications_draft(directory.path(), &target, "").is_err(),
        "riferimento AIFA senza farmaco"
    );

    let error = load_curated_metadata_with_current_imports(directory.path(), &source_documents)
        .expect_err("conflitto tra punto curato e punto importato");
    let observations_path = directory.path().join("observations").display().to_string();
    let expected_italian =
        format!("{observations_path}: punto curato {point_id} in conflitto con l'importazione");
    let expected_french =
        format!("{observations_path} : le point géré {point_id} est en conflit avec l’importation");
    assert_eq!(error.message(), expected_italian);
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
}

#[test]
fn metadata_candidate_overlays_active_peers_for_cross_file_validation_without_writes() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory documenti sintetica");
    directory.write(
        "therapies.toml",
        "[[therapy]]\nmedication_id = \"drug-a\"\nrole = \"synthetic\"\n",
    );
    let active_medications = directory.path().join("medications.toml");
    directory.write(
        "medications.toml",
        "[[medication]]\nid = \"drug-a\"\nname = \"Drug A\"\n",
    );
    let active_before = std::fs::read(&active_medications).expect("file attivo sintetico");

    let invalid =
        validate_metadata_draft(directory.path(), &source_documents, &active_medications, "")
            .expect_err("terapia attiva deve rifiutare la rimozione del farmaco referenziato");
    assert!(
        invalid
            .message()
            .contains("medication_id sconosciuto drug-a")
    );
    assert_eq!(std::fs::read(&active_medications).unwrap(), active_before);

    validate_metadata_draft(
        directory.path(),
        &source_documents,
        &active_medications,
        "[[medication]]\nid = \"drug-a\"\nname = \"Drug A aggiornato\"\n",
    )
    .expect("candidato valido con terapia attiva");
    assert_eq!(std::fs::read(&active_medications).unwrap(), active_before);
}

#[test]
fn metadata_candidate_in_dynamic_observation_file_checks_series_references() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory documenti sintetica");
    directory.write(
        "observations/series.toml",
        "[[series]]\nid = \"weight\"\nname = \"Peso\"\nvalue_type = \"numeric\"\nunit = \"kg\"\n",
    );
    let candidate_path = directory.path().join("observations/synthetic-points.toml");
    let invalid = validate_metadata_draft(
        directory.path(),
        &source_documents,
        &candidate_path,
        "[[point]]\nid = \"point-a\"\nseries_id = \"height\"\nobservation_date = \"2026-01-01\"\nsource_type = \"manual\"\nsource_reference = \"journal\"\n",
    )
    .expect_err("punto dinamico deve riferire una serie esistente");
    assert!(invalid.message().contains("series_id sconosciuto height"));
    assert!(
        !candidate_path.exists(),
        "validazione in memoria senza creazione file"
    );

    validate_metadata_draft(
        directory.path(),
        &source_documents,
        &candidate_path,
        "[[point]]\nid = \"point-a\"\nseries_id = \"weight\"\nobservation_date = \"2026-01-01\"\nsource_type = \"manual\"\nsource_reference = \"journal\"\nnumeric_value = 70.5\n",
    )
    .expect("punto dinamico valido");
    assert!(
        !candidate_path.exists(),
        "il candidato non viene persistito"
    );
}

#[test]
fn metadata_candidate_path_errors_have_french_templates() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory documenti sintetica");

    let forbidden = validate_metadata_draft(
        directory.path(),
        &source_documents,
        directory.path().join("private.txt"),
        "",
    )
    .expect_err("estensione non consentita");
    assert_eq!(
        forbidden.localized_message_id().map(|id| id.as_str()),
        Some("metadata.candidate.file_type_not_editable")
    );
    assert_eq!(
        forbidden
            .localized_message(OperationLocale::FRENCH)
            .as_deref(),
        Some("ce type de fichier ne peut pas être modifié dans l’éditeur des métadonnées gérées")
    );
    assert_eq!(
        forbidden.message(),
        "tipo di file metadata non modificabile dall'editor curato"
    );

    std::fs::create_dir_all(directory.path().join("observations/imported"))
        .expect("directory importazioni sintetica");
    let imported_without_layout = validate_metadata_draft_live(
        directory.path(),
        directory.path().join("observations/imported/series.toml"),
        "",
    )
    .expect_err("candidate importato senza layout isolato attivo");
    assert_eq!(
        imported_without_layout
            .localized_message_id()
            .map(|id| id.as_str()),
        Some("metadata.candidate.imported_requires_isolated_layout")
    );
    assert!(
        imported_without_layout
            .localized_message(OperationLocale::FRENCH)
            .expect("traduzione francese")
            .contains("disposition Rust isolée active")
    );
}

#[test]
fn imported_metadata_candidate_checks_curated_cross_references_without_writes() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory documenti sintetica");
    std::fs::write(
        source_documents.join("input.csv"),
        "Date,Weight\n2026-01-02,70.5\n",
    )
    .expect("fonte sintetica");
    directory.write(
        "observation_imports.toml",
        "[[series]]\nid = \" weight \"\nname = \"Peso\"\nvalue_type = \"numeric\"\nunit = \"kg\"\n\n[[source]]\npath = \"input.csv\"\nseries_id = \" weight \"\n[source.columns]\ndate = \"Date\"\nnumeric_value = \"Weight\"\n",
    );
    crate::observation_imports::import_observations(directory.path(), &source_documents)
        .expect("output Rust isolato sintetico");
    let imported_series = directory.path().join("observations/imported/series.toml");
    let before = std::fs::read(&imported_series).expect("serie importata attiva");
    let invalid = validate_metadata_draft(
        directory.path(),
        &source_documents,
        &imported_series,
        "[[series]]\nid = \"unknown\"\nname = \"Serie non referenziata\"\nvalue_type = \"numeric\"\nunit = \"kg\"\n",
    )
    .expect_err("punti importati devono riferire una serie valida");
    assert!(invalid.message().contains("series_id sconosciuto weight"));
    assert_eq!(std::fs::read(&imported_series).unwrap(), before);

    std::fs::write(
        source_documents.join("input.csv"),
        "Date,Weight\n2026-01-02,71.5\n",
    )
    .expect("modifica sintetica fonte importata");
    let active_candidate = std::str::from_utf8(&before).expect("serie importata UTF-8");
    validate_metadata_draft_live(directory.path(), &imported_series, active_candidate)
        .expect("validazione live non verifica nuovamente la freschezza delle fonti");
    assert!(
        validate_metadata_draft(
            directory.path(),
            &source_documents,
            &imported_series,
            active_candidate,
        )
        .is_err()
    );
}

#[test]
fn legacy_import_state_is_ignored_while_curated_and_rust_outputs_load_unchanged() {
    let directory = TestDirectory::new();
    let source_documents = directory.path().join("documents");
    std::fs::create_dir_all(&source_documents).expect("directory documenti sintetica");
    std::fs::write(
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

    directory.write(
        "observations/series.toml",
        "[[series]]\nid = \"weight\"\nname = \"Peso curato\"\nvalue_type = \"numeric\"\nunit = \"kg\"\n",
    );
    directory.write(
        "observations/diary.toml",
        "[[point]]\nid = \"manual-point\"\nseries_id = \"weight\"\nobservation_date = \"2026-01-01\"\nsource_type = \"manual\"\nsource_reference = \"diario\"\nnumeric_value = 72.0\n",
    );
    directory.write(
        "observations/import_state.toml",
        "not = [a valid TOML state",
    );
    let curated_before = std::fs::read(directory.path().join("observations/series.toml"))
        .expect("serie curata prima del caricamento");
    let point_before = std::fs::read(directory.path().join("observations/diary.toml"))
        .expect("punto curato prima del caricamento");
    let state_before = std::fs::read(directory.path().join("observations/import_state.toml"))
        .expect("marcatore precedente prima del caricamento");

    let loaded = load_curated_metadata(directory.path())
        .expect("il marcatore precedente non viene interpretato");
    assert_eq!(loaded.observation_series.len(), 1);
    assert_eq!(loaded.observation_series[0].name, "Peso curato");
    assert_eq!(loaded.observation_points.len(), 2);
    assert!(
        loaded
            .observation_points
            .iter()
            .any(|point| point.id == "manual-point")
    );
    assert_eq!(
        std::fs::read(directory.path().join("observations/series.toml")).unwrap(),
        curated_before
    );
    assert_eq!(
        std::fs::read(directory.path().join("observations/diary.toml")).unwrap(),
        point_before
    );
    assert_eq!(
        std::fs::read(directory.path().join("observations/import_state.toml")).unwrap(),
        state_before
    );
}
