//! Read-only semantic validation adapters for configuration editor drafts.

use super::sections::parse_search_dictionary_data;
use super::trace::{trace_config_call, trace_path, trace_sensitive_text, trace_toml_value};
use super::validation::{error, error_with_template};
use super::{AccountsConfig, PersonConfig, SearchDictionary, parse_accounts_data};
use crate::logging::{Component, TraceField, TraceValue, trace_current};
use crate::operation::{ErrorCode, OperationError};
use crate::parameter_rules::{
    ParameterRules, load_parameter_rules, merge_parameter_rules, parse_parameter_rules_text,
};
use std::fs;
use std::path::{Path, PathBuf};
use toml::Value;

/// Identifies which effective parameter-rules file a draft replaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParameterRulesDraftTarget {
    /// The rules shared beside the effective search dictionary.
    Common,
    /// The selected person's metadata `parameters.toml` file.
    Patient,
}

/// Parses and validates an account TOML draft and every person's effective rules.
///
/// This reads referenced active dictionaries and rules but never writes files.
/// `selected_person_id` is contextual UI state only; an absent or renamed ID does
/// not prevent repair-mode validation. The returned value is fully parsed.
pub fn validate_accounts_draft(
    contents: &str,
    source_path: &Path,
    selected_person_id: Option<&str>,
) -> Result<AccountsConfig, OperationError> {
    trace_config_call!(
        "config::validate_accounts_draft",
        [],
        paths ["source_path" => source_path],
        fields ["draft" => trace_draft_contents(contents), "selected_person_id" => selected_person_id.map(trace_sensitive_text).unwrap_or(TraceValue::Data(serde_json::Value::Null))],
        result_trace trace_draft_result,
        || {
            let accounts = parse_accounts_draft(contents, source_path)?;
            let _contextual_selection = selected_person_id;
            validate_all_effective_rules(&accounts)?;
            Ok(accounts)
        }
    )
}

/// Validates persisted account edits together with reconciled session-only paths.
///
/// Session fields are retained by stable person ID only when that field is
/// unchanged between `persisted_baseline` and the candidate. A changed persisted
/// value wins. Effective rules are validated for both configurations.
pub fn validate_accounts_draft_with_session(
    contents: &str,
    source_path: &Path,
    selected_person_id: Option<&str>,
    persisted_baseline: &AccountsConfig,
    effective_session: &AccountsConfig,
) -> Result<AccountsConfig, OperationError> {
    trace_config_call!(
        "config::validate_accounts_draft_with_session",
        [],
        paths ["source_path" => source_path],
        fields [
            "draft" => trace_draft_contents(contents),
            "selected_person_id" => selected_person_id.map(trace_sensitive_text).unwrap_or(TraceValue::Data(serde_json::Value::Null)),
            "baseline_person_count" => TraceValue::Data(serde_json::json!(persisted_baseline.people.len())),
            "session_person_count" => TraceValue::Data(serde_json::json!(effective_session.people.len())),
        ],
        result_trace trace_draft_result,
        || {
            let candidate = parse_accounts_draft(contents, source_path)?;
            validate_all_effective_rules(&candidate)?;
            let reconciled = reconcile_session_overrides(
                &candidate,
                persisted_baseline,
                effective_session,
            );
            validate_all_effective_rules(&reconciled)?;
            let _contextual_selection = selected_person_id;
            Ok(candidate)
        }
    )
}

fn parse_accounts_draft(
    contents: &str,
    source_path: &Path,
) -> Result<AccountsConfig, OperationError> {
    trace_config_call!(
        "config::drafts::parse_accounts_draft",
        [],
        paths ["source_path" => source_path],
        fields ["draft" => trace_draft_contents(contents)],
        result_trace trace_draft_result,
        || {
            let data = parse_draft_toml(contents, source_path)?;
            parse_accounts_data(&data, source_path)
        }
    )
}

fn validate_all_effective_rules(accounts: &AccountsConfig) -> Result<(), OperationError> {
    trace_config_call!(
        "config::drafts::validate_all_effective_rules",
        [],
        paths [],
        fields ["person_count" => TraceValue::Data(serde_json::json!(accounts.people.len()))],
        result_trace trace_draft_result,
        || {
            for person in &accounts.people {
                validate_effective_rules(person)?;
            }
            Ok(())
        }
    )
}

fn reconcile_session_overrides(
    candidate: &AccountsConfig,
    persisted_baseline: &AccountsConfig,
    effective_session: &AccountsConfig,
) -> AccountsConfig {
    trace_config_call!(
        "config::drafts::reconcile_session_overrides",
        [],
        paths [],
        fields [
            "candidate_person_count" => TraceValue::Data(serde_json::json!(candidate.people.len())),
            "baseline_person_count" => TraceValue::Data(serde_json::json!(persisted_baseline.people.len())),
            "session_person_count" => TraceValue::Data(serde_json::json!(effective_session.people.len())),
        ],
        result_trace |value: &AccountsConfig| super::trace::trace_accounts_paths(value),
        || {
            let mut reconciled = candidate.clone();
            for person in &mut reconciled.people {
                let Some(old) = persisted_baseline
                    .people
                    .iter()
                    .find(|old| old.id == person.id)
                else {
                    continue;
                };
                let Some(session) = effective_session
                    .people
                    .iter()
                    .find(|session| session.id == person.id)
                else {
                    continue;
                };
                if old.enabled == person.enabled {
                    person.enabled = session.enabled;
                }
                if old.source_documents == person.source_documents {
                    person.source_documents = session.source_documents.clone();
                }
                if old.metadata_directory == person.metadata_directory {
                    person.metadata_directory = session.metadata_directory.clone();
                }
                if old.local_build == person.local_build {
                    person.local_build = session.local_build.clone();
                }
            }
            reconciled
        }
    )
}

/// Parses and validates a dictionary draft against every person that uses its file.
///
/// Existing common and patient rules are parsed against the candidate dictionary,
/// including rules belonging to other people sharing the dictionary directory.
pub fn validate_search_dictionary_draft(
    contents: &str,
    dictionary_path: &Path,
    accounts: &AccountsConfig,
) -> Result<SearchDictionary, OperationError> {
    trace_config_call!(
        "config::validate_search_dictionary_draft",
        [],
        paths ["dictionary_path" => dictionary_path],
        fields ["draft" => trace_draft_contents(contents), "person_count" => TraceValue::Data(serde_json::json!(accounts.people.len()))],
        result_trace trace_draft_result,
        || {
            let value = parse_draft_toml(contents, dictionary_path)?;
            let dictionary = parse_search_dictionary_data(&value, "dizionario modificato")?;
            let candidate_path = comparable_path(dictionary_path)?;
            let mut referenced = accounts
                .search
                .dictionary
                .as_deref()
                .map(|path| comparable_path(path).map(|path| path == candidate_path))
                .transpose()?
                .unwrap_or(false);
            for person in &accounts.people {
                let uses_candidate = person_uses_dictionary(person, &candidate_path)?;
                referenced |= uses_candidate;
                let (common_matches, patient_matches) = person_rules_match(person, &candidate_path)?;
                if uses_candidate || common_matches || patient_matches {
                    validate_person_file_candidate(
                        contents,
                        dictionary_path,
                        person,
                        Some(&dictionary),
                    )?;
                }
            }
            if !referenced {
                return Err(error("il dizionario modificato non è referenziato dagli account"));
            }
            Ok(dictionary)
        }
    )
}

/// Parses a common or patient parameter-rules draft in its effective dictionary context.
///
/// A common draft is checked for every person resolving to the same common rules
/// path. A patient draft is checked in the selected person's context.
pub fn validate_parameter_rules_draft(
    contents: &str,
    target: ParameterRulesDraftTarget,
    accounts: &AccountsConfig,
    selected_person_id: &str,
) -> Result<ParameterRules, OperationError> {
    trace_config_call!(
        "config::validate_parameter_rules_draft",
        ["target" => &target],
        paths [],
        fields ["draft" => trace_draft_contents(contents), "selected_person_id" => trace_sensitive_text(selected_person_id)],
        result_trace trace_draft_result,
        || {
            let selected = accounts
                .people
                .iter()
                .find(|person| person.id == selected_person_id)
                .ok_or_else(|| {
                    error_with_template(
                        format!("persona selezionata assente: {selected_person_id}"),
                        "config.person.selected.missing",
                        "persona selezionata assente: {person_id}",
                        "personne sélectionnée absente : {person_id}",
                        [("person_id", selected_person_id.to_owned())],
                    )
                })?;
            let target_path = match target {
                ParameterRulesDraftTarget::Common => common_rules_path(selected),
                ParameterRulesDraftTarget::Patient => patient_rules_path(selected),
            };
            validate_rules_draft_for_consumers(contents, &target_path, selected, accounts)
        }
    )
}

fn validate_rules_draft_for_consumers(
    contents: &str,
    target_path: &Path,
    selected: &PersonConfig,
    accounts: &AccountsConfig,
) -> Result<ParameterRules, OperationError> {
    trace_config_call!(
        "config::drafts::validate_rules_draft_for_consumers",
        [],
        paths ["draft_path" => target_path],
        fields ["draft" => trace_draft_contents(contents), "people_count" => TraceValue::Data(serde_json::json!(accounts.people.len()))],
        result_trace trace_draft_result,
        || {
    let target_comparable = comparable_path(target_path)?;
    let dictionary_is_target = accounts
        .search
        .dictionary
        .as_deref()
        .map(|path| comparable_path(path).map(|path| path == target_comparable))
        .transpose()?
        .unwrap_or(false);
    let mut dictionary_is_referenced = dictionary_is_target;
    for person in &accounts.people {
        dictionary_is_referenced |= person_uses_dictionary(person, &target_comparable)?;
    }
    let candidate_dictionary = if dictionary_is_referenced {
        let value = parse_draft_toml(contents, target_path)?;
        Some(parse_search_dictionary_data(&value, "dizionario modificato")?)
    } else {
        None
    };
    let mut selected_result = None;
    for person in &accounts.people {
        let dictionary_matches = person_uses_dictionary(person, &target_comparable)?;
        let (common_matches, patient_matches) = person_rules_match(person, &target_comparable)?;
        if !dictionary_matches && !common_matches && !patient_matches {
            continue;
        }
        let effective = validate_person_file_candidate(
            contents,
            target_path,
            person,
            candidate_dictionary.as_ref(),
        )?;
        if person.id == selected.id && let Some(effective) = effective {
            selected_result = Some(effective);
        }
    }
    selected_result.ok_or_else(|| error("persona selezionata non usa il percorso di regole modificato"))
        }
    )
}

fn person_uses_dictionary(
    person: &PersonConfig,
    candidate_path: &Path,
) -> Result<bool, OperationError> {
    trace_config_call!(
        "config::drafts::person_uses_dictionary",
        [],
        paths ["candidate_path" => candidate_path],
        fields [],
        result_trace trace_draft_result,
        || {
            person
                .search
                .dictionary
                .as_deref()
                .map(|path| comparable_path(path).map(|path| path == candidate_path))
                .transpose()
                .map(|matches| matches.unwrap_or(false))
        }
    )
}

fn person_rules_match(
    person: &PersonConfig,
    candidate_path: &Path,
) -> Result<(bool, bool), OperationError> {
    trace_config_call!(
        "config::drafts::person_rules_match",
        [],
        paths ["candidate_path" => candidate_path],
        fields [],
        result_trace trace_draft_result,
        || {
            Ok((
                comparable_path(&common_rules_path(person))? == candidate_path,
                comparable_path(&patient_rules_path(person))? == candidate_path,
            ))
        }
    )
}

/// Validates the draft in every role served by its path for one person.
fn validate_person_file_candidate(
    contents: &str,
    candidate_path: &Path,
    person: &PersonConfig,
    candidate_dictionary: Option<&SearchDictionary>,
) -> Result<Option<ParameterRules>, OperationError> {
    trace_config_call!(
        "config::drafts::validate_person_file_candidate",
        [],
        paths ["candidate_path" => candidate_path, "metadata_directory" => &person.metadata_directory],
        fields [
            "draft" => trace_draft_contents(contents),
            "has_candidate_dictionary" => TraceValue::Data(serde_json::json!(candidate_dictionary.is_some())),
        ],
        result_trace trace_draft_result,
        || {
            let candidate_comparable = comparable_path(candidate_path)?;
            let dictionary_matches = person_uses_dictionary(person, &candidate_comparable)?;
            let (common_matches, patient_matches) = person_rules_match(person, &candidate_comparable)?;
            let dictionary = if dictionary_matches {
                candidate_dictionary.ok_or_else(|| error("dizionario candidato non analizzato"))?
            } else {
                &person.search.dictionary_data
            };
            let common_path = common_rules_path(person);
            let patient_path = patient_rules_path(person);

            if !common_matches && !patient_matches {
                if dictionary_matches {
                    validate_effective_rules_with_dictionary(person, dictionary)?;
                }
                return Ok(None);
            }

            let (candidate, candidate_has_discovery) =
                parse_parameter_rules_text(contents, candidate_path, dictionary)?;
            if !common_matches && !common_path.is_file() {
                let path = common_path.display().to_string();
                return Err(error_with_template(
                    format!("regole parametri comuni assenti: {path}"),
                    "config.parameter_rules.common.missing",
                    "regole parametri comuni assenti: {path}",
                    "règles de paramètres communes absentes : {path}",
                    [("path", path)],
                ));
            }
            let common = if common_matches {
                candidate.clone()
            } else {
                load_parameter_rules(&common_path, dictionary)?
            };
            let patient = if patient_matches {
                candidate
            } else {
                load_parameter_rules(&patient_path, dictionary)?
            };
            let patient_has_discovery = if patient_matches {
                candidate_has_discovery
            } else {
                patient_path.is_file()
                    && crate::parameter_rules::parameter_rules_has_discovery(&patient_path)
            };
            Ok(Some(merge_parameter_rules(
                common,
                patient,
                patient_has_discovery,
            )))
        }
    )
}

fn validate_effective_rules(person: &PersonConfig) -> Result<(), OperationError> {
    trace_config_call!(
        "config::drafts::validate_effective_rules",
        [],
        paths ["metadata_directory" => &person.metadata_directory],
        fields ["dictionary_term_count" => TraceValue::Data(serde_json::json!(person.search.dictionary_data.terms.len()))],
        result_trace trace_draft_result,
        || {
    validate_effective_rules_with_dictionary(person, &person.search.dictionary_data)
        }
    )
}

fn validate_effective_rules_with_dictionary(
    person: &PersonConfig,
    dictionary: &SearchDictionary,
) -> Result<(), OperationError> {
    trace_config_call!(
        "config::drafts::validate_effective_rules_with_dictionary",
        [],
        paths ["metadata_directory" => &person.metadata_directory],
        fields ["dictionary_term_count" => TraceValue::Data(serde_json::json!(dictionary.terms.len()))],
        result_trace trace_draft_result,
        || {
    let common_path = common_rules_path(person);
    let patient_path = patient_rules_path(person);
    if !common_path.exists() && !patient_path.exists() {
        return Ok(());
    }
    let _effective = crate::parameter_rules::load_patient_parameter_rules(
        common_path,
        patient_path,
        dictionary,
    )?;
    Ok(())
        }
    )
}

fn common_rules_path(person: &PersonConfig) -> PathBuf {
    trace_config_call!(
        "config::drafts::common_rules_path",
        [],
        paths ["metadata_directory" => &person.metadata_directory],
        result_trace trace_path,
        || {
    person
        .search
        .dictionary
        .as_ref()
        .and_then(|path| path.parent())
        .map(|directory| directory.join("parameters.toml"))
        .unwrap_or_else(|| person.metadata_directory.join("parameters.common.toml"))
        }
    )
}

fn patient_rules_path(person: &PersonConfig) -> PathBuf {
    trace_config_call!(
        "config::drafts::patient_rules_path",
        [],
        paths ["metadata_directory" => &person.metadata_directory],
        result_trace trace_path,
        || person.metadata_directory.join("parameters.toml")
    )
}

fn comparable_path(path: &Path) -> Result<PathBuf, OperationError> {
    trace_config_call!(
        "config::drafts::comparable_path",
        [],
        paths ["path" => path],
        result_paths super::trace::trace_path_result,
        || {
            if path.exists() {
                return fs::canonicalize(path).map_err(|cause| {
                    let displayed_path = path.display().to_string();
                    error_with_template(
                        format!("percorso non risolvibile {displayed_path}: {cause}"),
                        "config.path.unresolvable",
                        "percorso non risolvibile {path}: {cause}",
                        "chemin non résolvable {path} : {cause}",
                        [
                            ("path", displayed_path),
                            ("cause", cause.to_string()),
                        ],
                    )
                });
            }
            super::parse::absolute_non_strict(path)
        }
    )
}

fn trace_draft_result<T>(result: &Result<T, OperationError>) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::drafts::trace_draft_result",
        || {
            let value = match result {
                Ok(_) => TraceValue::Data(serde_json::json!({"state":"ok"})),
                Err(error) => TraceValue::Data(serde_json::json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                })),
            };
            vec![TraceField::new("result", value)]
        },
    );
    let result = match result {
        Ok(_) => TraceValue::Data(serde_json::json!({"state":"ok"})),
        Err(error) => TraceValue::Data(serde_json::json!({
            "state":"error",
            "code":error.code().as_str(),
            "message":error.trace_message_projection().to_json(),
        })),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn trace_draft_contents(contents: &str) -> TraceValue {
    let trace = trace_current(
        Component::Core,
        "config::drafts::trace_draft_contents",
        || vec![TraceField::new("draft", TraceValue::Secret)],
    );
    let result = match toml::from_str::<Value>(contents) {
        Ok(value) => trace_toml_value(&value),
        Err(_) => TraceValue::Secret,
    };
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

fn parse_draft_toml(contents: &str, path: &Path) -> Result<Value, OperationError> {
    trace_config_call!(
        "config::drafts::parse_draft_toml",
        [],
        paths ["path" => path],
        fields ["draft" => trace_draft_contents(contents)],
        result_trace trace_draft_result,
        || {
            toml::from_str(contents).map_err(|cause| {
                let message = format!("TOML non valido in {}: {cause}", path.display());
                OperationError::new_secret(ErrorCode::Configuration, message).with_localized_message(
                    super::validation::localized_template(
                        "config.toml.invalid",
                        "TOML non valido in {path}: {cause}",
                        "TOML invalide dans {path} : {cause}",
                        [
                            ("path", path.display().to_string()),
                            ("cause", cause.to_string()),
                        ],
                    ),
                )
            })
        }
    )
}

#[cfg(test)]
mod tests {
    use super::{
        ParameterRulesDraftTarget, validate_accounts_draft, validate_accounts_draft_with_session,
        validate_parameter_rules_draft, validate_search_dictionary_draft,
    };
    use crate::logging::{Component, Level, Session};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use toml::Value;

    struct Fixture(PathBuf);

    /// Builds isolated account and dictionary files for draft-validation tests.
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "sanikey-config-drafts-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(path.join("config")).expect("directory sintetica");
            Self(path)
        }

        fn accounts_path(&self) -> PathBuf {
            self.0.join("config/accounts.toml")
        }

        fn accounts_text(&self, first_id: &str) -> String {
            format!(
                r#"
[global]
config_version = 1
[global.search]
dictionary = "config/search.toml"

[[person]]
id = "{first_id}"
display_name = "Persona sintetica"
source_documents = "data/{first_id}/documents"
metadata_directory = "data/{first_id}/metadata"
local_build = "generated/{first_id}"
usb_uuid = "1A2B-3C4D"

[[person]]
id = "second-person"
display_name = "Seconda persona sintetica"
source_documents = "data/second-person/documents"
metadata_directory = "data/second-person/metadata"
local_build = "generated/second-person"
usb_uuid = "1A2B-3C4D"
"#
            )
        }

        fn initialize(&self) {
            fs::write(
                self.0.join("config/search.toml"),
                "[terms]\nmarker = [\"alias\"]\n",
            )
            .expect("dizionario sintetico");
            fs::write(self.accounts_path(), self.accounts_text("first-person"))
                .expect("account sintetici");
        }
    }

    /// Removes the temporary fixture tree after each test.
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn valid_rules(term: &str, display_name: &str) -> String {
        format!(
            "[parameters.measure]\ndisplay_name = \"{display_name}\"\nterm = \"{term}\"\nversion = 1\nvalue_type = \"scalar\"\nnumber_formats = [\"integer\"]\nunit_policy = \"allowed-but-unknown\"\nenabled = true\n"
        )
    }

    fn add_person_dictionary_override(
        contents: &str,
        display_name: &str,
        dictionary_path: &str,
    ) -> String {
        let person_start = contents
            .find(&format!("display_name = \"{display_name}\""))
            .expect("persona sintetica");
        let uuid_start = contents[person_start..]
            .find("usb_uuid = ")
            .map(|offset| person_start + offset)
            .expect("UUID sintetico");
        let line_end = contents[uuid_start..]
            .find('\n')
            .map(|offset| uuid_start + offset + 1)
            .unwrap_or(contents.len());
        format!(
            "{}[person.search]\ndictionary = \"{dictionary_path}\"\n{}",
            &contents[..line_end],
            &contents[line_end..]
        )
    }

    fn accounts(fixture: &Fixture) -> super::AccountsConfig {
        validate_accounts_draft(
            &fixture.accounts_text("first-person"),
            &fixture.accounts_path(),
            None,
        )
        .expect("account sintetici validi")
    }

    fn parse_accounts_without_rules(fixture: &Fixture, contents: &str) -> super::AccountsConfig {
        let value: Value = toml::from_str(contents).expect("TOML account sintetico");
        super::parse_accounts_data(&value, fixture.accounts_path())
            .expect("struttura account sintetica valida")
    }

    #[test]
    fn dictionary_draft_checks_shared_parameter_rules_and_does_not_write_active_files() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/parameters.toml"),
            valid_rules("marker", "Misura sintetica"),
        )
        .expect("regole sintetiche condivise");
        let before = fs::read_to_string(fixture.0.join("config/search.toml"))
            .expect("dizionario attivo leggibile");
        let config = accounts(&fixture);

        let result = validate_search_dictionary_draft(
            "[terms]\nother = [\"altro\"]\n",
            &fixture.0.join("config/search.toml"),
            &config,
        );

        assert!(format!("{result:?}").contains("term non presente nel dizionario"));
        assert_eq!(
            fs::read_to_string(fixture.0.join("config/search.toml"))
                .expect("dizionario attivo invariato"),
            before
        );
    }

    #[test]
    fn account_repair_validation_accepts_renamed_selection_and_validates_all_people() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/parameters.toml"),
            valid_rules("marker", "Misura sintetica"),
        )
        .expect("regole sintetiche condivise");

        let parsed = validate_accounts_draft(
            &fixture.accounts_text("renamed-person"),
            &fixture.accounts_path(),
            Some("old-person-id"),
        )
        .expect("riparazione account valida senza lookup della selezione precedente");
        assert_eq!(parsed.people[0].id, "renamed-person");

        let broken = valid_rules("missing-term", "Regola non valida");
        fs::write(fixture.0.join("config/parameters.toml"), broken)
            .expect("regola comune non valida per il dizionario");
        assert!(
            validate_accounts_draft(
                &fixture.accounts_text("renamed-person"),
                &fixture.accounts_path(),
                None,
            )
            .is_err()
        );
    }

    #[test]
    fn account_draft_validates_reconciled_session_metadata_and_changed_persisted_path_wins() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(fixture.0.join("config/parameters.toml"), "[parameters]\n")
            .expect("regole comuni sintetiche");
        let persisted_metadata = fixture.0.join("data/first-person/metadata");
        fs::create_dir_all(&persisted_metadata).expect("metadati persistiti sintetici");
        fs::write(
            persisted_metadata.join("parameters.toml"),
            valid_rules("marker", "Regola persistita valida"),
        )
        .expect("regole persistite valide");
        let session_metadata = fixture.0.join("data/session-only/metadata");
        fs::create_dir_all(&session_metadata).expect("metadati sessione sintetici");
        fs::write(
            session_metadata.join("parameters.toml"),
            valid_rules("missing-term", "Regola sessione non valida"),
        )
        .expect("regole sessione non valide");
        let persisted =
            parse_accounts_without_rules(&fixture, &fixture.accounts_text("first-person"));
        let mut effective_session = persisted.clone();
        effective_session.people[0].metadata_directory = session_metadata;
        let same_path_candidate = fixture.accounts_text("first-person");

        assert!(
            validate_accounts_draft_with_session(
                &same_path_candidate,
                &fixture.accounts_path(),
                Some("first-person"),
                &persisted,
                &effective_session,
            )
            .is_err()
        );

        let changed_path_candidate = same_path_candidate.replace(
            "metadata_directory = \"data/first-person/metadata\"",
            "metadata_directory = \"data/new-persisted/metadata\"",
        );
        validate_accounts_draft_with_session(
            &changed_path_candidate,
            &fixture.accounts_path(),
            Some("first-person"),
            &persisted,
            &effective_session,
        )
        .expect("il nuovo percorso persistito prevale sul vecchio override di sessione");
    }

    #[test]
    fn patient_draft_uses_common_context_and_override_semantics() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/parameters.toml"),
            valid_rules("marker", "Regola comune"),
        )
        .expect("regole comuni sintetiche");
        let patient_directory = fixture.0.join("data/first-person/metadata");
        fs::create_dir_all(&patient_directory).expect("metadati sintetici");
        fs::write(
            patient_directory.join("parameters.toml"),
            valid_rules("marker", "Regola paziente esistente"),
        )
        .expect("override paziente sintetico");
        let config = accounts(&fixture);

        let result = validate_parameter_rules_draft(
            &valid_rules("marker", "Override paziente modificato"),
            ParameterRulesDraftTarget::Patient,
            &config,
            "first-person",
        )
        .expect("draft paziente valida");

        assert_eq!(result.rules.len(), 1);
        assert_eq!(result.rules[0].display_name, "Override paziente modificato");
    }

    #[test]
    fn global_dictionary_draft_is_valid_when_all_people_override_it() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/search-first.toml"),
            "[terms]\nfirst = [\"one\"]\n",
        )
        .expect("dizionario persona uno");
        fs::write(
            fixture.0.join("config/search-second.toml"),
            "[terms]\nsecond = [\"two\"]\n",
        )
        .expect("dizionario persona due");
        let text = add_person_dictionary_override(
            &fixture.accounts_text("first-person"),
            "Persona sintetica",
            "config/search-first.toml",
        );
        let text = add_person_dictionary_override(
            &text,
            "Seconda persona sintetica",
            "config/search-second.toml",
        );
        let config = validate_accounts_draft(&text, &fixture.accounts_path(), None)
            .expect("profili con override dizionario validi");
        assert_ne!(
            config.people[0].search.dictionary, config.people[1].search.dictionary,
            "ogni persona deve avere un dizionario effettivo distinto"
        );
        assert_eq!(
            config.search.dictionary.as_deref(),
            Some(fixture.0.join("config/search.toml").as_path()),
            "il global mantiene il dizionario modificato"
        );
        let result = validate_search_dictionary_draft(
            "[terms]\nmarker = [\"alias\"]\n",
            &fixture.0.join("config/search.toml"),
            &config,
        );
        assert!(result.is_ok());
    }

    #[test]
    fn dictionary_draft_is_checked_as_common_rules_when_paths_alias() {
        let fixture = Fixture::new();
        fixture.initialize();
        let text = add_person_dictionary_override(
            &fixture.accounts_text("first-person"),
            "Persona sintetica",
            "config/parameters.toml",
        );
        fs::write(
            fixture.0.join("config/parameters.toml"),
            "[terms]\nmarker = [\"alias\"]\n",
        )
        .expect("dizionario valido al percorso alias");
        let config = parse_accounts_without_rules(&fixture, &text);

        let result = validate_search_dictionary_draft(
            "[terms]\nmarker = [\"alias\"]\n",
            &fixture.0.join("config/parameters.toml"),
            &config,
        );

        assert!(result.is_err(), "candidate must also parse as common rules");
    }

    #[test]
    fn dictionary_draft_is_checked_as_patient_rules_when_paths_alias() {
        let fixture = Fixture::new();
        fixture.initialize();
        let text = fixture.accounts_text("first-person").replace(
            "metadata_directory = \"data/first-person/metadata\"",
            "metadata_directory = \"config\"",
        );
        let text =
            add_person_dictionary_override(&text, "Persona sintetica", "config/parameters.toml");
        fs::write(
            fixture.0.join("config/parameters.toml"),
            "[terms]\nmarker = [\"alias\"]\n",
        )
        .expect("dizionario valido al percorso alias");
        let config = parse_accounts_without_rules(&fixture, &text);

        let result = validate_search_dictionary_draft(
            "[terms]\nmarker = [\"alias\"]\n",
            &fixture.0.join("config/parameters.toml"),
            &config,
        );

        assert!(
            result.is_err(),
            "candidate must also parse as patient rules"
        );
    }

    #[test]
    fn dictionary_draft_checks_rule_alias_for_person_using_another_dictionary() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/search-second.toml"),
            "[terms]\nsecond = [\"two\"]\n",
        )
        .expect("dizionario sintetico seconda persona");
        let text = add_person_dictionary_override(
            &fixture.accounts_text("first-person"),
            "Seconda persona sintetica",
            "config/parameters.toml",
        );
        fs::write(
            fixture.0.join("config/parameters.toml"),
            "[terms]\nmarker = [\"alias\"]\n",
        )
        .expect("dizionario valido al percorso alias");
        let config = parse_accounts_without_rules(&fixture, &text);

        let result = validate_search_dictionary_draft(
            "[terms]\nmarker = [\"alias\"]\n",
            &fixture.0.join("config/parameters.toml"),
            &config,
        );

        assert!(
            result.is_err(),
            "other person's dictionary reference must not hide a rules role alias"
        );
    }

    #[test]
    fn parameter_draft_is_checked_as_dictionary_when_paths_alias() {
        let fixture = Fixture::new();
        fixture.initialize();
        let text = fixture.accounts_text("first-person").replace(
            "metadata_directory = \"data/first-person/metadata\"",
            "metadata_directory = \"config\"",
        );
        let text =
            add_person_dictionary_override(&text, "Persona sintetica", "config/parameters.toml");
        fs::write(
            fixture.0.join("config/parameters.toml"),
            "[terms]\nmarker = [\"alias\"]\n",
        )
        .expect("dizionario valido al percorso alias");
        let config = parse_accounts_without_rules(&fixture, &text);

        let result = validate_parameter_rules_draft(
            &valid_rules("marker", "Regola sintetica"),
            ParameterRulesDraftTarget::Patient,
            &config,
            "first-person",
        );

        assert!(result.is_err(), "candidate must also parse as a dictionary");
    }

    #[test]
    fn rules_draft_replaces_both_roles_when_common_and_patient_paths_alias() {
        let fixture = Fixture::new();
        fixture.initialize();
        let text = fixture.accounts_text("first-person").replace(
            "metadata_directory = \"data/first-person/metadata\"",
            "metadata_directory = \"config\"",
        );
        let candidate = valid_rules("marker", "Regola sostitutiva");
        // The active file at the aliased path is deliberately invalid. It must not be
        // mixed with the candidate when that same path serves both effective roles.
        fs::write(
            fixture.0.join("config/parameters.toml"),
            valid_rules("missing", "Obsoleta"),
        )
        .expect("regole attive sintetiche obsolete");
        let config = parse_accounts_without_rules(&fixture, &text);

        for target in [
            ParameterRulesDraftTarget::Common,
            ParameterRulesDraftTarget::Patient,
        ] {
            let result =
                validate_parameter_rules_draft(&candidate, target, &config, "first-person")
                    .expect("draft sostituisce entrambi i ruoli alias");
            assert_eq!(result.rules[0].display_name, "Regola sostitutiva");
        }
    }

    #[test]
    fn shared_metadata_draft_checks_each_persons_dictionary_context() {
        let fixture = Fixture::new();
        fixture.initialize();
        fs::write(
            fixture.0.join("config/search-second.toml"),
            "[terms]\nother = [\"alias\"]\n",
        )
        .expect("dizionario seconda persona");
        fs::write(fixture.0.join("config/parameters.toml"), "[parameters]\n")
            .expect("regole comuni vuote sintetiche");
        let text = fixture.accounts_text("first-person").replace(
            "metadata_directory = \"data/second-person/metadata\"",
            "metadata_directory = \"data/first-person/metadata\"",
        );
        let text = add_person_dictionary_override(
            &text,
            "Seconda persona sintetica",
            "config/search-second.toml",
        );
        let config = parse_accounts_without_rules(&fixture, &text);
        assert_eq!(
            config.people[0].metadata_directory, config.people[1].metadata_directory,
            "fixture shares one metadata directory"
        );

        let result = validate_parameter_rules_draft(
            &valid_rules("marker", "Regola condivisa"),
            ParameterRulesDraftTarget::Patient,
            &config,
            "first-person",
        );

        assert!(format!("{result:?}").contains("term non presente nel dizionario"));
    }

    #[test]
    fn malformed_draft_diagnostics_are_secret_in_trace() {
        let fixture = Fixture::new();
        let trace_directory = fixture.0.join("trace");
        let (session, log_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Core,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        let secret = "SYNTHETIC_UNTERMINATED_PRIVATE_VALUE_71f0";
        let malformed = format!("api_token = \"{secret}\n[global");
        session.scoped(|| {
            assert!(validate_accounts_draft(&malformed, &fixture.accounts_path(), None).is_err());
            assert!(
                crate::parameter_rules::parse_parameter_rules_text(
                    &malformed,
                    &fixture.0.join("parameters.toml"),
                    &crate::config::SearchDictionary::default(),
                )
                .is_err()
            );
        });
        session.finish(Component::Core).expect("chiusura Trace");
        drop(session);

        let log = fs::read_to_string(log_path).expect("log Trace sintetico");
        assert!(
            !log.contains(secret),
            "Trace non deve contenere il draft malformato"
        );
    }

    #[test]
    fn valid_draft_trace_keeps_ordinary_values_and_redacts_recognized_secrets() {
        let fixture = Fixture::new();
        fixture.initialize();
        let trace_directory = fixture.0.join("trace");
        let (session, log_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Core,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        let ordinary = "TRACE_ORDINARY_SYNTHETIC_LABEL";
        let secret = "SYNTHETIC_API_TOKEN_VALUE_5c1e";
        let contents = fixture
            .accounts_text("first-person")
            .replace("Persona sintetica", ordinary)
            .replace(
                "[global]\n",
                &format!("api_token = \"{secret}\"\n[global]\n"),
            );
        session.scoped(|| {
            // This TOML is syntactically valid but rejected for its unknown root field.
            assert!(validate_accounts_draft(&contents, &fixture.accounts_path(), None).is_err());
            let dictionary = crate::config::SearchDictionary {
                terms: indexmap::IndexMap::from([("marker".into(), vec!["alias".into()])]),
                months: indexmap::IndexMap::new(),
            };
            assert!(
                crate::parameter_rules::parse_parameter_rules_text(
                    &format!(
                        "{}api_token = \"{secret}\"\n",
                        valid_rules("marker", ordinary)
                    ),
                    &fixture.0.join("parameters-with-secret.toml"),
                    &dictionary,
                )
                .is_err()
            );
            assert!(
                crate::parameter_rules::parse_parameter_rules_text(
                    &valid_rules("marker", ordinary),
                    &fixture.0.join("parameters-valid.toml"),
                    &dictionary,
                )
                .is_ok()
            );
        });
        session.finish(Component::Core).expect("chiusura Trace");
        drop(session);

        let log = fs::read_to_string(log_path).expect("log Trace sintetico");
        assert!(log.contains(ordinary), "Trace conserva valori ordinari");
        assert!(!log.contains(secret), "Trace omette il valore api_token");
    }
}
