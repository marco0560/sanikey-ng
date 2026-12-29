//! Fixture sintetiche per ricerca e persistenza AIFA.

#[test]
fn aifa_error_projection_keeps_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-AIFA-SECRET";
    let result: Result<(), OperationError> =
        Err(OperationError::new_secret(ErrorCode::Configuration, secret));
    let encoded = super::trace_operation_result(&result).to_json().to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

use super::{
    AifaCandidate, AifaCandidateSearch, AifaClient, ConfirmedReferenceDecision,
    confirm_aifa_candidate, create_private_temp_file, download_confirmed_leaflets_with,
    download_confirmed_leaflets_with_localized, leaflet_download_dates, local_leaflet_documents,
    localized_aifa_message, lookup_candidate_search_with, medication_fingerprint,
    update_confirmed_reference, write_confirmed_references,
};
use crate::logging::{Component, Level, Session, TraceValue, trace_sensitive_text};
use crate::metadata::{Medication, MedicationLeaflet, MedicationLeafletExclusion};
use crate::operation::OperationLocale;
use serde_json::{Value, json};
use std::fs;

#[test]
fn aifa_network_error_templates_render_in_every_desktop_locale() {
    let message = localized_aifa_message(
        "aifa.network.transport_failed",
        "errore di rete: {detail}",
        "erreur de réseau : {detail}",
        &[("detail", "synthetic transport failure".to_owned())],
    );
    for locale in [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ] {
        let rendered = message.render_for(locale).expect("translated AIFA error");
        assert!(rendered.contains("synthetic transport failure"));
        assert!(!rendered.contains("errore di rete"));
    }
}
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

struct SearchFixture {
    responses: std::vec::IntoIter<Option<Value>>,
    requests: Vec<String>,
}

/// Restituisce risposte controllate e conserva i percorsi richiesti dal test.
impl SearchFixture {
    fn new(responses: Vec<Option<Value>>) -> Self {
        Self {
            responses: responses.into_iter(),
            requests: Vec::new(),
        }
    }

    fn fetch(&mut self, path: &str) -> Option<Value> {
        self.requests.push(path.to_owned());
        self.responses.next().flatten()
    }
}

fn candidate(title: &str, active: &[&str], form: &str, strength: &str, code: u32) -> Value {
    json!({
        "principiAttiviIt": active,
        "formaFarmaceutica": form,
        "descrizioneFormaDosaggio": strength,
        "medicinale": {
            "codiceSis": code,
            "aic6": code + 1000,
            "denominazioneMedicinale": title,
        }
    })
}

fn response_with_candidates(items: Vec<Value>) -> Value {
    json!({"data": {"content": items}})
}

fn success(payload: Value) -> Option<Value> {
    Some(payload)
}

fn assert_trace_span<'a>(records: &'a [Value], function: &str) -> (&'a Value, &'a Value) {
    let entry = records
        .iter()
        .find(|record| record["type"] == "function_enter" && record["function"] == function)
        .unwrap_or_else(|| panic!("span di ingresso assente: {function}"));
    let call_id = entry["call_id"]
        .as_u64()
        .unwrap_or_else(|| panic!("call_id non numerico: {function}"));
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .unwrap_or_else(|| panic!("span di uscita abbinata assente: {function}"));
    assert_eq!(
        exit["outcome"], "returned",
        "esito non restituito: {function}"
    );
    assert!(
        exit["duration_ms"].is_u64(),
        "durata assente o non numerica: {function}"
    );
    assert!(
        entry["arguments"]
            .as_array()
            .is_some_and(|arguments| !arguments.is_empty()),
        "argomenti di ingresso assenti: {function}"
    );
    (entry, exit)
}

fn traced_body_parent(records: &[Value], parent_call_id: u64) -> u64 {
    records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::run_aifa_body"
                && record["parent_call_id"].as_u64() == Some(parent_call_id)
        })
        .and_then(|record| record["call_id"].as_u64())
        .unwrap_or(parent_call_id)
}

fn child_trace_span<'a>(
    records: &'a [Value],
    function: &str,
    parent_call_id: u64,
) -> (&'a Value, &'a Value) {
    let direct = records.iter().find(|record| {
        record["type"] == "function_enter"
            && record["function"] == function
            && record["parent_call_id"].as_u64() == Some(parent_call_id)
    });
    let parent_call_id = if direct.is_some() {
        parent_call_id
    } else {
        records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "aifa::run_aifa_body"
                    && record["parent_call_id"].as_u64() == Some(parent_call_id)
            })
            .and_then(|record| record["call_id"].as_u64())
            .unwrap_or(parent_call_id)
    };
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["parent_call_id"].as_u64() == Some(parent_call_id)
        })
        .unwrap_or_else(|| panic!("span figlia assente: {function} sotto {parent_call_id}"));
    let call_id = entry["call_id"]
        .as_u64()
        .unwrap_or_else(|| panic!("call_id figlia non numerico: {function}"));
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .unwrap_or_else(|| panic!("uscita figlia assente: {function}#{call_id}"));
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    (entry, exit)
}

fn trace_span_for_argument<'a>(
    records: &'a [Value],
    function: &str,
    parent_call_id: u64,
    argument_name: &str,
    argument_content: &Value,
) -> (&'a Value, &'a Value) {
    let direct = records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == function
            && record["parent_call_id"].as_u64() == Some(parent_call_id)
            && record["arguments"].as_array().is_some_and(|arguments| {
                arguments.iter().any(|argument| {
                    argument["name"] == argument_name && argument["content"] == *argument_content
                })
            })
    });
    let parent_call_id = if direct {
        parent_call_id
    } else {
        records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "aifa::run_aifa_body"
                    && record["parent_call_id"].as_u64() == Some(parent_call_id)
            })
            .and_then(|record| record["call_id"].as_u64())
            .unwrap_or(parent_call_id)
    };
    let entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == function
                && record["parent_call_id"].as_u64() == Some(parent_call_id)
                && record["arguments"].as_array().is_some_and(|arguments| {
                    arguments.iter().any(|argument| {
                        argument["name"] == argument_name
                            && argument["content"] == *argument_content
                    })
                })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        entries.len(),
        1,
        "span univoca di {function} per {argument_name}"
    );
    let entry = entries[0];
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    let exits = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect::<Vec<_>>();
    assert_eq!(exits.len(), 1, "uscita correlata di {function}#{call_id}");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    (entry, exit)
}

fn temporary_directory() -> PathBuf {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "sanikey-ng-aifa-{}-{sequence}-{nonce}",
        std::process::id()
    ))
}

#[test]
fn aifa_client_constructors_have_nested_trace_spans_and_representable_results() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione sintetica");

    session.scoped(|| {
        let client = AifaClient::new();
        let _default_client = AifaClient::default();
        let medication = Medication {
            id: "synthetic".into(),
            name: "synthetic".into(),
            active_ingredient: None,
            form: None,
            strength_per_unit: None,
        };
        let (result, classified) = client.lookup_candidate_search_classified(&medication, Some(""));
        assert!(result.is_some());
        assert!(!classified);
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    assert!(
        records
            .iter()
            .any(|record| record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::lookup_candidate_search_classified")
    );
    let default_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "aifa::AifaClient::default"
        })
        .collect();
    assert_eq!(default_entries.len(), 1);
    let default_entry = default_entries[0];
    let new_entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "aifa::AifaClient::new"
        })
        .collect();
    assert_eq!(
        new_entries.len(),
        2,
        "new diretta e new annidata in default"
    );

    let default_call_id = default_entry["call_id"].as_u64().expect("call_id default");
    let default_body_id = traced_body_parent(&records, default_call_id);
    let nested_new = new_entries
        .iter()
        .find(|entry| entry["parent_call_id"] == default_body_id)
        .copied()
        .expect("span new annidata nel Default");
    let nested_new_call_id = nested_new["call_id"]
        .as_u64()
        .expect("call_id new annidata");
    let direct_new = new_entries
        .iter()
        .find(|entry| entry["call_id"] != nested_new_call_id)
        .copied()
        .expect("span new diretta");
    let direct_new_call_id = direct_new["call_id"].as_u64().expect("call_id new diretta");
    assert_ne!(default_call_id, nested_new_call_id);
    assert_ne!(default_call_id, direct_new_call_id);
    assert_ne!(nested_new_call_id, direct_new_call_id);

    let assert_correlated_exit = |function: &str, entry: &Value| {
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(
            exits.len(),
            1,
            "una uscita correlata per {function}#{call_id}"
        );
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        assert!(exit["result"].to_string().contains("api.aifa.gov.it"));
        assert!(exit["result"].to_string().contains("unsupported_type"));
    };

    for entry in [direct_new, nested_new] {
        assert!(entry["arguments"].to_string().contains("api.aifa.gov.it"));
        assert_correlated_exit("aifa::AifaClient::new", entry);
    }
    assert!(
        default_entry["arguments"]
            .to_string()
            .contains("AifaClient::new")
    );
    assert_correlated_exit("aifa::AifaClient::default", default_entry);

    assert_eq!(nested_new["parent_call_id"], default_body_id);

    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn confirms_candidate_with_fingerprint_of_curated_fields() {
    let medication = Medication {
        id: "drug-a".into(),
        name: " Drug A ".into(),
        active_ingredient: Some("INGREDIENT".into()),
        form: Some("Tablet".into()),
        strength_per_unit: Some("10 MG".into()),
    };
    let candidate = AifaCandidate {
        title: "Drug A".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        active_ingredients: vec![],
        form: None,
        strength: None,
        company: None,
        atc: vec![],
        routes: vec![],
        packages: vec![],
        mismatches: vec![],
    };

    let reference = confirm_aifa_candidate(&medication, &candidate);

    assert_eq!(reference.medication_id, "drug-a");
    assert_eq!(reference.codice_sis, "123");
    assert_eq!(reference.aic6, "456");
    assert_eq!(
        reference.source_fingerprint.as_deref(),
        Some(medication_fingerprint(&medication).as_str())
    );
    assert_eq!(
        medication_fingerprint(&medication),
        "39a6161baf9e86a465f57f42a39875969c7da6363b41e05e9c8788c9dbf6e72d"
    );
    assert_eq!(
        medication_fingerprint(&medication),
        medication_fingerprint(&Medication {
            id: "different-id".into(),
            name: "drug a".into(),
            active_ingredient: Some("ingredient".into()),
            form: Some("tablet".into()),
            strength_per_unit: Some("10 mg".into()),
        })
    );
}

#[test]
fn persists_sorted_references_and_exclusions_as_loadable_toml() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid = \"a-drug\"\nname = \"A Drug\"\n\n[[medication]]\nid = \"z-drug\"\nname = \"Z Drug\"\n\n[[medication]]\nid = \"supplement\"\nname = \"Supplement\"\n",
    )
    .expect("scrittura farmaci sintetici");
    let references = [
        crate::metadata::MedicationLeaflet {
            medication_id: "z-drug".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            downloaded_at: None,
            source_fingerprint: Some("fingerprint-\"quoted\"".into()),
        },
        crate::metadata::MedicationLeaflet {
            medication_id: "a-drug".into(),
            codice_sis: "789".into(),
            aic6: "012".into(),
            downloaded_at: None,
            source_fingerprint: None,
        },
    ];
    let exclusions = [MedicationLeafletExclusion {
        medication_id: "supplement".into(),
        reason: "non_aifa".into(),
    }];

    let target = write_confirmed_references(&directory, &references, &exclusions)
        .expect("scrittura TOML riferimenti");
    let content = fs::read_to_string(&target).expect("lettura TOML riferimenti");
    let parsed: toml::Value = toml::from_str(&content).expect("TOML valido");
    let first_id = parsed["leaflet"][0]["medication_id"].as_str();

    assert_eq!(first_id, Some("a-drug"));
    assert_eq!(
        parsed["leaflet"][1]["source_fingerprint"].as_str(),
        Some("fingerprint-\"quoted\"")
    );
    assert_eq!(
        parsed["unavailable"][0]["medication_id"].as_str(),
        Some("supplement")
    );
    let loaded =
        crate::metadata::load_curated_metadata(&directory).expect("rilettura metadati persistiti");
    assert_eq!(
        loaded.medication_leaflets,
        [references[1].clone(), references[0].clone()]
    );
    assert_eq!(loaded.medication_leaflet_exclusions, exclusions);
}

#[test]
fn update_reference_merges_unrelated_changes_made_after_review_loaded() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Drug A'\n\n[[medication]]\nid='drug-b'\nname='Drug B'\n",
    )
    .expect("farmaci sintetici");
    let snapshot = crate::metadata::load_curated_metadata(&directory).expect("snapshot iniziale");
    let expected_fingerprint = medication_fingerprint(&snapshot.medications[0]);

    write_confirmed_references(
        &directory,
        &[MedicationLeaflet {
            medication_id: "drug-b".into(),
            codice_sis: "222".into(),
            aic6: "333".into(),
            downloaded_at: None,
            source_fingerprint: None,
        }],
        &[],
    )
    .expect("modifica concorrente all'altro farmaco");

    let updated = update_confirmed_reference(
        &directory,
        "drug-a",
        &expected_fingerprint,
        None,
        None,
        ConfirmedReferenceDecision::Confirm(MedicationLeaflet {
            medication_id: "drug-a".into(),
            codice_sis: "111".into(),
            aic6: "444".into(),
            downloaded_at: None,
            source_fingerprint: Some(expected_fingerprint.clone()),
        }),
    )
    .expect("merge della modifica recente");

    assert_eq!(updated.medication_leaflets.len(), 2);
    assert!(
        updated
            .medication_leaflets
            .iter()
            .any(|item| { item.medication_id == "drug-a" && item.aic6 == "444" })
    );
    assert!(
        updated
            .medication_leaflets
            .iter()
            .any(|item| { item.medication_id == "drug-b" && item.aic6 == "333" })
    );
}

#[test]
fn update_reference_ignores_invalid_unrelated_observation_metadata() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    )
    .expect("farmaco sintetico");
    fs::write(directory.join("observations.toml"), "not valid TOML = [\n")
        .expect("metadati osservazioni invalidi sintetici");

    let snapshot = crate::metadata::load_aifa_metadata(&directory)
        .expect("snapshot AIFA indipendente dalle osservazioni");
    let medication = &snapshot.medications[0];
    let fingerprint = medication_fingerprint(medication);
    let reference = MedicationLeaflet {
        medication_id: medication.id.clone(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: Some(fingerprint.clone()),
    };

    update_confirmed_reference(
        &directory,
        &medication.id,
        &fingerprint,
        None,
        None,
        ConfirmedReferenceDecision::Confirm(reference.clone()),
    )
    .expect("persistenza AIFA indipendente dalle osservazioni");

    let persisted = crate::metadata::load_aifa_metadata(&directory)
        .expect("rilettura AIFA indipendente dalle osservazioni");
    assert_eq!(persisted.medication_leaflets, [reference]);
    assert_eq!(
        fs::read_to_string(directory.join("observations.toml")).expect("osservazioni preservate"),
        "not valid TOML = [\n"
    );
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn update_reference_rejects_a_concurrent_change_to_the_same_medication() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    )
    .expect("farmaco sintetico");
    let snapshot = crate::metadata::load_curated_metadata(&directory).expect("snapshot iniziale");
    let expected_fingerprint = medication_fingerprint(&snapshot.medications[0]);
    write_confirmed_references(
        &directory,
        &[MedicationLeaflet {
            medication_id: "drug-a".into(),
            codice_sis: "222".into(),
            aic6: "333".into(),
            downloaded_at: None,
            source_fingerprint: None,
        }],
        &[],
    )
    .expect("modifica concorrente dello stesso farmaco");

    let result = update_confirmed_reference(
        &directory,
        "drug-a",
        &expected_fingerprint,
        None,
        None,
        ConfirmedReferenceDecision::Confirm(MedicationLeaflet {
            medication_id: "drug-a".into(),
            codice_sis: "111".into(),
            aic6: "444".into(),
            downloaded_at: None,
            source_fingerprint: Some(expected_fingerprint.clone()),
        }),
    );
    let latest = crate::metadata::load_curated_metadata(&directory).expect("snapshot corrente");

    assert!(result.is_err());
    assert_eq!(latest.medication_leaflets.len(), 1);
    assert_eq!(latest.medication_leaflets[0].aic6, "333");
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn stale_reference_conflict_traces_update_error_without_overwriting_metadata() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    )
    .expect("farmaco sintetico");
    let snapshot = crate::metadata::load_curated_metadata(&directory).expect("snapshot iniziale");
    let expected_fingerprint = medication_fingerprint(&snapshot.medications[0]);
    let existing_reference = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "222".into(),
        aic6: "333".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    write_confirmed_references(&directory, std::slice::from_ref(&existing_reference), &[])
        .expect("scrittura reference concorrente sintetica");
    let references_path = directory.join("medication_leaflets.toml");
    let references_before = fs::read(&references_path).expect("reference persistita");
    let replacement = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "111".into(),
        aic6: "444".into(),
        downloaded_at: None,
        source_fingerprint: Some(expected_fingerprint.clone()),
    };

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let result = session.scoped(|| {
        update_confirmed_reference(
            &directory,
            "drug-a",
            &expected_fingerprint,
            None,
            None,
            ConfirmedReferenceDecision::Confirm(replacement.clone()),
        )
    });
    let error = result.expect_err("conflitto AIFA rilevato");
    assert_eq!(
        error.message(),
        "conflitto AIFA: il riferimento di drug-a è stato modificato da un'altra operazione"
    );
    assert_eq!(
        error.localized_message_id().map(|id| id.as_str()),
        Some("aifa.reference_changed_concurrently")
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some("conflit AIFA : la référence de drug-a a été modifiée par une autre opération")
    );
    drop(session);
    assert_eq!(
        fs::read(&references_path).expect("reference invariata"),
        references_before
    );

    let records = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let assert_span = |function: &str, parent: Option<u64>| {
        let entries = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1, "ingresso univoco di {function}");
        let entry = entries[0];
        match parent {
            Some(parent) => assert_eq!(
                entry["parent_call_id"].as_u64(),
                Some(traced_body_parent(&records, parent))
            ),
            None => assert_eq!(entry.get("parent_call_id"), Some(&Value::Null)),
        }
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect::<Vec<_>>();
        assert_eq!(exits.len(), 1, "uscita correlata di {function}#{call_id}");
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        (entry, exit)
    };
    let assert_child_span = |function: &str, parent_call_id: u64| {
        let entries = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && record["parent_call_id"].as_u64()
                        == Some(traced_body_parent(&records, parent_call_id))
            })
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1, "span figlia univoca di {function}");
        let entry = entries[0];
        let call_id = entry["call_id"].as_u64().expect("call_id figlio numerico");
        let exits = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            exits.len(),
            1,
            "uscita figlia univoca di {function}#{call_id}"
        );
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        (entry, exit)
    };
    let trace_path = TraceValue::path(&directory).to_json();
    let (update_entry, update_exit) = assert_span("aifa::update_confirmed_reference", None);
    let update_id = update_entry["call_id"].as_u64().unwrap();
    assert_eq!(update_entry["arguments"].as_array().unwrap().len(), 6);
    assert_eq!(update_entry["arguments"][0]["name"], "metadata_directory");
    assert_eq!(update_entry["arguments"][0]["content"], trace_path);
    assert_eq!(update_entry["arguments"][1]["name"], "medication_id");
    assert_eq!(
        update_entry["arguments"][1]["content"],
        trace_sensitive_text("drug-a").to_json()
    );
    assert_eq!(
        update_entry["arguments"][2]["content"],
        trace_sensitive_text(&expected_fingerprint).to_json()
    );
    assert_eq!(
        update_entry["arguments"][3]["content"],
        json!({"kind":"data","value":null})
    );
    assert_eq!(
        update_entry["arguments"][4]["content"],
        trace_sensitive_text("None").to_json()
    );
    assert_eq!(
        update_entry["arguments"][5]["content"],
        trace_sensitive_text(&format!(
            "{:#?}",
            ConfirmedReferenceDecision::Confirm(replacement.clone())
        ))
        .to_json()
    );
    assert_eq!(
        update_exit["result"]["value"]["result"]["value"]["state"],
        "error"
    );
    assert_eq!(
        update_exit["result"]["value"]["result"]["value"]["code"],
        "configuration"
    );
    assert!(
        update_exit["result"]["value"]["result"]["value"]["message"]
            .to_string()
            .contains("conflitto AIFA")
    );

    let (impl_entry, impl_exit) =
        assert_child_span("aifa::update_confirmed_reference_impl", update_id);
    let impl_id = impl_entry["call_id"].as_u64().unwrap();
    assert_eq!(impl_entry["arguments"], update_entry["arguments"]);
    assert_eq!(
        impl_exit["result"]["value"]["result"]["value"]["state"],
        "error"
    );
    assert!(
        impl_exit["result"]["value"]["result"]["value"]["message"]
            .to_string()
            .contains("conflitto AIFA")
    );

    let (lock_entry, lock_exit) = assert_child_span("aifa::lock_confirmed_references", impl_id);
    let lock_id = lock_entry["call_id"].as_u64().unwrap();
    assert_eq!(lock_entry["arguments"][0]["content"], trace_path);
    assert_eq!(
        lock_exit["result"]["value"]["result"]["value"]["state"],
        "locked"
    );
    let (lock_impl_entry, lock_impl_exit) =
        assert_child_span("aifa::lock_confirmed_references_impl", lock_id);
    assert_eq!(lock_impl_entry["arguments"], lock_entry["arguments"]);
    assert_eq!(
        lock_impl_exit["result"]["value"]["result"]["value"]["state"],
        "locked"
    );

    let (error_entry, error_exit) = assert_child_span("aifa::aifa_persistence_error", impl_id);
    assert_eq!(error_entry["arguments"].as_array().unwrap().len(), 1);
    assert_eq!(error_entry["arguments"][0]["name"], "message");
    assert!(
        error_entry["arguments"][0]["content"]
            .to_string()
            .contains("conflitto AIFA")
    );
    assert!(
        error_exit["result"]["value"]["result"]
            .to_string()
            .contains("conflitto AIFA")
    );
    assert!(!records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "aifa::write_confirmed_references_unlocked"
    }));

    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn simultaneous_reference_updates_are_serialized_and_one_stale_writer_conflicts() {
    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid='drug-a'\nname='Drug A'\n",
    )
    .expect("farmaco sintetico");
    let snapshot = crate::metadata::load_curated_metadata(&directory).expect("snapshot iniziale");
    let expected_fingerprint = medication_fingerprint(&snapshot.medications[0]);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
    let writers = ["111", "222"].map(|aic6| {
        let directory = directory.clone();
        let expected_fingerprint = expected_fingerprint.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            barrier.wait();
            update_confirmed_reference(
                &directory,
                "drug-a",
                &expected_fingerprint,
                None,
                None,
                ConfirmedReferenceDecision::Confirm(MedicationLeaflet {
                    medication_id: "drug-a".into(),
                    codice_sis: "123".into(),
                    aic6: aic6.into(),
                    downloaded_at: None,
                    source_fingerprint: Some(expected_fingerprint.clone()),
                }),
            )
        })
    });
    barrier.wait();
    let results = writers.map(|writer| writer.join().expect("writer terminato"));
    let latest = crate::metadata::load_curated_metadata(&directory).expect("snapshot finale");

    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(results.iter().filter(|result| result.is_err()).count(), 1);
    assert_eq!(latest.medication_leaflets.len(), 1);
    assert!(["111", "222"].contains(&latest.medication_leaflets[0].aic6.as_str()));
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[cfg(unix)]
#[test]
fn atomic_reference_write_preserves_permissions_and_keeps_temp_and_lock_private() {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;

    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("creazione directory metadati");
    let target = directory.join("medication_leaflets.toml");
    fs::write(
        &target,
        "[[unavailable]]\nmedication_id='old'\nreason='non_aifa'\n",
    )
    .expect("TOML privato iniziale");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640))
        .expect("permessi TOML iniziali");

    let (temporary, mut file) = create_private_temp_file(&directory).expect("temporaneo privato");
    assert_eq!(
        file.metadata()
            .expect("metadati temporaneo")
            .permissions()
            .mode()
            & 0o7777,
        0o600
    );
    file.write_all(b"fixture privata sintetica")
        .expect("scrittura temporanea");
    assert_eq!(
        file.metadata()
            .expect("metadati temporaneo dopo scrittura")
            .permissions()
            .mode()
            & 0o7777,
        0o600
    );
    drop(file);
    fs::remove_file(temporary).expect("rimozione temporaneo di prova");

    write_confirmed_references(
        &directory,
        &[MedicationLeaflet {
            medication_id: "drug-a".into(),
            codice_sis: "123".into(),
            aic6: "456".into(),
            downloaded_at: None,
            source_fingerprint: None,
        }],
        &[],
    )
    .expect("sostituzione atomica");

    assert_eq!(
        fs::metadata(&target)
            .expect("TOML sostituito")
            .permissions()
            .mode()
            & 0o7777,
        0o640
    );
    let lock = directory.join(".medication_leaflets.lock");
    assert_eq!(fs::metadata(&lock).expect("lock").len(), 0);
    assert_eq!(
        fs::metadata(&lock)
            .expect("permessi lock")
            .permissions()
            .mode()
            & 0o7777,
        0o600
    );
    assert!(
        fs::read_dir(&directory)
            .expect("directory metadati")
            .all(|entry| !entry
                .expect("voce directory")
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
    );
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn downloads_and_records_only_a_complete_pdf_pair() {
    let directory = temporary_directory();
    let reference = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let mut requests = Vec::new();
    let result = download_confirmed_leaflets_with(&directory, &[reference], |url| {
        requests.push(url.to_owned());
        Ok(b"%PDF-synthetic".to_vec())
    })
    .expect("download sintetico");

    assert!(result.failures.is_empty());
    assert_eq!(requests.len(), 2);
    assert!(requests[0].ends_with("/123/farmaci/456/stampati?ts=FI"));
    assert!(requests[1].ends_with("/123/farmaci/456/stampati?ts=RCP"));
    assert_eq!(
        fs::read(directory.join("medication-leaflets/drug-a/foglio-illustrativo.pdf"))
            .expect("FI scaricato"),
        b"%PDF-synthetic"
    );
    assert_eq!(
        fs::read(directory.join("medication-leaflets/drug-a/rcp.pdf")).expect("RCP scaricato"),
        b"%PDF-synthetic"
    );
    assert_eq!(leaflet_download_dates(&directory), result.downloaded_at);
    assert!(result.downloaded_at.contains_key("drug-a"));
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn localized_leaflet_download_failure_keeps_legacy_reason_and_renderable_descriptor() {
    let directory = temporary_directory();
    let reference = MedicationLeaflet {
        medication_id: "drug-localized".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let result = download_confirmed_leaflets_with_localized(&directory, &[reference], |url| {
        if url.ends_with("?ts=FI") {
            Ok(b"%PDF-synthetic".to_vec())
        } else {
            Err(localized_aifa_message(
                "aifa.network.transport_failed",
                "errore di rete: synthetic timeout",
                "erreur de réseau : synthetic timeout",
                &[],
            ))
        }
    })
    .expect("risultato download localizzato");

    assert_eq!(result.result.failures.len(), 1);
    assert_eq!(result.failures.len(), 1);
    let failure = &result.failures[0];
    assert_eq!(failure.failure, result.result.failures[0]);
    assert_eq!(failure.failure.kind, "RCP");
    assert_eq!(failure.failure.reason, "errore di rete: synthetic timeout");
    assert_eq!(
        failure
            .reason
            .render_for(OperationLocale::FRENCH)
            .as_deref(),
        Some("erreur de réseau : synthetic timeout")
    );
    assert_eq!(
        failure.reason.id().as_str(),
        "aifa.network.transport_failed"
    );
    assert!(
        !directory
            .join("medication-leaflets/drug-localized")
            .exists()
    );
}

#[test]
fn localized_leaflet_probe_keeps_descriptor_and_traces_mocked_fetches() {
    let directory = temporary_directory();
    let reference = MedicationLeaflet {
        medication_id: "drug-probe-localized".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let mut requests = Vec::new();
    let failures = session.scoped(|| {
        super::probe_leaflet_documents_with_localized(&reference, |url| {
            requests.push(url.to_owned());
            if url.ends_with("ts=FI") {
                Ok(b"%PDF-synthetic-fi".to_vec())
            } else {
                Err(localized_aifa_message(
                    "aifa.network.transport_failed",
                    "errore di rete: synthetic timeout",
                    "erreur de réseau : synthetic timeout",
                    &[],
                ))
            }
        })
    });
    assert_eq!(requests.len(), 2);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].failure.kind, "RCP");
    assert_eq!(
        failures[0].failure.reason,
        "errore di rete: synthetic timeout"
    );
    assert_eq!(
        failures[0]
            .reason
            .render_for(OperationLocale::FRENCH)
            .as_deref(),
        Some("erreur de réseau : synthetic timeout")
    );

    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);
    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    assert_trace_span(&records, "aifa::probe_leaflet_documents_with_localized");
    assert_trace_span(&records, "aifa::fetch_leaflet_documents_localized");
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn synthetic_confirmed_download_trace_covers_success_and_preserved_fetch_failure() {
    let directory = temporary_directory();
    let success_root = directory.join("successful-build");
    let failed_root = directory.join("failed-build");
    let reference = MedicationLeaflet {
        medication_id: "drug-trace-download".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let old_leaflet = b"%PDF-old-leaflet";
    let old_rcp = b"%PDF-old-rcp";
    let failed_target = failed_root
        .join("medication-leaflets")
        .join(&reference.medication_id);
    fs::create_dir_all(&failed_target).expect("cache precedente sintetica");
    fs::write(failed_target.join("foglio-illustrativo.pdf"), old_leaflet)
        .expect("FI precedente sintetico");
    fs::write(failed_target.join("rcp.pdf"), old_rcp).expect("RCP precedente sintetico");
    fs::create_dir_all(failed_root.join("manifests")).expect("manifest precedente");
    let old_dates = serde_json::json!({
        "downloaded_at": {reference.medication_id.clone(): "2026-01-02"},
    });
    let old_manifest_path = failed_root.join("manifests/medication-leaflets.json");
    fs::write(
        &old_manifest_path,
        serde_json::to_vec_pretty(&old_dates).expect("manifest precedente valido"),
    )
    .expect("manifest precedente scritto");
    let old_manifest = fs::read(&old_manifest_path).expect("manifest precedente leggibile");

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let fi_bytes = b"%PDF-synthetic-fi".to_vec();
    let rcp_bytes = b"%PDF-synthetic-rcp".to_vec();
    let (success_result, success_requests) = session.scoped(|| {
        let mut requests = Vec::new();
        let result = download_confirmed_leaflets_with(
            &success_root,
            std::slice::from_ref(&reference),
            |url| {
                requests.push(url.to_owned());
                if url.ends_with("ts=FI") {
                    Ok(fi_bytes.clone())
                } else {
                    Ok(rcp_bytes.clone())
                }
            },
        )
        .expect("download sintetico completo");
        (result, requests)
    });
    assert!(success_result.failures.is_empty());
    let expected_urls = [
        format!(
            "{}organizzazione/{}/farmaci/{}/stampati?ts=FI",
            super::API_ROOT,
            reference.codice_sis,
            reference.aic6,
        ),
        format!(
            "{}organizzazione/{}/farmaci/{}/stampati?ts=RCP",
            super::API_ROOT,
            reference.codice_sis,
            reference.aic6,
        ),
    ];
    assert_eq!(success_requests, expected_urls);
    let success_fi_path = success_root
        .join("medication-leaflets")
        .join(&reference.medication_id)
        .join("foglio-illustrativo.pdf");
    let success_rcp_path = success_root
        .join("medication-leaflets")
        .join(&reference.medication_id)
        .join("rcp.pdf");
    assert_eq!(fs::read(&success_fi_path).unwrap(), fi_bytes);
    assert_eq!(fs::read(&success_rcp_path).unwrap(), rcp_bytes);
    let success_manifest_path = success_root.join("manifests/medication-leaflets.json");
    let success_manifest: Value =
        serde_json::from_slice(&fs::read(&success_manifest_path).unwrap())
            .expect("manifest date sintetico valido");
    assert_eq!(
        success_manifest["downloaded_at"][&reference.medication_id],
        success_result.downloaded_at[&reference.medication_id]
    );

    let (failed_result, failed_requests) = session.scoped(|| {
        let mut requests = Vec::new();
        let result = download_confirmed_leaflets_with(
            &failed_root,
            std::slice::from_ref(&reference),
            |url| {
                requests.push(url.to_owned());
                if url.ends_with("ts=FI") {
                    Ok(b"%PDF-new-fi".to_vec())
                } else {
                    Err("synthetic RCP fetch failure".to_owned())
                }
            },
        )
        .expect("fallimento singolo incluso nel risultato");
        (result, requests)
    });
    assert_eq!(
        failed_result.downloaded_at[&reference.medication_id],
        "2026-01-02"
    );
    assert_eq!(failed_result.failures.len(), 1);
    assert_eq!(failed_result.failures[0].kind, "RCP");
    assert_eq!(
        failed_result.failures[0].reason,
        "synthetic RCP fetch failure"
    );
    assert_eq!(failed_requests, expected_urls);
    assert_eq!(
        fs::read(failed_target.join("foglio-illustrativo.pdf")).unwrap(),
        old_leaflet
    );
    assert_eq!(fs::read(failed_target.join("rcp.pdf")).unwrap(), old_rcp);
    assert_eq!(fs::read(old_manifest_path).unwrap(), old_manifest);
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let expected_download_projection = |result: &super::LeafletDownloadResult| {
        json!({
            "kind":"data",
            "value":{
                "downloaded_at":result.downloaded_at,
                "failures":{
                    "kind":"data",
                    "value":result.failures.iter().map(|failure| json!({
                        "medication_id":failure.medication_id,
                        "kind":failure.kind,
                        "url":failure.url,
                        "reason":failure.reason,
                    })).collect::<Vec<_>>(),
                },
            },
        })
    };
    let spans_for = |function: &str, parent_id: Option<u64>| {
        records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == function
                    && match parent_id {
                        Some(parent_id) => {
                            record["parent_call_id"].as_u64()
                                == Some(traced_body_parent(&records, parent_id))
                        }
                        None => record.get("parent_call_id") == Some(&Value::Null),
                    }
            })
            .map(|entry| {
                let call_id = entry["call_id"].as_u64().expect("call_id numerico");
                let exits = records
                    .iter()
                    .filter(|record| {
                        record["type"] == "function_exit"
                            && record["function"] == function
                            && record["call_id"].as_u64() == Some(call_id)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
                assert_eq!(exits[0]["outcome"], "returned");
                assert!(exits[0]["duration_ms"].as_u64().is_some());
                (entry.clone(), exits[0].clone())
            })
            .collect::<Vec<_>>()
    };
    let success_root_spans = spans_for("aifa::download_confirmed_leaflets_with", None);
    let failed_root_spans = spans_for("aifa::download_confirmed_leaflets_with", None);
    assert_eq!(success_root_spans.len(), 2);
    let path_value = |path: &Path| TraceValue::path(path).to_json();
    let root_span_for_path = |spans: &[(Value, Value)], root: &Path| {
        spans
            .iter()
            .find(|(entry, _)| entry["arguments"][0]["content"] == path_value(root))
            .cloned()
            .expect("span root per build_root")
    };
    let (success_entry, success_exit) = root_span_for_path(&success_root_spans, &success_root);
    let (failed_entry, failed_exit) = root_span_for_path(&failed_root_spans, &failed_root);
    let references_value = super::trace_references(std::slice::from_ref(&reference)).to_json();
    for (entry, root) in [
        (&success_entry, &success_root),
        (&failed_entry, &failed_root),
    ] {
        assert_eq!(entry["parent_call_id"], Value::Null);
        assert_eq!(
            entry["arguments"],
            json!([
                {"name":"build_root", "content":path_value(root)},
                {"name":"references", "content":references_value},
                {"name":"network_fetch_closure", "content":{"kind":"omitted", "reason":"unsupported_type"}},
                {"name":"download_policy", "content":TraceValue::data("replace only complete FI/RCP pairs").to_json()},
            ])
        );
    }
    assert_eq!(
        success_exit["result"]["value"]["result"],
        expected_download_projection(&success_result)
    );
    assert_eq!(
        failed_exit["result"]["value"]["result"],
        expected_download_projection(&failed_result)
    );

    for (root_entry, root, result) in [
        (&success_entry, &success_root, &success_result),
        (&failed_entry, &failed_root, &failed_result),
    ] {
        let root_id = root_entry["call_id"].as_u64().unwrap();
        let (impl_entry, impl_exit) = child_trace_span(
            &records,
            "aifa::download_confirmed_leaflets_with_impl",
            root_id,
        );
        let impl_id = impl_entry["call_id"].as_u64().unwrap();
        assert_eq!(impl_entry["arguments"][0]["content"], path_value(root));
        assert_eq!(impl_entry["arguments"][1]["content"], references_value);
        assert_eq!(
            impl_entry["arguments"][2]["content"],
            json!({"kind":"omitted", "reason":"unsupported_type"})
        );
        assert_eq!(
            impl_exit["result"]["value"]["result"],
            expected_download_projection(result)
        );

        let fetch_spans = spans_for("aifa::fetch_leaflet_documents_with", Some(impl_id));
        assert_eq!(fetch_spans.len(), 1);
        for (fetch_entry, fetch_exit) in fetch_spans {
            let fetch_id = fetch_entry["call_id"].as_u64().unwrap();
            assert_eq!(
                fetch_entry["arguments"],
                json!([
                    {"name":"reference", "content":super::trace_reference(&reference).to_json()},
                    {"name":"fetch_closure", "content":{"kind":"omitted", "reason":"unsupported_type"}},
                ])
            );
            let (fetch_impl_entry, fetch_impl_exit) = child_trace_span(
                &records,
                "aifa::fetch_leaflet_documents_with_impl",
                fetch_id,
            );
            let fetch_impl_id = fetch_impl_entry["call_id"].as_u64().unwrap();
            assert_eq!(fetch_impl_entry["arguments"], fetch_entry["arguments"]);
            let inner = &fetch_exit["result"]["value"]["result"]["value"];
            let files = inner["downloaded"].as_object().unwrap();
            if root == &success_root {
                assert_eq!(files.len(), 2);
                assert_eq!(files["foglio-illustrativo.pdf"], json!(fi_bytes));
                assert_eq!(files["rcp.pdf"], json!(rcp_bytes));
            } else {
                assert_eq!(files.len(), 1);
                assert_eq!(files["foglio-illustrativo.pdf"], json!(b"%PDF-new-fi"));
            }
            if result.failures.is_empty() {
                assert_eq!(inner["failures"]["value"], json!([]));
            } else {
                assert_eq!(
                    inner["failures"]["value"],
                    json!([{
                        "medication_id":reference.medication_id,
                        "kind":"RCP",
                        "url":format!("{}organizzazione/123/farmaci/456/stampati?ts=RCP", super::API_ROOT),
                        "reason":"synthetic RCP fetch failure",
                    }])
                );
            }
            assert_eq!(fetch_impl_exit["result"], fetch_exit["result"]);

            let url_spans = spans_for("aifa::leaflet_document_url", Some(fetch_impl_id));
            assert_eq!(url_spans.len(), 2);
            for (url_entry, url_exit) in url_spans {
                let kind = url_entry["arguments"][1]["content"]["value"]
                    .as_str()
                    .expect("tipo documento nella span URL");
                assert!(matches!(kind, "FI" | "RCP"));
                let expected_url = format!(
                    "{}organizzazione/{}/farmaci/{}/stampati?ts={kind}",
                    super::API_ROOT,
                    reference.codice_sis,
                    reference.aic6,
                );
                assert_eq!(
                    url_entry["arguments"],
                    json!([
                        {"name":"reference", "content":super::trace_reference(&reference).to_json()},
                        {"name":"document_kind", "content":TraceValue::data(kind).to_json()},
                    ])
                );
                assert_eq!(
                    url_exit["result"],
                    json!({"kind":"data", "value":{"result":super::trace_sensitive_text(&expected_url).to_json()}})
                );
            }
        }

        let temp_spans = spans_for("aifa::write_temporary", Some(impl_id));
        let date_spans = spans_for("aifa::write_download_dates", Some(impl_id));
        if root == &success_root {
            assert_eq!(temp_spans.len(), 2);
            assert_eq!(date_spans.len(), 1);
            for (entry, exit) in temp_spans {
                let temp_id = entry["call_id"].as_u64().unwrap();
                let path_text = entry["arguments"][0]["content"]["value"]["value"]
                    .as_str()
                    .expect("path temporaneo UTF-8");
                let (expected_path, expected_bytes): (PathBuf, &[u8]) =
                    if path_text.ends_with(".foglio-illustrativo.pdf.tmp") {
                        (
                            success_root
                                .join("medication-leaflets")
                                .join(&reference.medication_id)
                                .join(".foglio-illustrativo.pdf.tmp"),
                            fi_bytes.as_slice(),
                        )
                    } else {
                        (
                            success_root
                                .join("medication-leaflets")
                                .join(&reference.medication_id)
                                .join(".rcp.pdf.tmp"),
                            rcp_bytes.as_slice(),
                        )
                    };
                assert_eq!(entry["arguments"][0]["content"], path_value(&expected_path));
                assert_eq!(
                    entry["arguments"][1]["content"],
                    TraceValue::Data(json!(expected_bytes)).to_json()
                );
                let (temp_impl_entry, temp_impl_exit) =
                    child_trace_span(&records, "aifa::write_temporary_impl", temp_id);
                assert_eq!(temp_impl_entry["arguments"], entry["arguments"]);
                assert_eq!(
                    exit["result"]["value"]["result"],
                    super::trace_sensitive_text("()").to_json()
                );
                assert_eq!(temp_impl_exit["result"], exit["result"]);
            }
            let (date_entry, date_exit) = &date_spans[0];
            let date_id = date_entry["call_id"].as_u64().unwrap();
            assert_eq!(
                date_entry["arguments"][0]["content"],
                path_value(&success_root)
            );
            let dates_json = serde_json::json!(success_result.downloaded_at);
            assert_eq!(
                date_entry["arguments"][1]["content"],
                super::trace_json_value(&dates_json).to_json()
            );
            let (date_impl_entry, date_impl_exit) =
                child_trace_span(&records, "aifa::write_download_dates_impl", date_id);
            assert_eq!(date_impl_entry["arguments"], date_entry["arguments"]);
            assert_eq!(
                date_exit["result"]["value"]["result"],
                super::trace_sensitive_text("()").to_json()
            );
            assert_eq!(date_impl_exit["result"], date_exit["result"]);
        } else {
            assert!(temp_spans.is_empty());
            assert!(date_spans.is_empty());
        }
    }

    fs::remove_dir_all(directory).expect("pulizia fixture sintetica");
}

#[test]
fn failed_document_keeps_the_existing_pair_and_cached_date() {
    let directory = temporary_directory();
    let target = directory.join("medication-leaflets/drug-a");
    fs::create_dir_all(&target).expect("creazione cache sintetica");
    fs::write(target.join("foglio-illustrativo.pdf"), b"%PDF-old-fi").expect("FI precedente");
    fs::write(target.join("rcp.pdf"), b"%PDF-old-rcp").expect("RCP precedente");
    fs::create_dir_all(directory.join("manifests")).expect("creazione manifest sintetico");
    fs::write(
        directory.join("manifests/medication-leaflets.json"),
        r#"{"downloaded_at":{"drug-a":"2026-10-27"}}"#,
    )
    .expect("manifest precedente");
    let reference = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let result = download_confirmed_leaflets_with(&directory, &[reference], |url| {
        if url.ends_with("ts=RCP") {
            Err("HTTP 503: servizio sospeso".into())
        } else {
            Ok(b"%PDF-new-fi".to_vec())
        }
    })
    .expect("un errore per documento resta nel risultato");

    assert_eq!(result.downloaded_at["drug-a"], "2026-10-27");
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].kind, "RCP");
    assert_eq!(result.failures[0].reason, "HTTP 503: servizio sospeso");
    assert_eq!(
        fs::read(target.join("foglio-illustrativo.pdf")).expect("FI conservato"),
        b"%PDF-old-fi"
    );
    assert_eq!(
        fs::read(target.join("rcp.pdf")).expect("RCP conservato"),
        b"%PDF-old-rcp"
    );
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn rejects_non_pdf_bodies_and_extracts_aifa_error_details() {
    let reference = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };
    let (_, failures) = super::fetch_leaflet_documents_with(&reference, |_| {
        Ok(br#"{"message":"non disponibile"}"#.to_vec())
    });

    assert_eq!(failures.len(), 2);
    assert!(
        failures
            .iter()
            .all(|failure| { failure.reason == "risposta AIFA non in formato PDF" })
    );
    assert_eq!(
        super::aifa_error_detail(r#"{"errors":["Stampato RCP/FI non disponibile"]}"#).as_deref(),
        Some("Stampato RCP/FI non disponibile")
    );
}

#[test]
fn finds_cached_leaflet_files_for_offline_use() {
    let directory = temporary_directory();
    let cache = directory.join("medication-leaflets/drug-a");
    fs::create_dir_all(&cache).expect("creazione cache sintetica");
    fs::write(cache.join("foglio-illustrativo.pdf"), b"%PDF-synthetic").expect("FI sintetico");
    fs::write(cache.join("rcp.pdf"), b"%PDF-synthetic").expect("RCP sintetico");

    let documents = local_leaflet_documents(&directory, "drug-a");

    assert_eq!(
        documents.leaflet_pdf,
        Some(cache.join("foglio-illustrativo.pdf"))
    );
    assert_eq!(documents.rcp_pdf, Some(cache.join("rcp.pdf")));
    assert_eq!(
        local_leaflet_documents(&directory, "missing-drug"),
        Default::default()
    );
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn leaflet_dates_and_cached_documents_trace_inputs_results_and_children() {
    let directory = temporary_directory();
    let build_root = directory.join("build");
    let manifest_path = build_root
        .join("manifests")
        .join("medication-leaflets.json");
    let manifest = json!({
        "downloaded_at": {
            "drug-trace": "2026-02-03",
            "invalid-date": 42,
        }
    });
    let manifest_content = serde_json::to_vec_pretty(&manifest).expect("manifest valido");
    fs::create_dir_all(manifest_path.parent().unwrap()).expect("directory manifest sintetico");
    fs::write(&manifest_path, &manifest_content).expect("manifest scritto");

    let medication_id = "drug-trace";
    let cache_directory = build_root.join("medication-leaflets").join(medication_id);
    fs::create_dir_all(&cache_directory).expect("directory cache sintetica");
    let leaflet_path = cache_directory.join("foglio-illustrativo.pdf");
    let rcp_path = cache_directory.join("rcp.pdf");
    fs::write(&leaflet_path, b"%PDF-synthetic-fi").expect("FI sintetico");
    fs::write(&rcp_path, b"%PDF-synthetic-rcp").expect("RCP sintetico");

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let (dates, documents) = session.scoped(|| {
        (
            leaflet_download_dates(&build_root),
            local_leaflet_documents(&build_root, medication_id),
        )
    });
    assert_eq!(
        dates,
        [(medication_id.to_owned(), "2026-02-03".to_owned())].into()
    );
    assert_eq!(
        documents.leaflet_pdf.as_deref(),
        Some(leaflet_path.as_path())
    );
    assert_eq!(documents.rcp_pdf.as_deref(), Some(rcp_path.as_path()));
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let (dates_entry, dates_exit) = assert_trace_span(&records, "aifa::leaflet_download_dates");
    assert_eq!(
        dates_entry.get("parent_call_id"),
        Some(&Value::Null),
        "il wrapper date è una radice Trace"
    );
    assert_eq!(
        dates_entry["arguments"],
        json!([
            {"name":"build_root", "content":TraceValue::path(&build_root).to_json()},
            {"name":"manifest_path", "content":TraceValue::path(&manifest_path).to_json()},
        ])
    );
    let dates_projection = super::trace_json_value(&json!({medication_id:"2026-02-03"})).to_json();
    assert_eq!(dates_exit["result"]["value"]["result"], dates_projection);
    let dates_id = dates_entry["call_id"]
        .as_u64()
        .expect("call_id wrapper date");
    let date_impl_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::leaflet_download_dates_impl"
                && record["parent_call_id"].as_u64() == Some(traced_body_parent(&records, dates_id))
        })
        .count();
    assert_eq!(date_impl_entries, 1, "unica impl date figlia del wrapper");
    let (date_impl_entry, date_impl_exit) =
        child_trace_span(&records, "aifa::leaflet_download_dates_impl", dates_id);
    assert_eq!(
        date_impl_entry["arguments"],
        json!([
            {"name":"manifest_path", "content":TraceValue::path(&manifest_path).to_json()},
            {"name":"manifest_content", "content":trace_sensitive_text(std::str::from_utf8(&manifest_content).unwrap()).to_json()},
        ])
    );
    assert_eq!(
        date_impl_exit["result"]["value"]["result"],
        dates_projection
    );
    assert_ne!(dates_id, date_impl_entry["call_id"].as_u64().unwrap());

    let (documents_entry, documents_exit) =
        assert_trace_span(&records, "aifa::local_leaflet_documents");
    assert_eq!(
        documents_entry.get("parent_call_id"),
        Some(&Value::Null),
        "il wrapper cache è una radice Trace"
    );
    assert_eq!(
        documents_entry["arguments"],
        json!([
            {"name":"build_root", "content":TraceValue::path(&build_root).to_json()},
            {"name":"medication_id", "content":trace_sensitive_text(medication_id).to_json()},
        ])
    );
    let documents_projection = TraceValue::Data(json!({
        "leaflet_pdf": TraceValue::path(&leaflet_path).to_json(),
        "rcp_pdf": TraceValue::path(&rcp_path).to_json(),
    }))
    .to_json();
    assert_eq!(
        documents_exit["result"]["value"]["result"],
        documents_projection
    );
    let documents_id = documents_entry["call_id"]
        .as_u64()
        .expect("call_id wrapper cache");
    let document_impl_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::local_leaflet_documents_impl"
                && record["parent_call_id"].as_u64()
                    == Some(traced_body_parent(&records, documents_id))
        })
        .count();
    assert_eq!(
        document_impl_entries, 1,
        "unica impl cache figlia del wrapper"
    );
    let (document_impl_entry, document_impl_exit) =
        child_trace_span(&records, "aifa::local_leaflet_documents_impl", documents_id);
    assert_eq!(
        document_impl_entry["arguments"],
        documents_entry["arguments"]
    );
    assert_eq!(
        document_impl_exit["result"]["value"]["result"],
        documents_projection
    );
    assert_ne!(
        documents_id,
        document_impl_entry["call_id"].as_u64().unwrap()
    );

    fs::remove_dir_all(directory).expect("pulizia fixture sintetica");
}

#[test]
fn distinguishes_unavailable_service_from_empty_catalog_response() {
    let medication = Medication {
        id: "drug-a".into(),
        name: "Drug A".into(),
        active_ingredient: None,
        form: None,
        strength_per_unit: None,
    };
    let mut unavailable = SearchFixture::new(vec![None]);

    assert_eq!(
        lookup_candidate_search_with(&medication, None, |path| unavailable.fetch(path)),
        None
    );
    assert_eq!(
        unavailable.requests,
        ["formadosaggio/ricerca?query=Drug+A&page=0"]
    );

    let mut empty = SearchFixture::new(vec![success(response_with_candidates(vec![]))]);
    assert_eq!(
        lookup_candidate_search_with(&medication, None, |path| empty.fetch(path)),
        Some(AifaCandidateSearch::default())
    );
}

#[test]
fn localized_search_keeps_successful_candidates_and_failed_request_details() {
    let medication = Medication {
        id: "drug-a".into(),
        name: "Drug A".into(),
        active_ingredient: Some("Active B".into()),
        form: None,
        strength_per_unit: None,
    };
    let result = super::lookup_candidate_search_with_localized_error(&medication, None, |path| {
        if path.contains("Drug+A") {
            Ok(response_with_candidates(vec![candidate(
                "Drug A",
                &["Active B"],
                "capsule",
                "1 mg",
                11,
            )]))
        } else {
            Err(localized_aifa_message(
                "aifa.network.http_status",
                "HTTP {status}",
                "HTTP {status}",
                &[("status", "503".into())],
            ))
        }
    });

    let search = result.search.expect("risultato parziale disponibile");
    assert_eq!(search.all_candidates.len(), 1);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(
        result.errors[0]
            .render_for(OperationLocale::ITALIAN)
            .as_deref(),
        Some("HTTP 503")
    );
    assert_eq!(
        result.errors[0]
            .render_for(OperationLocale::FRENCH)
            .as_deref(),
        Some("HTTP 503")
    );
}

#[test]
fn localized_json_request_keeps_http_status_for_both_locales() {
    let client = AifaClient::new();
    let error = client
        .get_json_localized_with_request("synthetic/http", |_| {
            let response = ureq::Response::new(
                503,
                "Service Unavailable",
                r#"{"errors":["synthetic service unavailable"]}"#,
            )
            .expect("risposta HTTP sintetica");
            Err(Box::new(ureq::Error::Status(503, response)))
        })
        .expect_err("lo status HTTP deve restare un errore localizzato");

    assert_eq!(error.id().as_str(), "aifa.network.http_status");
    assert_eq!(
        error.render_for(OperationLocale::ITALIAN).as_deref(),
        Some("HTTP 503")
    );
    assert_eq!(
        error.render_for(OperationLocale::FRENCH).as_deref(),
        Some("HTTP 503")
    );
}

#[test]
fn localized_search_trace_omits_identified_secrets_from_aifa_payloads() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let secret = "password=synthetic-aifa-secret";
    let medication = Medication {
        id: "drug-a".into(),
        name: "Drug A".into(),
        active_ingredient: None,
        form: None,
        strength_per_unit: None,
    };

    let (result, payload_has_secret) = session.scoped(|| {
        super::lookup_candidate_search_with_localized_error_classified(&medication, None, |_| {
            Ok(response_with_candidates(vec![candidate(
                secret,
                &["ACTIVE"],
                "capsule",
                "1 mg",
                11,
            )]))
        })
    });

    assert!(result.search.is_some());
    assert!(payload_has_secret);
    drop(session);
    let log = fs::read_to_string(log_path).expect("log sintetico");
    assert!(!log.contains(secret));
    assert!(log.contains("secret_omitted"));
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn keeps_only_exact_dosage_and_form_as_confirmed_candidates() {
    let medication = Medication {
        id: "atenololo".into(),
        name: "Atenololo 100 mg".into(),
        active_ingredient: Some("Atenololo".into()),
        form: Some("compresse".into()),
        strength_per_unit: Some("100 mg".into()),
    };
    let payload = response_with_candidates(vec![
        candidate(
            "ATENOLOLO",
            &["ATENOLOLO"],
            "Compressa",
            "25 mg COMPRESSA",
            123,
        ),
        candidate(
            "ATENOLOLO",
            &["ATENOLOLO"],
            "Compressa",
            "50 mg COMPRESSA",
            124,
        ),
        candidate(
            "ATENOLOLO",
            &["ATENOLOLO"],
            "Compressa",
            "100 mg COMPRESSA",
            125,
        ),
    ]);
    let mut fixture = SearchFixture::new(vec![success(payload.clone()), success(payload)]);

    let search = lookup_candidate_search_with(&medication, None, |path| fixture.fetch(path))
        .expect("risposta AIFA disponibile");

    assert_eq!(search.exact.len(), 1);
    assert_eq!(
        search.exact[0].strength.as_deref(),
        Some("100 mg COMPRESSA")
    );
    assert_eq!(search.review.len(), 2);
    assert_eq!(search.all_candidates.len(), 3);
    assert_eq!(
        fixture.requests,
        [
            "formadosaggio/ricerca?query=Atenololo+100+mg&page=0",
            "formadosaggio/ricerca?query=Atenololo&page=0"
        ]
    );
}

#[test]
fn classifies_plausible_formulation_mismatches_for_operator_review() {
    let medication = Medication {
        id: "zanedip".into(),
        name: "Zanedip 10 mg".into(),
        active_ingredient: Some("Lercanidipina".into()),
        form: Some("compresse".into()),
        strength_per_unit: Some("10 mg".into()),
    };
    let payload = response_with_candidates(vec![
        candidate(
            "ZANEDIP",
            &["LERCANIDIPINA"],
            "Gocce orali",
            "10 mg GOCCE",
            123,
        ),
        candidate("DIS 10", &["SODIO"], "Gocce orali", "10 mg GOCCE", 124),
    ]);
    let mut fixture = SearchFixture::new(vec![success(payload)]);

    let search =
        lookup_candidate_search_with(&medication, Some("Zanedip"), |path| fixture.fetch(path))
            .expect("risposta AIFA disponibile");

    assert!(search.exact.is_empty());
    assert_eq!(search.review.len(), 1);
    assert_eq!(search.review[0].title, "ZANEDIP");
    assert_eq!(search.review[0].mismatches, ["forma"]);
    assert_eq!(search.all_candidates.len(), 2);
    assert_eq!(
        fixture.requests,
        ["formadosaggio/ricerca?query=Zanedip&page=0"]
    );
}

#[test]
fn active_ingredient_components_and_dose_signatures_match_combinations() {
    let medication = Medication {
        id: "codamol".into(),
        name: "Codamol 500 mg + 30 mg".into(),
        active_ingredient: Some("Paracetamolo e codeina".into()),
        form: Some("compresse".into()),
        strength_per_unit: Some("500/30".into()),
    };
    let payload = response_with_candidates(vec![candidate(
        "CODAMOL",
        &["PARACETAMOLO", "CODEINA FOSFATO"],
        "Compressa",
        "500 mg + 30 mg COMPRESSA",
        123,
    )]);
    let mut fixture = SearchFixture::new(vec![success(payload.clone()), success(payload)]);

    let search = lookup_candidate_search_with(&medication, None, |path| fixture.fetch(path))
        .expect("risposta AIFA disponibile");

    assert_eq!(search.exact.len(), 1);
    assert_eq!(
        search.exact[0].active_ingredients,
        ["PARACETAMOLO", "CODEINA FOSFATO"]
    );
    assert_eq!(search.all_candidates.len(), 1);
    assert_eq!(fixture.requests.len(), 2);
}

#[test]
fn malformed_catalog_items_are_discarded_without_failing_successful_search() {
    let medication = Medication {
        id: "drug-a".into(),
        name: "Drug A".into(),
        active_ingredient: None,
        form: None,
        strength_per_unit: None,
    };
    let payload = json!({"data": {"content": [null, {}, {
        "medicinale": {
            "codiceSis": 123,
            "aic6": "456",
            "denominazioneMedicinale": "Drug A"
        }
    }]}});
    let mut fixture = SearchFixture::new(vec![success(payload)]);

    let search = lookup_candidate_search_with(&medication, None, |path| fixture.fetch(path))
        .expect("risposta AIFA disponibile");

    assert_eq!(search.all_candidates.len(), 1);
    assert_eq!(search.exact.len(), 1);
    assert_eq!(search.exact[0].codice_sis, "123");
}

#[test]
fn automatic_search_deduplicates_normalized_query_terms() {
    let medication = Medication {
        id: "drug-a".into(),
        name: "  Drug A  ".into(),
        active_ingredient: Some("drug a".into()),
        form: None,
        strength_per_unit: None,
    };
    let payload = response_with_candidates(vec![candidate("Drug A", &["Drug A"], "", "", 123)]);
    let mut fixture = SearchFixture::new(vec![success(payload)]);

    let search = lookup_candidate_search_with(&medication, None, |path| fixture.fetch(path))
        .expect("risposta AIFA disponibile");

    assert_eq!(search.exact.len(), 1);
    assert_eq!(
        fixture.requests,
        ["formadosaggio/ricerca?query=Drug+A&page=0"]
    );
}

#[test]
fn synthetic_trace_captures_aifa_request_and_pdf_bytes_but_events_stay_terse() {
    let directory = temporary_directory();
    let medication = Medication {
        id: "drug-private".into(),
        name: "Synthetic Private Medication".into(),
        active_ingredient: Some("Synthetic Ingredient".into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("12 mg".into()),
    };
    let reference = MedicationLeaflet {
        medication_id: medication.id.clone(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let build_root = directory.join(format!("build-{suffix}"));
        let logs = directory.join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        session.scoped(|| {
            let mut payload = response_with_candidates(vec![candidate(
                "Synthetic Private Medication",
                &["Synthetic Ingredient"],
                "capsule",
                "12 mg capsule",
                123,
            )]);
            payload["nested"] = serde_json::json!({
                "api_key": "synthetic-aifa-payload-secret",
                "ordinary": "private payload detail",
            });
            let mut fixture = SearchFixture::new(vec![success(payload)]);
            let search =
                lookup_candidate_search_with(&medication, None, |path| fixture.fetch(path));
            assert!(search.is_some());

            let downloaded = download_confirmed_leaflets_with(
                &build_root,
                std::slice::from_ref(&reference),
                |_| Ok(b"%PDF-synthetic-private-leaflet".to_vec()),
            )
            .expect("download sintetico");
            assert!(downloaded.failures.is_empty());

            let failed_reference = MedicationLeaflet {
                medication_id: "drug-failure".into(),
                ..reference.clone()
            };
            let failed = super::fetch_leaflet_documents_with(&failed_reference, |_| {
                Err("password = synthetic-aifa-secret\nprivate network detail".into())
            });
            assert_eq!(failed.1.len(), 2);

            // Uno schema non supportato termina prima di aprire una connessione:
            // copre il confine HTTP PDF reale senza dipendere dal servizio AIFA.
            let client = AifaClient::new();
            assert!(
                client
                    .get_pdf("unsupported://example.invalid/leaflet.pdf")
                    .is_err()
            );
            assert!(client
                .get_pdf(
                    "unsupported://example.invalid/leaflet.pdf?password=synthetic-aifa-pdf-secret"
                )
                .is_err());
        });
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(log.contains("aifa::lookup_candidate_search_with_classification"));
            assert!(log.contains("aifa::lookup_queries"));
            assert!(log.contains("aifa::catalog_request"));
            assert!(log.contains("formadosaggio/ricerca?query=Synthetic+Private+Medication"));
            assert!(log.contains("Synthetic Private Medication"));
            assert!(log.contains("private payload detail"));
            assert!(log.contains("secret_omitted"));
            assert!(!log.contains("synthetic-aifa-payload-secret"));
            assert!(log.contains("aifa::fetch_leaflet_documents_with"));
            assert!(log.contains("downloaded"));
            let encoded_pdf = serde_json::to_string(b"%PDF-synthetic-private-leaflet")
                .expect("byte fixture JSON");
            assert!(log.contains(&encoded_pdf));
            assert!(log.contains("private network detail"));
            assert!(log.contains("secret_omitted"));
            assert!(!log.contains("synthetic-aifa-secret"));
            assert!(log.contains("external_component"));
            let records = log
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
                .collect::<Vec<_>>();
            let (pdf_entry, pdf_exit) = assert_trace_span(&records, "aifa::AifaClient::get_pdf");
            assert_eq!(pdf_entry["arguments"][0]["name"], "url");
            assert!(
                pdf_entry["arguments"][0]["content"]
                    .to_string()
                    .contains("unsupported://example.invalid/leaflet.pdf")
            );
            assert_eq!(
                pdf_exit["result"]["value"]["result"]["value"]["state"],
                "failed"
            );
            assert!(pdf_exit["result"].to_string().contains("errore di rete"));
            assert!(log.contains("secret_omitted"));
            assert!(!log.contains("synthetic-aifa-pdf-secret"));
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("Synthetic Private Medication"));
            assert!(!log.contains("synthetic-private-leaflet"));
            assert!(!log.contains("private network detail"));
            assert!(!log.contains("synthetic-aifa-secret"));
            assert!(!log.contains("synthetic-aifa-pdf-secret"));
            assert!(!log.contains("aifa::AifaClient::get_pdf"));
        }
    }
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn aifa_pdf_request_diagnostics_retain_localized_origin_templates() {
    let response = ureq::Response::new(
        503,
        "Service Unavailable",
        r#"{"errors":["synthetic service unavailable"]}"#,
    )
    .expect("risposta HTTP sintetica");
    let message = super::aifa_request_error_localized(ureq::Error::Status(503, response));

    assert_eq!(
        message.id().as_str(),
        "aifa.network.http_status_with_detail"
    );
    assert_eq!(
        message.render_for(OperationLocale::ITALIAN).as_deref(),
        Some("HTTP 503: synthetic service unavailable")
    );
    assert_eq!(
        message.render_for(OperationLocale::FRENCH).as_deref(),
        Some("HTTP 503 : synthetic service unavailable")
    );
}

#[test]
fn aifa_json_request_errors_trace_http_status_and_transport_without_network() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    session.scoped(|| {
        let client = AifaClient::new();
        let success_result = client.get_json_with_request("synthetic/success", |url| {
            assert!(url.ends_with("synthetic/success"));
            Ok(
                ureq::Response::new(200, "OK", r#"{"status":"synthetic ready"}"#)
                    .expect("risposta JSON sintetica"),
            )
        });
        let http_result = client.get_json_with_request("synthetic/http", |url| {
            assert!(url.ends_with("synthetic/http"));
            let response = ureq::Response::new(
                503,
                "Service Unavailable",
                r#"{"errors":["synthetic service unavailable"]}"#,
            )
            .expect("risposta HTTP sintetica");
            Err(Box::new(ureq::Error::Status(503, response)))
        });
        let transport_result = client.get_json_with_request("synthetic/transport", |_| {
            Err(Box::new(ureq::Error::from(std::io::Error::other(
                "synthetic transport failure",
            ))))
        });
        let invalid_json_result = client.get_json_with_request("synthetic/invalid-json", |url| {
            assert!(url.ends_with("synthetic/invalid-json"));
            Ok(ureq::Response::new(200, "OK", "not-json").expect("risposta non JSON"))
        });
        let non_object_result = client.get_json_with_request("synthetic/non-object", |url| {
            assert!(url.ends_with("synthetic/non-object"));
            Ok(ureq::Response::new(200, "OK", "[1,2,3]").expect("risposta array JSON"))
        });
        let response_body_read_failed_result =
            client.get_json_with_request("synthetic/reader-failed", |url| {
                assert!(url.ends_with("synthetic/reader-failed"));
                let response: ureq::Response = "HTTP/1.1 206 Partial Content\r\n\
                    Transfer-Encoding: chunked\r\n\
                    \r\n\
                    Z\r\n"
                    .parse()
                    .expect("risposta sintetica con chunk incompleto");
                Ok(response)
            });
        let secret_result = client.get_json_with_request(
            "synthetic?query=password%3Dsynthetic-aifa-secret",
            |_| {
                let response = ureq::Response::new(503, "Service Unavailable", "synthetic")
                    .expect("risposta HTTP sintetica");
                Err(Box::new(ureq::Error::Status(503, response)))
            },
        );
        let fallback_detail = super::aifa_error_detail(
            r#"{"errors":[" "],"description":"synthetic fallback detail"}"#,
        );
        let missing_detail = super::aifa_error_detail(r#"{"errors":[]}"#);
        assert_eq!(success_result, Some(json!({"status":"synthetic ready"})));
        assert!(http_result.is_none());
        assert!(transport_result.is_none());
        assert!(invalid_json_result.is_none());
        assert!(non_object_result.is_none());
        assert!(response_body_read_failed_result.is_none());
        assert!(secret_result.is_none());
        assert_eq!(
            fallback_detail.as_deref(),
            Some("synthetic fallback detail")
        );
        assert_eq!(missing_detail, None);
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let success_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["arguments"]
                    .to_string()
                    .contains("synthetic/success")
        })
        .expect("ingresso risposta JSON riuscita");
    let success_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["call_id"] == success_entry["call_id"]
        })
        .expect("uscita risposta JSON riuscita correlata");
    assert!(success_entry["call_id"].is_u64());
    assert_eq!(success_exit["outcome"], "returned");
    assert!(success_exit["duration_ms"].is_u64());
    assert_eq!(success_exit["result"]["value"]["outcome"], "succeeded");
    assert_eq!(success_exit["result"]["value"]["response_status"], 200);
    assert!(success_exit["result"]["value"]["response_body_read_error"].is_null());
    assert_eq!(
        success_exit["result"]["value"]["parsed_payload"],
        json!({"kind":"data", "value":{"status":"synthetic ready"}})
    );
    assert_eq!(success_entry["arguments"][1]["name"], "accept_header");
    assert_eq!(
        success_entry["arguments"][1]["content"]["value"],
        "application/json"
    );
    assert_eq!(
        success_entry["arguments"][2]["name"],
        "authorization_header_present"
    );
    assert_eq!(success_entry["arguments"][2]["content"]["value"], false);
    assert_eq!(
        success_entry["arguments"][3]["name"],
        "http_transport_internals"
    );
    assert_eq!(success_entry["arguments"][3]["content"]["kind"], "omitted");
    assert_eq!(
        success_entry["arguments"][3]["content"]["reason"],
        "external_component"
    );
    for path in ["synthetic/http", "synthetic/transport"] {
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "aifa::AifaClient::get_json_with_request"
                    && record["arguments"].to_string().contains(path)
            })
            .unwrap_or_else(|| panic!("ingresso get_json assente per {path}"));
        let call_id = entry["call_id"]
            .as_u64()
            .expect("call_id richiesta numerico");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "aifa::AifaClient::get_json_with_request"
                    && record["call_id"] == entry["call_id"]
            })
            .unwrap_or_else(|| panic!("uscita get_json assente per {path}"));
        assert_eq!(exit["call_id"].as_u64(), Some(call_id));
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        assert_eq!(exit["result"]["value"]["outcome"], "unavailable");
        assert_eq!(exit["result"]["value"]["failure_stage"], "request_failed");
        assert!(exit["result"]["value"]["response_status"].is_null());
        assert!(exit["result"]["value"]["response_body_read_error"].is_null());
    }
    for (path, expected_stage, expected_body) in [
        ("synthetic/invalid-json", "json_decode_failed", "not-json"),
        ("synthetic/non-object", "response_not_object", "[1,2,3]"),
    ] {
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "aifa::AifaClient::get_json_with_request"
                    && record["arguments"].to_string().contains(path)
            })
            .unwrap_or_else(|| panic!("ingresso get_json assente per {path}"));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "aifa::AifaClient::get_json_with_request"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .unwrap_or_else(|| panic!("uscita get_json assente per {path}"));
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        assert_eq!(exit["result"]["value"]["outcome"], "unavailable");
        assert_eq!(exit["result"]["value"]["failure_stage"], expected_stage);
        assert_eq!(exit["result"]["value"]["response_status"], 200);
        assert!(exit["result"]["value"]["response_body_read_error"].is_null());
        assert!(
            exit["result"]["value"]["response_body"]
                .to_string()
                .contains(expected_body)
        );
        assert!(exit["result"]["value"]["parsed_payload"].is_null());
    }
    let read_failure_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["arguments"]
                    .to_string()
                    .contains("synthetic/reader-failed")
        })
        .expect("ingresso body reader sintetico fallito");
    let read_failure_id = read_failure_entry["call_id"]
        .as_u64()
        .expect("call_id reader failure numerico");
    let read_failure_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["call_id"].as_u64() == Some(read_failure_id)
        })
        .expect("uscita reader failure correlata");
    assert_eq!(read_failure_entry.get("parent_call_id"), Some(&Value::Null));
    assert_eq!(read_failure_exit["outcome"], "returned");
    assert!(read_failure_exit["duration_ms"].as_u64().is_some());
    assert_eq!(
        read_failure_exit["result"]["value"]["outcome"],
        "unavailable"
    );
    assert_eq!(
        read_failure_exit["result"]["value"]["failure_stage"],
        "response_body_read_failed"
    );
    assert_eq!(read_failure_exit["result"]["value"]["response_status"], 206);
    assert_eq!(
        read_failure_exit["result"]["value"]["response_body_read_error"]["kind"],
        "InvalidInput"
    );
    assert!(read_failure_exit["result"]["value"]["response_body_read_error"]["message"]
        ["value"]["value"]
        .as_str()
        .is_some_and(|message| message.contains("Error while decoding chunks")));
    assert!(read_failure_exit["result"]["value"]["response_body"].is_null());
    assert!(read_failure_exit["result"]["value"]["parsed_payload"].is_null());
    let http_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["arguments"].to_string().contains("synthetic/http")
        })
        .expect("ingresso HTTP sintetico");
    let json_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["call_id"] == http_entry["call_id"]
        })
        .expect("uscita HTTP sintetica");
    assert!(json_exit["result"].to_string().contains("HTTP 503"));
    assert!(
        json_exit["result"]
            .to_string()
            .contains("synthetic service unavailable")
    );
    let transport_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["arguments"]
                    .to_string()
                    .contains("synthetic/transport")
        })
        .expect("ingresso trasporto sintetico");
    let transport_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["call_id"] == transport_entry["call_id"]
        })
        .expect("uscita trasporto sintetica");
    assert!(
        transport_exit["result"]
            .to_string()
            .contains("errore di rete")
    );
    assert!(
        transport_exit["result"]
            .to_string()
            .contains("synthetic transport failure")
    );
    let get_json_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
        })
        .collect::<Vec<_>>();
    assert_eq!(get_json_entries.len(), 7);
    let secret_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::AifaClient::get_json_with_request"
                && record["call_id"] == get_json_entries[6]["call_id"]
        })
        .expect("uscita get_json con input sensibile");
    assert_eq!(secret_exit["result"]["kind"], "secret_omitted");
    assert!(!log.contains("synthetic-aifa-secret"));

    let request_error_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::trace_aifa_json_request_error"
        })
        .collect::<Vec<_>>();
    assert_eq!(request_error_entries.len(), 3);
    let http_request_error = request_error_entries
        .iter()
        .find(|entry| entry["parent_call_id"] == http_entry["call_id"])
        .copied()
        .expect("helper errore HTTP annidato nel request seam");
    let transport_request_error = request_error_entries
        .iter()
        .find(|entry| entry["parent_call_id"] == transport_entry["call_id"])
        .copied()
        .expect("helper errore trasporto annidato nel request seam");
    let request_error_call_id = http_request_error["call_id"]
        .as_u64()
        .expect("call_id helper errore HTTP");
    assert_eq!(http_request_error["arguments"][0]["name"], "trace_enabled");
    assert_eq!(http_request_error["arguments"][0]["content"]["value"], true);
    assert_eq!(
        http_request_error["arguments"][1]["name"],
        "input_has_secret"
    );
    assert_eq!(
        http_request_error["arguments"][1]["content"]["value"],
        false
    );
    assert_eq!(http_request_error["arguments"][2]["name"], "error_kind");
    assert_eq!(
        http_request_error["arguments"][2]["content"]["value"],
        "http_status"
    );
    assert_eq!(http_request_error["arguments"][3]["name"], "error_details");
    assert_eq!(
        http_request_error["arguments"][3]["content"]["kind"],
        "omitted"
    );
    assert_eq!(
        http_request_error["arguments"][3]["content"]["reason"],
        "external_component"
    );
    assert_eq!(
        transport_request_error["arguments"][2]["name"],
        "error_kind"
    );
    assert_eq!(
        transport_request_error["arguments"][2]["content"]["value"],
        "transport"
    );
    let request_error_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::trace_aifa_json_request_error"
                && record["call_id"].as_u64() == Some(request_error_call_id)
        })
        .expect("uscita helper errore HTTP correlata");
    assert!(request_error_exit["duration_ms"].is_u64());
    assert!(
        request_error_exit["result"]
            .to_string()
            .contains("HTTP 503")
    );
    let request_error = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::aifa_request_error"
                && record["parent_call_id"].as_u64()
                    == Some(traced_body_parent(&records, request_error_call_id))
        })
        .expect("aifa_request_error annidato nel gate");
    let request_error_call_id = request_error["call_id"]
        .as_u64()
        .expect("call_id aifa_request_error");
    let (request_error_entry, request_error_exit) = child_trace_span(
        &records,
        "aifa::aifa_request_error",
        http_request_error["call_id"]
            .as_u64()
            .expect("call_id gate HTTP"),
    );
    assert_eq!(request_error_entry, request_error);
    assert_eq!(
        request_error_entry["arguments"],
        json!([{
            "name":"http_error",
            "content":super::trace_sensitive_text(&format!(
                "{:#?}",
                ureq::Error::Status(
                    503,
                    ureq::Response::new(
                        503,
                        "Service Unavailable",
                        r#"{"errors":["synthetic service unavailable"]}"#,
                    )
                    .expect("risposta HTTP attesa"),
                )
            )).to_json(),
        }])
    );
    assert_eq!(
        request_error_exit["call_id"],
        request_error_entry["call_id"]
    );
    assert_eq!(
        request_error_exit["result"]["value"]["result"],
        super::trace_sensitive_text("HTTP 503: synthetic service unavailable").to_json()
    );
    let (detail_entry, detail_exit) =
        child_trace_span(&records, "aifa::aifa_error_detail", request_error_call_id);
    let detail_call_id = detail_entry["call_id"]
        .as_u64()
        .expect("call_id dettaglio HTTP");
    let (detail_impl_entry, detail_impl_exit) =
        child_trace_span(&records, "aifa::aifa_error_detail_impl", detail_call_id);
    let expected_error_body = r#"{"errors":["synthetic service unavailable"]}"#;
    let expected_error_body_projection = super::trace_aifa_json_body(expected_error_body).to_json();
    assert_eq!(
        detail_entry["arguments"],
        json!([{"name":"response_body", "content":expected_error_body_projection}])
    );
    assert_eq!(detail_impl_entry["arguments"], detail_entry["arguments"]);
    for (entry, exit, parent_id) in [
        (detail_entry, detail_exit, request_error_call_id),
        (detail_impl_entry, detail_impl_exit, detail_call_id),
    ] {
        assert_eq!(
            entry["parent_call_id"].as_u64(),
            Some(traced_body_parent(&records, parent_id))
        );
        assert_eq!(exit["call_id"], entry["call_id"]);
        assert!(exit["duration_ms"].as_u64().is_some());
    }
    for exit in [detail_exit, detail_impl_exit] {
        assert_eq!(
            exit["result"]["value"]["result"],
            super::trace_sensitive_text("synthetic service unavailable").to_json()
        );
    }
    assert_eq!(detail_entry["call_id"], detail_exit["call_id"]);
    assert!(request_error["call_id"].is_u64());

    let transport_request_error = records
        .iter()
        .find(|entry| {
            entry["type"] == "function_enter"
                && entry["function"] == "aifa::trace_aifa_json_request_error"
                && entry["parent_call_id"] == transport_entry["call_id"]
        })
        .expect("gate errore trasporto");
    let transport_gate_id = transport_request_error["call_id"]
        .as_u64()
        .expect("call_id gate trasporto");
    let transport_gate_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::trace_aifa_json_request_error"
                && record["call_id"].as_u64() == Some(transport_gate_id)
        })
        .expect("uscita gate trasporto correlata");
    assert_eq!(
        transport_request_error["arguments"][2]["content"]["value"],
        "transport"
    );
    assert_eq!(
        transport_gate_exit["result"],
        super::trace_sensitive_text("errore di rete: Network Error: synthetic transport failure",)
            .to_json()
    );
    assert!(transport_gate_exit["duration_ms"].as_u64().is_some());
    let (transport_error_entry, transport_error_exit) =
        child_trace_span(&records, "aifa::aifa_request_error", transport_gate_id);
    assert_eq!(
        transport_error_entry["arguments"],
        json!([{
            "name":"http_error",
            "content":super::trace_sensitive_text(&format!(
                "{:#?}",
                ureq::Error::from(std::io::Error::other("synthetic transport failure"))
            )).to_json(),
        }])
    );
    assert_eq!(
        transport_error_exit["result"]["value"]["result"],
        super::trace_sensitive_text("errore di rete: Network Error: synthetic transport failure",)
            .to_json()
    );
    assert_eq!(
        transport_error_exit["call_id"],
        transport_error_entry["call_id"]
    );

    let assert_root_error_detail = |body: &str, expected: Option<&str>| {
        let argument_content = super::trace_aifa_json_body(body).to_json();
        let entries = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "aifa::aifa_error_detail"
                    && record.get("parent_call_id") == Some(&Value::Null)
                    && record["arguments"]
                        == json!([{"name":"response_body", "content":argument_content}])
            })
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1, "entry root univoca aifa_error_detail");
        let entry = entries[0];
        let call_id = entry["call_id"].as_u64().expect("call_id dettaglio root");
        let exits = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "aifa::aifa_error_detail"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect::<Vec<_>>();
        assert_eq!(exits.len(), 1, "exit correlata aifa_error_detail#{call_id}");
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        let expected_result = expected.map_or_else(
            || TraceValue::data(Value::Null).to_json(),
            |value| super::trace_sensitive_text(value).to_json(),
        );
        assert_eq!(exit["result"]["value"]["result"], expected_result);
        let (impl_entry, impl_exit) =
            child_trace_span(&records, "aifa::aifa_error_detail_impl", call_id);
        assert_eq!(
            impl_entry["arguments"], entry["arguments"],
            "input preservato dal wrapper al parser"
        );
        assert_eq!(impl_exit["call_id"], impl_entry["call_id"]);
        assert_eq!(impl_exit["result"]["value"]["result"], expected_result);
    };
    assert_root_error_detail(
        r#"{"errors":[" "],"description":"synthetic fallback detail"}"#,
        Some("synthetic fallback detail"),
    );
    assert_root_error_detail(r#"{"errors":[]}"#, None);

    let secret_request = request_error_entries
        .iter()
        .find(|entry| entry["parent_call_id"] == get_json_entries[6]["call_id"])
        .copied()
        .expect("gate errore con input sensibile");
    assert_eq!(secret_request["arguments"][1]["content"]["value"], true);
    assert_eq!(
        secret_request["arguments"][2]["content"]["value"],
        "http_status"
    );
    let secret_request_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::trace_aifa_json_request_error"
                && record["call_id"] == secret_request["call_id"]
        })
        .expect("uscita gate input sensibile");
    assert_eq!(secret_request_exit["result"]["value"], Value::Null);
    assert!(!records.iter().any(|record| {
        record["type"] == "function_enter"
            && record["function"] == "aifa::aifa_request_error"
            && record["parent_call_id"] == secret_request["call_id"]
    }));
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");

    let event_directory = temporary_directory();
    let (events, event_path) = Session::create_in_directory_with_level(
        &event_directory.join("logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let event_result = events.scoped(|| {
        AifaClient::new().get_json_with_request("synthetic/http", |_| {
            let response = ureq::Response::new(503, "Service Unavailable", "synthetic")
                .expect("risposta HTTP sintetica");
            Err(Box::new(ureq::Error::Status(503, response)))
        })
    });
    assert!(event_result.is_none());
    drop(events);
    let events_log = fs::read_to_string(event_path).expect("log Events sintetico");
    assert!(!events_log.contains("function_enter"));
    assert!(!events_log.contains("HTTP 503"));
    fs::remove_dir_all(event_directory).expect("pulizia directory Events sintetica");
}

#[test]
fn aifa_get_json_wrapper_and_request_seam_have_distinct_correlated_spans_without_network() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let result = session.scoped(|| {
        let mut client = AifaClient::new();
        // Uno schema non supportato fa fallire ureq prima di aprire una connessione.
        client.api_root = "unsupported://example.invalid/".to_owned();
        client.get_json("synthetic/path")
    });
    assert!(result.is_none());
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let (wrapper_entry, wrapper_exit) = assert_trace_span(&records, "aifa::AifaClient::get_json");
    assert!(wrapper_entry["call_id"].is_u64());
    assert_eq!(wrapper_entry["arguments"][0]["name"], "url");
    assert!(
        wrapper_entry["arguments"][0]["content"]
            .to_string()
            .contains("unsupported://example.invalid/synthetic/path")
    );
    let wrapper_result_fields = wrapper_exit["result"]["value"]["result"]["value"]
        .as_array()
        .expect("campi risultato wrapper");
    let wrapper_outcome = wrapper_result_fields
        .iter()
        .find(|field| field["name"] == "outcome")
        .expect("campo outcome wrapper");
    assert_eq!(wrapper_outcome["content"]["value"], "unavailable");
    let wrapper_payload = wrapper_result_fields
        .iter()
        .find(|field| field["name"] == "payload")
        .expect("campo payload wrapper");
    assert_eq!(
        wrapper_payload["content"],
        json!({"kind":"data", "value":null})
    );

    let wrapper_call_id = wrapper_entry["call_id"].as_u64().expect("call_id wrapper");
    let (request_entry, request_exit) =
        assert_trace_span(&records, "aifa::AifaClient::get_json_with_request");
    assert_eq!(
        request_entry["parent_call_id"].as_u64(),
        Some(traced_body_parent(&records, wrapper_call_id))
    );
    assert_eq!(request_entry["arguments"][0]["name"], "url");
    assert_eq!(request_entry["arguments"][1]["name"], "accept_header");
    assert_eq!(request_entry["arguments"][3]["content"]["kind"], "omitted");
    assert_eq!(
        request_entry["arguments"][3]["content"]["reason"],
        "external_component"
    );
    assert_eq!(
        request_exit["result"]["value"]["failure_stage"],
        "request_failed"
    );

    let request_call_id = request_entry["call_id"].as_u64().expect("call_id seam");
    let (error_gate_entry, error_gate_exit) =
        assert_trace_span(&records, "aifa::trace_aifa_json_request_error");
    assert_eq!(
        error_gate_entry["parent_call_id"].as_u64(),
        Some(request_call_id)
    );
    assert_eq!(
        error_gate_entry["arguments"][2]["content"]["value"],
        "transport"
    );
    assert!(
        error_gate_exit["result"]
            .to_string()
            .contains("errore di rete")
    );

    let error_gate_call_id = error_gate_entry["call_id"]
        .as_u64()
        .expect("call_id gate errore");
    let (request_error_entry, request_error_exit) =
        assert_trace_span(&records, "aifa::aifa_request_error");
    assert_eq!(
        request_error_entry["parent_call_id"].as_u64(),
        Some(error_gate_call_id)
    );
    assert!(
        request_error_exit["result"]
            .to_string()
            .contains("errore di rete")
    );
    assert!(!log.contains("HTTP 503"));
    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn lookup_queries_trace_complete_inputs_and_result_or_secret_omission() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let safe_medication = Medication {
        id: "drug-safe".into(),
        name: "Farmaco di controllo".into(),
        active_ingredient: Some("Principio di controllo".into()),
        form: Some("capsula".into()),
        strength_per_unit: Some("10 mg".into()),
    };
    let sensitive_medication = Medication {
        id: "drug-query-secret".into(),
        name: "Farmaco query sintetica".into(),
        active_ingredient: Some("Principio query sintetico".into()),
        form: Some("compressa".into()),
        strength_per_unit: Some("25 mg".into()),
    };
    let secret_query = "password=synthetic-aifa-lookup-query-secret";

    session.scoped(|| {
        assert_eq!(
            super::lookup_queries(&safe_medication, None),
            ["Farmaco di controllo", "Principio di controllo"]
        );
        assert_eq!(
            super::lookup_queries(&sensitive_medication, Some(secret_query)),
            [secret_query]
        );
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "aifa::lookup_queries"
        })
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 2, "attesi i due ingressi sintetici");

    let verify_exit = |entry: &Value, expected: Value| {
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "aifa::lookup_queries"
                    && record["call_id"] == entry["call_id"]
            })
            .expect("uscita abbinata tramite call_id");
        assert!(entry["call_id"].is_u64());
        assert_eq!(exit["call_id"], entry["call_id"]);
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].is_u64());
        assert_eq!(exit["result"], expected);
    };

    let safe_entry = entries
        .iter()
        .find(|entry| entry["arguments"][0]["content"]["value"]["id"] == "drug-safe")
        .expect("ingresso farmaco non sensibile");
    assert_eq!(
        safe_entry["arguments"],
        json!([
            {
                "name": "medication",
                "content": {
                    "kind": "data",
                    "value": {
                        "id": "drug-safe",
                        "name": "Farmaco di controllo",
                        "active_ingredient": "Principio di controllo",
                        "form": "capsula",
                        "strength_per_unit": "10 mg"
                    }
                }
            },
            {
                "name": "query",
                "content": {"kind": "data", "value": null}
            }
        ])
    );
    verify_exit(
        safe_entry,
        json!({
            "kind": "data",
            "value": {
                "result": {
                    "kind": "data",
                    "value": ["Farmaco di controllo", "Principio di controllo"]
                }
            }
        }),
    );

    let sensitive_entry = entries
        .iter()
        .find(|entry| entry["arguments"][0]["content"]["value"]["id"] == "drug-query-secret")
        .expect("ingresso farmaco con query sensibile");
    assert_eq!(
        sensitive_entry["arguments"],
        json!([
            {
                "name": "medication",
                "content": {
                    "kind": "data",
                    "value": {
                        "id": "drug-query-secret",
                        "name": "Farmaco query sintetica",
                        "active_ingredient": "Principio query sintetico",
                        "form": "compressa",
                        "strength_per_unit": "25 mg"
                    }
                }
            },
            {
                "name": "query",
                "content": {
                    "kind": "data",
                    "value": {
                        "format": "text_redacted_known_secret_assignments",
                        "value": "password=[secret_omitted]"
                    }
                }
            }
        ])
    );
    verify_exit(
        sensitive_entry,
        json!({
            "kind": "data",
            "value": {"result": {"kind": "secret_omitted"}}
        }),
    );
    assert!(!log.contains(secret_query));
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn derived_search_results_and_pdf_flows_keep_secret_provenance() {
    let directory = temporary_directory();
    let logs = directory.join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione sintetica");
    let medication = Medication {
        id: "drug-synthetic".into(),
        name: "Ordinary synthetic medication".into(),
        active_ingredient: Some("Other synthetic ingredient".into()),
        form: Some("tablet".into()),
        strength_per_unit: Some("12 mg".into()),
    };
    let reference = MedicationLeaflet {
        medication_id: "drug-synthetic".into(),
        codice_sis: "api_key=synthetic-derived-pdf-secret".into(),
        aic6: "123456".into(),
        downloaded_at: None,
        source_fingerprint: None,
    };

    session.scoped(|| {
        let mut payload = response_with_candidates(vec![candidate(
            "Ordinary candidate title before redaction",
            &["Synthetic ingredient"],
            "capsule",
            "10 mg",
            123,
        )]);
        let derived_secret = "synthetic-derived-search-secret";
        payload["ordinary_note"] = json!("private payload note remains recordable");
        payload["response_metadata"] = json!({
            "api_key": derived_secret
        });
        payload["data"]["content"][0]["medicinale"]["denominazioneMedicinale"] =
            json!(derived_secret);
        let (search, payload_has_secret) =
            super::lookup_candidate_search_with_classification(&medication, None, |_| {
                Some(payload.clone())
            });
        assert!(search.is_some());
        assert!(payload_has_secret);
        assert_eq!(
            search.as_ref().unwrap().all_candidates[0].title,
            derived_secret
        );
        assert!(search.as_ref().unwrap().review.is_empty());

        let mut requested = Vec::new();
        let (downloaded, failures) = super::fetch_leaflet_documents_with(&reference, |url| {
            requested.push(url.to_owned());
            Ok(b"%PDF-synthetic-derived-content".to_vec())
        });
        assert_eq!(downloaded.len(), 2);
        assert!(failures.is_empty());
        assert!(
            requested
                .iter()
                .all(|url| url.contains("synthetic-derived-pdf-secret"))
        );
        super::write_confirmed_references(
            &directory.join("secret-metadata"),
            std::slice::from_ref(&reference),
            &[],
        )
        .expect("scrittura riferimenti sintetici con fonte secret-like");
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    for function in [
        "aifa::lookup_candidate_search_with_classification",
        "aifa::lookup_candidate_search_with_impl",
        "aifa::candidates_from_payload",
        "aifa::candidates_from_payload_impl",
        "aifa::ordered_candidates",
        "aifa::candidate_mismatches",
        "aifa::active_ingredients_match",
        "aifa::active_ingredient_components",
        "aifa::form_stems",
        "aifa::dose_signatures",
        "aifa::candidate_is_plausible",
        "aifa::commercial_names_match",
        "aifa::fetch_leaflet_documents_with",
        "aifa::fetch_leaflet_documents_with_impl",
        "aifa::leaflet_document_url",
        "aifa::write_confirmed_references_impl",
        "aifa::write_confirmed_references_unlocked_impl",
        "aifa::write_file_atomically_impl",
    ] {
        let (entry, exit) = assert_trace_span(&records, function);
        if !matches!(
            function,
            "aifa::lookup_candidate_search_with_classification"
                | "aifa::lookup_candidate_search_with_impl"
        ) {
            assert!(
                entry["arguments"].to_string().contains("secret_omitted"),
                "input derivato non omesso: {function}"
            );
        }
        assert!(
            exit["result"].to_string().contains("secret_omitted"),
            "risultato derivato non omesso: {function}"
        );
    }
    let search_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::lookup_candidate_search_with_classification"
        })
        .expect("argomenti ricerca AIFA");
    assert!(
        search_entry["arguments"]
            .to_string()
            .contains("Ordinary synthetic medication")
    );
    let download_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::fetch_leaflet_documents_with"
        })
        .expect("argomenti download foglietto");
    assert!(
        download_entry["arguments"]
            .to_string()
            .contains("secret_omitted")
    );
    assert!(log.contains("private payload note remains recordable"));
    assert!(!log.contains("Ordinary candidate title before redaction"));
    assert!(!log.contains("synthetic-derived-search-secret"));
    assert!(!log.contains("synthetic-derived-pdf-secret"));
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn safe_synthetic_lookup_pipeline_traces_inputs_results_and_parent_calls() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let medication = Medication {
        id: "drug-trace-safe".into(),
        name: "Farmaco sintetico".into(),
        active_ingredient: Some("Principio attivo".into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("10 mg".into()),
    };
    let query = "Farmaco sintetico + città/5%";
    let encoded_query = "Farmaco+sintetico+%2B+citt%C3%A0%2F5%25";
    let payload = response_with_candidates(vec![candidate(
        "Farmaco sintetico",
        &["Principio attivo"],
        "capsule",
        "10 mg",
        123,
    )]);

    let (search, payload_has_secret) = session.scoped(|| {
        super::lookup_candidate_search_with_classification(&medication, Some(query), |path| {
            assert_eq!(
                path,
                format!("formadosaggio/ricerca?query={encoded_query}&page=0")
            );
            Some(payload.clone())
        })
    });
    assert!(!payload_has_secret);
    let search = search.expect("ricerca sintetica disponibile");
    assert_eq!(search.exact.len(), 1);
    assert!(search.review.is_empty());
    assert_eq!(search.all_candidates.len(), 1);
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let (search_entry, search_exit) = assert_trace_span(
        &records,
        "aifa::lookup_candidate_search_with_classification",
    );
    let (impl_entry, impl_exit) =
        assert_trace_span(&records, "aifa::lookup_candidate_search_with_impl");
    let (payload_entry, payload_exit) =
        assert_trace_span(&records, "aifa::candidates_from_payload");
    let (payload_impl_entry, payload_impl_exit) =
        assert_trace_span(&records, "aifa::candidates_from_payload_impl");

    let search_call_id = search_entry["call_id"].as_u64().expect("call_id ricerca");
    let impl_call_id = impl_entry["call_id"]
        .as_u64()
        .expect("call_id ricerca interna");
    let payload_call_id = payload_entry["call_id"].as_u64().expect("call_id parser");
    assert_eq!(search_entry["parent_call_id"], Value::Null);
    assert_eq!(
        impl_entry["parent_call_id"].as_u64(),
        Some(traced_body_parent(&records, search_call_id))
    );
    assert_eq!(
        payload_entry["parent_call_id"].as_u64(),
        Some(traced_body_parent(&records, impl_call_id))
    );
    assert_eq!(
        payload_impl_entry["parent_call_id"].as_u64(),
        Some(traced_body_parent(&records, payload_call_id))
    );
    assert_eq!(search_exit["call_id"].as_u64(), Some(search_call_id));
    assert_eq!(impl_exit["call_id"].as_u64(), Some(impl_call_id));
    assert_eq!(payload_exit["call_id"].as_u64(), Some(payload_call_id));

    let medication_value = json!({
        "kind":"data",
        "value":{
            "id":"drug-trace-safe",
            "name":"Farmaco sintetico",
            "active_ingredient":"Principio attivo",
            "form":"capsule",
            "strength_per_unit":"10 mg",
        }
    });
    let query_value = json!({
        "kind":"data",
        "value":{
            "format":"text_redacted_known_secret_assignments",
        "value":query
        }
    });
    assert_eq!(
        search_entry["arguments"],
        json!([
            {"name":"medication", "content":medication_value},
            {"name":"query", "content":query_value},
            {
                "name":"fetch_json_closure",
                "content":{"kind":"omitted", "reason":"unsupported_type"}
            },
            {
                "name":"http_transport_internals",
                "content":{"kind":"omitted", "reason":"external_component"}
            }
        ])
    );
    assert_eq!(
        impl_entry["arguments"],
        json!([
            {"name":"medication", "content":medication_value},
            {"name":"query", "content":query_value},
            {
                "name":"fetch_json_closure",
                "content":{"kind":"omitted", "reason":"unsupported_type"}
            }
        ])
    );
    let encode_entries = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::encode_query"
                && record["parent_call_id"].as_u64()
                    == Some(traced_body_parent(&records, impl_call_id))
        })
        .collect::<Vec<_>>();
    assert_eq!(encode_entries.len(), 1, "una span encode_query nel lookup");
    let (encode_entry, encode_exit) =
        child_trace_span(&records, "aifa::encode_query", impl_call_id);
    let encode_id = encode_entry["call_id"]
        .as_u64()
        .expect("call_id encode_query");
    assert_ne!(encode_id, impl_call_id);
    assert_eq!(
        encode_entry["arguments"],
        json!([{
            "name":"value",
            "content":super::trace_sensitive_text(query).to_json(),
        }])
    );
    assert_eq!(
        encode_exit["result"]["value"]["result"],
        super::trace_sensitive_text(encoded_query).to_json()
    );
    let payload_value = json!({"kind":"data", "value":payload});
    for entry in [payload_entry, payload_impl_entry] {
        assert_eq!(
            entry["arguments"],
            json!([{"name":"aifa_json_payload", "content":payload_value}])
        );
    }

    let traced_candidate = json!({
        "kind":"data",
        "value":{
            "title":"Farmaco sintetico",
            "codice_sis":"123",
            "aic6":"1123",
            "active_ingredients":["Principio attivo"],
            "form":"capsule",
            "strength":"10 mg",
            "company":null,
            "atc":[],
            "routes":[],
            "packages":[],
            "mismatches":[],
        }
    });
    let traced_candidates = json!({"kind":"data", "value":[traced_candidate]});
    for exit in [payload_exit, payload_impl_exit] {
        assert_eq!(
            exit["result"],
            json!({"kind":"data", "value":{"result":traced_candidates}})
        );
    }
    let traced_search = json!({
        "kind":"data",
        "value":{
            "exact":traced_candidates,
            "review":{"kind":"data", "value":[]},
            "all_candidates":traced_candidates,
        }
    });
    for exit in [search_exit, impl_exit] {
        assert_eq!(
            exit["result"],
            json!({"kind":"data", "value":{"result":traced_search}})
        );
    }
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn safe_synthetic_confirmation_and_persistence_trace_complete_calls() {
    use sha2::{Digest, Sha256};

    let directory = temporary_directory();
    fs::create_dir_all(&directory).expect("directory metadati sintetica");
    fs::write(
        directory.join("medications.toml"),
        "[[medication]]\nid = 'drug-trace'\nname = 'Farmaco sintetico'\nactive_ingredient = 'Principio attivo'\nform = 'capsule'\nstrength_per_unit = '10 mg'\n",
    )
    .expect("farmaco sintetico");
    let medication = Medication {
        id: "drug-trace".into(),
        name: "Farmaco sintetico".into(),
        active_ingredient: Some("Principio attivo".into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("10 mg".into()),
    };
    let candidate = AifaCandidate {
        title: "Farmaco sintetico".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        active_ingredients: vec!["Principio attivo".into()],
        form: Some("capsule".into()),
        strength: Some("10 mg".into()),
        company: Some("Azienda sintetica".into()),
        atc: vec!["A01".into()],
        routes: vec!["orale".into()],
        packages: vec!["confezione sintetica".into()],
        mismatches: Vec::new(),
    };
    let identity = [
        medication.name.as_str(),
        medication.active_ingredient.as_deref().unwrap_or_default(),
        medication.form.as_deref().unwrap_or_default(),
        medication.strength_per_unit.as_deref().unwrap_or_default(),
    ]
    .into_iter()
    .map(|value| value.trim().to_lowercase())
    .collect::<Vec<_>>()
    .join("\u{1f}");
    let fingerprint = format!("{:x}", Sha256::digest(identity.as_bytes()));
    let expected_reference = MedicationLeaflet {
        medication_id: "drug-trace".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: Some(fingerprint.clone()),
    };
    let updated_reference = MedicationLeaflet {
        downloaded_at: Some("2026-11-21".into()),
        ..expected_reference.clone()
    };
    let decision = ConfirmedReferenceDecision::Confirm(updated_reference.clone());

    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let (confirmed, fingerprint_result, written_path, initial_persisted_toml, updated_metadata) =
        session.scoped(|| {
            let confirmed = confirm_aifa_candidate(&medication, &candidate);
            let fingerprint_result = medication_fingerprint(&medication);
            let written_path =
                write_confirmed_references(&directory, std::slice::from_ref(&confirmed), &[])
                    .expect("persistenza iniziale riferimento");
            let initial_persisted_toml =
                fs::read_to_string(&written_path).expect("TOML della prima scrittura");
            let updated_metadata = update_confirmed_reference(
                &directory,
                &medication.id,
                &fingerprint,
                Some(&confirmed),
                None,
                decision.clone(),
            )
            .expect("aggiornamento sintetico riferimento");
            (
                confirmed,
                fingerprint_result,
                written_path,
                initial_persisted_toml,
                updated_metadata,
            )
        });
    drop(session);

    assert_eq!(confirmed, expected_reference);
    assert_eq!(fingerprint_result, fingerprint);
    assert_eq!(written_path, directory.join("medication_leaflets.toml"));
    assert_eq!(
        updated_metadata.medication_leaflets.as_slice(),
        std::slice::from_ref(&updated_reference)
    );
    let persisted_toml = fs::read_to_string(&written_path).expect("TOML aggiornato");
    let persisted_value: toml::Value =
        toml::from_str(&persisted_toml).expect("TOML aggiornato valido");
    assert_eq!(
        persisted_value["leaflet"][0]["medication_id"].as_str(),
        Some("drug-trace")
    );
    assert_eq!(persisted_value["leaflet"][0]["aic6"].as_str(), Some("456"));
    assert_eq!(
        persisted_value["leaflet"][0]["source_fingerprint"].as_str(),
        Some(fingerprint.as_str())
    );
    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();

    let (confirm_entry, confirm_exit) = assert_trace_span(&records, "aifa::confirm_aifa_candidate");
    let confirm_id = confirm_entry["call_id"].as_u64().expect("call_id conferma");
    let (confirm_impl_entry, confirm_impl_exit) =
        child_trace_span(&records, "aifa::confirm_aifa_candidate_impl", confirm_id);
    let confirm_impl_id = confirm_impl_entry["call_id"]
        .as_u64()
        .expect("call_id implementazione conferma");
    let (fingerprint_entry, fingerprint_exit) =
        child_trace_span(&records, "aifa::medication_fingerprint", confirm_impl_id);
    let fingerprint_id = fingerprint_entry["call_id"]
        .as_u64()
        .expect("call_id fingerprint annidato");
    let (fingerprint_impl_entry, fingerprint_impl_exit) = child_trace_span(
        &records,
        "aifa::medication_fingerprint_impl",
        fingerprint_id,
    );
    assert_eq!(confirm_entry["parent_call_id"], Value::Null);
    assert_eq!(confirm_exit["call_id"].as_u64(), Some(confirm_id));
    assert_eq!(confirm_impl_exit["call_id"].as_u64(), Some(confirm_impl_id));
    assert_eq!(fingerprint_exit["call_id"].as_u64(), Some(fingerprint_id));
    let medication_value = json!({
        "kind":"data",
        "value":{
            "id":"drug-trace",
            "name":"Farmaco sintetico",
            "active_ingredient":"Principio attivo",
            "form":"capsule",
            "strength_per_unit":"10 mg",
        }
    });
    let candidate_value = json!({
        "kind":"data",
        "value":{
            "title":"Farmaco sintetico",
            "codice_sis":"123",
            "aic6":"456",
            "active_ingredients":["Principio attivo"],
            "form":"capsule",
            "strength":"10 mg",
            "company":"Azienda sintetica",
            "atc":["A01"],
            "routes":["orale"],
            "packages":["confezione sintetica"],
            "mismatches":[],
        }
    });
    let reference_value = json!({
        "kind":"data",
        "value":{
            "medication_id":"drug-trace",
            "codice_sis":"123",
            "aic6":"456",
            "downloaded_at":null,
            "source_fingerprint":fingerprint,
        }
    });
    for entry in [confirm_entry, confirm_impl_entry] {
        assert_eq!(
            entry["arguments"],
            json!([
                {"name":"medication", "content":medication_value},
                {"name":"candidate", "content":candidate_value},
            ])
        );
    }
    for exit in [confirm_exit, confirm_impl_exit] {
        assert_eq!(
            exit["result"],
            json!({"kind":"data", "value":{"result":reference_value}})
        );
    }
    assert_eq!(
        fingerprint_entry["arguments"],
        json!([{"name":"medication", "content":medication_value}])
    );
    assert_eq!(
        fingerprint_impl_entry["arguments"],
        json!([{"name":"medication", "content":medication_value}])
    );
    assert_eq!(
        fingerprint_exit["result"]["value"]["result"]["value"],
        fingerprint
    );
    assert_eq!(
        fingerprint_impl_exit["result"]["value"]["result"]["value"],
        fingerprint
    );

    let (write_entry, write_exit) = assert_trace_span(&records, "aifa::write_confirmed_references");
    let write_id = write_entry["call_id"].as_u64().expect("call_id write");
    let (write_impl_entry, write_impl_exit) =
        child_trace_span(&records, "aifa::write_confirmed_references_impl", write_id);
    let write_impl_id = write_impl_entry["call_id"]
        .as_u64()
        .expect("call_id implementazione write");
    let (_, lock_exit) =
        child_trace_span(&records, "aifa::lock_confirmed_references", write_impl_id);
    let (unlocked_entry, unlocked_exit) = child_trace_span(
        &records,
        "aifa::write_confirmed_references_unlocked",
        write_impl_id,
    );
    let unlocked_id = unlocked_entry["call_id"]
        .as_u64()
        .expect("call_id writer interno");
    let (unlocked_impl_entry, unlocked_impl_exit) = child_trace_span(
        &records,
        "aifa::write_confirmed_references_unlocked_impl",
        unlocked_id,
    );
    let unlocked_impl_id = unlocked_impl_entry["call_id"]
        .as_u64()
        .expect("call_id implementazione writer iniziale");
    let (atomic_entry, atomic_exit) =
        child_trace_span(&records, "aifa::write_file_atomically", unlocked_impl_id);
    let atomic_id = atomic_entry["call_id"]
        .as_u64()
        .expect("call_id atomic write");
    let (atomic_impl_entry, atomic_impl_exit) =
        child_trace_span(&records, "aifa::write_file_atomically_impl", atomic_id);
    let atomic_impl_id = atomic_impl_entry["call_id"]
        .as_u64()
        .expect("call_id implementazione atomic write");
    let (temp_entry, temp_exit) =
        child_trace_span(&records, "aifa::create_private_temp_file", atomic_impl_id);
    let temp_id = temp_entry["call_id"]
        .as_u64()
        .expect("call_id file temporaneo");
    let (temp_impl_entry, temp_impl_exit) =
        child_trace_span(&records, "aifa::create_private_temp_file_impl", temp_id);
    assert_eq!(write_entry["parent_call_id"], Value::Null);
    assert_eq!(write_exit["call_id"].as_u64(), Some(write_id));
    assert_eq!(write_impl_exit["call_id"].as_u64(), Some(write_impl_id));
    assert!(lock_exit["call_id"].is_u64());
    assert_eq!(unlocked_exit["call_id"].as_u64(), Some(unlocked_id));
    assert!(unlocked_impl_exit["call_id"].is_u64());
    for (entry, exit, parent_id) in [
        (atomic_entry, atomic_exit, unlocked_impl_id),
        (atomic_impl_entry, atomic_impl_exit, atomic_id),
        (temp_entry, temp_exit, atomic_impl_id),
        (temp_impl_entry, temp_impl_exit, temp_id),
    ] {
        assert_eq!(
            entry["parent_call_id"].as_u64(),
            Some(traced_body_parent(&records, parent_id))
        );
        assert_eq!(exit["call_id"], entry["call_id"]);
        assert!(exit["duration_ms"].as_u64().is_some());
    }
    let atomic_arguments = atomic_entry["arguments"]
        .as_array()
        .expect("argomenti atomic");
    assert_eq!(atomic_arguments.len(), 3);
    assert_eq!(atomic_arguments[0]["name"], "directory");
    assert_eq!(
        atomic_arguments[0]["content"],
        TraceValue::path(&directory).to_json()
    );
    assert_eq!(atomic_arguments[1]["name"], "target");
    assert_eq!(
        atomic_arguments[1]["content"],
        TraceValue::path(&written_path).to_json()
    );
    assert_eq!(atomic_arguments[2]["name"], "contents");
    assert_eq!(
        atomic_arguments[2]["content"],
        trace_sensitive_text(&initial_persisted_toml).to_json()
    );
    assert_eq!(atomic_impl_entry["arguments"], atomic_entry["arguments"]);
    assert_eq!(
        atomic_exit["result"]["value"]["result"],
        trace_sensitive_text("()").to_json()
    );
    assert_eq!(
        atomic_impl_exit["result"]["value"]["result"],
        trace_sensitive_text("()").to_json()
    );
    assert_eq!(temp_entry["arguments"][0]["name"], "directory");
    assert_eq!(
        temp_entry["arguments"][0]["content"],
        TraceValue::path(&directory).to_json()
    );
    assert_eq!(temp_impl_entry["arguments"], temp_entry["arguments"]);
    assert_eq!(
        temp_impl_exit["result"]["value"]["result"]["value"]["file_handle"],
        json!({
            "kind":"omitted",
            "reason":"external_component",
        })
    );
    assert_eq!(temp_exit["result"], temp_impl_exit["result"]);
    let temp_path = temp_impl_exit["result"]["value"]["result"]["value"]["path"]["value"]["value"]
        .as_str()
        .expect("path temporaneo UTF-8 rappresentato");
    let temp_path = PathBuf::from(temp_path);
    assert_eq!(temp_path.parent(), Some(directory.as_path()));
    assert!(
        temp_path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(".medication_leaflets.") && name.ends_with(".tmp"))
    );
    let reference_list = json!({"kind":"data", "value":[reference_value]});
    for entry in [
        write_entry,
        write_impl_entry,
        unlocked_entry,
        unlocked_impl_entry,
    ] {
        let arguments = entry["arguments"].as_array().expect("argomenti write");
        assert_eq!(arguments[0]["name"], "metadata_directory");
        assert_eq!(
            arguments[0]["content"],
            TraceValue::path(&directory).to_json()
        );
        assert_eq!(arguments[1]["name"], "references");
        assert_eq!(arguments[1]["content"], reference_list);
        assert_eq!(arguments[2]["name"], "exclusions");
        assert_eq!(
            arguments[2]["content"],
            trace_sensitive_text("[]").to_json()
        );
    }
    for exit in [
        write_exit,
        write_impl_exit,
        unlocked_exit,
        unlocked_impl_exit,
    ] {
        assert_eq!(
            exit["result"]["value"]["result"],
            TraceValue::path(&written_path).to_json()
        );
    }

    let (update_entry, update_exit) =
        assert_trace_span(&records, "aifa::update_confirmed_reference");
    let update_id = update_entry["call_id"].as_u64().expect("call_id update");
    let (update_impl_entry, update_impl_exit) =
        child_trace_span(&records, "aifa::update_confirmed_reference_impl", update_id);
    let update_impl_id = update_impl_entry["call_id"]
        .as_u64()
        .expect("call_id implementazione update");
    let (_, update_fingerprint_exit) =
        child_trace_span(&records, "aifa::medication_fingerprint", update_impl_id);
    let (_, update_lock_exit) =
        child_trace_span(&records, "aifa::lock_confirmed_references", update_impl_id);
    let (update_unlocked_entry, update_unlocked_exit) = child_trace_span(
        &records,
        "aifa::write_confirmed_references_unlocked",
        update_impl_id,
    );
    let update_unlocked_id = update_unlocked_entry["call_id"]
        .as_u64()
        .expect("call_id writer update");
    let (_, update_unlocked_impl_exit) = child_trace_span(
        &records,
        "aifa::write_confirmed_references_unlocked_impl",
        update_unlocked_id,
    );
    assert_eq!(update_entry["parent_call_id"], Value::Null);
    assert_eq!(update_exit["call_id"].as_u64(), Some(update_id));
    assert_eq!(update_impl_exit["call_id"].as_u64(), Some(update_impl_id));
    assert!(update_fingerprint_exit["call_id"].is_u64());
    assert!(update_lock_exit["call_id"].is_u64());
    assert_eq!(
        update_unlocked_exit["call_id"].as_u64(),
        Some(update_unlocked_id)
    );
    assert!(update_unlocked_impl_exit["call_id"].is_u64());
    assert_eq!(update_entry["arguments"][0]["name"], "metadata_directory");
    assert_eq!(
        update_entry["arguments"][0]["content"],
        TraceValue::path(&directory).to_json()
    );
    assert_eq!(update_entry["arguments"][1]["name"], "medication_id");
    assert_eq!(
        update_entry["arguments"][1]["content"],
        trace_sensitive_text("drug-trace").to_json()
    );
    assert_eq!(
        update_entry["arguments"][2]["name"],
        "expected_source_fingerprint"
    );
    assert_eq!(
        update_entry["arguments"][2]["content"],
        trace_sensitive_text(&fingerprint).to_json()
    );
    assert_eq!(update_entry["arguments"][3]["name"], "expected_reference");
    assert_eq!(update_entry["arguments"][3]["content"], reference_value);
    assert_eq!(update_entry["arguments"][4]["name"], "expected_exclusion");
    assert_eq!(
        update_entry["arguments"][4]["content"],
        trace_sensitive_text("None").to_json()
    );
    assert_eq!(update_entry["arguments"][5]["name"], "decision");
    assert_eq!(
        update_entry["arguments"][5]["content"],
        trace_sensitive_text(&format!("{decision:#?}")).to_json()
    );
    let updated_result = trace_sensitive_text(&format!("{updated_metadata:#?}")).to_json();
    let updated_impl_result = trace_sensitive_text(&format!(
        "{:#?}",
        Ok::<_, crate::operation::OperationError>(updated_metadata.clone())
    ))
    .to_json();
    assert_eq!(update_exit["result"]["value"]["result"], updated_result);
    assert_eq!(
        update_impl_exit["result"]["value"]["result"],
        updated_impl_result
    );

    fs::remove_dir_all(directory).expect("pulizia directory sintetica");
}

#[test]
fn synthetic_candidate_scoring_traces_exact_and_review_candidates_individually() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let medication = Medication {
        id: "drug-scoring".into(),
        name: "Farmaco sintetico".into(),
        active_ingredient: Some("Principio attivo".into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("10 mg".into()),
    };
    let exact_payload_candidate = candidate(
        "Farmaco sintetico",
        &["Principio attivo"],
        "capsule",
        "10 mg",
        123,
    );
    let review_payload_candidate = candidate(
        "Farmaco sintetico",
        &["Principio diverso"],
        "compresse",
        "20 mg",
        124,
    );
    let payload = response_with_candidates(vec![
        review_payload_candidate.clone(),
        exact_payload_candidate.clone(),
    ]);

    let (search, classified) = session.scoped(|| {
        super::lookup_candidate_search_with_classification(
            &medication,
            Some("Farmaco sintetico"),
            |path| {
                assert_eq!(path, "formadosaggio/ricerca?query=Farmaco+sintetico&page=0");
                Some(payload.clone())
            },
        )
    });
    assert!(!classified);
    let search = search.expect("catalogo sintetico disponibile");
    assert_eq!(search.exact.len(), 1);
    assert_eq!(search.exact[0].aic6, "1123");
    assert_eq!(search.review.len(), 1);
    assert_eq!(search.review[0].aic6, "1124");
    assert_eq!(
        search.review[0].mismatches,
        ["principio attivo", "forma", "dosaggio"]
    );
    assert_eq!(search.all_candidates.len(), 2);
    drop(session);

    let records = fs::read_to_string(log_path)
        .expect("log Trace sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let (search_entry, search_exit) = assert_trace_span(
        &records,
        "aifa::lookup_candidate_search_with_classification",
    );
    let search_id = search_entry["call_id"].as_u64().unwrap();
    assert_eq!(search_entry.get("parent_call_id"), Some(&Value::Null));
    let (impl_entry, impl_exit) = child_trace_span(
        &records,
        "aifa::lookup_candidate_search_with_impl",
        search_id,
    );
    let impl_id = impl_entry["call_id"].as_u64().unwrap();

    let exact_candidate = AifaCandidate {
        title: "Farmaco sintetico".into(),
        codice_sis: "123".into(),
        aic6: "1123".into(),
        active_ingredients: vec!["Principio attivo".into()],
        form: Some("capsule".into()),
        strength: Some("10 mg".into()),
        company: None,
        atc: Vec::new(),
        routes: Vec::new(),
        packages: Vec::new(),
        mismatches: Vec::new(),
    };
    let review_candidate = AifaCandidate {
        title: "Farmaco sintetico".into(),
        codice_sis: "124".into(),
        aic6: "1124".into(),
        active_ingredients: vec!["Principio diverso".into()],
        form: Some("compresse".into()),
        strength: Some("20 mg".into()),
        company: None,
        atc: Vec::new(),
        routes: Vec::new(),
        packages: Vec::new(),
        mismatches: Vec::new(),
    };
    let exact_candidate_value = super::trace_candidate(&exact_candidate).to_json();
    let review_candidate_value = super::trace_candidate(&review_candidate).to_json();
    let medication_value = super::trace_medication(&medication).to_json();

    let (ordered_entry, ordered_exit) = trace_span_for_argument(
        &records,
        "aifa::ordered_candidates",
        impl_id,
        "candidates",
        &json!({
            "kind":"data",
            "value":[review_candidate_value.clone(), exact_candidate_value.clone()],
        }),
    );
    let ordered_id = ordered_entry["call_id"].as_u64().unwrap();
    assert_eq!(
        ordered_entry["parent_call_id"].as_u64(),
        Some(traced_body_parent(&records, impl_id))
    );
    assert_eq!(
        ordered_exit["result"]["value"]["result"]["value"],
        json!([exact_candidate_value, review_candidate_value])
    );

    let (exact_mismatch_entry, exact_mismatch_exit) = trace_span_for_argument(
        &records,
        "aifa::candidate_mismatches",
        impl_id,
        "candidate",
        &super::trace_candidate(&exact_candidate).to_json(),
    );
    let exact_mismatch_id = exact_mismatch_entry["call_id"].as_u64().unwrap();
    assert_eq!(
        exact_mismatch_entry["arguments"][1]["content"],
        medication_value
    );
    assert_eq!(
        exact_mismatch_exit["result"]["value"]["result"],
        TraceValue::Data(json!([])).to_json()
    );

    let (review_mismatch_entry, review_mismatch_exit) = trace_span_for_argument(
        &records,
        "aifa::candidate_mismatches",
        impl_id,
        "candidate",
        &super::trace_candidate(&review_candidate).to_json(),
    );
    let review_mismatch_id = review_mismatch_entry["call_id"].as_u64().unwrap();
    assert_eq!(
        review_mismatch_entry["arguments"][1]["content"],
        medication_value
    );
    assert_eq!(
        review_mismatch_exit["result"]["value"]["result"],
        TraceValue::Data(json!(["principio attivo", "forma", "dosaggio"])).to_json()
    );

    let (exact_active_entry, exact_active_exit) = trace_span_for_argument(
        &records,
        "aifa::active_ingredients_match",
        exact_mismatch_id,
        "candidate",
        &super::trace_candidate(&exact_candidate).to_json(),
    );
    let exact_active_id = exact_active_entry["call_id"].as_u64().unwrap();
    assert_eq!(
        exact_active_entry["arguments"][1]["content"],
        medication_value
    );
    assert_eq!(
        exact_active_exit["result"]["value"]["result"],
        TraceValue::data(true).to_json()
    );

    let (review_active_entry, review_active_exit) = trace_span_for_argument(
        &records,
        "aifa::active_ingredients_match",
        review_mismatch_id,
        "candidate",
        &super::trace_candidate(&review_candidate).to_json(),
    );
    let review_active_id = review_active_entry["call_id"].as_u64().unwrap();
    assert_eq!(
        review_active_entry["arguments"][1]["content"],
        medication_value
    );
    assert_eq!(
        review_active_exit["result"]["value"]["result"],
        TraceValue::data(false).to_json()
    );

    for (parent_id, expected_components) in [
        (exact_active_id, json!(["principio attivo"])),
        (review_active_id, json!(["principio attivo"])),
    ] {
        let (entry, exit) = trace_span_for_argument(
            &records,
            "aifa::active_ingredient_components",
            parent_id,
            "value",
            &trace_sensitive_text("Principio attivo").to_json(),
        );
        assert!(entry["call_id"].as_u64().is_some());
        assert_eq!(
            exit["result"]["value"]["result"],
            TraceValue::Data(expected_components).to_json()
        );
    }

    let (plausible_entry, plausible_exit) = trace_span_for_argument(
        &records,
        "aifa::candidate_is_plausible",
        impl_id,
        "candidate",
        &super::trace_candidate(&AifaCandidate {
            mismatches: vec!["principio attivo".into(), "forma".into(), "dosaggio".into()],
            ..review_candidate.clone()
        })
        .to_json(),
    );
    let plausible_id = plausible_entry["call_id"].as_u64().unwrap();
    assert_eq!(plausible_entry["arguments"][1]["content"], medication_value);
    assert_eq!(
        plausible_exit["result"]["value"]["result"],
        TraceValue::data(true).to_json()
    );

    let (commercial_entry, commercial_exit) = trace_span_for_argument(
        &records,
        "aifa::commercial_names_match",
        plausible_id,
        "candidate_name",
        &trace_sensitive_text("Farmaco sintetico").to_json(),
    );
    assert_eq!(
        commercial_entry["arguments"][1]["content"],
        trace_sensitive_text("Farmaco sintetico").to_json()
    );
    assert_eq!(
        commercial_exit["result"]["value"]["result"],
        TraceValue::data(true).to_json()
    );

    let (form_entry, form_exit) = trace_span_for_argument(
        &records,
        "aifa::form_stems",
        review_mismatch_id,
        "value",
        &trace_sensitive_text("compresse").to_json(),
    );
    assert!(form_entry["call_id"].as_u64().is_some());
    assert_eq!(
        form_exit["result"]["value"]["result"],
        TraceValue::Data(json!(["compress"])).to_json()
    );

    let (dose_entry, dose_exit) = trace_span_for_argument(
        &records,
        "aifa::dose_signatures",
        review_mismatch_id,
        "value",
        &trace_sensitive_text("20 mg").to_json(),
    );
    assert!(dose_entry["call_id"].as_u64().is_some());
    assert_eq!(
        dose_exit["result"]["value"]["result"],
        TraceValue::Data(json!([["20", "mg"]])).to_json()
    );

    let normalized_spans = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::normalized_text"
                && record["parent_call_id"].as_u64()
                    == commercial_entry["call_id"]
                        .as_u64()
                        .map(|parent_id| traced_body_parent(&records, parent_id))
                && record["arguments"][0]["name"] == "value"
                && record["arguments"][0]["content"]
                    == trace_sensitive_text("Farmaco sintetico").to_json()
        })
        .collect::<Vec<_>>();
    assert_eq!(normalized_spans.len(), 2, "normalizzazione dei due nomi");
    let mut normalized_ids = Vec::new();
    for entry in normalized_spans {
        let call_id = entry["call_id"].as_u64().expect("call_id normalizzazione");
        let exits = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "aifa::normalized_text"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect::<Vec<_>>();
        assert_eq!(exits.len(), 1, "uscita unica normalizzazione#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert!(exits[0]["duration_ms"].as_u64().is_some());
        assert_eq!(
            exits[0]["result"]["value"]["result"],
            trace_sensitive_text("farmaco sintetico").to_json()
        );
        normalized_ids.push(call_id);
    }
    normalized_ids.sort_unstable();
    normalized_ids.dedup();
    assert_eq!(normalized_ids.len(), 2);

    for exit in [search_exit, impl_exit] {
        assert!(exit["duration_ms"].as_u64().is_some());
        assert!(exit["result"].to_string().contains("1123"));
        assert!(exit["result"].to_string().contains("1124"));
    }
    assert_ne!(ordered_id, exact_mismatch_id);
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn aifa_operational_inner_boundaries_have_independent_spans() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione sintetica");
    let metadata_directory = directory.join("metadata");
    fs::create_dir_all(&metadata_directory).expect("directory metadati sintetici");
    fs::write(
        metadata_directory.join("medications.toml"),
        "[[medication]]\nid = 'drug-a'\nname = 'Drug A'\n",
    )
    .expect("farmaco sintetico");
    let metadata = crate::metadata::load_curated_metadata(&metadata_directory)
        .expect("metadati sintetici validi");
    let medication = metadata.medications.first().expect("farmaco presente");
    let fingerprint = super::medication_fingerprint(medication);
    let reference = MedicationLeaflet {
        medication_id: "drug-a".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        downloaded_at: None,
        source_fingerprint: Some(fingerprint.clone()),
    };
    let exclusion = MedicationLeafletExclusion {
        medication_id: "drug-b".into(),
        reason: "non_aifa".into(),
    };

    session.scoped(|| {
        super::write_confirmed_references(
            &directory.join("reference-write"),
            std::slice::from_ref(&reference),
            std::slice::from_ref(&exclusion),
        )
        .expect("scrittura riferimenti sintetici");
        super::update_confirmed_reference(
            &metadata_directory,
            "drug-a",
            &fingerprint,
            None,
            None,
            ConfirmedReferenceDecision::Confirm(reference.clone()),
        )
        .expect("aggiornamento riferimento sintetico");
        let _ = super::local_leaflet_documents(&directory, "drug-a");
        let result = super::download_confirmed_leaflets_with(
            &directory,
            std::slice::from_ref(&reference),
            |_| Ok(b"%PDF-synthetic-inner-span".to_vec()),
        );
        assert!(result.is_ok());
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    for function in [
        "aifa::write_confirmed_references_impl",
        "aifa::update_confirmed_reference_impl",
        "aifa::write_confirmed_references_unlocked_impl",
        "aifa::lock_confirmed_references_impl",
        "aifa::write_file_atomically_impl",
        "aifa::create_private_temp_file_impl",
        "aifa::local_leaflet_documents_impl",
        "aifa::download_confirmed_leaflets_with_impl",
        "aifa::fetch_leaflet_documents_with_impl",
        "aifa::write_temporary_impl",
        "aifa::write_download_dates_impl",
    ] {
        let (entry, exit) = assert_trace_span(&records, function);
        assert!(entry["arguments"].is_array());
        assert!(!exit["result"].is_null(), "risultato assente: {function}");
    }
    let write_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::write_confirmed_references_impl"
        })
        .expect("ingresso persistenza riferimenti");
    let write_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::write_confirmed_references_impl"
                && record["call_id"] == write_entry["call_id"]
        })
        .expect("uscita persistenza riferimenti");
    assert!(write_entry["arguments"].to_string().contains("drug-a"));
    assert!(
        write_exit["result"]
            .to_string()
            .contains("medication_leaflets.toml")
    );

    let update_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "aifa::update_confirmed_reference_impl"
        })
        .expect("ingresso aggiornamento riferimento");
    let update_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::update_confirmed_reference_impl"
                && record["call_id"] == update_entry["call_id"]
        })
        .expect("uscita aggiornamento riferimento");
    assert!(update_entry["arguments"].to_string().contains("drug-a"));
    assert!(update_exit["result"].to_string().contains("456"));

    let download_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "aifa::download_confirmed_leaflets_with_impl"
        })
        .expect("uscita download foglietti");
    assert!(
        download_exit["result"]
            .to_string()
            .contains("downloaded_at")
    );
    fs::remove_dir_all(directory).expect("pulizia dati sintetici");
}

#[test]
fn normalized_secret_is_not_reintroduced_in_trace_output() {
    let directory = temporary_directory();
    let (session, path) = Session::create_in_directory_with_level(
        &directory.join("secret-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione sintetica");
    let output = session.scoped(|| super::normalized_text("password=syntheticsecretaifa", true));
    assert_eq!(output, "password syntheticsecretaifa");
    drop(session);
    let log = fs::read_to_string(path).expect("log sintetico");
    assert!(log.contains("aifa::normalized_text"));
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("syntheticsecretaifa"));
}

#[test]
fn aifa_parser_and_matching_helpers_omit_results_derived_from_identified_secrets() {
    let directory = temporary_directory();
    let (session, path) = Session::create_in_directory_with_level(
        &directory.join("helper-secret-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let secret = "password=synthetic-aifa-helper-secret; capsule 12 mg";
    let medication = Medication {
        id: "drug-safe".into(),
        name: "Farmaco sintetico".into(),
        active_ingredient: Some(secret.into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("12 mg".into()),
    };
    let payload = json!({
        "data": {"content": [{
            "principiAttiviIt": [secret],
            "formaFarmaceutica": "capsule",
            "descrizioneFormaDosaggio": "12 mg",
            "medicinale": {
                "codiceSis": "123",
                "aic6": "456",
                "denominazioneMedicinale": "Farmaco sintetico",
                "aziendaTitolare": secret
            }
        }]}
    });
    let aifa_candidate = AifaCandidate {
        title: "Farmaco sintetico".into(),
        codice_sis: "123".into(),
        aic6: "456".into(),
        active_ingredients: vec![secret.into()],
        form: Some("capsule".into()),
        strength: Some("12 mg".into()),
        company: Some(secret.into()),
        atc: Vec::new(),
        routes: Vec::new(),
        packages: Vec::new(),
        mismatches: Vec::new(),
    };

    let search_payload = response_with_candidates(vec![candidate(
        "Farmaco sintetico",
        &["principio sintetico"],
        "capsule",
        "12 mg",
        123,
    )]);
    let mut fixture = SearchFixture::new(vec![success(search_payload)]);
    let build_root = directory.join("helper-build");
    let manifests = build_root.join("manifests");
    fs::create_dir_all(&manifests).expect("directory manifest sintetica");
    fs::write(
        manifests.join("medication-leaflets.json"),
        json!({"downloaded_at":{"drug-safe":secret}}).to_string(),
    )
    .expect("manifest sintetico");
    session.scoped(|| {
        let encoded_secret_path =
            "formadosaggio/ricerca?query=password%3Dsynthetic-aifa-helper-secret%3B+capsule&page=0";
        assert!(super::request_path_contains_identified_secret(encoded_secret_path));
        assert_eq!(
            super::trace_aifa_request_url(
                "https://example.invalid/formadosaggio/ricerca?query=password%3Dsynthetic-aifa-helper-secret",
                encoded_secret_path,
            )
            .to_json()["kind"],
            "secret_omitted"
        );
        assert_eq!(
            super::trace_aifa_request_url(
                "https://example.invalid/formadosaggio/ricerca?query=Farmaco+sicuro",
                "formadosaggio/ricerca?query=Farmaco+sicuro&page=0",
            )
            .to_json()["value"]["value"],
            "https://example.invalid/formadosaggio/ricerca?query=Farmaco+sicuro"
        );
        assert!(!super::active_ingredient_components(secret, false).is_empty());
        assert!(super::form_stems(secret, false).contains("capsul"));
        assert!(
            super::dose_signatures(secret, false).contains(&("12".to_owned(), "mg".to_owned()))
        );
        assert_eq!(
            super::json_string(&Value::String(secret.into()), false).as_deref(),
            Some(secret)
        );
        assert_eq!(
            super::optional_string(Some(&Value::String(secret.into())), false).as_deref(),
            Some(secret)
        );
        assert_eq!(
            super::string_array(Some(&json!([secret])), false),
            [secret.to_owned()]
        );
        assert_eq!(
            super::aifa_error_detail_impl(&format!(r#"{{"errors":["{secret}"]}}"#))
                .as_deref(),
            Some(secret)
        );
        assert_eq!(
            super::aifa_error_detail(&format!(r#"{{"errors":["{secret}"]}}"#)).as_deref(),
            Some(secret)
        );
        assert_eq!(super::medication_fingerprint(&medication).len(), 64);
        assert!(super::confirm_aifa_candidate(&medication, &aifa_candidate)
            .source_fingerprint
            .is_some());
        assert_eq!(
            super::leaflet_download_dates_impl(&build_root).get("drug-safe"),
            Some(&secret.to_owned())
        );
        assert_eq!(super::candidates_from_payload_impl(&payload).len(), 1);
        assert_eq!(super::candidates_from_payload(&payload).len(), 1);
        assert_eq!(
            super::ordered_candidates(vec![aifa_candidate.clone()], false).len(),
            1
        );
        let _ = super::candidate_mismatches(&aifa_candidate, &medication, false);
        let _ = super::active_ingredients_match(&aifa_candidate, &medication, false);
        let _ = super::candidate_is_plausible(&aifa_candidate, &medication, false);
        let _ = super::commercial_names_match(secret, "farmaco sintetico", false);
        assert!(
            super::lookup_candidate_search_with(&medication, Some(secret), |request| fixture
                .fetch(request),)
            .is_some()
        );
    });
    drop(session);

    let log = fs::read_to_string(path).expect("log sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    for function in [
        "aifa::active_ingredient_components",
        "aifa::form_stems",
        "aifa::dose_signatures",
        "aifa::json_string",
        "aifa::optional_string",
        "aifa::string_array",
        "aifa::aifa_error_detail_impl",
        "aifa::aifa_error_detail",
        "aifa::medication_fingerprint_impl",
        "aifa::medication_fingerprint",
        "aifa::confirm_aifa_candidate_impl",
        "aifa::confirm_aifa_candidate",
        "aifa::leaflet_download_dates_impl",
        "aifa::candidates_from_payload_impl",
        "aifa::candidates_from_payload",
        "aifa::ordered_candidates",
        "aifa::candidate_mismatches",
        "aifa::active_ingredients_match",
        "aifa::candidate_is_plausible",
        "aifa::commercial_names_match",
        "aifa::lookup_queries",
        "aifa::catalog_request",
        "aifa::lookup_candidate_search_with_impl",
        "aifa::lookup_candidate_search_with_classification",
    ] {
        let (entry, exit) = assert_trace_span(&records, function);
        assert!(
            entry["arguments"].to_string().contains("secret_omitted"),
            "input derivato non omesso: {function}"
        );
        assert!(
            exit["result"].to_string().contains("secret_omitted"),
            "risultato derivato non omesso: {function}"
        );
    }
    assert!(!log.contains("synthetic-aifa-helper-secret"));
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn safe_aifa_string_parser_helpers_trace_exact_inputs_and_results() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("parser-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let string_input = json!("Farmaco sintetico");
    let optional_input = json!("  capsula  ");
    let array_input = json!([" FI ", "", 7, " RCP "]);

    let (string_result, optional_result, array_result) = session.scoped(|| {
        (
            super::json_string(&string_input, false),
            super::optional_string(Some(&optional_input), false),
            super::string_array(Some(&array_input), false),
        )
    });
    assert_eq!(string_result.as_deref(), Some("Farmaco sintetico"));
    assert_eq!(optional_result.as_deref(), Some("capsula"));
    assert_eq!(array_result, ["FI", "RCP"]);
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let expected = [
        (
            "aifa::json_string",
            &string_input,
            super::trace_sensitive_text("Farmaco sintetico").to_json(),
        ),
        (
            "aifa::optional_string",
            &optional_input,
            super::trace_sensitive_text("capsula").to_json(),
        ),
        (
            "aifa::string_array",
            &array_input,
            TraceValue::Data(json!(["FI", "RCP"])).to_json(),
        ),
    ];
    let mut call_ids = Vec::new();
    for (function, input, result) in expected {
        let (entry, exit) = assert_trace_span(&records, function);
        let call_id = entry["call_id"].as_u64().expect("call_id parser numerico");
        assert_eq!(entry.get("parent_call_id"), Some(&Value::Null));
        assert_eq!(
            records
                .iter()
                .filter(
                    |record| record["type"] == "function_enter" && record["function"] == function
                )
                .count(),
            1,
            "unico ingresso {function}"
        );
        assert_eq!(
            records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .count(),
            1,
            "unica uscita correlata {function}"
        );
        assert_eq!(
            entry["arguments"],
            json!([{
                "name":"value",
                "content":super::trace_aifa_json_value(input).to_json(),
            }]),
            "input tracciato {function}"
        );
        assert_eq!(
            exit["result"]["value"]["result"], result,
            "risultato tracciato {function}"
        );
        call_ids.push(call_id);
    }
    call_ids.sort_unstable();
    call_ids.dedup();
    assert_eq!(call_ids.len(), 3, "call_id distinti per i tre helper");
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn aifa_trace_and_redaction_helpers_capture_classified_inputs_and_results() {
    use super::{LeafletDownloadFailure, LeafletDownloadResult};

    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("helper-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let secret = "synthetic-aifa-trace-secret";
    let payload = json!({
        "api_key": secret,
        "ordinary": "public synthetic detail",
        "derived_copy": secret,
    });
    let medication = Medication {
        id: "medicine-123".into(),
        name: "Farmaco sintetico".into(),
        active_ingredient: Some("Principio sintetico".into()),
        form: Some("capsule".into()),
        strength_per_unit: Some("12 mg".into()),
    };
    let reference = MedicationLeaflet {
        medication_id: medication.id.clone(),
        codice_sis: "456".into(),
        aic6: "789".into(),
        downloaded_at: Some("2026-01-02".into()),
        source_fingerprint: Some("fingerprint-safe".into()),
    };
    let candidate = AifaCandidate {
        title: "Farmaco sintetico".into(),
        codice_sis: "456".into(),
        aic6: "789".into(),
        active_ingredients: vec!["Principio sintetico".into()],
        form: Some("capsule".into()),
        strength: Some("12 mg".into()),
        company: Some("Azienda sintetica".into()),
        atc: vec!["A01AA".into()],
        routes: vec!["orale".into()],
        packages: vec!["confezione sintetica".into()],
        mismatches: Vec::new(),
    };
    let search = Some(AifaCandidateSearch {
        exact: vec![candidate.clone()],
        review: Vec::new(),
        all_candidates: vec![candidate.clone()],
    });
    let download = LeafletDownloadResult {
        downloaded_at: [(medication.id.clone(), "2026-01-02".into())].into(),
        failures: vec![LeafletDownloadFailure {
            medication_id: medication.id.clone(),
            kind: "FI".into(),
            url: "https://example.invalid/fi.pdf".into(),
            reason: "errore sintetico".into(),
        }],
    };

    let projected = session.scoped(|| {
        let projected = super::trace_aifa_json_value(&payload);
        assert!(super::text_contains_identified_secret(&format!(
            "password={secret}"
        )));
        assert!(!super::bytes_contain_identified_secret(
            b"ordinary synthetic bytes"
        ));
        assert!(super::request_path_contains_identified_secret(&format!(
            "catalog?query=password%3D{secret}"
        )));
        let _ = super::trace_aifa_request_url(
            &format!("https://example.invalid/catalog?query=password%3D{secret}"),
            &format!("catalog?query=password%3D{secret}"),
        );
        let _ = super::json_contains_identified_secret(&payload);
        let _ = super::trace_medication(&medication);
        let _ = super::medication_contains_identified_secret(&medication);
        let _ = super::trace_reference(&reference);
        let _ = super::trace_references(std::slice::from_ref(&reference));
        let _ = super::references_contain_identified_secret(std::slice::from_ref(&reference));
        let _ = super::trace_candidate(&candidate);
        let _ = super::candidate_contains_identified_secret(&candidate);
        let _ = super::trace_candidates(std::slice::from_ref(&candidate));
        let _ = super::trace_search_result(&search);
        let _ = super::trace_download_failures(&download.failures);
        let _ = super::trace_download_result(&download);
        let _ = super::trace_operation_result(&Ok::<_, crate::operation::OperationError>(()));
        let _ = super::trace_aifa_json_body(&payload.to_string());
        projected
    });
    assert_eq!(
        projected.to_json()["value"]["ordinary"],
        "public synthetic detail"
    );
    assert_eq!(
        projected.to_json()["value"]["derived_copy"]["kind"],
        "secret_omitted"
    );
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let log = fs::read_to_string(&log_path).expect("log sintetico");
    assert!(!log.contains(secret), "nessun valore segreto nel log");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    for function in [
        "aifa::trace_aifa_json_body",
        "aifa::trace_aifa_json_value",
        "aifa::collect_aifa_secret_values",
        "aifa::collect_aifa_string_values",
        "aifa::redact_aifa_derived_values",
        "aifa::trace_medication",
        "aifa::text_contains_identified_secret",
        "aifa::bytes_contain_identified_secret",
        "aifa::request_path_contains_identified_secret",
        "aifa::trace_aifa_request_url",
        "aifa::json_contains_identified_secret",
        "aifa::medication_contains_identified_secret",
        "aifa::trace_reference",
        "aifa::trace_references",
        "aifa::references_contain_identified_secret",
        "aifa::trace_candidate",
        "aifa::candidate_contains_identified_secret",
        "aifa::trace_candidates",
        "aifa::trace_search_result",
        "aifa::trace_download_failures",
        "aifa::trace_download_result",
        "aifa::trace_operation_result",
    ] {
        assert_trace_span(&records, function);
    }
    assert!(log.contains("public synthetic detail"));
    assert!(log.contains("unsupported_type"));

    let (events_session, events_path) = Session::create_in_directory_with_level(
        &directory.join("events-logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione Events sintetica");
    let event_result = events_session.scoped(|| super::trace_aifa_json_value(&payload));
    assert_eq!(event_result.to_json(), projected.to_json());
    drop(events_session);
    let events_log = fs::read_to_string(events_path).expect("log Events sintetico");
    assert!(!events_log.contains("function_enter"));
    assert!(!events_log.contains(secret));
    fs::remove_dir_all(directory).expect("pulizia log sintetici");
}

#[test]
fn trace_aifa_call_closes_nested_spans_on_payload_early_return() {
    let directory = temporary_directory();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.join("early-return-logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let payload = json!({"data": {}});

    let candidates = session.scoped(|| super::candidates_from_payload(&payload));
    assert!(candidates.is_empty());
    session.finish(Component::Core).expect("chiusura Trace");
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    let records = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("record JSON valido"))
        .collect::<Vec<_>>();
    let (wrapper_entry, wrapper_exit) =
        assert_trace_span(&records, "aifa::candidates_from_payload");
    let wrapper_id = wrapper_entry["call_id"]
        .as_u64()
        .expect("call_id wrapper numerico");
    assert_eq!(wrapper_entry.get("parent_call_id"), Some(&Value::Null));
    assert_eq!(
        wrapper_entry["arguments"],
        json!([{
            "name":"aifa_json_payload",
            "content":TraceValue::Data(payload.clone()).to_json(),
        }])
    );
    assert_eq!(wrapper_exit["call_id"].as_u64(), Some(wrapper_id));
    assert_eq!(
        wrapper_exit["result"]["value"]["result"],
        TraceValue::Data(json!([])).to_json()
    );

    let (impl_entry, impl_exit) =
        child_trace_span(&records, "aifa::candidates_from_payload_impl", wrapper_id);
    let impl_id = impl_entry["call_id"]
        .as_u64()
        .expect("call_id impl numerico");
    assert_ne!(wrapper_id, impl_id);
    assert_eq!(impl_entry["arguments"], wrapper_entry["arguments"]);
    assert_eq!(impl_exit["call_id"].as_u64(), Some(impl_id));
    assert_eq!(
        impl_exit["result"]["value"]["result"],
        TraceValue::Data(json!([])).to_json()
    );
    for (function, call_id) in [
        ("aifa::candidates_from_payload", wrapper_id),
        ("aifa::candidates_from_payload_impl", impl_id),
    ] {
        assert_eq!(
            records
                .iter()
                .filter(
                    |record| record["type"] == "function_enter" && record["function"] == function
                )
                .count(),
            1,
            "ingresso unico {function}"
        );
        assert_eq!(
            records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .count(),
            1,
            "uscita correlata unica {function}"
        );
    }
    fs::remove_dir_all(directory).expect("pulizia log sintetico");
}

#[test]
fn aifa_candidate_trace_projections_preserve_fields_and_search_buckets() {
    let exact = AifaCandidate {
        title: "Farmaco esatto sintetico".into(),
        codice_sis: "123".into(),
        aic6: "1123".into(),
        active_ingredients: vec!["Principio attivo A".into(), "Principio attivo B".into()],
        form: Some("capsule".into()),
        strength: Some("10 mg".into()),
        company: Some("Azienda Alfa".into()),
        atc: vec!["A01AA".into()],
        routes: vec!["orale".into()],
        packages: vec!["confezione da 20".into()],
        mismatches: Vec::new(),
    };
    let review = AifaCandidate {
        title: "Farmaco da rivedere sintetico".into(),
        codice_sis: "456".into(),
        aic6: "1456".into(),
        active_ingredients: vec!["Principio attivo diverso".into()],
        form: Some("compresse".into()),
        strength: Some("25 mg".into()),
        company: Some("Azienda Beta".into()),
        atc: vec!["B02BC".into()],
        routes: vec!["orale".into(), "topica".into()],
        packages: vec!["scatola da 10".into(), "scatola da 30".into()],
        mismatches: vec!["principio attivo".into(), "forma".into()],
    };
    let search = AifaCandidateSearch {
        exact: vec![exact.clone()],
        review: vec![review.clone()],
        all_candidates: vec![review.clone(), exact.clone()],
    };

    let exact_projection = json!({
        "kind":"data",
        "value":{
            "title":"Farmaco esatto sintetico",
            "codice_sis":"123",
            "aic6":"1123",
            "active_ingredients":["Principio attivo A", "Principio attivo B"],
            "form":"capsule",
            "strength":"10 mg",
            "company":"Azienda Alfa",
            "atc":["A01AA"],
            "routes":["orale"],
            "packages":["confezione da 20"],
            "mismatches":[],
        }
    });
    let review_projection = json!({
        "kind":"data",
        "value":{
            "title":"Farmaco da rivedere sintetico",
            "codice_sis":"456",
            "aic6":"1456",
            "active_ingredients":["Principio attivo diverso"],
            "form":"compresse",
            "strength":"25 mg",
            "company":"Azienda Beta",
            "atc":["B02BC"],
            "routes":["orale", "topica"],
            "packages":["scatola da 10", "scatola da 30"],
            "mismatches":["principio attivo", "forma"],
        }
    });
    let exact_bucket = json!({
        "kind":"data",
        "value":[exact_projection.clone()],
    });
    let review_bucket = json!({
        "kind":"data",
        "value":[review_projection.clone()],
    });
    let all_candidates_bucket = json!({
        "kind":"data",
        "value":[review_projection.clone(), exact_projection.clone()],
    });

    assert_eq!(super::trace_candidate(&exact).to_json(), exact_projection);
    assert_eq!(super::trace_candidate(&review).to_json(), review_projection);
    assert_eq!(
        super::trace_candidates(&[exact.clone(), review.clone()]).to_json(),
        json!({
            "kind":"data",
            "value":[exact_projection, review_projection],
        })
    );
    assert_eq!(
        super::trace_search_result(&Some(search)).to_json(),
        json!({
            "kind":"data",
            "value":{
                "exact":exact_bucket,
                "review":review_bucket,
                "all_candidates":all_candidates_bucket,
            }
        })
    );
}

#[test]
fn structured_aifa_diagnostics_translate_without_changing_ids_or_arguments() {
    let cases = [
        (
            "aifa.metadata_directory_create_failed",
            "creazione directory metadati: {detail}",
            "échec de la création du répertoire de métadonnées : {detail}",
        ),
        (
            "aifa.curated_medication_not_found",
            "farmaco curato non trovato: {medication_id}",
            "médicament sélectionné introuvable : {medication_id}",
        ),
        (
            "aifa.curated_medication_changed",
            "conflitto AIFA: l'identità curata di {medication_id} è cambiata durante la ricerca",
            "conflit AIFA : l’identité sélectionnée de {medication_id} a changé pendant la recherche",
        ),
        (
            "aifa.reference_changed_concurrently",
            "conflitto AIFA: il riferimento di {medication_id} è stato modificato da un'altra operazione",
            "conflit AIFA : la référence de {medication_id} a été modifiée par une autre opération",
        ),
        (
            "aifa.confirmation_medication_mismatch",
            "la conferma AIFA non corrisponde al farmaco {medication_id}",
            "la confirmation AIFA ne correspond pas au médicament {medication_id}",
        ),
        (
            "aifa.exclusion_medication_mismatch",
            "l'esclusione AIFA non corrisponde al farmaco {medication_id}",
            "l’exclusion AIFA ne correspond pas au médicament {medication_id}",
        ),
        (
            "aifa.references_serialization_failed",
            "serializzazione dei riferimenti AIFA: {detail}",
            "échec de la sérialisation des références AIFA : {detail}",
        ),
        (
            "aifa.lock_open_failed",
            "apertura lock AIFA: {detail}",
            "échec de l’ouverture du verrou AIFA : {detail}",
        ),
        (
            "aifa.references_lock_failed",
            "lock riferimenti AIFA: {detail}",
            "échec du verrouillage des références AIFA : {detail}",
        ),
        (
            "aifa.target_permissions_read_failed",
            "lettura permessi {path}: {detail}",
            "échec de la lecture des permissions de {path} : {detail}",
        ),
        (
            "aifa.temporary_file_write_failed",
            "scrittura file temporaneo AIFA: {detail}",
            "échec de l’écriture du fichier temporaire AIFA : {detail}",
        ),
        (
            "aifa.temporary_file_sync_failed",
            "sincronizzazione file temporaneo AIFA: {detail}",
            "échec de la synchronisation du fichier temporaire AIFA : {detail}",
        ),
        (
            "aifa.temporary_permissions_read_failed",
            "lettura permessi temporaneo AIFA: {detail}",
            "échec de la lecture des permissions temporaires AIFA : {detail}",
        ),
        (
            "aifa.metadata_permissions_restore_failed",
            "ripristino permessi TOML AIFA: {detail}",
            "échec du rétablissement des permissions TOML AIFA : {detail}",
        ),
        (
            "aifa.metadata_permissions_sync_failed",
            "sincronizzazione permessi TOML AIFA: {detail}",
            "échec de la synchronisation des permissions TOML AIFA : {detail}",
        ),
        (
            "aifa.atomic_replacement_failed",
            "sostituzione atomica {path}: {detail}",
            "échec du remplacement atomique de {path} : {detail}",
        ),
        (
            "aifa.temporary_file_create_failed",
            "creazione file temporaneo AIFA: {detail}",
            "échec de la création du fichier temporaire AIFA : {detail}",
        ),
        (
            "aifa.unique_temporary_file_unavailable",
            "impossibile creare un file temporaneo univoco per i riferimenti AIFA",
            "impossible de créer un fichier temporaire unique pour les références AIFA",
        ),
        ("aifa.network.http_status", "HTTP {status}", "HTTP {status}"),
        (
            "aifa.network.transport_failed",
            "errore di rete: {detail}",
            "erreur de réseau : {detail}",
        ),
        (
            "aifa.search.invalid_response",
            "Risposta AIFA non valida o non leggibile.",
            "Réponse AIFA invalide ou illisible.",
        ),
        (
            "aifa.network.response_read_failed",
            "errore di rete: {detail}",
            "erreur de réseau : {detail}",
        ),
        (
            "aifa.leaflet_directory_create_failed",
            "creazione directory {path}: {detail}",
            "échec de la création du répertoire {path} : {detail}",
        ),
        (
            "aifa.leaflet_replacement_failed",
            "sostituzione {path}: {detail}",
            "échec du remplacement de {path} : {detail}",
        ),
        (
            "aifa.rcp_replacement_failed",
            "sostituzione {path}: {detail}",
            "échec du remplacement de {path} : {detail}",
        ),
        (
            "aifa.download.response_not_pdf",
            "risposta AIFA non in formato PDF",
            "la réponse AIFA n’est pas au format PDF",
        ),
        (
            "aifa.network.http_status_with_detail",
            "HTTP {status}: {detail}",
            "HTTP {status} : {detail}",
        ),
        (
            "aifa.temporary_file_create_failed",
            "creazione file temporaneo {path}: {detail}",
            "échec de la création du fichier temporaire {path} : {detail}",
        ),
        (
            "aifa.temporary_file_write_failed",
            "scrittura file temporaneo {path}: {detail}",
            "échec de l’écriture du fichier temporaire {path} : {detail}",
        ),
        (
            "aifa.download_manifest_directory_create_failed",
            "creazione directory {path}: {detail}",
            "échec de la création du répertoire {path} : {detail}",
        ),
        (
            "aifa.download_manifest_serialization_failed",
            "serializzazione manifest: {detail}",
            "échec de la sérialisation du manifest : {detail}",
        ),
        (
            "aifa.download_manifest_write_failed",
            "scrittura manifest download AIFA: {detail}",
            "échec de l’écriture du manifest de téléchargement AIFA : {detail}",
        ),
    ];
    for (id, italian, french) in cases {
        let arguments: Vec<_> = italian
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .map(|name| (name, format!("synthetic-{name}-{{literal}}")))
            .collect();
        let error = super::aifa_persistence_error_localized(
            "raw synthetic AIFA diagnostic".into(),
            id,
            italian,
            french,
            &arguments,
        );
        assert_eq!(error.message(), "raw synthetic AIFA diagnostic");
        assert_eq!(error.localized_message_id().map(|id| id.as_str()), Some(id));
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated AIFA diagnostic");
            assert_ne!(rendered, italian, "{id} {locale:?}");
            for (name, value) in &arguments {
                assert!(rendered.contains(value), "{id} {locale:?}: {rendered}");
                assert!(
                    !rendered.contains(&format!("{{{name}}}")),
                    "{id} {locale:?}: {rendered}"
                );
            }
            assert!(!rendered.contains("{path}"), "{id} {locale:?}: {rendered}");
        }
    }
}
