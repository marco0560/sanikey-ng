//! Selezione esplicita, limitata alla sessione, dei conflitti osservazione.

use std::collections::HashMap;

use crate::run_desktop_body;
use sanikey_core::config::PersonConfig;
use sanikey_core::logging::{Component, TraceField, TraceOmission, TraceValue, trace_current};
use sanikey_core::metadata::{ObservationConflict, observation_conflicts_for_build};
use sanikey_core::operation::OperationError;

/// Conflitti rilevati per una persona; contiene dati privati e non implementa Debug.
#[derive(Clone)]
pub(crate) struct PersonConflicts {
    pub(crate) person_id: String,
    pub(crate) display_name: String,
    pub(crate) conflicts: Vec<ObservationConflict>,
}

/// Errore della ricerca associato alla persona interessata.
pub(crate) struct DiscoveryFailure {
    pub(crate) display_name: String,
    pub(crate) error: OperationError,
}

/// Legge gli input correnti senza modificarli. Un errore non viene mai ignorato.
pub(crate) fn discover(people: &[PersonConfig]) -> Result<Vec<PersonConflicts>, DiscoveryFailure> {
    trace_desktop_call!("desktop::observation_review::discover", fields [
        "people" => TraceValue::Omitted(TraceOmission::UnsupportedType),
        "count" => TraceValue::data(people.len()),
    ], output |result: &Result<Vec<PersonConflicts>, DiscoveryFailure>| match result {
        Ok(items) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("success")),
            TraceField::new("people", TraceValue::data(items.len())),
            TraceField::new("conflicts", TraceValue::data(items.iter().map(|item| item.conflicts.len()).sum::<usize>())),
        ]),
        Err(error) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("error", error.error.trace_message_projection()),
        ]),
    }, || people.iter().map(|person| {
        observation_conflicts_for_build(&person.metadata_directory, &person.source_documents)
            .map(|conflicts| PersonConflicts {
                person_id: person.id.clone(),
                display_name: person.display_name.clone(),
                conflicts,
            })
            .map_err(|error| DiscoveryFailure { display_name: person.display_name.clone(), error })
    }).collect())
}

/// Stato e consensi in memoria: una nuova ricerca richiede sempre una nuova scelta.
#[derive(Default)]
pub(crate) struct ObservationReview {
    people: Vec<PersonConflicts>,
    selected: HashMap<String, Vec<ObservationConflict>>,
    discovered: bool,
}

/// Gestisce la scelta esplicita senza salvare i consensi sui file.
impl ObservationReview {
    /// Dimentica risultati e consensi quando cambia il contesto.
    pub(crate) fn clear(&mut self) {
        trace_desktop_call!("desktop::observation_review::clear", fields ["state" => TraceValue::Omitted(TraceOmission::UnsupportedType)], output |_result: &()| TraceValue::data(()), || {
        self.people.clear();
        self.selected.clear();
        self.discovered = false;
        });
    }

    /// Sostituisce i risultati e richiede un nuovo consenso esplicito.
    pub(crate) fn replace(&mut self, people: Vec<PersonConflicts>) {
        trace_desktop_call!("desktop::observation_review::replace", fields ["people" => TraceValue::Omitted(TraceOmission::UnsupportedType), "count" => TraceValue::data(people.len())], output |_result: &()| TraceValue::data(()), || {
        self.people = people;
        self.selected.clear();
        self.discovered = true;
        });
    }

    /// Indica se è disponibile un risultato di ricerca per il contesto corrente.
    pub(crate) fn discovered(&self) -> bool {
        trace_desktop_call!("desktop::observation_review::discovered", fields [], output |value: &bool| TraceValue::data(*value), || self.discovered)
    }
    /// Restituisce i risultati mostrabili all'operatore.
    pub(crate) fn people(&self) -> &[PersonConflicts] {
        trace_desktop_call!("desktop::observation_review::people", fields [], output |items: &&[PersonConflicts]| TraceValue::data(items.len()), || self.people.as_slice())
    }
    /// Crea uno snapshot indipendente dei consensi per un worker.
    pub(crate) fn exclusions(&self) -> HashMap<String, Vec<ObservationConflict>> {
        trace_desktop_call!("desktop::observation_review::exclusions", fields [], output |items: &HashMap<String, Vec<ObservationConflict>>| TraceValue::data(items.values().map(Vec::len).sum::<usize>()), || self.selected.clone())
    }

    /// Indica se lo specifico conflitto della persona è escluso.
    pub(crate) fn is_selected(&self, person_id: &str, conflict: &ObservationConflict) -> bool {
        trace_desktop_call!("desktop::observation_review::is_selected", fields ["person" => TraceValue::Omitted(TraceOmission::UnsupportedType), "conflict" => TraceValue::Omitted(TraceOmission::UnsupportedType)], output |value: &bool| TraceValue::data(*value), || self.selected.get(person_id).is_some_and(|items| items.contains(conflict)))
    }

    /// Accetta soltanto snapshot restituiti dall'ultima ricerca di quella persona.
    pub(crate) fn set_selected(
        &mut self,
        person_id: &str,
        conflict: &ObservationConflict,
        selected: bool,
    ) -> bool {
        trace_desktop_call!("desktop::observation_review::set_selected", fields ["person" => TraceValue::Omitted(TraceOmission::UnsupportedType), "conflict" => TraceValue::Omitted(TraceOmission::UnsupportedType), "selected" => TraceValue::data(selected)], output |value: &bool| TraceValue::data(*value), || {
        if !self.people.iter().any(|person| person.person_id == person_id && person.conflicts.contains(conflict)) {
            return false;
        }
        let items = self.selected.entry(person_id.to_owned()).or_default();
        let previous = items.contains(conflict);
        if selected && !previous { items.push(conflict.clone()); }
        if !selected && previous { items.retain(|item| item != conflict); }
        if items.is_empty() { self.selected.remove(person_id); }
        previous != selected
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sanikey_core::config::AccountsProfile;
    use sanikey_core::observation_imports::import_observations;
    use std::fs;

    fn person(root: &std::path::Path, id: &str) -> PersonConfig {
        let source = root.join(id).join("documents");
        let metadata = root.join(id).join("metadata");
        let output = root.join(id).join("build");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&metadata).unwrap();
        fs::write(source.join("input.csv"), "Data,Peso\n2026-01-02,70.5\n").unwrap();
        fs::write(metadata.join("observation_imports.toml"), "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n").unwrap();
        import_observations(&metadata, &source).unwrap();
        let imported =
            fs::read_to_string(metadata.join("observations/imported/points.toml")).unwrap();
        let curated = imported.replace("numeric_value = 70.5", "numeric_value = 71.5");
        assert_ne!(curated, imported);
        fs::write(metadata.join("observations/curated_points.toml"), curated).unwrap();
        let config_path = root.join(format!("{id}.toml"));
        fs::write(&config_path, format!("[global]\nconfig_version=1\n[[person]]\nid='{id}'\ndisplay_name='Persona sintetica'\nsource_documents='{}'\nmetadata_directory='{}'\nlocal_build='{}'\nusb_uuid='1A2B-3C4D'\nenabled=true\n", source.display(), metadata.display(), output.display())).unwrap();
        AccountsProfile::import(config_path)
            .unwrap()
            .accounts()
            .people[0]
            .clone()
    }

    #[test]
    fn choices_are_explicit_person_scoped_snapshotted_and_cleared_on_refresh() {
        let root = tempfile::tempdir().unwrap();
        let first = person(root.path(), "first");
        let second = person(root.path(), "second");
        let result = discover(&[first, second]).unwrap_or_else(|_| panic!("ricerca sintetica"));
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].conflicts.len(), 1);
        let conflict = result[0].conflicts[0].clone();
        let mut state = ObservationReview::default();
        state.replace(result.clone());
        assert!(state.exclusions().is_empty());
        assert!(!state.set_selected("second", &conflict, true));
        assert!(state.set_selected("first", &conflict, true));
        let worker_snapshot = state.exclusions();
        assert_eq!(worker_snapshot["first"].len(), 1);
        assert!(!worker_snapshot.contains_key("second"));
        state.replace(result);
        assert!(state.exclusions().is_empty());
        assert_eq!(worker_snapshot["first"].len(), 1);
        state.clear();
        assert!(!state.discovered());
    }

    #[test]
    fn stale_imports_cannot_produce_a_selectable_snapshot() {
        let root = tempfile::tempdir().unwrap();
        let person = person(root.path(), "first");
        fs::write(
            person.source_documents.join("input.csv"),
            "Data,Peso\n2026-01-02,72\n",
        )
        .unwrap();
        assert!(discover(&[person]).is_err());
    }
}
