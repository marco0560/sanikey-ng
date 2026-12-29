//! Validazione di identificatori e riferimenti tra file curati.

use super::models::CuratedMetadata;
use super::value::value_error;
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceValue, trace_sensitive_text};
use crate::operation::{LocalizedMessage, OperationError, OperationLocale, OperationMessageId};
use std::collections::BTreeSet;
use std::path::Path;

fn validation_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = crate::metadata::localization::translate_message(
        id,
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
    );
    for (name, value) in arguments {
        localized = localized.with_argument(name, value.clone());
    }
    value_error(message).with_localized_message(localized)
}

pub(super) fn validate_curated_metadata(
    metadata: &CuratedMetadata,
    metadata_dir: &Path,
) -> Result<(), OperationError> {
    trace_metadata_call(
        "metadata::validate_curated_metadata",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("metadata", trace_sensitive_text(&format!("{metadata:#?}"))),
            ]
        },
        || {
            validate_medication_dependencies(metadata, metadata_dir)?;
            validate_unique_ids(
                "problem",
                metadata.problems.iter().map(|item| item.id.as_str()),
                &metadata_dir.join("problems.toml"),
            )?;
            validate_unique_ids(
                "procedure",
                metadata.procedures.iter().map(|item| item.id.as_str()),
                &metadata_dir.join("procedures.toml"),
            )?;
            validate_unique_ids(
                "observation",
                metadata.observations.iter().map(|item| item.id.as_str()),
                &metadata_dir.join("observations.toml"),
            )?;
            let series = validate_unique_ids(
                "observation_series",
                metadata
                    .observation_series
                    .iter()
                    .map(|item| item.id.as_str()),
                &metadata_dir.join("observations/series.toml"),
            )?;
            validate_unique_ids(
                "observation_point",
                metadata
                    .observation_points
                    .iter()
                    .map(|item| item.id.as_str()),
                &metadata_dir.join("observations"),
            )?;
            for point in &metadata.observation_points {
                if !series.contains(point.series_id.as_str()) {
                    let path = metadata_dir.join("observations").display().to_string();
                    let point_id = point.id.clone();
                    let series_id = point.series_id.clone();
                    return Err(validation_error(
                        format!(
                            "{path}: observation point {point_id} referenzia series_id sconosciuto {series_id}"
                        ),
                        "metadata.validation.observation_point_unknown_series",
                        "{path}: observation point {point_id} referenzia series_id sconosciuto {series_id}",
                        "{path} : le point d’observation {point_id} référence un series_id inconnu {series_id}",
                        &[
                            ("path", path),
                            ("point_id", point_id),
                            ("series_id", series_id),
                        ],
                    ));
                }
            }
            validate_unique_ids(
                "event",
                metadata.timeline_events.iter().map(|item| item.id.as_str()),
                &metadata_dir.join("timeline_events.toml"),
            )?;
            Ok(())
        },
        trace_metadata_result,
    )
}

pub(super) fn validate_medication_dependencies(
    metadata: &CuratedMetadata,
    metadata_dir: &Path,
) -> Result<(), OperationError> {
    let medications = validate_aifa_metadata(metadata, metadata_dir)?;
    validate_unique_ids(
        "therapy",
        metadata.therapies.iter().map(|item| item.id.as_str()),
        &metadata_dir.join("therapies.toml"),
    )?;
    for therapy in &metadata.therapies {
        if !medications.contains(therapy.medication_id.as_str()) {
            let path = metadata_dir.join("therapies.toml").display().to_string();
            let therapy_id = therapy.id.clone();
            let medication_id = therapy.medication_id.clone();
            return Err(validation_error(
                format!(
                    "{path}: therapy {therapy_id} referenzia medication_id sconosciuto {medication_id}"
                ),
                "metadata.validation.therapy_unknown_medication",
                "{path}: therapy {therapy_id} referenzia medication_id sconosciuto {medication_id}",
                "{path} : la thérapie {therapy_id} référence un medication_id inconnu {medication_id}",
                &[
                    ("path", path),
                    ("therapy_id", therapy_id),
                    ("medication_id", medication_id),
                ],
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_aifa_metadata<'a>(
    metadata: &'a CuratedMetadata,
    metadata_dir: &Path,
) -> Result<BTreeSet<&'a str>, OperationError> {
    trace_metadata_call(
        "metadata::validate_aifa_metadata",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("metadata", trace_sensitive_text(&format!("{metadata:#?}"))),
            ]
        },
        || {
            let medications = validate_unique_ids(
                "medication",
                metadata.medications.iter().map(|item| item.id.as_str()),
                &metadata_dir.join("medications.toml"),
            )?;
            let exclusions = validate_unique_ids(
                "medication_leaflet_unavailable",
                metadata
                    .medication_leaflet_exclusions
                    .iter()
                    .map(|item| item.medication_id.as_str()),
                &metadata_dir.join("medication_leaflets.toml"),
            )?;
            let references = validate_unique_ids(
                "medication_leaflet",
                metadata
                    .medication_leaflets
                    .iter()
                    .map(|item| item.medication_id.as_str()),
                &metadata_dir.join("medication_leaflets.toml"),
            )?;
            if let Some(overlap) = references.intersection(&exclusions).next() {
                let path = metadata_dir
                    .join("medication_leaflets.toml")
                    .display()
                    .to_string();
                let medication_id = (*overlap).to_owned();
                return Err(validation_error(
                    format!(
                        "{path}: medication_id con riferimento AIFA e stato non_aifa: {medication_id}"
                    ),
                    "metadata.validation.aifa_reference_exclusion_overlap",
                    "{path}: medication_id con riferimento AIFA e stato non_aifa: {medication_id}",
                    "{path} : le medication_id possède à la fois une notice AIFA et le statut non_aifa : {medication_id}",
                    &[("path", path), ("medication_id", medication_id)],
                ));
            }
            for medication_id in &references {
                if !medications.contains(medication_id) {
                    let path = metadata_dir
                        .join("medication_leaflets.toml")
                        .display()
                        .to_string();
                    return Err(validation_error(
                        format!(
                            "{path}: riferimento AIFA per medication_id sconosciuto {medication_id}"
                        ),
                        "metadata.validation.aifa_reference_unknown_medication",
                        "{path}: riferimento AIFA per medication_id sconosciuto {medication_id}",
                        "{path} : la référence AIFA vise un medication_id inconnu {medication_id}",
                        &[
                            ("path", path),
                            ("medication_id", (*medication_id).to_owned()),
                        ],
                    ));
                }
            }
            for medication_id in &exclusions {
                if !medications.contains(medication_id) {
                    let path = metadata_dir
                        .join("medication_leaflets.toml")
                        .display()
                        .to_string();
                    return Err(validation_error(
                        format!(
                            "{path}: stato non_aifa per medication_id sconosciuto {medication_id}"
                        ),
                        "metadata.validation.aifa_exclusion_unknown_medication",
                        "{path}: stato non_aifa per medication_id sconosciuto {medication_id}",
                        "{path} : le statut non_aifa vise un medication_id inconnu {medication_id}",
                        &[
                            ("path", path),
                            ("medication_id", (*medication_id).to_owned()),
                        ],
                    ));
                }
            }
            Ok(medications)
        },
        trace_metadata_result,
    )
}

pub(super) fn validate_unique_ids<'a>(
    label: &str,
    ids: impl IntoIterator<Item = &'a str>,
    path: &Path,
) -> Result<BTreeSet<&'a str>, OperationError> {
    trace_metadata_call(
        "metadata::validate_unique_ids",
        || {
            vec![
                TraceField::new("label", TraceValue::data(label)),
                TraceField::new("path", TraceValue::path(path)),
            ]
        },
        || {
            let mut seen = BTreeSet::new();
            for item_id in ids {
                if !seen.insert(item_id) {
                    let path = path.display().to_string();
                    return Err(validation_error(
                        format!("{path}: id {label} duplicato: {item_id}"),
                        "metadata.validation.duplicate_id",
                        "{path}: id {label} duplicato: {item_id}",
                        "{path} : l’identifiant {label} est dupliqué : {item_id}",
                        &[
                            ("path", path),
                            ("label", label.to_owned()),
                            ("item_id", item_id.to_owned()),
                        ],
                    ));
                }
            }
            Ok(seen)
        },
        trace_metadata_result,
    )
}
