//! Per-person account parsing and cross-person validation.

use super::super::sections::{parse_ingestion, parse_search, parse_ui};
use super::super::trace::{
    trace_config_call, trace_operation_result, trace_person_result, trace_toml_value,
};
use super::super::validation::{
    error, error_with_localized_message, error_with_template, optional_bool, reject_unknown,
    require_table, required_string,
};
use super::super::{IngestionConfig, PersonConfig, SearchConfig, UiConfig, UsbConfig};
use super::paths::resolve_person_path;
use super::root_section;
use crate::operation::OperationError;
use std::collections::BTreeSet;
use std::path::Path;
use toml::Value;

const PERSON_FIELDS: &[&str] = &[
    "id",
    "display_name",
    "source_documents",
    "metadata_directory",
    "local_build",
    "enabled",
    "ingestion",
    "search",
    "ui",
    "usb_uuid",
];
const REQUIRED_PERSON_FIELDS: &[&str] = &[
    "id",
    "display_name",
    "source_documents",
    "metadata_directory",
    "local_build",
];

pub(super) fn parse_person(
    value: &Value,
    index: usize,
    base_dir: &Path,
    global_ui: &UiConfig,
    global_search: &SearchConfig,
    global_ingestion: &IngestionConfig,
    global_usb: &UsbConfig,
) -> Result<PersonConfig, OperationError> {
    trace_config_call!(
        "config::parse_person",
        ["index" => &index, "global_ui" => global_ui, "global_search" => global_search, "global_ingestion" => global_ingestion, "global_usb" => global_usb],
        paths ["base_dir" => base_dir],
        fields ["value" => trace_toml_value(value), "global_ui_native_paths" => super::super::trace::trace_ui_paths(global_ui), "global_search_native_paths" => super::super::trace::trace_search_paths(global_search)],
        result_paths trace_person_result,
        || {
    let context = format!("voce [[person]] {index}");
    let table = require_table(value, &context).map_err(|_| {
        person_error(
            "config.person.table",
            format!("{context} deve essere una tabella"),
            "voce [[person]] {index} deve essere una tabella",
            "personne [[person]] {index} doit être une table",
            [("index", index.to_string())],
        )
    })?;
    if reject_unknown(table, PERSON_FIELDS, &context).is_err() {
        let mut unknown: Vec<_> = table
            .keys()
            .filter(|key| !PERSON_FIELDS.contains(&key.as_str()))
            .cloned()
            .collect();
        unknown.sort();
        let fields = unknown.join(", ");
        return Err(person_error(
            "config.person.fields.unknown",
            format!("{context} campi sconosciuti: {fields}"),
            "voce [[person]] {index} campi sconosciuti: {fields}",
            "personne [[person]] {index} : champs inconnus : {fields}",
            [("index", index.to_string()), ("fields", fields)],
        ));
    }
    let missing: Vec<_> = REQUIRED_PERSON_FIELDS
        .iter()
        .filter(|field| !table.contains_key(**field))
        .copied()
        .collect();
    if !missing.is_empty() {
        let fields = missing.join(", ");
        return Err(error_with_template(
            format!("{context} campi mancanti: {fields}"),
            "config.person.fields_missing",
            "voce [[person]] {index} campi mancanti: {fields}",
            "personne [[person]] {index} champs manquants : {fields}",
            [("index", index.to_string()), ("fields", fields)],
        ));
    }

    let id = required_string(table, "id", &context).map_err(|_| {
        person_error(
            "config.person.field.string_required",
            format!("{context} campo id deve essere una stringa non vuota"),
            "voce [[person]] {index} campo id deve essere una stringa non vuota",
            "personne [[person]] {index} le champ id doit être une chaîne non vide",
            [("index", index.to_string()), ("field", "id".to_owned())],
        )
    })?;
    if !valid_person_id(&id) {
        return Err(error_with_template(
            format!("{context} ha id non valido {id:?}; usare lettere minuscole, cifre e trattini"),
            "config.person.id.invalid",
            "voce [[person]] {index} ha id non valido {id}; usare lettere minuscole, cifre e trattini",
            "personne [[person]] {index} a un identifiant invalide {id} ; utiliser des lettres minuscules, des chiffres et des tirets",
            [("index", index.to_string()), ("id", format!("{id:?}"))],
        ));
    }
    let enabled = optional_bool(table, "enabled", &context, true).map_err(|_| {
        person_error(
            "config.person.field.boolean",
            format!("{context} campo enabled deve essere booleano"),
            "voce [[person]] {index} campo enabled deve essere booleano",
            "personne [[person]] {index} le champ enabled doit être booléen",
            [("index", index.to_string())],
        )
    })?;
    let ui = parse_ui(
        root_section(table, "ui")?,
        &format!("[[person]] entry {index} ui"),
        base_dir,
        Some(global_ui),
    )?;
    let search = parse_search(
        root_section(table, "search")?,
        &format!("[[person]] entry {index} search"),
        base_dir,
        Some(global_search),
    )?;
    let ingestion = parse_ingestion(
        root_section(table, "ingestion")?,
        &format!("[[person]] entry {index} ingestion"),
        Some(global_ingestion),
    )?;
    let usb_uuid_value = match table.get("usb_uuid") {
        None => None,
        Some(toml::Value::String(value)) if !value.trim().is_empty() => {
            Some(value.trim().to_owned())
        }
        Some(toml::Value::String(_)) => {
            return Err(person_error(
                "config.person.field.string_required",
                format!("[[person]] entry {index} campo usb_uuid deve essere una stringa non vuota"),
                "[[person]] entry {index} campo usb_uuid deve essere una stringa non vuota",
                "personne [[person]] {index} le champ usb_uuid doit être une chaîne non vide",
                [("index", index.to_string()), ("field", "usb_uuid".to_owned())],
            ));
        }
        Some(_) => {
            return Err(person_error(
                "config.person.field.string_or_null_required",
                format!("[[person]] entry {index} campo usb_uuid deve essere una stringa non vuota o nullo"),
                "[[person]] entry {index} campo usb_uuid deve essere una stringa non vuota o nullo",
                "personne [[person]] {index} le champ usb_uuid doit être une chaîne non vide ou nul",
                [("index", index.to_string())],
            ));
        }
    };
    let usb_uuid = usb_uuid_value
        .or_else(|| global_usb.usb_uuid.clone())
        .ok_or_else(|| {
            person_error(
                "config.person.usb_uuid.required",
                format!("{context} campi mancanti: usb_uuid or [global.usb].usb_uuid"),
                "voce [[person]] {index} campi mancanti: usb_uuid or [global.usb].usb_uuid",
                "personne [[person]] {index} : usb_uuid ou [global.usb].usb_uuid est requis",
                [("index", index.to_string())],
            )
        })?;

    Ok(PersonConfig {
        id,
        display_name: required_string(table, "display_name", &context).map_err(|_| {
            person_error(
                "config.person.field.string_required",
                format!("{context} campo display_name deve essere una stringa non vuota"),
                "voce [[person]] {index} campo display_name deve essere una stringa non vuota",
                "personne [[person]] {index} le champ display_name doit être une chaîne non vide",
                [("index", index.to_string()), ("field", "display_name".to_owned())],
            )
        })?,
        source_documents: resolve_person_path(table, "source_documents", index, base_dir)?,
        metadata_directory: resolve_person_path(table, "metadata_directory", index, base_dir)?,
        local_build: resolve_person_path(table, "local_build", index, base_dir)?,
        usb_uuid,
        enabled,
        ui,
        search,
        ingestion,
    })
        }
    )
}

fn valid_person_id(value: &str) -> bool {
    trace_config_call!("config::valid_person_id", ["value" => &value], || {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes[0].is_ascii_lowercase()
        && is_id_letter_or_digit(bytes[bytes.len() - 1])
        && bytes.iter().enumerate().all(|(index, byte)| {
            is_id_letter_or_digit(*byte)
                || (*byte == b'-'
                    && index > 0
                    && index + 1 < bytes.len()
                    && is_id_letter_or_digit(bytes[index - 1])
                    && is_id_letter_or_digit(bytes[index + 1]))
        })
    })
}

fn is_id_letter_or_digit(value: u8) -> bool {
    trace_config_call!("config::is_id_letter_or_digit", ["value" => &value], || {
        value.is_ascii_lowercase() || value.is_ascii_digit()
    })
}

fn person_error<const N: usize>(
    id: &'static str,
    message: impl Into<String>,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> OperationError {
    let localized = crate::config::validation::localized_template(id, italian, french, arguments);
    error_with_localized_message(message, localized)
}

pub(super) fn validate_unique_ids(people: &[PersonConfig]) -> Result<(), OperationError> {
    trace_config_call!(
        "config::validate_unique_ids",
        ["people" => people],
        paths [],
        fields ["people_native_paths" => crate::config::trace::trace_people_paths(people)],
        result_trace trace_operation_result,
        || {
    let mut seen = BTreeSet::new();
    for person in people {
        if !seen.insert(&person.id) {
            return Err(error_with_template(
                format!("id paziente duplicato: {}", person.id),
                "config.person.id.duplicate",
                "id paziente duplicato: {id}",
                "identifiant de personne en double : {id}",
                [("id", person.id.clone())],
            ));
        }
    }
    Ok(())
        }
    )
}

pub(super) fn validate_enabled_usb_uuid(
    people: &[PersonConfig],
    usb: &UsbConfig,
) -> Result<(), OperationError> {
    trace_config_call!(
        "config::validate_enabled_usb_uuid",
        ["people" => people, "usb" => usb],
        paths [],
        fields ["people_native_paths" => crate::config::trace::trace_people_paths(people)],
        result_trace trace_operation_result,
        || {
    let enabled_uuids: BTreeSet<_> = people
        .iter()
        .filter(|person| person.enabled)
        .map(|person| person.usb_uuid.trim())
        .collect();
    if let Some(global_uuid) = &usb.usb_uuid {
        let mismatches: Vec<_> = enabled_uuids
            .into_iter()
            .filter(|uuid| *uuid != global_uuid)
            .collect();
        if !mismatches.is_empty() {
            let values = mismatches.join(", ");
            return Err(error_with_template(
                format!("[global.usb].usb_uuid e' in conflitto con i valori usb_uuid dei pazienti abilitati: {values}"),
                "config.usb.enabled_uuid_conflict",
                "[global.usb].usb_uuid e' in conflitto con i valori usb_uuid dei pazienti abilitati: {values}",
                "[global.usb].usb_uuid est en conflit avec les valeurs usb_uuid des personnes activées : {values}",
                [("values", values)],
            ));
        }
    } else if enabled_uuids.len() > 1 {
        return Err(error(
            "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid",
        ));
    }
    Ok(())
        }
    )
}

#[cfg(test)]
mod internal_tests {
    use super::{parse_person, valid_person_id};
    use crate::config::{IngestionConfig, SearchConfig, UiConfig, UsbConfig};
    use crate::operation::OperationLocale;
    use std::path::Path;
    use toml::{Table, Value};

    #[test]
    fn person_id_uses_lowercase_ascii_words_separated_by_hyphens() {
        for accepted in ["a", "a1", "patient-a", "a-1-b"] {
            assert!(valid_person_id(accepted));
        }
        for rejected in ["", "A", "a-", "-a", "a--b", "a_b", "a b", "é"] {
            assert!(!valid_person_id(rejected), "{rejected}");
        }
    }

    #[test]
    fn person_validation_keeps_italian_diagnostic_and_localizes_context() {
        let error = parse_person(
            &Value::Table(Table::new()),
            3,
            Path::new("/synthetic"),
            &UiConfig::default(),
            &SearchConfig::default(),
            &IngestionConfig::default(),
            &UsbConfig::default(),
        )
        .expect_err("campi persona mancanti");

        assert_eq!(
            error.message(),
            "voce [[person]] 3 campi mancanti: id, display_name, source_documents, metadata_directory, local_build"
        );
        let french = error
            .localized_message(OperationLocale::FRENCH)
            .expect("diagnostica francese");
        assert_eq!(
            french,
            "personne [[person]] 3 champs manquants : id, display_name, source_documents, metadata_directory, local_build"
        );
        assert!(!french.contains("voce"));
        assert_eq!(
            error.localized_message_id().map(|id| id.as_str()),
            Some("config.person.fields_missing")
        );
    }

    #[test]
    fn invalid_person_string_fields_keep_their_structured_names_in_every_locale() {
        for field in ["id", "display_name", "usb_uuid"] {
            let mut table = Table::new();
            for (name, value) in [
                ("id", "synthetic-person"),
                ("display_name", "Synthetic person"),
                ("usb_uuid", "synthetic-usb"),
                ("source_documents", "/synthetic/source"),
                ("metadata_directory", "/synthetic/metadata"),
                ("local_build", "/synthetic/build"),
            ] {
                table.insert(name.to_owned(), Value::String(value.to_owned()));
            }
            table.insert(field.to_owned(), Value::String(" ".to_owned()));
            let error = parse_person(
                &Value::Table(table),
                7,
                Path::new("/synthetic"),
                &UiConfig::default(),
                &SearchConfig::default(),
                &IngestionConfig::default(),
                &UsbConfig::default(),
            )
            .expect_err("empty person field");
            assert_eq!(
                error.localized_message_id().map(|id| id.as_str()),
                Some("config.person.field.string_required")
            );
            for locale in [
                OperationLocale::ITALIAN,
                OperationLocale::FRENCH,
                OperationLocale::ENGLISH,
                OperationLocale::GERMAN,
                OperationLocale::SPANISH,
                OperationLocale::CHINESE,
                OperationLocale::ARABIC,
            ] {
                let rendered = error.localized_message(locale).expect("person diagnostic");
                assert!(rendered.contains(field), "{field} {locale:?}: {rendered}");
                assert!(rendered.contains('7'), "{rendered}");
                assert!(!rendered.contains("{field}"), "{rendered}");
            }
        }
    }
}
