//! Errori di parsing e riferimenti tra i metadati curati.

use super::common::{TestDirectory, error_message, metadata};
use crate::metadata::load_curated_metadata;
use crate::operation::{OperationError, OperationLocale};

fn assert_localized_error(error: &OperationError, id: &str, raw_detail: &str, french_detail: &str) {
    assert!(error.message().contains(raw_detail), "{}", error.message());
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some(id)
    );
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("template francese disponibile");
    assert!(french.contains(french_detail), "{french}");
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let translated = error
            .localized_message(locale)
            .expect("translated metadata error");
        assert!(!translated.is_empty());
        assert!(!translated.contains("{path}"));
        assert!(!translated.contains("{cause}"));
    }
    assert_eq!(error.localized_message(OperationLocale::new("ja")), None);
}

#[test]
fn load_curated_metadata_rejects_malformed_items() {
    let directory = TestDirectory::new();
    directory.write("problems.toml", "[[problem]]\nid='missing-title'\n");

    let error = error_message(directory.path());

    assert!(error.contains("title"));
}

#[test]
fn load_curated_metadata_rejects_invalid_toml() {
    let directory = TestDirectory::new();
    directory.write("therapies.toml", "[[therapy]\nid='broken'\n");

    let path = directory.path().join("therapies.toml");
    let error = load_curated_metadata(directory.path()).expect_err("TOML non valido");

    assert!(error.message().contains("TOML non valido"));
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.io.invalid_toml")
    );
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("traduzione francese senza fallback");
    assert!(french.contains("TOML invalide dans"));
    assert!(french.contains(&path.display().to_string()));
    let detail = error
        .message()
        .strip_prefix(&format!("TOML non valido in {}: ", path.display()))
        .expect("dettaglio TOML conservato");
    assert!(french.contains(detail));
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let translated = error
            .localized_message(locale)
            .expect("translated metadata error");
        assert!(!translated.is_empty());
        assert!(!translated.contains("{path}"));
        assert!(!translated.contains("{cause}"));
    }
    assert_eq!(error.localized_message(OperationLocale::new("ja")), None);
}

#[test]
fn load_curated_metadata_localizes_non_array_sections() {
    let section_case = TestDirectory::new();
    section_case.write("problems.toml", "[problem]\nid='synthetic'\n");
    let section_error =
        load_curated_metadata(section_case.path()).expect_err("sezione problema non array");
    assert_eq!(
        section_error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.io.record_list_required")
    );
    let french = section_error
        .localized_message(OperationLocale::FRENCH)
        .expect("traduzione lista record");
    assert!(french.contains("problems.toml"));
    assert!(french.contains("problem doit être un tableau de tables"));
    assert!(
        section_error
            .message()
            .contains("problem deve essere un array di tabelle")
    );
}

#[test]
fn load_curated_metadata_preserves_read_failure_details_in_french() {
    let directory = TestDirectory::new();
    let path = directory.path().join("problems.toml");
    std::fs::create_dir(&path).expect("directory sintetica al posto del file metadata");

    let error = load_curated_metadata(directory.path()).expect_err("lettura directory come TOML");
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.io.read_failed")
    );
    let prefix = format!("impossibile leggere metadati {}: ", path.display());
    let detail = error
        .message()
        .strip_prefix(&prefix)
        .expect("dettaglio errore di lettura conservato");
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("traduzione errore di lettura");
    assert!(french.starts_with(&format!(
        "impossible de lire les métadonnées {} : ",
        path.display()
    )));
    assert!(french.ends_with(detail));
}

#[test]
fn load_curated_metadata_localizes_unsupported_exclusion_reason() {
    let directory = TestDirectory::new();
    directory.write(
        "medication_leaflets.toml",
        "[[unavailable]]\nmedication_id='synthetic'\nreason='synthetic_reason'\n",
    );

    let error = load_curated_metadata(directory.path()).expect_err("motivo non supportato");
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.parse.exclusion_reason_unsupported")
    );
    let french = error
        .localized_message(OperationLocale::FRENCH)
        .expect("traduzione motivo");
    assert!(french.contains("synthetic_reason"));
    assert!(french.contains("n’est pas pris en charge"));
    assert!(
        error
            .message()
            .contains("reason non supportato: synthetic_reason")
    );
}

#[test]
fn load_curated_metadata_localizes_document_tags_and_summary_type_errors() {
    let tags_case = TestDirectory::new();
    tags_case.write("document_tags.toml", "tags = 'invalid'\n");
    let tags_error = load_curated_metadata(tags_case.path()).expect_err("tags non tabella");
    assert_eq!(
        tags_error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.parse.document_tags_table_required")
    );
    assert!(
        tags_error
            .localized_message(OperationLocale::FRENCH)
            .expect("traduzione tags")
            .contains("tags doit être une table")
    );

    let summary_case = TestDirectory::new();
    summary_case.write("clinical_summary.toml", "summary = 42\n");
    let summary_error =
        load_curated_metadata(summary_case.path()).expect_err("summary non stringa");
    assert_eq!(
        summary_error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.parse.summary_string_required")
    );
    assert!(
        summary_error
            .localized_message(OperationLocale::FRENCH)
            .expect("traduzione sintesi")
            .contains("summary doit être une chaîne")
    );
}

#[test]
fn load_curated_metadata_rejects_a_file_instead_of_directory() {
    let directory = TestDirectory::new();
    directory.write("not-a-directory", "metadata fixture");

    let path = directory.path().join("not-a-directory");
    let error = load_curated_metadata(&path).expect_err("il percorso è un file");

    assert_eq!(
        error.message(),
        format!(
            "il percorso dei metadati non è una directory: {}",
            path.display()
        )
    );
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("metadata.load.path_not_directory")
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some(
            format!(
                "le chemin des métadonnées n’est pas un dossier : {}",
                path.display()
            )
            .as_str()
        )
    );
}

#[test]
fn load_curated_metadata_generates_stable_therapy_ids() {
    let directory = TestDirectory::new();
    directory.write(
        "medications.toml",
        "[[medication]]\nid='atenololo'\nname='Atenololo'\n",
    );
    directory.write(
        "therapies.toml",
        "[[therapy]]\nmedication_id='atenololo'\nrole='antipertensivo'\n\n[[therapy]]\nmedication_id='atenololo'\nrole='cardioprotezione'\n",
    );

    let loaded = metadata(directory.path());

    assert_eq!(
        loaded
            .therapies
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["therapy-atenololo-1", "therapy-atenololo-2"]
    );
    assert_eq!(loaded.therapies[0].role.as_deref(), Some("antipertensivo"));
}

#[test]
fn load_curated_metadata_rejects_duplicate_ids() {
    let directory = TestDirectory::new();
    directory.write(
        "medications.toml",
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    );
    directory.write(
        "therapies.toml",
        "[[therapy]]\nid='duplicate'\nmedication_id='drug-a'\n\n[[therapy]]\nid='duplicate'\nmedication_id='drug-a'\n",
    );

    let error = load_curated_metadata(directory.path()).expect_err("ID therapy duplicato");

    assert_localized_error(
        &error,
        "metadata.validation.duplicate_id",
        "id therapy duplicato: duplicate",
        "l’identifiant therapy est dupliqué : duplicate",
    );
}

#[test]
fn load_curated_metadata_rejects_unknown_medication_reference() {
    let directory = TestDirectory::new();
    directory.write("therapies.toml", "[[therapy]]\nmedication_id='missing'\n");

    let error = load_curated_metadata(directory.path()).expect_err("riferimento medication ignoto");

    assert_localized_error(
        &error,
        "metadata.validation.therapy_unknown_medication",
        "therapy therapy-missing-1 referenzia medication_id sconosciuto missing",
        "la thérapie therapy-missing-1 référence un medication_id inconnu missing",
    );
}

#[test]
fn load_curated_metadata_rejects_aifa_and_non_aifa_overlap() {
    let directory = TestDirectory::new();
    directory.write(
        "medications.toml",
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    );
    directory.write(
        "medication_leaflets.toml",
        "[[leaflet]]\nmedication_id='drug-a'\ncodice_sis='123'\naic6='456'\n\n[[unavailable]]\nmedication_id='drug-a'\n",
    );

    let error =
        load_curated_metadata(directory.path()).expect_err("riferimento e stato incompatibili");

    assert_localized_error(
        &error,
        "metadata.validation.aifa_reference_exclusion_overlap",
        "medication_id con riferimento AIFA e stato non_aifa: drug-a",
        "le medication_id possède à la fois une notice AIFA et le statut non_aifa : drug-a",
    );
}

#[test]
fn load_curated_metadata_rejects_point_with_unknown_series() {
    let directory = TestDirectory::new();
    directory.write(
        "observations/points.toml",
        "[[point]]\nid='point-a'\nseries_id='missing'\nobservation_date='2026-01-01'\nsource_type='manual'\nsource_reference='journal'\n",
    );

    let error = load_curated_metadata(directory.path()).expect_err("serie sconosciuta");

    assert_localized_error(
        &error,
        "metadata.validation.observation_point_unknown_series",
        "observation point point-a referenzia series_id sconosciuto missing",
        "le point d’observation point-a référence un series_id inconnu missing",
    );
}

#[test]
fn load_curated_metadata_rejects_aifa_reference_and_exclusion_for_unknown_medications() {
    let reference_case = TestDirectory::new();
    reference_case.write(
        "medication_leaflets.toml",
        "[[leaflet]]\nmedication_id='unknown-reference'\ncodice_sis='123'\naic6='456'\n",
    );
    let reference_error =
        load_curated_metadata(reference_case.path()).expect_err("riferimento AIFA orfano");
    assert_localized_error(
        &reference_error,
        "metadata.validation.aifa_reference_unknown_medication",
        "riferimento AIFA per medication_id sconosciuto unknown-reference",
        "la référence AIFA vise un medication_id inconnu unknown-reference",
    );

    let exclusion_case = TestDirectory::new();
    exclusion_case.write(
        "medication_leaflets.toml",
        "[[unavailable]]\nmedication_id='unknown-exclusion'\n",
    );
    let exclusion_error =
        load_curated_metadata(exclusion_case.path()).expect_err("esclusione AIFA orfana");
    assert_localized_error(
        &exclusion_error,
        "metadata.validation.aifa_exclusion_unknown_medication",
        "stato non_aifa per medication_id sconosciuto unknown-exclusion",
        "le statut non_aifa vise un medication_id inconnu unknown-exclusion",
    );
}
