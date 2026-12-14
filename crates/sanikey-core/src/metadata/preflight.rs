//! Preparazione completa dei metadati prima del lavoro sui documenti.

use super::load::{
    ObservationConflict, load_curated_metadata, load_curated_metadata_for_build_with_exclusions,
    load_curated_metadata_with_current_imports, stale_observation_exclusion,
};
use super::models::CuratedMetadata;
use super::{trace_metadata_call, trace_metadata_result};
use crate::config::AccountsConfig;
use crate::logging::{TraceField, TraceValue};
use crate::operation::OperationError;
use crate::privacy::validate_runtime_privacy;
use std::path::Path;

/// Metadati validati e associati a una sola persona abilitata.
#[derive(Clone, Debug, PartialEq)]
pub struct PersonMetadata {
    /// Identificatore tecnico della persona.
    pub person_id: String,
    /// Aggregato indipendente caricato dalla sua directory metadata.
    pub metadata: CuratedMetadata,
}

/// Valida privacy e metadati di tutte le persone abilitate prima di elaborare.
///
/// Il vettore viene restituito solo se ogni persona supera il preflight: un
/// errore non espone risultati parziali a una fase di elaborazione successiva.
/// Non esegue controlli Git; la scansione dei contenuti candidati alla
/// pubblicazione è riservata agli strumenti di sviluppo.
///
/// # Errors
///
/// Restituisce il primo errore privacy o configuration rilevato.
pub fn prepare_people_metadata(
    config: &AccountsConfig,
    repo_root: impl AsRef<Path>,
) -> Result<Vec<PersonMetadata>, OperationError> {
    let repo_root = repo_root.as_ref();
    trace_metadata_call(
        "metadata::prepare_people_metadata",
        || {
            vec![
                TraceField::new("repo_root", TraceValue::path(repo_root)),
                TraceField::new("config_path", TraceValue::path(&config.path)),
            ]
        },
        || prepare_people_metadata_inner(config, repo_root, false, None),
        trace_metadata_result,
    )
}

/// Valida privacy e metadati per il preflight con esclusioni esplicite per persona.
///
/// # Errors
///
/// Rifiuta selezioni obsolete e qualunque errore non coperto dall'esclusione.
pub fn prepare_people_metadata_with_observation_exclusions(
    config: &AccountsConfig,
    repo_root: impl AsRef<Path>,
    exclusions: &std::collections::HashMap<String, Vec<ObservationConflict>>,
) -> Result<Vec<PersonMetadata>, OperationError> {
    let repo_root = repo_root.as_ref();
    trace_metadata_call(
        "metadata::prepare_people_metadata_with_observation_exclusions",
        || {
            vec![
                TraceField::new("repo_root", TraceValue::path(repo_root)),
                TraceField::new("person_count", TraceValue::data(exclusions.len())),
            ]
        },
        || prepare_people_metadata_inner(config, repo_root, false, Some(exclusions)),
        trace_metadata_result,
    )
}

pub(crate) fn prepare_people_metadata_for_build(
    config: &AccountsConfig,
    repo_root: impl AsRef<Path>,
) -> Result<Vec<PersonMetadata>, OperationError> {
    let repo_root = repo_root.as_ref();
    trace_metadata_call(
        "metadata::prepare_people_metadata_for_build",
        || {
            vec![
                TraceField::new("repo_root", TraceValue::path(repo_root)),
                TraceField::new("config_path", TraceValue::path(&config.path)),
            ]
        },
        || prepare_people_metadata_inner(config, repo_root, true, None),
        trace_metadata_result,
    )
}

fn prepare_people_metadata_inner(
    config: &AccountsConfig,
    repo_root: &Path,
    require_current_imports: bool,
    exclusions: Option<&std::collections::HashMap<String, Vec<ObservationConflict>>>,
) -> Result<Vec<PersonMetadata>, OperationError> {
    trace_metadata_call(
        "metadata::prepare_people_metadata_inner",
        || {
            let mut fields = vec![
                TraceField::new("repo_root", TraceValue::path(repo_root)),
                TraceField::new("config_path", TraceValue::path(&config.path)),
                TraceField::new(
                    "require_current_imports",
                    TraceValue::data(require_current_imports),
                ),
            ];
            for person in config.enabled_people() {
                fields.push(TraceField::new(
                    "person_id",
                    TraceValue::data(person.id.as_str()),
                ));
                fields.push(TraceField::new(
                    "metadata_directory",
                    TraceValue::path(&person.metadata_directory),
                ));
            }
            fields
        },
        || {
            validate_runtime_privacy(config, repo_root)?;
            if exclusions.is_some_and(|selected| {
                selected
                    .keys()
                    .any(|id| !config.enabled_people().any(|person| &person.id == id))
            }) {
                return Err(stale_observation_exclusion());
            }
            config
                .enabled_people()
                .map(|person| {
                    let metadata =
                        if let Some(selected) = exclusions.and_then(|all| all.get(&person.id)) {
                            load_curated_metadata_for_build_with_exclusions(
                                &person.metadata_directory,
                                &person.source_documents,
                                selected,
                            )?
                        } else if require_current_imports {
                            load_curated_metadata_with_current_imports(
                                &person.metadata_directory,
                                &person.source_documents,
                            )?
                        } else {
                            load_curated_metadata(&person.metadata_directory)?
                        };
                    Ok(PersonMetadata {
                        person_id: person.id.clone(),
                        metadata,
                    })
                })
                .collect()
        },
        trace_metadata_result,
    )
}
