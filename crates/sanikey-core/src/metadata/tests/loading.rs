//! Casi di caricamento e isolamento delle directory metadata.

use super::common::{TestDirectory, metadata};
use crate::metadata::{
    load_curated_metadata, validate_metadata_draft, validate_metadata_draft_live,
};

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
fn coexisting_import_layout_accepts_semantically_equivalent_candidate_and_rejects_divergence() {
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

    let observations = directory.path().join("observations");
    let imported = observations.join("imported");
    std::fs::copy(
        imported.join("series.toml"),
        observations.join("series.toml"),
    )
    .expect("serie Python sintetica");
    std::fs::copy(
        imported.join("points.toml"),
        observations.join("weight.toml"),
    )
    .expect("punti Python sintetici");
    std::fs::copy(
        imported.join("import_state.toml"),
        observations.join("import_state.toml"),
    )
    .expect("stato Python sintetico");
    let imported_series = imported.join("series.toml");
    let active = std::fs::read_to_string(&imported_series).expect("serie importata attiva");

    validate_metadata_draft(
        directory.path(),
        &source_documents,
        &imported_series,
        &active,
    )
    .expect("il candidato semanticamente identico mantiene i layout equivalenti");

    let divergent = active.replace("name = \"Peso\"", "name = \"Peso modificato\"");
    assert_ne!(divergent, active, "candidato differente dalla serie attiva");
    let error = validate_metadata_draft(
        directory.path(),
        &source_documents,
        &imported_series,
        &divergent,
    )
    .expect_err("un candidato Rust divergente deve essere rifiutato");
    assert!(error.message().contains("diverge"));
}

#[test]
fn coexisting_import_candidate_can_reconcile_divergent_layout_without_writes() {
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

    let observations = directory.path().join("observations");
    let imported = observations.join("imported");
    std::fs::copy(
        imported.join("series.toml"),
        observations.join("series.toml"),
    )
    .expect("serie Python sintetica");
    std::fs::copy(
        imported.join("points.toml"),
        observations.join("weight.toml"),
    )
    .expect("punti Python sintetici");
    std::fs::copy(
        imported.join("import_state.toml"),
        observations.join("import_state.toml"),
    )
    .expect("stato Python sintetico");

    let imported_series = imported.join("series.toml");
    let python_series =
        std::fs::read_to_string(observations.join("series.toml")).expect("serie Python attiva");
    let divergent = python_series.replace("name = \"Peso\"", "name = \"Peso Rust\"");
    std::fs::write(&imported_series, &divergent).expect("divergenza sintetica Rust");
    let rust_before = std::fs::read(&imported_series).expect("serie Rust prima della prova");
    let python_before =
        std::fs::read(observations.join("series.toml")).expect("serie Python prima della prova");

    validate_metadata_draft_live(directory.path(), &imported_series, &python_series)
        .expect("la sostituzione del candidato riallinea il layout live");
    validate_metadata_draft(
        directory.path(),
        &source_documents,
        &imported_series,
        &python_series,
    )
    .expect("la sostituzione del candidato riallinea il layout completo");
    crate::observation_imports::validate_import_draft_for_apply(
        directory.path(),
        &source_documents,
        &imported_series,
        &python_series,
    )
    .expect("la validazione import verifica anche freschezza e riferimenti");

    let still_divergent = python_series.replace("name = \"Peso\"", "name = \"Peso candidato\"");
    assert!(
        validate_metadata_draft_live(directory.path(), &imported_series, &still_divergent).is_err(),
        "validazione live blocca il candidato ancora divergente"
    );
    let error = validate_metadata_draft(
        directory.path(),
        &source_documents,
        &imported_series,
        &still_divergent,
    )
    .expect_err("un candidato ancora divergente resta bloccato");
    assert!(error.message().contains("divergenti"));
    assert_eq!(std::fs::read(&imported_series).unwrap(), rust_before);
    assert_eq!(
        std::fs::read(observations.join("series.toml")).unwrap(),
        python_before
    );
}
