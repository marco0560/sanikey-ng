//! Stable catalog identifiers for static configuration diagnostics.

use crate::operation::{LocalizedMessage, OperationLocale, OperationMessageId};

pub(in crate::config) fn static_message(message: &str) -> Option<LocalizedMessage> {
    let (id, italian, french) = match message {
        "[global].config_version e' obbligatorio" => (
            "config.global.version.required",
            "[global].config_version e' obbligatorio",
            "[global].config_version est obligatoire",
        ),
        "[global].config_version deve essere un intero" => (
            "config.global.version.integer",
            "[global].config_version deve essere un intero",
            "[global].config_version doit être un entier",
        ),
        "e' richiesta almeno una voce [[person]]" => (
            "config.person.required",
            "e' richiesta almeno una voce [[person]]",
            "au moins une entrée [[person]] est requise",
        ),
        "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid" => (
            "config.usb.enabled_uuid_mismatch",
            "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid",
            "les personnes activées déclarent des usb_uuid différents sans [global.usb].usb_uuid",
        ),
        "il dizionario modificato non è referenziato dagli account" => (
            "config.dictionary.unreferenced",
            "il dizionario modificato non è referenziato dagli account",
            "le dictionnaire modifié n'est référencé par aucun compte",
        ),
        "persona selezionata non usa il percorso di regole modificato" => (
            "config.rules.selected_person_not_consumer",
            "persona selezionata non usa il percorso di regole modificato",
            "la personne sélectionnée n'utilise pas le chemin de règles modifié",
        ),
        "dizionario candidato non analizzato" => (
            "config.dictionary.candidate_not_parsed",
            "dizionario candidato non analizzato",
            "le dictionnaire candidat n'a pas été analysé",
        ),
        _ => return None,
    };
    Some(
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
    )
}

pub(in crate::config) fn template<const N: usize>(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> LocalizedMessage {
    arguments.into_iter().fold(
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
        |message, (name, value)| message.with_argument(name, value),
    )
}
