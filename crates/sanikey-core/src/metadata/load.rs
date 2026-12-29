//! Caricamento della directory TOML dei metadati curati.

use super::io::{CandidateFile, load_items_with_candidate};
use super::models::{CuratedMetadata, ObservationPoint};
use super::parse;
use super::validation::{validate_curated_metadata, validate_unique_ids};
use super::value::value_error;
use super::{trace_metadata_call, trace_metadata_result};
use crate::logging::{TraceField, TraceValue};
use crate::observation_imports::{
    ObservationImportLayout, current_observation_import_layout,
    current_observation_import_layout_with_candidate,
};
use crate::operation::{LocalizedMessage, OperationError, OperationLocale, OperationMessageId};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Conflitto tra due rappresentazioni di uno stesso punto, legato alla directory persona.
#[derive(Clone)]
pub struct ObservationConflict {
    /// Identificatore del punto coinvolto.
    point_id: String,
    /// Versione curata attuale.
    curated: ObservationPoint,
    /// Versione importata attuale.
    imported: ObservationPoint,
    metadata_dir: PathBuf,
}

/// Confronta gli snapshot senza perdere i bit dei valori numerici non finiti.
fn same_observation_snapshot(left: &ObservationPoint, right: &ObservationPoint) -> bool {
    trace_metadata_call(
        "metadata::same_observation_snapshot",
        || vec![TraceField::new("points", TraceValue::Secret)],
        || {
            let numbers_equal = [
                (left.numeric_value, right.numeric_value),
                (left.systolic, right.systolic),
                (left.diastolic, right.diastolic),
                (left.pulse, right.pulse),
                (left.parsed_value, right.parsed_value),
            ]
            .iter()
            .all(|(a, b)| a.map(f64::to_bits) == b.map(f64::to_bits));
            let mut a = left.clone();
            let mut b = right.clone();
            for point in [&mut a, &mut b] {
                point.numeric_value = None;
                point.systolic = None;
                point.diastolic = None;
                point.pulse = None;
                point.parsed_value = None;
            }
            numbers_equal && a == b
        },
        |equal| TraceValue::data(*equal),
    )
}

/// Confronta identità, provenienza e valori degli snapshot esatti.
impl PartialEq for ObservationConflict {
    fn eq(&self, other: &Self) -> bool {
        self.point_id == other.point_id
            && self.metadata_dir == other.metadata_dir
            && same_observation_snapshot(&self.curated, &other.curated)
            && same_observation_snapshot(&self.imported, &other.imported)
    }
}

/// Espone soltanto viste immutabili delle due versioni esaminate.
impl ObservationConflict {
    /// Identificatore del punto coinvolto.
    pub fn point_id(&self) -> &str {
        &self.point_id
    }
    /// Versione curata osservata durante la ricognizione.
    pub fn curated(&self) -> &ObservationPoint {
        &self.curated
    }
    /// Versione importata osservata durante la ricognizione.
    pub fn imported(&self) -> &ObservationPoint {
        &self.imported
    }
}

/// Evita di esporre dati sanitari nella rappresentazione di debug.
impl std::fmt::Debug for ObservationConflict {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ObservationConflict")
            .finish_non_exhaustive()
    }
}

/// Comportamento del merge dei punti per i diversi chiamanti del loader.
enum ObservationConflictPolicy<'a> {
    Strict,
    Collect(&'a mut Vec<ObservationConflict>),
    Exclude(&'a [ObservationConflict]),
}

fn load_error(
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
            let import_layout = if observations_dir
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

/// Carica soltanto farmaci e riferimenti necessari alla revisione AIFA.
///
/// I file delle osservazioni e gli altri metadati curati non partecipano a
/// questa operazione: un loro errore resta attribuito al flusso che li usa.
///
/// # Errors
///
/// Restituisce un errore se la directory o i metadati AIFA non sono validi.
pub fn load_aifa_metadata(
    metadata_dir: impl AsRef<Path>,
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    trace_metadata_call(
        "metadata::load_aifa_metadata",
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
                let path = metadata_dir.display().to_string();
                return Err(load_error(
                    format!("il percorso dei metadati non è una directory: {path}"),
                    "metadata.load.path_not_directory",
                    "il percorso dei metadati non è una directory: {path}",
                    "le chemin des métadonnées n’est pas un dossier : {path}",
                    &[("path", path)],
                ));
            }
            let metadata = CuratedMetadata {
                medications: load_items_with_candidate(
                    &metadata_dir.join("medications.toml"),
                    "medication",
                    parse::parse_medication,
                    None,
                )?,
                medication_leaflets: load_items_with_candidate(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "leaflet",
                    parse::parse_leaflet,
                    None,
                )?,
                medication_leaflet_exclusions: load_items_with_candidate(
                    &metadata_dir.join("medication_leaflets.toml"),
                    "unavailable",
                    parse::parse_exclusion,
                    None,
                )?,
                ..CuratedMetadata::default()
            };
            super::validation::validate_aifa_metadata(&metadata, metadata_dir)?;
            Ok(metadata)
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

/// Elenca tutti i punti curati/importati discordanti per una build, senza modificare i file.
///
/// # Errors
///
/// Restituisce gli errori di freschezza, lettura e validazione dei metadati.
pub fn observation_conflicts_for_build(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
) -> Result<Vec<ObservationConflict>, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_metadata_call(
        "metadata::observation_conflicts_for_build",
        || {
            vec![TraceField::new(
                "metadata_dir",
                TraceValue::path(metadata_dir),
            )]
        },
        || {
            let layout = current_observation_import_layout(metadata_dir, source_documents_dir)?;
            let mut conflicts = Vec::new();
            load_curated_metadata_with_policy(
                metadata_dir,
                layout,
                None,
                &mut ObservationConflictPolicy::Collect(&mut conflicts),
            )?;
            Ok(conflicts)
        },
        |result: &Result<Vec<ObservationConflict>, OperationError>| match result {
            Ok(conflicts) => TraceValue::data(conflicts.len()),
            Err(error) => error.trace_message_projection(),
        },
    )
}

/// Carica metadati per la build omettendo soltanto conflitti confermati e ancora identici.
///
/// # Errors
///
/// Rifiuta selezioni obsolete, conflitti non esclusi e ogni errore ordinario di validazione.
pub fn load_curated_metadata_for_build_with_exclusions(
    metadata_dir: impl AsRef<Path>,
    source_documents_dir: impl AsRef<Path>,
    exclusions: &[ObservationConflict],
) -> Result<CuratedMetadata, OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let source_documents_dir = source_documents_dir.as_ref();
    trace_metadata_call(
        "metadata::load_curated_metadata_for_build_with_exclusions",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("exclusion_count", TraceValue::data(exclusions.len())),
            ]
        },
        || {
            let layout = current_observation_import_layout(metadata_dir, source_documents_dir)?;
            load_curated_metadata_with_policy(
                metadata_dir,
                layout,
                None,
                &mut ObservationConflictPolicy::Exclude(exclusions),
            )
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
                let metadata_root = metadata_dir.canonicalize().map_err(|_| {
                    load_error(
                        "directory dei metadati non disponibile",
                        "metadata.load.directory_unavailable",
                        "directory dei metadati non disponibile",
                        "le dossier des métadonnées n’est pas disponible",
                        &[],
                    )
                })?;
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
        },
        trace_metadata_result,
    )
}

/// Valida farmaci e riferimenti dipendenti senza caricare osservazioni indipendenti.
///
/// # Errors
/// Restituisce un errore per percorsi non validi, documenti non leggibili o
/// riferimenti e identificatori incoerenti.
pub fn validate_medications_draft(
    metadata_dir: impl AsRef<Path>,
    target: impl AsRef<Path>,
    draft: &str,
) -> Result<(), OperationError> {
    let metadata_dir = metadata_dir.as_ref();
    let target = target.as_ref();
    trace_metadata_call(
        "metadata::validate_medications_draft",
        || {
            vec![
                TraceField::new("metadata_dir", TraceValue::path(metadata_dir)),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("draft", TraceValue::Secret),
            ]
        },
        || {
            let _draft_trace = super::MetadataDraftTraceGuard::enter();
            let root = metadata_dir.canonicalize().map_err(|_| {
                load_error(
                    "directory dei metadati non disponibile",
                    "metadata.load.directory_unavailable",
                    "directory dei metadati non disponibile",
                    "le dossier des métadonnées n’est pas disponible",
                    &[],
                )
            })?;
            let target = validate_metadata_candidate_path(&root, target)?;
            if target != root.join("medications.toml") {
                return Err(load_error(
                    "percorso farmaci non valido",
                    "metadata.candidate.invalid_medications_path",
                    "percorso farmaci non valido",
                    "chemin des médicaments invalide",
                    &[],
                ));
            }
            let candidate = Some(CandidateFile {
                path: &target,
                contents: draft,
            });
            let metadata = CuratedMetadata {
                medications: load_items_with_candidate(
                    &target,
                    "medication",
                    parse::parse_medication,
                    candidate,
                )?,
                medication_leaflets: load_items_with_candidate(
                    &root.join("medication_leaflets.toml"),
                    "leaflet",
                    parse::parse_leaflet,
                    candidate,
                )?,
                medication_leaflet_exclusions: load_items_with_candidate(
                    &root.join("medication_leaflets.toml"),
                    "unavailable",
                    parse::parse_exclusion,
                    candidate,
                )?,
                therapies: load_items_with_candidate(
                    &root.join("therapies.toml"),
                    "therapy",
                    parse::parse_therapy,
                    candidate,
                )?,
                ..CuratedMetadata::default()
            };
            super::validation::validate_medication_dependencies(&metadata, &root)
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
                let metadata_root = metadata_dir.canonicalize().map_err(|_| {
                    load_error(
                        "directory dei metadati non disponibile",
                        "metadata.load.directory_unavailable",
                        "directory dei metadati non disponibile",
                        "le dossier des métadonnées n’est pas disponible",
                        &[],
                    )
                })?;
                let candidate_path = validate_metadata_candidate_path(&metadata_root, target)?;
                let observations_dir = metadata_root.join("observations");
                let import_layout = if observations_dir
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
                    return Err(load_error(
                        "i file importati Rust si modificano solo con un layout Rust isolato attivo",
                        "metadata.candidate.imported_requires_isolated_layout",
                        "i file importati Rust si modificano solo con un layout Rust isolato attivo",
                        "les fichiers importés par Rust ne peuvent être modifiés qu’avec une disposition Rust isolée active",
                        &[],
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
                load_error(
                    "il candidato metadata deve essere un file",
                    "metadata.candidate.must_be_file",
                    "il candidato metadata deve essere un file",
                    "le candidat de métadonnées doit être un fichier",
                    &[],
                )
            })?;
            let parent = target.parent().ok_or_else(|| {
                load_error(
                    "directory del candidato metadata non disponibile",
                    "metadata.candidate.parent_unavailable",
                    "directory del candidato metadata non disponibile",
                    "le dossier parent du candidat de métadonnées n’est pas disponible",
                    &[],
                )
            })?;
            let parent = parent.canonicalize().map_err(|_| {
                load_error(
                    "directory del candidato metadata non disponibile",
                    "metadata.candidate.parent_unavailable",
                    "directory del candidato metadata non disponibile",
                    "le dossier parent du candidat de métadonnées n’est pas disponible",
                    &[],
                )
            })?;
            if !parent.starts_with(metadata_root) {
                return Err(load_error(
                    "il candidato metadata deve appartenere alla directory della persona",
                    "metadata.candidate.outside_person_directory",
                    "il candidato metadata deve appartenere alla directory della persona",
                    "le candidat de métadonnées doit se trouver dans le dossier de la personne",
                    &[],
                ));
            }
            let candidate = parent.join(file_name);
            if std::fs::symlink_metadata(&candidate)
                .is_ok_and(|metadata| metadata.file_type().is_symlink())
            {
                return Err(load_error(
                    "il candidato metadata non può essere un collegamento simbolico",
                    "metadata.candidate.symlink_forbidden",
                    "il candidato metadata non può essere un collegamento simbolico",
                    "le candidat de métadonnées ne peut pas être un lien symbolique",
                    &[],
                ));
            }
            let relative = candidate.strip_prefix(metadata_root).map_err(|_| {
                load_error(
                    "il candidato metadata deve appartenere alla directory della persona",
                    "metadata.candidate.outside_person_directory",
                    "il candidato metadata deve appartenere alla directory della persona",
                    "le candidat de métadonnées doit se trouver dans le dossier de la personne",
                    &[],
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
                return Err(load_error(
                    "tipo di file metadata non modificabile dall'editor curato",
                    "metadata.candidate.file_type_not_editable",
                    "tipo di file metadata non modificabile dall'editor curato",
                    "ce type de fichier ne peut pas être modifié dans l’éditeur des métadonnées gérées",
                    &[],
                ));
            }
            Ok(candidate)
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
    load_curated_metadata_with_policy(
        metadata_dir,
        import_layout,
        candidate,
        &mut ObservationConflictPolicy::Strict,
    )
}

/// Carica i metadati applicando la politica esplicita ai punti discordanti.
fn load_curated_metadata_with_policy(
    metadata_dir: impl AsRef<Path>,
    import_layout: Option<ObservationImportLayout>,
    candidate: Option<CandidateFile<'_>>,
    policy: &mut ObservationConflictPolicy<'_>,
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
                            ObservationImportLayout::RustIsolated => "rust_isolated",
                        })
                    }),
                ),
            ]
        },
        || {
            if !metadata_dir.exists() {
                if matches!(policy, ObservationConflictPolicy::Exclude(exclusions) if !exclusions.is_empty())
                {
                    return Err(stale_observation_exclusion());
                }
                return Ok(CuratedMetadata::default());
            }
            if !metadata_dir.is_dir() {
                let path = metadata_dir.display().to_string();
                return Err(load_error(
                    format!("il percorso dei metadati non è una directory: {path}"),
                    "metadata.load.path_not_directory",
                    "il percorso dei metadati non è una directory: {path}",
                    "le chemin des métadonnées n’est pas un dossier : {path}",
                    &[("path", path)],
                ));
            }
            let observations_dir = metadata_dir.join("observations");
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
                    policy,
                )?;
            } else if matches!(policy, ObservationConflictPolicy::Exclude(exclusions) if !exclusions.is_empty())
            {
                return Err(stale_observation_exclusion());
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
                    let path = metadata_dir
                        .join("observations/series.toml")
                        .display()
                        .to_string();
                    let series_id = series.id.clone();
                    return Err(load_error(
                        format!(
                            "{path}: serie curata {series_id} incompatibile con l'importazione"
                        ),
                        "observations.curated_series_import_conflict",
                        "{path}: serie curata {series_id} incompatibile con l'importazione",
                        "{path} : la série gérée {series_id} est incompatible avec l’importation",
                        &[("path", path), ("series_id", series_id)],
                    ));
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
    policy: &mut ObservationConflictPolicy<'_>,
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
        validate_unique_ids(
            "observation_point",
            curated.iter().map(|point| point.id.as_str()),
            &metadata_dir.join("observations"),
        )?;
        validate_unique_ids(
            "observation_point",
            imported.iter().map(|point| point.id.as_str()),
            &metadata_dir.join("observations/imported/points.toml"),
        )?;
        let mut excluded = HashSet::new();
        if let ObservationConflictPolicy::Exclude(selections) = &*policy {
            let mut ids = HashSet::new();
            if selections.iter().any(|selection| {
                selection.metadata_dir != metadata_dir || !ids.insert(&selection.point_id)
            }) {
                return Err(stale_observation_exclusion());
            }
        }
        let mut indexes: HashMap<String, usize> = curated
            .iter()
            .enumerate()
            .map(|(index, point)| (point.id.clone(), index))
            .collect();
        for point in imported {
            if let Some(index) = indexes.get(&point.id).copied() {
                if !same_observation_snapshot(&curated[index], &point) {
                    match &mut *policy {
                        ObservationConflictPolicy::Collect(conflicts) => {
                            conflicts.push(ObservationConflict {
                                point_id: point.id.clone(),
                                curated: curated[index].clone(),
                                imported: point.clone(),
                                metadata_dir: metadata_dir.to_path_buf(),
                            });
                            continue;
                        }
                        ObservationConflictPolicy::Exclude(selections) => {
                            if let Some(selection) = selections
                                .iter()
                                .find(|selection| selection.point_id == point.id)
                            {
                                if !same_observation_snapshot(&selection.curated, &curated[index])
                                    || !same_observation_snapshot(&selection.imported, &point)
                                {
                                    return Err(stale_observation_exclusion());
                                }
                                excluded.insert(point.id.clone());
                                continue;
                            }
                        }
                        ObservationConflictPolicy::Strict => {}
                    }
                    let observations_path = metadata_dir.join("observations").display().to_string();
                    let point_id = point.id.clone();
                    let message = format!(
                        "{observations_path}: punto curato {point_id} in conflitto con l'importazione"
                    );
                    let localized = LocalizedMessage::new(OperationMessageId::new(
                        "observations.curated_point_import_conflict",
                    ))
                    .with_template(
                        OperationLocale::ITALIAN,
                        "{observations_path}: punto curato {point_id} in conflitto con l'importazione",
                    )
                    .with_template(
                        OperationLocale::FRENCH,
                        "{observations_path} : le point géré {point_id} est en conflit avec l’importation",
                    )
                    .with_template(OperationLocale::ENGLISH, "{observations_path}: curated point {point_id} conflicts with the import")
                    .with_template(OperationLocale::GERMAN, "{observations_path}: kuratierter Punkt {point_id} steht im Konflikt mit dem Import")
                    .with_template(OperationLocale::SPANISH, "{observations_path}: el punto revisado {point_id} entra en conflicto con la importación")
                    .with_template(OperationLocale::CHINESE, "{observations_path}：人工维护的观测点 {point_id} 与导入内容冲突")
                    .with_template(OperationLocale::ARABIC, "{observations_path}: تتعارض النقطة المنقحة {point_id} مع الاستيراد")
                    .with_argument("observations_path", observations_path)
                    .with_argument("point_id", point_id);
                    return Err(value_error(message).with_localized_message(localized));
                }
            } else {
                indexes.insert(point.id.clone(), curated.len());
                curated.push(point);
            }
        }
        if let ObservationConflictPolicy::Exclude(selections) = &*policy {
            if excluded.len() != selections.len() {
                return Err(stale_observation_exclusion());
            }
            curated.retain(|point| !excluded.contains(&point.id));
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

/// Segnala una selezione di esclusione non più corrispondente ai dati attuali.
pub(super) fn stale_observation_exclusion() -> OperationError {
    load_error(
        "La selezione delle osservazioni da escludere non è più valida; riesaminare i conflitti.",
        "observations.exclusion.stale",
        "La selezione delle osservazioni da escludere non è più valida; riesaminare i conflitti.",
        "La sélection des observations à exclure n’est plus valide ; examinez à nouveau les conflits.",
        &[],
    )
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
                let path = directory.display().to_string();
                return Err(load_error(
                    format!("directory osservazioni non valida: {path}"),
                    "metadata.observations.directory_not_directory",
                    "directory osservazioni non valida: {path}",
                    "le dossier des observations n’est pas valide : {path}",
                    &[("path", path)],
                ));
            }
            let entries = fs::read_dir(directory).map_err(|cause| {
                let path = directory.display().to_string();
                let cause = cause.to_string();
                load_error(
                    format!("impossibile leggere directory osservazioni {path}: {cause}"),
                    "metadata.observations.directory_read_failed",
                    "impossibile leggere directory osservazioni {path}: {cause}",
                    "impossible de lire le dossier des observations {path} : {cause}",
                    &[("path", path), ("cause", cause)],
                )
            })?;
            let mut paths = entries
                .map(|entry| {
                    entry.map(|entry| entry.path()).map_err(|cause| {
                        let cause = cause.to_string();
                        load_error(
                            format!("directory osservazioni non leggibile: {cause}"),
                            "metadata.observations.directory_entry_failed",
                            "directory osservazioni non leggibile: {cause}",
                            "impossible de lire une entrée du dossier des observations : {cause}",
                            &[("cause", cause)],
                        )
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
