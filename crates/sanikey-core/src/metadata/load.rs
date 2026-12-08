//! Caricamento della directory TOML dei metadati curati.

use super::io::{CandidateFile, load_items_with_candidate};
use super::models::CuratedMetadata;
use super::parse;
use super::validation::validate_curated_metadata;
use super::value::value_error;
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceValue};
use crate::observation_imports::{
    ObservationImportLayout, current_observation_import_layout,
    current_observation_import_layout_with_candidate, validate_coexisting_observation_layouts,
    validate_coexisting_observation_layouts_with_candidate,
};
use crate::operation::OperationError;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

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

/// Valida un singolo file metadata sostituendolo in memoria durante il caricamento.
///
/// Tutti gli altri file e gli output d'importazione correnti vengono letti dal
/// profilo attivo. Il candidato non viene scritto e il risultato passa anche
/// attraverso i controlli di riferimento fra file curati.
pub fn validate_metadata_draft(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
    target: impl AsRef<Path>,
    draft: &str,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    let target = target.as_ref();
    trace_metadata_call(
        "metadata::validate_metadata_draft",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "source_documents_dir",
                    TraceValue::path(source_documents_dir),
                ),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("draft_bytes", TraceValue::data(draft.len())),
                TraceField::new("draft", TraceValue::Secret),
            ]
        },
        || {
            let _draft_trace = super::MetadataDraftTraceGuard::enter();
            (|| {
                let metadata_root = metadata_dir
                    .canonicalize()
                    .map_err(|_| value_error("directory dei metadati non disponibile"))?;
                let candidate_path = validate_metadata_candidate_path(&metadata_root, target)?;
                let import_layout = current_observation_import_layout_with_candidate(
                    &metadata_root,
                    source_documents_dir,
                    &candidate_path,
                    draft,
                )?;
                validate_metadata_draft_with_layout(
                    &metadata_root,
                    &candidate_path,
                    draft,
                    import_layout,
                )
            })()
            .map_err(|error: OperationError| {
                OperationError::new_secret(error.code(), error.message().to_owned())
            })
        },
        trace_metadata_result,
    )
}

/// Valida un candidato senza ricalcolare la freschezza dei file importati.
///
/// Usare questa variante per la validazione interattiva a ogni modifica; prima
/// dell'applicazione usare [`validate_metadata_draft`] per includere anche la
/// verifica di manifest e fonti correnti.
pub fn validate_metadata_draft_live(
    metadata_dir: impl AsRef<Path>,
    target: impl AsRef<Path>,
    draft: &str,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let target = target.as_ref();
    trace_metadata_call(
        "metadata::validate_metadata_draft_live",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("draft_bytes", TraceValue::data(draft.len())),
                TraceField::new("draft", TraceValue::Secret),
            ]
        },
        || {
            let _draft_trace = super::MetadataDraftTraceGuard::enter();
            (|| {
                let metadata_root = metadata_dir
                    .canonicalize()
                    .map_err(|_| value_error("directory dei metadati non disponibile"))?;
                let candidate_path = validate_metadata_candidate_path(&metadata_root, target)?;
                validate_coexisting_observation_layouts_with_candidate(
                    &metadata_root,
                    &candidate_path,
                    draft,
                )?;
                let observations_dir = metadata_root.join("observations");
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
                validate_metadata_draft_with_layout(
                    &metadata_root,
                    &candidate_path,
                    draft,
                    import_layout,
                )
            })()
            .map_err(|error: OperationError| {
                OperationError::new_secret(error.code(), error.message().to_owned())
            })
        },
        trace_metadata_result,
    )
}

fn validate_metadata_draft_with_layout(
    metadata_root: &Path,
    target: &Path,
    draft: &str,
    import_layout: Option<ObservationImportLayout>,
) -> Result<(), OperationError> {
    trace_metadata_call(
        "metadata::validate_metadata_draft_with_layout",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_root)),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("draft_bytes", TraceValue::data(draft.len())),
                TraceField::new("draft", TraceValue::Secret),
            ]
        },
        || {
            (|| {
                let candidate_path = validate_metadata_candidate_path(metadata_root, target)?;
                let coexisting_candidate = candidate_path
                    .starts_with(metadata_root.join("observations/imported"))
                    && metadata_root
                        .join("observations/import_state.toml")
                        .is_file()
                    && metadata_root
                        .join("observations/imported/import_state.toml")
                        .is_file();
                if candidate_path.starts_with(metadata_root.join("observations/imported"))
                    && import_layout != Some(ObservationImportLayout::RustIsolated)
                    && !coexisting_candidate
                {
                    return Err(value_error(
                        "i file importati Rust si modificano solo con un layout Rust isolato attivo",
                    ));
                }
                let candidate = CandidateFile {
                    path: &candidate_path,
                    contents: draft,
                };
                load_curated_metadata_with_candidate(
                    metadata_root,
                    import_layout,
                    Some(candidate),
                )?;
                Ok(())
            })()
        },
        trace_metadata_result,
    )
}

fn validate_metadata_candidate_path(
    metadata_root: &Path,
    target: &Path,
) -> Result<PathBuf, OperationError> {
    trace_metadata_call(
        "metadata::validate_metadata_candidate_path",
        || {
            vec![
                TraceField::new("metadata_root", TraceValue::path(metadata_root)),
                TraceField::new("target", TraceValue::path(target)),
            ]
        },
        || {
            let target = if target.is_absolute() {
                target.to_path_buf()
            } else {
                metadata_root.join(target)
            };
            let file_name = target.file_name().ok_or_else(|| {
                super::value::value_error("il candidato metadata deve essere un file")
            })?;
            let parent = target.parent().ok_or_else(|| {
                super::value::value_error("directory del candidato metadata non disponibile")
            })?;
            let parent = parent.canonicalize().map_err(|_| {
                super::value::value_error("directory del candidato metadata non disponibile")
            })?;
            if !parent.starts_with(metadata_root) {
                return Err(super::value::value_error(
                    "il candidato metadata deve appartenere alla directory della persona",
                ));
            }
            let candidate = parent.join(file_name);
            if std::fs::symlink_metadata(&candidate)
                .is_ok_and(|metadata| metadata.file_type().is_symlink())
            {
                return Err(super::value::value_error(
                    "il candidato metadata non può essere un collegamento simbolico",
                ));
            }
            let relative = candidate.strip_prefix(metadata_root).map_err(|_| {
                super::value::value_error(
                    "il candidato metadata deve appartenere alla directory della persona",
                )
            })?;
            let allowed = match relative.components().collect::<Vec<_>>().as_slice() {
                [Component::Normal(name)] => matches!(
                    name.to_str(),
                    Some(
                        "problems.toml"
                            | "medications.toml"
                            | "medication_leaflets.toml"
                            | "therapies.toml"
                            | "procedures.toml"
                            | "observations.toml"
                            | "timeline_events.toml"
                            | "document_tags.toml"
                            | "clinical_summary.toml"
                    )
                ),
                [Component::Normal(directory), Component::Normal(name)]
                    if directory.to_str() == Some("observations") =>
                {
                    name.to_str()
                        .is_some_and(|name| name.ends_with(".toml") && name != "import_state.toml")
                }
                [
                    Component::Normal(directory),
                    Component::Normal(imported),
                    Component::Normal(name),
                ] if directory.to_str() == Some("observations")
                    && imported.to_str() == Some("imported") =>
                {
                    matches!(name.to_str(), Some("series.toml" | "points.toml"))
                }
                _ => false,
            };
            if !allowed {
                return Err(super::value::value_error(
                    "tipo di file metadata non modificabile dall'editor curato",
                ));
            }
            Ok(candidate)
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
            observation_import_layouts_match_with_candidate(
                metadata_dir,
                expected_series,
                source_references,
                None,
            )
        },
        trace_metadata_result,
    )
}

pub(crate) fn observation_import_layouts_match_with_candidate(
    metadata_dir: impl AsRef<Path>,
    expected_series: &[super::models::ObservationSeries],
    source_references: &[String],
    candidate: Option<(&Path, &str)>,
) -> Result<bool, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::observation_import_layouts_match_with_candidate",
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
                TraceField::new("candidate_present", TraceValue::data(candidate.is_some())),
                TraceField::new(
                    "candidate_bytes",
                    candidate.map_or(TraceValue::data(0), |(_, text)| {
                        TraceValue::data(text.len())
                    }),
                ),
            ]
        },
        || {
            let observations_dir = metadata_dir.join("observations");
            let imported_dir = observations_dir.join("imported");
            let candidate_file = candidate.map(|(path, contents)| CandidateFile { path, contents });
            let python_series = load_items_with_candidate(
                &observations_dir.join("series.toml"),
                "series",
                parse::parse_observation_series,
                candidate_file,
            )?;
            let python_points = load_observation_points(&observations_dir, candidate_file)?;
            let rust_series = load_items_with_candidate(
                &imported_dir.join("series.toml"),
                "series",
                parse::parse_observation_series,
                candidate_file,
            )?;
            let rust_points = load_items_with_candidate(
                &imported_dir.join("points.toml"),
                "point",
                parse::parse_observation_point,
                candidate_file,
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
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new(
                    "import_layout",
                    import_layout.map_or(TraceValue::Data(serde_json::Value::Null), |layout| {
                        TraceValue::data(match layout {
                            ObservationImportLayout::PythonBaseline => "python_baseline",
                            ObservationImportLayout::RustIsolated => "rust_isolated",
                        })
                    }),
                ),
            ]
        },
        || load_curated_metadata_with_candidate(metadata_dir, import_layout, None),
        trace_metadata_result,
    )
}

fn load_curated_metadata_with_candidate(
    metadata_dir: impl AsRef<Path>,
    import_layout: Option<ObservationImportLayout>,
    candidate: Option<CandidateFile<'_>>,
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::load_curated_metadata_with_candidate",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("candidate_present", TraceValue::data(candidate.is_some())),
                TraceField::new(
                    "import_layout",
                    import_layout.map_or(TraceValue::Data(serde_json::Value::Null), |layout| {
                        TraceValue::data(match layout {
                            ObservationImportLayout::PythonBaseline => "python_baseline",
                            ObservationImportLayout::RustIsolated => "rust_isolated",
                        })
                    }),
                ),
            ]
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
                problems: load_items_with_candidate(
                    &metadata_dir.join("problems.toml"),
                    "problem",
                    parse::parse_problem,
                    candidate,
                )?,
                medications: load_items_with_candidate(
                    &metadata_dir.join("medications.toml"),
                    "medication",
                    parse::parse_medication,
                    candidate,
                )?,
                medication_leaflets: load_items_with_candidate(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "leaflet",
                    parse::parse_leaflet,
                    candidate,
                )?,
                medication_leaflet_exclusions: load_items_with_candidate(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "unavailable",
                    parse::parse_exclusion,
                    candidate,
                )?,
                therapies: load_items_with_candidate(
                    &metadata_dir.join("therapies.toml"),
                    "therapy",
                    parse::parse_therapy,
                    candidate,
                )?,
                procedures: load_items_with_candidate(
                    &metadata_dir.join("procedures.toml"),
                    "procedure",
                    parse::parse_procedure,
                    candidate,
                )?,
                observations: load_items_with_candidate(
                    &metadata_dir.join("observations.toml"),
                    "observation",
                    parse::parse_observation,
                    candidate,
                )?,
                observation_series: load_items_with_candidate(
                    &observations_dir.join("series.toml"),
                    "series",
                    parse::parse_observation_series,
                    candidate,
                )?,
                timeline_events: load_items_with_candidate(
                    &metadata_dir.join("timeline_events.toml"),
                    "event",
                    parse::parse_event,
                    candidate,
                )?,
                document_tags: if candidate.is_some() {
                    parse::parse_document_tags_with_candidate(
                        &metadata_dir.join("document_tags.toml"),
                        candidate,
                    )?
                } else {
                    parse::parse_document_tags(&metadata_dir.join("document_tags.toml"))?
                },
                clinical_summary: if candidate.is_some() {
                    parse::parse_summary_with_candidate(
                        &metadata_dir.join("clinical_summary.toml"),
                        candidate,
                    )?
                } else {
                    parse::parse_summary(&metadata_dir.join("clinical_summary.toml"))?
                },
                ..CuratedMetadata::default()
            };
            metadata.observation_points = load_observation_points(&observations_dir, candidate)?;
            if import_layout == Some(ObservationImportLayout::RustIsolated) {
                let imported_dir = metadata_dir.join("observations/imported");
                let imported_series = load_items_with_candidate(
                    &imported_dir.join("series.toml"),
                    "series",
                    parse::parse_observation_series,
                    candidate,
                )?;
                merge_imported_series(
                    &mut metadata.observation_series,
                    imported_series,
                    metadata_dir,
                )?;
                let imported_points = load_items_with_candidate(
                    &imported_dir.join("points.toml"),
                    "point",
                    parse::parse_observation_point,
                    candidate,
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
    candidate: Option<CandidateFile<'_>>,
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
            if let Some(candidate_path) = candidate.map(|candidate| candidate.path)
                && candidate_path.parent() == Some(directory)
                && candidate_path
                    .extension()
                    .is_some_and(|extension| extension == "toml")
                && !matches!(
                    candidate_path.file_name().and_then(|name| name.to_str()),
                    Some("series.toml" | "import_state.toml")
                )
                && !paths.contains(&candidate_path.to_path_buf())
            {
                paths.push(candidate_path.to_path_buf());
            }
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
                points.extend(load_items_with_candidate(
                    &path,
                    "point",
                    parse::parse_observation_point,
                    candidate,
                )?);
            }
            Ok(points)
        },
        trace_metadata_result,
    )
}
