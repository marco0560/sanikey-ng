//! Caricamento della directory TOML dei metadati curati.

use super::io::load_items;
use super::models::CuratedMetadata;
use super::parse;
use super::validation::validate_curated_metadata;
use super::value::value_error;
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceValue};
use crate::observation_imports::{
    ObservationImportLayout, current_observation_import_layout,
    validate_coexisting_observation_layouts,
};
use crate::operation::OperationError;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Carica i metadati curati di una sola persona.
///
/// I file assenti producono collezioni vuote; i file presenti vengono
/// completamente analizzati e validati prima di restituire il risultato.
/// Chiamare questa funzione separatamente per ciascuna directory persona
/// mantiene distinti gli aggregati e impedisce condivisioni accidentali.
///
/// # Errors
///
/// Restituisce un errore `configuration` se la directory, un file o un
/// riferimento tra metadati non è valido.
pub fn load_curated_metadata(
    metadata_dir: impl AsRef<Path>,
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::load_curated_metadata",
        || {
            vec![TraceField::new(
                "metadata_dir",
                TraceValue::path(metadata_dir),
            )]
        },
        || {
            let observations_dir = metadata_dir.join("observations");
            validate_coexisting_observation_layouts(metadata_dir)?;
            let import_layout = if observations_dir.join("import_state.toml").is_file() {
                Some(ObservationImportLayout::PythonBaseline)
            } else if observations_dir
                .join("imported/import_state.toml")
                .is_file()
            {
                Some(ObservationImportLayout::RustIsolated)
            } else {
                None
            };
            load_curated_metadata_with_import_layout(metadata_dir, import_layout)
        },
        trace_metadata_result,
    )
}

/// Carica metadati curati e osservazioni importate verificando la freschezza
/// rispetto al manifest e ai documenti sorgente correnti.
///
/// # Errors
///
/// Restituisce un errore se gli output importati sono obsoleti, divergenti o
/// non validi, oppure se i metadati curati non possono essere caricati.
pub fn load_curated_metadata_with_current_imports(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_metadata_call(
        "metadata::load_curated_metadata_with_current_imports",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
            ]
        },
        || {
            let import_layout =
                current_observation_import_layout(metadata_dir, source_documents_dir)?;
            load_curated_metadata_with_import_layout(metadata_dir, import_layout)
        },
        trace_metadata_result,
    )
}

pub(crate) fn observation_import_layouts_match(
    metadata_dir: impl AsRef<Path>,
    expected_series: &[super::models::ObservationSeries],
    source_references: &[String],
) -> Result<bool, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::observation_import_layouts_match",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "expected_series",
                    crate::logging::trace_sensitive_text(&format!("{expected_series:#?}")),
                ),
                TraceField::new(
                    "source_references",
                    crate::logging::trace_sensitive_text(&format!("{source_references:#?}")),
                ),
            ]
        },
        || {
            let observations_dir = metadata_dir.join("observations");
            let imported_dir = observations_dir.join("imported");
            let python_series = load_items(
                &observations_dir.join("series.toml"),
                "series",
                parse::parse_observation_series,
            )?;
            let python_points = load_observation_points(&observations_dir)?;
            let rust_series = load_items(
                &imported_dir.join("series.toml"),
                "series",
                parse::parse_observation_series,
            )?;
            let rust_points = load_items(
                &imported_dir.join("points.toml"),
                "point",
                parse::parse_observation_point,
            )?;

            let expected_series_ids = expected_series
                .iter()
                .map(|series| series.id.as_str())
                .collect::<std::collections::HashSet<_>>();
            let mut python_imported_series = python_series
                .into_iter()
                .filter(|series| expected_series_ids.contains(series.id.as_str()))
                .collect::<Vec<_>>();
            let mut rust_imported_series = rust_series
                .into_iter()
                .filter(|series| expected_series_ids.contains(series.id.as_str()))
                .collect::<Vec<_>>();
            python_imported_series.sort_by(|left, right| left.id.cmp(&right.id));
            rust_imported_series.sort_by(|left, right| left.id.cmp(&right.id));
            let mut expected_series = expected_series.to_vec();
            expected_series.sort_by(|left, right| left.id.cmp(&right.id));

            let source_references = source_references
                .iter()
                .map(String::as_str)
                .collect::<std::collections::HashSet<_>>();
            let mut python_imported_points = python_points
                .into_iter()
                .filter(|point| {
                    expected_series_ids.contains(point.series_id.as_str())
                        && source_references.contains(point.source_reference.as_str())
                })
                .collect::<Vec<_>>();
            let mut rust_imported_points = rust_points;
            python_imported_points.sort_by(|left, right| left.id.cmp(&right.id));
            rust_imported_points.sort_by(|left, right| left.id.cmp(&right.id));

            Ok(python_imported_series == expected_series
                && rust_imported_series == expected_series
                && python_imported_points == rust_imported_points)
        },
        trace_metadata_result,
    )
}

pub(crate) fn load_curated_metadata_with_import_layout(
    metadata_dir: impl AsRef<Path>,
    import_layout: Option<ObservationImportLayout>,
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::load_curated_metadata_with_import_layout",
        || {
            vec![TraceField::new(
                "metadata_dir",
                TraceValue::path(metadata_dir),
            )]
        },
        || {
            if !metadata_dir.exists() {
                return Ok(CuratedMetadata::default());
            }
            if !metadata_dir.is_dir() {
                return Err(value_error(format!(
                    "il percorso dei metadati non è una directory: {}",
                    metadata_dir.display()
                )));
            }
            let observations_dir = metadata_dir.join("observations");
            if import_layout == Some(ObservationImportLayout::RustIsolated)
                && observations_dir.join("import_state.toml").is_file()
            {
                return Err(value_error(format!(
                    "output Python e Rust coesistono in {}; selezionare e riconciliare gli artefatti importati prima del caricamento",
                    observations_dir.display()
                )));
            }
            let mut metadata = CuratedMetadata {
                problems: load_items(
                    &metadata_dir.join("problems.toml"),
                    "problem",
                    parse::parse_problem,
                )?,
                medications: load_items(
                    &metadata_dir.join("medications.toml"),
                    "medication",
                    parse::parse_medication,
                )?,
                medication_leaflets: load_items(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "leaflet",
                    parse::parse_leaflet,
                )?,
                medication_leaflet_exclusions: load_items(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "unavailable",
                    parse::parse_exclusion,
                )?,
                therapies: load_items(
                    &metadata_dir.join("therapies.toml"),
                    "therapy",
                    parse::parse_therapy,
                )?,
                procedures: load_items(
                    &metadata_dir.join("procedures.toml"),
                    "procedure",
                    parse::parse_procedure,
                )?,
                observations: load_items(
                    &metadata_dir.join("observations.toml"),
                    "observation",
                    parse::parse_observation,
                )?,
                observation_series: load_items(
                    &observations_dir.join("series.toml"),
                    "series",
                    parse::parse_observation_series,
                )?,
                timeline_events: load_items(
                    &metadata_dir.join("timeline_events.toml"),
                    "event",
                    parse::parse_event,
                )?,
                document_tags: parse::parse_document_tags(
                    &metadata_dir.join("document_tags.toml"),
                )?,
                clinical_summary: parse::parse_summary(
                    &metadata_dir.join("clinical_summary.toml"),
                )?,
                ..CuratedMetadata::default()
            };
            metadata.observation_points = load_observation_points(&observations_dir)?;
            if import_layout == Some(ObservationImportLayout::RustIsolated) {
                let imported_dir = metadata_dir.join("observations/imported");
                let imported_series = load_items(
                    &imported_dir.join("series.toml"),
                    "series",
                    parse::parse_observation_series,
                )?;
                merge_imported_series(
                    &mut metadata.observation_series,
                    imported_series,
                    metadata_dir,
                )?;
                let imported_points = load_items(
                    &imported_dir.join("points.toml"),
                    "point",
                    parse::parse_observation_point,
                )?;
                merge_imported_points(
                    &mut metadata.observation_points,
                    imported_points,
                    metadata_dir,
                )?;
            }
            validate_curated_metadata(&metadata, metadata_dir)?;
            Ok(metadata)
        },
        trace_metadata_result,
    )
}

fn merge_imported_series(
    curated: &mut Vec<super::models::ObservationSeries>,
    imported: Vec<super::models::ObservationSeries>,
    metadata_dir: &Path,
) -> Result<(), OperationError> {
    let trace = crate::logging::trace_current(
        crate::logging::Component::Core,
        "metadata::merge_imported_series",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "curated_series",
                    crate::logging::trace_sensitive_text(&format!("{curated:#?}")),
                ),
                TraceField::new(
                    "imported_series",
                    crate::logging::trace_sensitive_text(&format!("{imported:#?}")),
                ),
            ]
        },
    );
    let result = (|| {
        for series in imported {
            if let Some(existing) = curated.iter().find(|item| item.id == series.id) {
                let units_match = match (&existing.unit, &series.unit) {
                    (None, None) => true,
                    (Some(left), Some(right)) => left.trim().eq_ignore_ascii_case(right.trim()),
                    _ => false,
                };
                if existing.value_type != series.value_type || !units_match {
                    return Err(value_error(format!(
                        "{}: serie curata {} incompatibile con l'importazione",
                        metadata_dir.join("observations/series.toml").display(),
                        series.id
                    )));
                }
            } else {
                curated.push(series);
            }
        }
        Ok(())
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new("outcome", trace_metadata_result(&result)),
            TraceField::new(
                "merged_series",
                crate::logging::trace_sensitive_text(&format!("{curated:#?}")),
            ),
        ]));
    }
    result
}

fn merge_imported_points(
    curated: &mut Vec<super::models::ObservationPoint>,
    imported: Vec<super::models::ObservationPoint>,
    metadata_dir: &Path,
) -> Result<(), OperationError> {
    let trace = crate::logging::trace_current(
        crate::logging::Component::Core,
        "metadata::merge_imported_points",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "curated_points",
                    crate::logging::trace_sensitive_text(&format!("{curated:#?}")),
                ),
                TraceField::new(
                    "imported_points",
                    crate::logging::trace_sensitive_text(&format!("{imported:#?}")),
                ),
            ]
        },
    );
    let result = (|| {
        let mut indexes: HashMap<String, usize> = curated
            .iter()
            .enumerate()
            .map(|(index, point)| (point.id.clone(), index))
            .collect();
        for point in imported {
            if let Some(index) = indexes.get(&point.id).copied() {
                if curated[index] != point {
                    return Err(value_error(format!(
                        "{}: punto curato {} in conflitto con l'importazione",
                        metadata_dir.join("observations").display(),
                        point.id
                    )));
                }
            } else {
                indexes.insert(point.id.clone(), curated.len());
                curated.push(point);
            }
        }
        Ok(())
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new("outcome", trace_metadata_result(&result)),
            TraceField::new(
                "merged_points",
                crate::logging::trace_sensitive_text(&format!("{curated:#?}")),
            ),
        ]));
    }
    result
}

fn load_observation_points(
    directory: &Path,
) -> Result<Vec<super::models::ObservationPoint>, OperationError> {
    trace_metadata_call(
        "metadata::load_observation_points",
        || vec![TraceField::new("directory", TraceValue::path(directory))],
        || {
            if !directory.exists() {
                return Ok(Vec::new());
            }
            if !directory.is_dir() {
                return Err(value_error(format!(
                    "directory osservazioni non valida: {}",
                    directory.display()
                )));
            }
            let entries = fs::read_dir(directory).map_err(|cause| {
                value_error(format!(
                    "impossibile leggere directory osservazioni {}: {cause}",
                    directory.display()
                ))
            })?;
            let mut paths = entries
                .map(|entry| {
                    entry.map(|entry| entry.path()).map_err(|cause| {
                        value_error(format!("directory osservazioni non leggibile: {cause}"))
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            paths.sort();
            let mut points = Vec::new();
            for path in paths {
                if path.extension().is_none_or(|extension| extension != "toml")
                    || matches!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some("series.toml" | "import_state.toml")
                    )
                {
                    continue;
                }
                points.extend(load_items(&path, "point", parse::parse_observation_point)?);
            }
            Ok(points)
        },
        trace_metadata_result,
    )
}
