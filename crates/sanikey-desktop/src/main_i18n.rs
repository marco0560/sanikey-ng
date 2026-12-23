//! Catalogo dei testi generali della finestra desktop.

use super::settings::Language;
use sanikey_core::operation::{LocalizedMessage, OperationLocale, OperationMessageId};
use std::borrow::Cow;

#[path = "chinese_catalog.rs"]
pub(super) mod chinese_catalog;
#[path = "english_catalog.rs"]
pub(super) mod english_catalog;
#[path = "german_catalog.rs"]
pub(super) mod german_catalog;
#[path = "spanish_catalog.rs"]
pub(super) mod spanish_catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProgressLabel {
    Started,
    Preparing,
    Processing,
    Finalizing,
}

pub(crate) fn progress_status(
    language: Language,
    phase: ProgressLabel,
    completed: u64,
    total: Option<u64>,
) -> String {
    match (language, phase) {
        (Language::Italian, ProgressLabel::Started) => "Build avviata…".to_owned(),
        (Language::French, ProgressLabel::Started) => "Génération démarrée…".to_owned(),
        (Language::Italian, ProgressLabel::Preparing) => format!(
            "Preflight: {completed} unità esaminate su {} individuate (stima).",
            total.unwrap_or(0)
        ),
        (Language::French, ProgressLabel::Preparing) => format!(
            "Contrôle préalable : {completed} unités examinées sur {} identifiées (estimation).",
            total.unwrap_or(0)
        ),
        (Language::Italian, ProgressLabel::Processing) => format!(
            "Avanzamento: {completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::French, ProgressLabel::Processing) => format!(
            "Progression : {completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::Italian, ProgressLabel::Finalizing) => "Finalizzazione build…".to_owned(),
        (Language::French, ProgressLabel::Finalizing) => {
            "Finalisation de la génération…".to_owned()
        }
        (Language::English, ProgressLabel::Started) => "Build started…".to_owned(),
        (Language::English, ProgressLabel::Preparing) => format!(
            "Preflight: examined {completed} of {} identified units (estimate).",
            total.unwrap_or(0)
        ),
        (Language::English, ProgressLabel::Processing) => format!(
            "Progress: {completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::English, ProgressLabel::Finalizing) => "Finalizing build…".to_owned(),
        (Language::German, ProgressLabel::Started) => "Build gestartet…".to_owned(),
        (Language::German, ProgressLabel::Preparing) => format!(
            "Vorprüfung: {completed} von {} ermittelten Einheiten geprüft (Schätzung).",
            total.unwrap_or(0)
        ),
        (Language::German, ProgressLabel::Processing) => format!(
            "Fortschritt: {completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::German, ProgressLabel::Finalizing) => "Build wird abgeschlossen…".to_owned(),
        (Language::Spanish, ProgressLabel::Started) => "Compilación iniciada…".to_owned(),
        (Language::Spanish, ProgressLabel::Preparing) => format!(
            "Comprobación previa: {completed} de {} unidades identificadas examinadas (estimación).",
            total.unwrap_or(0)
        ),
        (Language::Spanish, ProgressLabel::Processing) => format!(
            "Progreso: {completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::Spanish, ProgressLabel::Finalizing) => "Finalizando compilación…".to_owned(),
        (Language::Chinese, ProgressLabel::Started) => "构建已开始…".to_owned(),
        (Language::Chinese, ProgressLabel::Preparing) => format!(
            "预检：已检查 {completed}/{} 个已识别单元（估计）。",
            total.unwrap_or(0)
        ),
        (Language::Chinese, ProgressLabel::Processing) => format!(
            "进度：{completed}{}",
            total.map_or(String::new(), |total| format!("/{total}"))
        ),
        (Language::Chinese, ProgressLabel::Finalizing) => "正在完成构建…".to_owned(),
    }
}

thread_local! {
    static ACTIVE_LANGUAGE: std::cell::Cell<Language> = const { std::cell::Cell::new(Language::Italian) };
}

/// Applica la lingua GUI al catalogo mentre si costruisce una presentazione.
pub(crate) struct LanguageScope(Language);

/// Imposta la lingua attiva e conserva il valore da ripristinare alla fine.
impl LanguageScope {
    pub(crate) fn set(language: Language) -> Self {
        Self(ACTIVE_LANGUAGE.with(|active| active.replace(language)))
    }
}

/// Ripristina la lingua precedente quando termina lo scope del catalogo.
impl Drop for LanguageScope {
    fn drop(&mut self) {
        ACTIVE_LANGUAGE.with(|active| active.set(self.0));
    }
}

pub(crate) fn text(italian: &'static str) -> Cow<'static, str> {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => Cow::Borrowed(italian),
        Language::French => Cow::Borrowed(french(italian).unwrap_or(italian)),
        Language::English => catalog_text(english_catalog::lookup(italian), italian, "en"),
        Language::German => catalog_text(german_catalog::lookup(italian), italian, "de"),
        Language::Spanish => catalog_text(spanish_catalog::lookup(italian), italian, "es"),
        Language::Chinese => catalog_text(chinese_catalog::lookup(italian), italian, "zh-Hans"),
    })
}

fn catalog_text(
    value: Option<&'static str>,
    source: &'static str,
    locale: &str,
) -> Cow<'static, str> {
    value.map_or_else(
        || Cow::Owned(format!("[{locale}: missing translation] {source}")),
        Cow::Borrowed,
    )
}

pub(super) fn operation_template(
    language: Language,
    italian: &'static str,
) -> Option<&'static str> {
    match language {
        Language::Italian => Some(italian),
        Language::French => french(italian),
        Language::English => english_catalog::lookup(italian),
        Language::German => german_catalog::lookup(italian),
        Language::Spanish => spanish_catalog::lookup(italian),
        Language::Chinese => chinese_catalog::lookup(italian),
    }
}

pub(crate) const fn operation_locale(language: Language) -> OperationLocale {
    match language {
        Language::Italian => OperationLocale::ITALIAN,
        Language::French => OperationLocale::FRENCH,
        Language::English => OperationLocale::ENGLISH,
        Language::German => OperationLocale::GERMAN,
        Language::Spanish => OperationLocale::SPANISH,
        Language::Chinese => OperationLocale::CHINESE,
    }
}

#[cfg(test)]
mod english_catalog_coverage_tests {
    use super::english_catalog;

    #[test]
    fn english_catalog_reports_known_and_unknown_keys_explicitly() {
        assert_eq!(
            english_catalog::lookup("Registrazione log per questa sessione"),
            Some("Session logging")
        );
        assert_eq!(
            english_catalog::lookup("Stato: attiva"),
            Some("Status: active")
        );
        assert_eq!(english_catalog::lookup("__MISSING_SYNTHETIC_KEY__"), None);
    }

    #[test]
    fn english_catalog_static_gui_inventory_is_complete() {
        use super::tests::{static_call_texts, static_presented_texts};
        let source = include_str!("main.rs");
        let mut keys = static_presented_texts(source);
        keys.extend(static_call_texts(source, "main_i18n::text("));
        for assignment in source.split("self.status =").skip(1) {
            let Some(literal) = assignment.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some((text, _)) = literal.split_once('"') {
                keys.push(text.to_owned());
            }
        }
        keys.sort();
        keys.dedup();
        let missing = keys
            .iter()
            .filter(|key| english_catalog::lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "English GUI catalog missing {} of {} keys:\n{}",
            missing.len(),
            keys.len(),
            missing
                .iter()
                .map(|key| format!("- {key}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[cfg(test)]
mod spanish_catalog_coverage_tests {
    use super::spanish_catalog;

    #[test]
    fn spanish_catalog_covers_static_gui_inventory() {
        use super::tests::{static_call_texts, static_presented_texts};
        let source = include_str!("main.rs");
        let mut keys = static_presented_texts(source);
        keys.extend(static_call_texts(source, "main_i18n::text("));
        for assignment in source.split("self.status =").skip(1) {
            let Some(literal) = assignment.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some((text, _)) = literal.split_once('"') {
                keys.push(text.to_owned());
            }
        }
        keys.sort();
        keys.dedup();
        let missing = keys
            .iter()
            .filter(|key| spanish_catalog::lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "Spanish GUI catalog missing {} of {} keys:\n{}",
            missing.len(),
            keys.len(),
            missing
                .iter()
                .map(|key| format!("- {key}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[cfg(test)]
mod german_catalog_coverage_tests {
    use super::german_catalog;

    #[test]
    fn german_catalog_covers_static_gui_inventory() {
        use super::tests::{static_call_texts, static_presented_texts};
        let source = include_str!("main.rs");
        let mut keys = static_presented_texts(source);
        keys.extend(static_call_texts(source, "main_i18n::text("));
        for assignment in source.split("self.status =").skip(1) {
            let Some(literal) = assignment.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some((text, _)) = literal.split_once('"') {
                keys.push(text.to_owned());
            }
        }
        keys.sort();
        keys.dedup();
        let missing = keys
            .iter()
            .filter(|key| german_catalog::lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "German GUI catalog missing {} of {} keys:\n{}",
            missing.len(),
            keys.len(),
            missing
                .iter()
                .map(|key| format!("- {key}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[cfg(test)]
mod chinese_catalog_coverage_tests {
    use super::chinese_catalog;

    #[test]
    fn chinese_catalog_covers_static_gui_inventory() {
        use super::tests::{static_call_texts, static_presented_texts};
        let source = include_str!("main.rs");
        let mut keys = static_presented_texts(source);
        keys.extend(static_call_texts(source, "main_i18n::text("));
        for assignment in source.split("self.status =").skip(1) {
            let Some(literal) = assignment.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some((text, _)) = literal.split_once('"') {
                keys.push(text.to_owned());
            }
        }
        keys.sort();
        keys.dedup();
        let missing = keys
            .iter()
            .filter(|key| chinese_catalog::lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "Chinese GUI catalog missing {} of {} keys:\n{}",
            missing.len(),
            keys.len(),
            missing
                .iter()
                .map(|key| format!("- {key}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

pub(crate) fn localized_message<const N: usize>(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> LocalizedMessage {
    let message = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let message = [
        (OperationLocale::ENGLISH, english_catalog::lookup(italian)),
        (OperationLocale::GERMAN, german_catalog::lookup(italian)),
        (OperationLocale::SPANISH, spanish_catalog::lookup(italian)),
        (OperationLocale::CHINESE, chinese_catalog::lookup(italian)),
    ]
    .into_iter()
    .fold(message, |message, (locale, template)| {
        if let Some(template) = template {
            message.with_template(locale, template)
        } else {
            message
        }
    });
    arguments
        .into_iter()
        .fold(message, |message, (name, value)| {
            message.with_argument(name, value)
        })
}

pub(crate) fn render_message(message: &LocalizedMessage, language: Language) -> String {
    let locale = match language {
        Language::Italian => OperationLocale::ITALIAN,
        Language::French => OperationLocale::FRENCH,
        Language::English => OperationLocale::ENGLISH,
        Language::German => OperationLocale::GERMAN,
        Language::Spanish => OperationLocale::SPANISH,
        Language::Chinese => OperationLocale::CHINESE,
    };
    message.render_for(locale).unwrap_or_else(|| {
        format!(
            "[{}: missing message {}]",
            locale.as_str(),
            message.id().as_str()
        )
    })
}

pub(crate) fn duplicate_group_label(language: Language, person_name: &str, group: usize) -> String {
    match language {
        Language::Italian => format!("{person_name} · gruppo {group}"),
        Language::French => format!("{person_name} · groupe {group}"),
        Language::English => format!("{person_name} · group {group}"),
        Language::German => format!("{person_name} · Gruppe {group}"),
        Language::Spanish => format!("{person_name} · grupo {group}"),
        Language::Chinese => format!("{person_name} · 第 {group} 组"),
    }
}

pub(crate) fn completed_builds_summary(language: Language, people: &str) -> String {
    match language {
        Language::Italian => format!("Build completate: {people}"),
        Language::French => format!("Générations terminées : {people}"),
        Language::English => format!("Builds complete: {people}"),
        Language::German => format!("Builds abgeschlossen: {people}"),
        Language::Spanish => format!("Compilaciones completadas: {people}"),
        Language::Chinese => format!("构建已完成：{people}"),
    }
}

/// Localizes an AIFA heading while keeping patient supplied values untouched.
pub(crate) fn aifa_person_heading(name: &str, id: &str, medication_count: usize) -> String {
    format!("{name} ({id}) · {medication_count} {}", text("farmaci"))
}

fn label_separator() -> &'static str {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => ": ",
        Language::French => " : ",
        Language::English | Language::German | Language::Spanish => ": ",
        Language::Chinese => "：",
    })
}

/// Localizes the fixed label and fallback values while preserving supplied data.
pub(crate) fn aifa_therapy(
    role: Option<&str>,
    dosage: Option<&str>,
    schedule: &[String],
) -> String {
    let role_fallback = text("ruolo non indicato");
    let dosage_fallback = text("posologia non indicata");
    format!(
        "{}{}{} · {} · {}",
        text("Terapia curata"),
        label_separator(),
        role.unwrap_or(role_fallback.as_ref()),
        dosage.unwrap_or(dosage_fallback.as_ref()),
        schedule.join(", ")
    )
}

/// Localizes an AIFA field label around its unchanged private value.
pub(crate) fn aifa_labeled_value(label: &'static str, value: &str) -> String {
    format!(
        "{}{separator}{value}",
        text(label),
        separator = label_separator()
    )
}

pub(crate) fn aifa_local_documents(
    has_leaflet: bool,
    has_rcp: bool,
    downloaded_at: Option<&str>,
) -> [String; 2] {
    let documents = format!(
        "{}{}{} · {}{}{}",
        text("FI locale"),
        label_separator(),
        text(if has_leaflet {
            "disponibile"
        } else {
            "assente"
        }),
        text("RCP locale"),
        label_separator(),
        text(if has_rcp { "disponibile" } else { "assente" }),
    );
    let date = match downloaded_at {
        Some(value) => aifa_labeled_value("Data download", value),
        None if has_leaflet || has_rcp => {
            aifa_labeled_value("Data download", text("non registrata").as_ref())
        }
        None => aifa_labeled_value("Data download", text("nessun documento locale").as_ref()),
    };
    [documents, date]
}

pub(crate) fn aifa_download_date(
    local_index: Option<&str>,
    metadata: Option<&str>,
) -> Option<String> {
    local_index.or(metadata).map(str::to_owned)
}

/// Localizes only the controlled mismatch names returned by core.
/// Unknown values are preserved verbatim as source data.
pub(crate) fn aifa_mismatch_summary(mismatches: &[String]) -> String {
    mismatches
        .iter()
        .map(|mismatch| match mismatch.as_str() {
            "principio attivo" => text("principio attivo").into_owned(),
            "forma" => text("forma").into_owned(),
            "dosaggio" => text("dosaggio").into_owned(),
            _ => mismatch.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Localizes an optional AIFA field, translating only the application fallback.
pub(crate) fn aifa_optional_value(
    label: &'static str,
    value: Option<&str>,
    fallback: &'static str,
) -> String {
    let fallback = text(fallback);
    aifa_labeled_value(label, value.unwrap_or(fallback.as_ref()))
}

/// Localizes optional AIFA candidate attributes without translating source data.
pub(crate) fn aifa_candidate_label(
    title: &str,
    strength: Option<&str>,
    form: Option<&str>,
) -> String {
    let strength_fallback = text("dosaggio non indicato");
    let form_fallback = text("forma non indicata");
    format!(
        "{} · {} · {}",
        title,
        strength.unwrap_or(strength_fallback.as_ref()),
        form.unwrap_or(form_fallback.as_ref())
    )
}

/// Returns a localized AIFA candidate category label.
pub(crate) fn aifa_category_label(exact: bool) -> Cow<'static, str> {
    text(if exact {
        "Candidati esatti"
    } else {
        "Candidati da rivedere"
    })
}

pub(crate) fn display(message: &str) -> Cow<'_, str> {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => Cow::Borrowed(message),
        Language::English => catalog_or_dynamic_prefix(english_catalog::lookup(message), message, "en"),
        Language::German => catalog_or_dynamic_prefix(german_catalog::lookup(message), message, "de"),
        Language::Spanish => catalog_or_dynamic_prefix(spanish_catalog::lookup(message), message, "es"),
        Language::Chinese => catalog_or_dynamic_prefix(chinese_catalog::lookup(message), message, "zh-Hans"),
        Language::French => {
            if let Some(value) = french(message) {
                return Cow::Borrowed(value);
            }
            if let Some(rest) = message.strip_prefix("Build fallita (")
                && let Some((code, detail)) = rest.split_once("): ")
            {
                return Cow::Owned(format!("Échec de la génération ({code}) : {detail}"));
            }
            if let Some(summary) = observation_summary(message) {
                return Cow::Owned(summary);
            }
            if let Some(summary) = completion_summary(message) {
                return Cow::Owned(summary);
            }
            if let Some(summary) = preflight_summary(message) {
                return Cow::Owned(summary);
            }
            if let Some(summary) = verified_image_summary(message) {
                return Cow::Owned(summary);
            }
            if let Some(report) = usb_copy_report(message) {
                return Cow::Owned(report);
            }
            for (prefix, translated_prefix) in [
                (
                    "Ricerca conflitti osservazioni fallita: ",
                    "Recherche des conflits d’observations impossible : ",
                ),
                (
                    "Importazione osservazioni fallita: ",
                    "Échec de l’importation des observations : ",
                ),
                (
                    "Caricamento metadati AIFA fallito: ",
                    "Échec du chargement des métadonnées AIFA : ",
                ),
                (
                    "Riferimento AIFA non salvato: ",
                    "Référence AIFA non enregistrée : ",
                ),
                ("Preflight fallito: ", "Échec du contrôle préalable : "),
                (
                    "Importazione profilo fallita: ",
                    "Échec de l’importation du profil : ",
                ),
                (
                    "Preparazione immagine fallita: ",
                    "Échec de la préparation de l’image : ",
                ),
                ("Copia USB fallita: ", "Échec de la copie USB : "),
                ("Ricerca USB fallita: ", "Échec de la recherche des périphériques USB : "),
                ("Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: ", "Formatage USB interrompu. Le support peut avoir été partiellement modifié ; les étapes terminées sont indiquées dans l’erreur : "),
                ("Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: ", "Formatage terminé et vérifié : GPT, une partition exFAT. Étapes : "),
                ("Copia USB fallita (", "Échec de la copie USB ("),
                ("Build fallita (", "Échec de la génération ("),
                ("Target USB non disponibile: ", "Cible USB indisponible : "),
                (
                    "Impossibile creare il riepilogo temporaneo: ",
                    "Impossible de créer le résumé temporaire : ",
                ),
                ("Report copia: ", "Rapport de copie : "),
                ("Build fallita per ", "Échec de la génération pour "),
                (
                    "Ultima importazione riuscita: ",
                    "Dernière importation réussie : ",
                ),
                ("Importazione completata: ", "Importation terminée : "),
                ("Controlli completati: ", "Vérifications terminées : "),
                ("Profilo caricato: ", "Profil chargé : "),
                ("Farmaci caricati: ", "Médicaments chargés : "),
                (
                    "Ricerca AIFA in corso per ",
                    "Recherche AIFA en cours pour ",
                ),
                (
                    "Verifica e salvataggio AIFA in corso per ",
                    "Vérification et enregistrement AIFA en cours pour ",
                ),
                (
                    "Ricerca AIFA completata per ",
                    "Recherche AIFA terminée pour ",
                ),
                (
                    "Stato non AIFA salvato per ",
                    "Statut non AIFA enregistré pour ",
                ),
                ("Riferimento AIFA ", "Référence AIFA "),
                ("Build completate: ", "Générations terminées : "),
                ("Immagine pronta e validata: ", "Image prête et vérifiée : "),
                ("Copia USB in corso", "Copie USB en cours"),
                ("Farmaci caricati: ", "Médicaments chargés : "),
                (
                    "Cartella predefinita dei log non disponibile: ",
                    "Dossier de journaux par défaut indisponible : ",
                ),
                (
                    "Impossibile avviare il log nella cartella selezionata: ",
                    "Impossible de démarrer le journal dans le dossier sélectionné : ",
                ),
                (
                    "Impossibile controllare il percorso ",
                    "Impossible de vérifier le chemin ",
                ),
                ("Errore durante ", "Erreur pendant "),
            ] {
                if let Some(suffix) = message.strip_prefix(prefix) {
                    return Cow::Owned(format!("{translated_prefix}{suffix}"));
                }
            }
            Cow::Borrowed(message)
        }
    })
}

fn catalog_or_dynamic_prefix<'a>(
    translated: Option<&'static str>,
    message: &'a str,
    locale: &str,
) -> Cow<'a, str> {
    if let Some(value) = translated {
        return Cow::Borrowed(value);
    }
    let pairs: &[(&str, &str)] = match locale {
        "en" => &[
            ("Ricerca USB fallita: ", "USB device search failed: "),
            (
                "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: ",
                "USB formatting interrupted. The device may be partially modified; completed stages are listed in the error: ",
            ),
            (
                "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: ",
                "Formatting completed and verified: GPT, one exFAT partition. Stages: ",
            ),
        ],
        "de" => &[
            (
                "Ricerca USB fallita: ",
                "Suche nach USB-Geräten fehlgeschlagen: ",
            ),
            (
                "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: ",
                "USB-Formatierung unterbrochen. Das Medium kann teilweise verändert sein; abgeschlossene Schritte stehen in der Fehlermeldung: ",
            ),
            (
                "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: ",
                "Formatierung abgeschlossen und geprüft: GPT, eine exFAT-Partition. Schritte: ",
            ),
        ],
        "es" => &[
            (
                "Ricerca USB fallita: ",
                "Error al buscar dispositivos USB: ",
            ),
            (
                "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: ",
                "Formateo USB interrumpido. El dispositivo puede haberse modificado parcialmente; las etapas completadas se indican en el error: ",
            ),
            (
                "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: ",
                "Formateo completado y verificado: GPT, una partición exFAT. Etapas: ",
            ),
        ],
        "zh-Hans" => &[
            ("Ricerca USB fallita: ", "搜索 USB 设备失败："),
            (
                "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: ",
                "USB 格式化已中断。设备可能已被部分修改；错误详情中列出了已完成的阶段：",
            ),
            (
                "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: ",
                "格式化已完成并通过验证：GPT，单个 exFAT 分区。阶段：",
            ),
        ],
        _ => return Cow::Owned(format!("[{locale}: missing translation] {message}")),
    };
    for (prefix, translated_prefix) in pairs {
        if let Some(detail) = message.strip_prefix(prefix) {
            return Cow::Owned(format!("{translated_prefix}{detail}"));
        }
    }
    Cow::Owned(format!("[{locale}: missing translation] {message}"))
}

pub(crate) fn presented_value(message: &str, public: bool) -> Cow<'_, str> {
    if public {
        display(message)
    } else {
        Cow::Borrowed(message)
    }
}

pub(crate) fn logging_directory(directory: &str) -> String {
    format!(
        "{}{separator}{directory}",
        text("Cartella log"),
        separator = label_separator()
    )
}

pub(crate) fn logging_session_file(path: &str) -> String {
    format!(
        "{}{separator}{path}",
        text("File della sessione"),
        separator = label_separator()
    )
}

pub(crate) fn log_action_error_text(message: &str, language: Language) -> String {
    let _language_scope = LanguageScope::set(language);
    display(message).into_owned()
}

pub(crate) fn about(version: &str) -> String {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => {
            format!("SaniKey {version} · Copyright © 2026 Marco Coppola · Licenza MIT")
        }
        Language::French => {
            format!("SaniKey {version} · Copyright © 2026 Marco Coppola · Licence MIT")
        }
        Language::English => {
            format!("SaniKey {version} · Copyright © 2026 Marco Coppola · MIT License")
        }
        Language::German => {
            format!("SaniKey {version} · Copyright © 2026 Marco Coppola · MIT-Lizenz")
        }
        Language::Spanish => {
            format!("SaniKey {version} · Copyright © 2026 Marco Coppola · Licencia MIT")
        }
        Language::Chinese => {
            format!("SaniKey {version} · 版权所有 © 2026 Marco Coppola · MIT 许可证")
        }
    })
}

fn observation_summary(message: &str) -> Option<String> {
    let tail = message.strip_prefix("Ultima importazione riuscita: ")?;
    let (people, tail) = tail.split_once(" persone · ")?;
    let (series, tail) = tail.split_once(" serie · ")?;
    let (points, warnings) = tail.split_once(" osservazioni · ")?;
    let warnings = warnings.strip_suffix(" avvisi")?;
    Some(format!(
        "Dernière importation réussie : {people} {} · {series} {} · {points} {} · {warnings} {}",
        french_noun(people, "personne", "personnes"),
        french_noun(series, "série", "séries"),
        french_noun(points, "observation", "observations"),
        french_noun(warnings, "avertissement", "avertissements"),
    ))
}

fn completion_summary(message: &str) -> Option<String> {
    let tail = message.strip_prefix("Importazione completata: ")?;
    let tail = tail.strip_suffix('.')?;
    let (people, tail) = tail.split_once(" persone, ")?;
    let (series, tail) = tail.split_once(" serie, ")?;
    let (points, warnings) = tail.split_once(" osservazioni, ")?;
    let warnings = warnings.strip_suffix(" avvisi")?;
    Some(format!(
        "Importation terminée : {people} {}, {series} {}, {points} {}, {warnings} {}.",
        french_noun(people, "personne", "personnes"),
        french_noun(series, "série", "séries"),
        french_noun(points, "observation", "observations"),
        french_noun(warnings, "avertissement", "avertissements"),
    ))
}

fn french_noun<'a>(count: &str, singular: &'a str, plural: &'a str) -> &'a str {
    if count == "1" { singular } else { plural }
}

fn preflight_summary(message: &str) -> Option<String> {
    let tail = message.strip_prefix("Controlli completati: ")?;
    let tail = tail.strip_suffix('.')?;
    let (people, tail) = tail.split_once(" persone, ")?;
    let (documents, groups) = tail.split_once(" documenti, ")?;
    let groups = groups.strip_suffix(" gruppi duplicati")?;
    Some(format!(
        "Vérifications terminées : {people} personnes, {documents} documents, {groups} groupes de doublons."
    ))
}

fn verified_image_summary(message: &str) -> Option<String> {
    let tail = message.strip_prefix("Immagine verificata: ")?;
    let (people, tail) = tail.split_once(" persone · ")?;
    let (files, bytes) = tail.split_once(" file · ")?;
    let bytes = bytes.strip_suffix(" byte")?;
    Some(format!(
        "Image vérifiée : {people} personnes · {files} fichiers · {bytes} octets"
    ))
}

fn usb_copy_report(message: &str) -> Option<String> {
    let tail = message.strip_prefix("Report copia: ")?;
    let (copied, tail) = tail.split_once(" copiati · ")?;
    let (reused, tail) = tail.split_once(" riutilizzati · ")?;
    let (removed, tail) = tail.split_once(" rimossi · ")?;
    let (bytes, target) = tail.split_once(" byte scritti · ")?;
    let target = target.strip_suffix('.')?;
    Some(format!(
        "Rapport de copie : {copied} copiés · {reused} réutilisés · {removed} supprimés · {bytes} octets écrits · cible {target}."
    ))
}

fn french(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "Génération en cours ; l’annulation prendra effet à la fin du traitement de la personne en cours."
        }
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "Enregistrez les brouillons modifiés dans l’onglet Configuration avant de changer de profil."
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "Terminez toutes les générations sélectionnées avant de préparer l’image USB."
        }
        "Finalizzazione build…" => "Finalisation de la génération…",
        "Registrazione log per questa sessione" => "Journalisation de cette session",
        "Apri un profilo prima di salvare la seduta." => {
            "Ouvrez un profil avant d’enregistrer la session."
        }
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "Attendez la fin de l’opération active avant d’enregistrer la session."
        }
        "Esci" => "Quitter",
        "Esci da SaniKey" => "Quitter SaniKey",
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "La session enregistrée n’a pas passé la validation ; les résultats et sélections n’ont pas été restaurés."
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "Le processus d’enregistrement s’est interrompu ; aucun état n’a été déclaré enregistré."
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "Enregistrez ou abandonnez les brouillons dans l’onglet Configuration avant d’enregistrer la session ; le texte non enregistré ne sera pas inclus."
        }
        "Salvataggio privato della seduta in corso…" => {
            "Enregistrement privé de la session en cours…"
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "Session enregistrée de manière privée ; vous pourrez la reprendre au prochain démarrage."
        }
        "Verifica del salvataggio della seduta in corso…" => {
            "Vérification de la session enregistrée…"
        }
        "Conflitti rilevati: {conflicts}" => "Conflits détectés : {conflicts}",
        "Importa/aggiorna osservazioni e rileva conflitti" => {
            "Importer/mettre à jour les observations et détecter les conflits"
        }
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "Importation des observations et détection des conflits…"
        }
        "Strategia di copia USB" => "Stratégie de copie USB",
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "Confirmez l’avertissement et saisissez l’identifiant complet du périphérique."
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "Formatage USB en cours ; les étapes terminées seront indiquées en cas d’erreur…"
        }
        "La guida è disponibile solo in italiano e francese." => {
            "Le guide est disponible uniquement en italien et en français."
        }
        "Ricerca dei dispositivi USB…" => "Recherche de périphériques USB…",
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "Sous Windows, la reprise de la session est désactivée car SaniKey ne vérifie pas les ACL du dossier d’état."
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "Pendant la copie, aucun autre processus ne doit modifier le volume."
        }
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "Pendant la génération, ne modifiez pas le profil, les documents, les fichiers de configuration ni l’image d’arrière-plan ; toute modification détectée entraîne l’abandon du résultat."
        }
        "Ricarica il profilo prima di avviare la build." => {
            "Rechargez le profil avant de lancer la génération."
        }
        "Salva seduta e chiudi" => "Enregistrer la session et quitter",
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "Avec rsync-preferred, rsync est utilisé s’il est disponible et si la vérification réussit ; sinon, la méthode portable est utilisée."
        }
        "Nessun dispositivo USB idoneo trovato." => "Aucun périphérique USB compatible trouvé.",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "Périphériques USB détectés ; vérifiez le numéro de série et la capacité avant de continuer."
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "Enregistrez ou abandonnez les brouillons avant de fermer l’éditeur de configuration."
        }
        "Stato: attiva" => "État : active",
        "Stato: non attiva" => "État : inactive",
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "Je confirme le démarrage d’un nouvel enregistrement et la création d’un nouveau fichier."
        }
        "Avvia una nuova registrazione" => "Démarrer un nouvel enregistrement",
        "Cartella log: {directory_text}" => "Dossier des journaux : {directory_text}",
        "File della sessione: {}" => "Fichier de session : {}",
        "Registra eventi operativi senza testo privato della GUI." => {
            "Enregistre les événements opérationnels sans texte privé de l’interface."
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "Peut enregistrer des données de santé, des chemins et d’autres textes privés affichés dans l’interface."
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "Peut inclure des données privées. La couverture fonctionnelle est progressive et le journal peut comporter des omissions."
        }
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "Sur les systèmes non Unix, l’accès aux journaux dépend des ACL héritées, que l’interface ne vérifie pas."
        }
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "Je confirme vouloir enregistrer des contenus privés pour cette session."
        }
        "Attiva / applica livello" => "Activer / appliquer le niveau",
        "Disattiva" => "Désactiver",
        "Scrittura del log fallita; conferma per chiudere senza aggiornare il file." => {
            "Échec de l’écriture du journal ; confirmez la fermeture sans mettre le fichier à jour."
        }
        "Chiudi senza aggiornare il log" => "Fermer sans mettre le journal à jour",
        "Annulla" => "Annuler",
        "i" => "i",
        "SaniKey" => "SaniKey",
        "Registrazione" => "Journalisation",
        "Cartella log" => "Dossier des journaux",
        "File della sessione" => "Fichier de session",
        "cartella utente non disponibile" => "dossier utilisateur indisponible",
        "Configurazione" => "Configuration",
        "Aiuto" => "Aide",
        "Guida" => "Guide",
        "Elaborazione" => "Traitement",
        "Chiavetta" => "Clé USB",
        "Preflight" => "Contrôle préalable",
        "Preflight obbligatorio" => "Contrôle préalable obligatoire",
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "Effectuez ce contrôle avant de lancer AIFA ou la génération."
        }
        "Profilo" => "Profil",
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "Chargez un profil pour choisir les dossiers et démarrer les opérations."
        }
        "Profilo account" => "Profil de compte",
        "Apri profilo… (Ctrl+O)" => "Ouvrir un profil… (Ctrl+O)",
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "Les choix de cet écran ne modifient pas le fichier de profil."
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "Les chemins relatifs saisis sont résolus depuis le dossier du profil."
        }
        "Controlla preflight e anomalie" => "Vérifier le profil et les anomalies",
        "Persone" => "Personnes",
        "Nessuna persona selezionata: selezionane almeno una." => {
            "Aucune personne sélectionnée : choisissez-en au moins une."
        }
        "Includi questa persona" => "Inclure cette personne",
        "Profilo non caricato." => "Aucun profil chargé.",
        "Export USB Linux" => "Export USB Linux",
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "Attendez la fin de l’opération en cours avant de poursuivre avec l’USB."
        }
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "Terminez les générations sélectionnées avant de préparer une image USB."
        }
        "Immagine verificata: {} persone · {} file · {} byte" => {
            "Image vérifiée : {} personnes · {} fichiers · {} octets"
        }
        "Scegli volume Linux…" => "Choisir un volume Linux…",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "Choisissez et confirmez un volume Linux pour pouvoir copier l’image."
        }
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "Système de fichiers : {} · UUID : {} · espace libre : {} octets"
        }
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "Je confirme que le volume affiché est le bon et j’autorise la mise à jour des fichiers SaniKey à sa racine."
        }
        "Copia, verifica e mostra il risultato" => "Copier, vérifier et afficher le résultat",
        "USB" => "USB",
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "La préparation et la copie USB depuis le bureau sont disponibles sous Linux."
        }
        "Riepilogo preflight" => "Résumé du contrôle préalable",
        "Persone: {} · Documenti: {} · Gruppi duplicati: {}" => {
            "Personnes : {} · Documents : {} · Groupes de doublons : {}"
        }
        "Rivedi i documenti duplicati" => "Examiner les documents en double",
        "Nessun duplicato rilevato." => "Aucun doublon détecté.",
        "{person} · gruppo {}" => "{person} · groupe {}",
        "Riferimenti farmaceutici AIFA" => "Références pharmaceutiques AIFA",
        "FI locale" => "Notice locale",
        "RCP locale" => "RCP local",
        "disponibile" => "disponible",
        "assente" => "absent",
        "Data download" => "Date de téléchargement",
        "non registrata" => "non enregistrée",
        "nessun documento locale" => "aucun document local",
        "farmaci" => "médicaments",
        "Terapia curata" => "Traitement documenté",
        "ruolo non indicato" => "rôle non indiqué",
        "posologia non indicata" => "posologie non indiquée",
        "Istruzioni" => "Instructions",
        "Riferimento registrato" => "Référence enregistrée",
        "dosaggio non indicato" => "dosage non indiqué",
        "forma non indicata" => "forme non indiquée",
        "non indicata" => "non indiquée",
        "non indicato" => "non indiqué",
        "Candidati esatti" => "Candidats exacts",
        "Candidati da rivedere" => "Candidats à examiner",
        "Principi attivi" => "Principes actifs",
        "principio attivo" => "principe actif",
        "forma" => "forme",
        "dosaggio" => "dosage",
        "Forma" => "Forme",
        "Dosaggio" => "Dosage",
        "Titolare" => "Titulaire",
        "Vie" => "Voies",
        "Confezioni" => "Conditionnements",
        "Identificativo AIFA" => "Identifiant AIFA",
        "Campi da verificare" => "Champs à vérifier",
        "Dati locali del medicinale" => "Données locales du médicament",
        "Identificativo locale" => "Identifiant local",
        "Principio attivo" => "Principe actif",
        "Licenza del programma" => "Licence du logiciel",
        "Impostazioni salvate" => "Paramètres enregistrés",
        "Modifiche non salvate" => "Modifications non enregistrées",
        "Seleziona un profilo prima di importare le osservazioni." => {
            "Sélectionnez un profil avant d’importer les observations."
        }
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "Comparez les données locales à celles du candidat AIFA ; vérifiez les différences avant de confirmer."
        }
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "Si la notice ou le RCP ne sont pas disponibles, confirmez à nouveau le candidat plus tard."
        }
        "ATC" => "ATC",
        "Stato registrato: non applicabile ad AIFA." => {
            "Statut enregistré : non référencé par l’AIFA."
        }
        "Ricerca manuale" => "Recherche manuelle",
        "Cerca nome e principio attivo" => "Rechercher le nom et le principe actif",
        "Cerca testo" => "Rechercher le texte",
        "Nessun candidato da confermare." => "Aucun candidat à confirmer.",
        "Conferma candidato e verifica FI/RCP" => "Confirmer le candidat et vérifier la notice/RCP",
        "Conferma stato non AIFA" => "Confirmer le statut non AIFA",
        "Risultato importazione osservazioni" => "Résultat de l’importation des observations",
        "{} persone · {} serie · {} osservazioni · {} avvisi" => {
            "{} personnes · {} séries · {} observations · {} avertissements"
        }
        "Build completate: {}" => "Générations terminées : {}",
        "Worker ancora attivo" => "Opération toujours en cours",
        "Continua ad attendere" => "Continuer à attendre",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "Journalisation interrompue ou incomplète ; vérifiez le fichier journal."
        }
        "Importazione delle osservazioni selezionate…" => {
            "Importation des observations sélectionnées…"
        }
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "Vérification de la confidentialité, des métadonnées, des documents et des doublons…"
        }
        "Seleziona almeno una persona prima di avviare la build." => {
            "Sélectionnez au moins une personne avant de lancer la génération."
        }
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "Sélectionnez au moins une personne avant d’importer les observations."
        }
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "Sélectionnez au moins une personne avant d’examiner les médicaments AIFA."
        }
        "Inserisci un testo per la ricerca manuale AIFA." => {
            "Saisissez un texte pour la recherche manuelle AIFA."
        }
        "Inserisci il testo per la ricerca manuale." => {
            "Saisissez le texte pour la recherche manuelle."
        }
        "Caricamento dei farmaci e dei riferimenti AIFA…" => {
            "Chargement des médicaments et des références AIFA…"
        }
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "Préparation et vérification de l’image USB multipersonne…"
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "Lecture du système de fichiers et de l’espace libre du volume…"
        }
        "La strategia di copia USB configurata non è valida." => {
            "La stratégie de copie USB configurée n’est pas valide."
        }
        "Conferma esplicitamente la destinazione prima della copia." => {
            "Confirmez explicitement la destination avant la copie."
        }
        "Copia USB in corso; verifica finale in attesa…" => {
            "Copie USB en cours ; vérification finale en attente…"
        }
        "Copia completata e immagine USB validata sul volume." => {
            "Copie terminée et image USB vérifiée sur le volume."
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "Copie annulée ; la cible peut être partielle et sera réalignée en répétant la copie."
        }
        "Build avviata…" => "Génération démarrée…",
        "Aprire un profilo account per iniziare" => "Ouvrez un profil de compte pour commencer",
        "Build completata." => "Génération terminée.",
        "Build annullata al punto sicuro." => "Génération annulée au point sûr.",
        "Evento terminale inatteso." => "Événement terminal inattendu.",
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "Opération interrompue sans résultat ; vérifiez les artefacts et relancez la génération incrémentale."
        }
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "Attendez la fin de l’opération avant de démarrer une nouvelle session."
        }
        "Annullamento richiesto; attendo il punto sicuro." => {
            "Annulation demandée ; attente du prochain point sûr."
        }
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "Fermeture autorisée sans mise à jour complète du journal."
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "Fermeture forcée ; l’opération active peut ne pas avoir terminé ses artefacts."
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "Fermeture en attente : annulation demandée au processus ; attendez la fin de l’opération."
        }
        "Il worker non ha terminato entro 10 secondi. Se chiudi ora, la sessione di log sarà marcata come incompleta." => {
            "Le processus n’a pas terminé dans les 10 secondes. Si vous fermez maintenant, la session de journalisation sera marquée comme incomplète."
        }
        "Il worker non ha terminato entro 10 secondi. La registrazione log non è attiva; puoi attendere o chiudere comunque." => {
            "Le processus n’a pas terminé dans les 10 secondes. La journalisation est inactive ; vous pouvez attendre ou fermer quand même."
        }
        "Il worker desktop si è interrotto in modo inatteso." => {
            "Le processus du bureau s’est interrompu de manière inattendue."
        }
        "Cartella predefinita dei log non disponibile su questo sistema." => {
            "Le dossier de journaux par défaut n’est pas disponible sur ce système."
        }
        "Impossibile scrivere nel log l'esito di chiusura. La registrazione resta incompleta; conferma di nuovo per chiudere senza aggiornare il file." => {
            "Impossible d’écrire le résultat de la fermeture dans le journal. La journalisation reste incomplète ; confirmez à nouveau pour fermer sans mettre le fichier à jour."
        }
        "Chiusura forzata con worker attivo: la sessione di registrazione è incompleta." => {
            "Fermeture forcée avec un processus actif : la session de journalisation est incomplète."
        }
        "Impossibile completare il file di log; la registrazione potrebbe essere incompleta." => {
            "Impossible de terminer le fichier journal ; la journalisation peut être incomplète."
        }
        "Chiusura con worker attivo: la sessione di registrazione è incompleta." => {
            "Fermeture avec un processus actif : la session de journalisation est incomplète."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "Enregistrez ou annulez les brouillons modifiés dans l’onglet Configuration avant de fermer."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "Enregistrez ou annulez les brouillons modifiés dans l’onglet Configuration avant de changer de profil."
        }
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "Enregistrez les autres brouillons avant de recharger le profil."
        }
        "Attendi la fine dell'operazione in corso." => "Attendez la fin de l’opération en cours.",
        "Conferma il volume selezionato prima di avviare la copia." => {
            "Confirmez le volume sélectionné avant de lancer la copie."
        }
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "L’importation des observations a réussi ; la génération suivante a détecté une erreur distincte. Consultez les détails dans l’onglet Génération."
        }
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "Importez ou actualisez les observations avant la génération ; les métadonnées curées restent inchangées."
        }
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "Les recherches en ligne s’exécutent en arrière-plan. La référence est enregistrée uniquement après confirmation et vérification de la notice et du RCP."
        }
        "Guida all'uso" => "Guide d’utilisation",
        "Guida completa" => "Guide complète",
        "Apri la guida completa" => "Ouvrir le guide complet",
        "Apri la guida" => "Ouvrir le guide",
        "Informazioni" => "À propos",
        "Licenza del carattere incorporato" => "Licence de la police intégrée",
        "Visualizza riepilogo in sola lettura" => "Afficher le résumé en lecture seule",
        "Scegli programma…" => "Choisir un programme…",
        "Importa/aggiorna osservazioni" => "Importer/actualiser les observations",
        "AIFA" => "AIFA",
        "Build" => "Génération",
        "Annulla dopo la persona corrente" => "Annuler après la personne en cours",
        "Completa un preflight prima di importare le osservazioni." => {
            "Effectuez un contrôle préalable avant d’importer les observations."
        }
        "Seleziona almeno una persona prima di importare." => {
            "Sélectionnez au moins une personne avant l’importation."
        }
        "Importazione non disponibile." => "Importation indisponible.",
        "Completa un preflight prima della revisione AIFA." => {
            "Effectuez un contrôle préalable avant l’examen AIFA."
        }
        "Revisione AIFA già disponibile." => "L’examen AIFA est déjà disponible.",
        "Completa un preflight prima della build." => {
            "Effectuez un contrôle préalable avant la génération."
        }
        "Build non disponibile." => "Génération indisponible.",
        "Report copia: {} copiati · {} riutilizzati · {} rimossi · {} byte scritti · target validato." => {
            "Rapport de copie : {} copiés · {} réutilisés · {} supprimés · {} octets écrits · cible vérifiée."
        }
        "{name}: {count} documenti esaminati" => "{name} : {count} documents examinés",
        "Documenti" => "Documents",
        "Cartella contenente i documenti originali della persona. Gli originali non vengono modificati dalla build." => {
            "Dossier contenant les documents originaux de la personne. La génération ne modifie pas les originaux."
        }
        "Metadati" => "Métadonnées",
        "Cartella privata con i metadati e le osservazioni della persona." => {
            "Dossier privé contenant les métadonnées et les observations de la personne."
        }
        "Destinazione build" => "Dossier de génération",
        "Cartella in cui SaniKey scrive i risultati della build della persona." => {
            "Dossier dans lequel SaniKey écrit les résultats de génération de la personne."
        }
        "Scegli una cartella oppure inseriscine il percorso." => {
            "Choisissez un dossier ou saisissez son chemin."
        }
        "Scegli…" => "Choisir…",
        "Percorso immagine:" => "Chemin de l’image :",
        "Volume selezionato:" => "Volume sélectionné :",
        "Radice di export:" => "Racine d’export :",
        "Mount del volume:" => "Point de montage du volume :",
        "Nuova sessione" => "Nouvelle session",
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "Les choix et résultats de la session seront réinitialisés. Les fichiers enregistrés ne seront pas supprimés ; les brouillons non enregistrés seront perdus."
        }
        "Conferma nuova sessione" => "Confirmer la nouvelle session",
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "Fichier temporaire de session, affiché en lecture seule."
        }
        "Colori e caratteri sono in anteprima; salva per conservare le modifiche e applicare la lingua." => {
            "Les couleurs et les polices sont prévisualisées ; enregistrez pour conserver les modifications et appliquer la langue."
        }
        "Persona per dizionari e regole" => "Personne pour les dictionnaires et les règles",
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "Les chemins ou la sélection de session ont changé. Enregistrez ou annulez les brouillons avant d’actualiser le contexte."
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "Le profil ou le dictionnaire a changé à l’extérieur. Enregistrez les brouillons et rechargez le contexte avant d’appliquer d’autres modifications."
        }
        "Ricarica profilo e contesto" => "Recharger le profil et le contexte",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "Fichier TOML des comptes. Les chemins relatifs sont résolus depuis le dossier du profil."
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "Pour lancer le contrôle préalable, chargez d’abord un profil dans l’onglet Profil."
        }
        "Seleziona almeno una persona per avviare il preflight." => {
            "Sélectionnez au moins une personne pour lancer le contrôle préalable."
        }
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "Complétez tous les chemins des personnes sélectionnées avant le contrôle préalable."
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "Le contrôle préalable est déjà disponible ci-dessous ; modifiez la sélection ou relancez-le."
        }
        "Modifica selezione" => "Modifier la sélection",
        "Rifai preflight" => "Relancer le contrôle préalable",
        "Rivedi riferimenti AIFA" => "Examiner les références AIFA",
        "Avvia build incrementale" => "Lancer la génération incrémentale",
        "Prepara e valida immagine USB" => "Préparer et vérifier l’image USB",
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "La copie remplace les fichiers SaniKey à la racine du volume et supprime les artefacts SaniKey obsolètes. Les autres fichiers du volume restent intacts."
        }
        "Osservazioni" => "Observations",
        "Rileva conflitti osservazioni" => "Détecter les conflits d’observations",
        "Controllo dei conflitti tra osservazioni…" => "Contrôle des conflits d’observations…",
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Les points sélectionnés seront exclus des séries d’observations de la génération. Les versions originales restent inchangées ; la même mesure peut apparaître dans d’autres points dérivés, dans les documents originaux et dans les rapports d’extraction."
        }
        "Escludi il punto {id}" => "Exclure le point {id}",
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "Points exclus des séries d’observations : {count}. La même mesure peut apparaître dans d’autres points dérivés, dans les documents originaux et dans les rapports d’extraction."
        }
        "Configurazione della GUI" => "Configuration de l’interface",
        "Editor iniziale" => "Éditeur au démarrage",
        "Guidato" => "Guidé",
        "TOML avanzato" => "TOML avancé",
        "Esterno" => "Externe",
        "Programma editor esterno (senza argomenti)" => {
            "Programme d’édition externe (sans arguments)"
        }
        "Indica il programma per usare l'editor esterno." => {
            "Indiquez le programme à utiliser comme éditeur externe."
        }
        "Salva impostazioni GUI" => "Enregistrer les paramètres de l’interface",
        "Scarta le modifiche non salvate alle impostazioni GUI." => {
            "Annuler les modifications non enregistrées des paramètres de l’interface."
        }
        "Ricarica impostazioni salvate" => "Recharger les paramètres enregistrés",
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "Choisissez un fichier de comptes dans l’onglet Profil pour commencer à modifier la configuration."
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "Pour créer ou modifier le fichier des profils, utilisez l’onglet Configuration."
        }
        "Predefinito" => "Par défaut",
        "Lingua dell'interfaccia" => "Langue de l’interface",
        "Sfondo schermate" => "Arrière-plan des écrans",
        "Sfondo campi" => "Arrière-plan des champs",
        "Testo" => "Texte",
        "Colore principale" => "Couleur principale",
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "Le contraste entre le texte et l’arrière-plan est faible ; le texte peut être difficile à lire."
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => {
            "Le contraste entre le texte et l’arrière-plan des champs est faible."
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "La couleur principale contraste peu avec l’arrière-plan ; les titres et les liens peuvent être difficiles à lire."
        }
        "Dimensione carattere interfaccia" => "Taille de la police de l’interface",
        "Dimensione carattere editor" => "Taille de la police de l’éditeur",
        "Il carattere selezionato non è leggibile. Scegline un altro o ripristina quello predefinito." => {
            "La police sélectionnée n’est pas lisible. Choisissez-en une autre ou rétablissez la police par défaut."
        }
        "Carattere interfaccia" => "Police de l’interface",
        "Programmi installati" => "Programmes installés",
        "Scegli un programma" => "Choisir un programme",
        "Impossibile salvare le impostazioni personali: {error}" => {
            "Impossible d’enregistrer les paramètres personnels : {error}"
        }
        "Impossibile ricaricare le impostazioni personali: {error}" => {
            "Impossible de recharger les paramètres personnels : {error}"
        }
        "Importazione completata: {} persone, {} serie, {} osservazioni, {} avvisi." => {
            "Importation terminée : {} personnes, {} séries, {} observations, {} avertissements."
        }
        "Ultima importazione riuscita: {} persone · {} serie · {} osservazioni · {} avvisi" => {
            "Dernière importation réussie : {} personnes · {} séries · {} observations · {} avertissements"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Language, LanguageScope, ProgressLabel, aifa_candidate_label, aifa_category_label,
        aifa_labeled_value, aifa_mismatch_summary, aifa_optional_value, aifa_person_heading,
        aifa_therapy, display, french, log_action_error_text, logging_directory,
        logging_session_file, presented_value, progress_status, text,
    };

    pub(super) fn static_presented_texts(source: &str) -> Vec<String> {
        let mut texts = Vec::new();
        let mut search_from = 0;
        while let Some(relative_start) = source[search_from..].find("presented!(") {
            let start = search_from + relative_start + "presented!(".len();
            let bytes = source.as_bytes();
            let mut cursor = start;
            let mut depth = 1_i32;
            let mut in_string = false;
            let mut escaped = false;
            while cursor < bytes.len() && depth > 0 {
                let byte = bytes[cursor];
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if byte == b'\\' {
                        escaped = true;
                    } else if byte == b'"' {
                        in_string = false;
                    }
                } else {
                    match byte {
                        b'"' => in_string = true,
                        b'(' | b'[' | b'{' => depth += 1,
                        b')' | b']' | b'}' => depth -= 1,
                        _ => {}
                    }
                }
                cursor += 1;
            }
            let body = &source[start..cursor - 1];
            if let Some(value) = top_level_arguments(body).get(3)
                && let Some(literal) = static_value_literal(value)
            {
                texts.push(literal);
            }
            search_from = cursor;
        }
        texts
    }

    pub(super) fn static_call_texts(source: &str, function: &str) -> Vec<String> {
        let mut texts = Vec::new();
        let mut search_from = 0;
        while let Some(relative_start) = source[search_from..].find(function) {
            let start = search_from + relative_start + function.len();
            let bytes = source.as_bytes();
            let mut cursor = start;
            let mut depth = 1_i32;
            let mut in_string = false;
            let mut escaped = false;
            while cursor < bytes.len() && depth > 0 {
                let byte = bytes[cursor];
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if byte == b'\\' {
                        escaped = true;
                    } else if byte == b'"' {
                        in_string = false;
                    }
                } else {
                    match byte {
                        b'"' => in_string = true,
                        b'(' | b'[' | b'{' => depth += 1,
                        b')' | b']' | b'}' => depth -= 1,
                        _ => {}
                    }
                }
                cursor += 1;
            }
            if let Some(literal) = static_value_literal(&source[start..cursor - 1]) {
                texts.push(literal);
            }
            search_from = cursor;
        }
        texts
    }

    fn top_level_arguments(source: &str) -> Vec<&str> {
        let bytes = source.as_bytes();
        let mut arguments = Vec::new();
        let mut start = 0;
        let mut cursor = 0;
        let mut depth = 0_i32;
        let mut in_string = false;
        let mut escaped = false;
        while cursor < bytes.len() {
            let byte = bytes[cursor];
            if in_string {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    in_string = false;
                }
            } else {
                match byte {
                    b'"' => in_string = true,
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth -= 1,
                    b',' if depth == 0 => {
                        arguments.push(source[start..cursor].trim());
                        start = cursor + 1;
                    }
                    _ => {}
                }
            }
            cursor += 1;
        }
        arguments.push(source[start..].trim());
        arguments
    }

    fn static_value_literal(value: &str) -> Option<String> {
        let source = if let Some(format) = value.strip_prefix("format!(") {
            format
        } else {
            value
        };
        let start = source.find('"')?;
        let mut cursor = start + 1;
        let mut escaped = false;
        while cursor < source.len() {
            let byte = source.as_bytes()[cursor];
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                return serde_json::from_str(&source[start..=cursor]).ok();
            }
            cursor += 1;
        }
        None
    }

    #[test]
    fn translates_main_interface_text_and_restores_language_scope() {
        let _scope = LanguageScope::set(Language::French);
        assert_eq!(text("Profil"), "Profil");
        assert_eq!(text("Persone"), "Personnes");
        assert_eq!(presented_value("Profilo", false), "Profilo");
        assert_eq!(presented_value("Profilo", true), "Profil");
        assert_eq!(
            display("Caricamento metadati AIFA fallito: dettaglio privato"),
            "Échec du chargement des métadonnées AIFA : dettaglio privato"
        );
        assert_eq!(
            display("Aprire un profilo account per iniziare"),
            "Ouvrez un profil de compte pour commencer"
        );
        assert_eq!(
            display(
                "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento."
            ),
            "Fermeture en attente : annulation demandée au processus ; attendez la fin de l’opération."
        );
        assert_eq!(
            text(
                "Il carattere selezionato non è leggibile. Scegline un altro o ripristina quello predefinito."
            ),
            "La police sélectionnée n’est pas lisible. Choisissez-en une autre ou rétablissez la police par défaut."
        );
        assert_eq!(
            display(
                "Ultima importazione riuscita: 1 persone · 2 serie · 3 osservazioni · 0 avvisi"
            ),
            "Dernière importation réussie : 1 personne · 2 séries · 3 observations · 0 avertissements"
        );
        assert_eq!(
            display("Importazione completata: 1 persone, 2 serie, 3 osservazioni, 0 avvisi."),
            "Importation terminée : 1 personne, 2 séries, 3 observations, 0 avertissements."
        );
        assert_eq!(
            display("Build fallita (configuration): Persona {private} : Erreur détaillée"),
            "Échec de la génération (configuration) : Persona {private} : Erreur détaillée"
        );
    }

    #[test]
    fn logging_labels_and_dynamic_errors_localize_without_rewriting_values() {
        let _scope = LanguageScope::set(Language::French);
        let private_path = "/private/{synthetic}/sanikey.log";
        assert_eq!(
            logging_directory(private_path),
            "Dossier des journaux : /private/{synthetic}/sanikey.log"
        );
        assert_eq!(
            logging_session_file(private_path),
            "Fichier de session : /private/{synthetic}/sanikey.log"
        );
        assert_eq!(
            log_action_error_text(
                "Impossibile avviare il log nella cartella selezionata: ERRORE-SINTETICO-PRIVATE",
                Language::French,
            ),
            "Impossible de démarrer le journal dans le dossier sélectionné : ERRORE-SINTETICO-PRIVATE"
        );
        assert_eq!(
            log_action_error_text(
                "Cartella predefinita dei log non disponibile: ERRORE-SINTETICO-PRIVATE",
                Language::French,
            ),
            "Dossier de journaux par défaut indisponible : ERRORE-SINTETICO-PRIVATE"
        );
        assert_eq!(
            log_action_error_text(
                "Cartella predefinita dei log non disponibile su questo sistema.",
                Language::French,
            ),
            "Le dossier de journaux par défaut n’est pas disponible sur ce système."
        );
        assert_eq!(
            display(
                "Il worker non ha terminato entro 10 secondi. Se chiudi ora, la sessione di log sarà marcata come incompleta."
            ),
            "Le processus n’a pas terminé dans les 10 secondes. Si vous fermez maintenant, la session de journalisation sera marquée comme incomplète."
        );
        for italian in [
            "Il worker desktop si è interrotto in modo inatteso.",
            "Impossibile scrivere nel log l'esito di chiusura. La registrazione resta incompleta; conferma di nuovo per chiudere senza aggiornare il file.",
            "Chiusura forzata con worker attivo: la sessione di registrazione è incompleta.",
            "Impossibile completare il file di log; la registrazione potrebbe essere incompleta.",
            "Chiusura con worker attivo: la sessione di registrazione è incompleta.",
            "Scrittura del log fallita; conferma per chiudere senza aggiornare il file.",
            "Registrazione interrotta o incompleta; verifica il file di log.",
        ] {
            assert!(french(italian).is_some(), "traduzione mancante: {italian}");
        }
    }

    #[test]
    fn aifa_templates_localize_labels_and_preserve_private_values_in_french() {
        let _scope = LanguageScope::set(Language::French);
        let schedule = vec!["SCHEDULE/RAW".to_owned()];

        assert_eq!(
            aifa_person_heading("PERSON/RAW", "ID/RAW", 2),
            "PERSON/RAW (ID/RAW) · 2 médicaments"
        );
        assert_eq!(
            aifa_therapy(Some("ROLE/RAW"), None, &schedule),
            "Traitement documenté : ROLE/RAW · posologie non indiquée · SCHEDULE/RAW"
        );
        assert_eq!(
            aifa_labeled_value("Istruzioni", "INSTRUCTION/RAW"),
            "Instructions : INSTRUCTION/RAW"
        );
        assert_eq!(
            aifa_labeled_value("Riferimento registrato", "AIFA SIS/RAW"),
            "Référence enregistrée : AIFA SIS/RAW"
        );
        assert_eq!(
            aifa_labeled_value("Identificativo AIFA", "MEDICATION-ID/RAW"),
            "Identifiant AIFA : MEDICATION-ID/RAW"
        );
        assert_eq!(
            aifa_candidate_label("CANDIDATE/RAW", None, Some("FORM/RAW")),
            "CANDIDATE/RAW · dosage non indiqué · FORM/RAW"
        );
        assert_eq!(aifa_category_label(true), "Candidats exacts");
        assert_eq!(aifa_category_label(false), "Candidats à examiner");
        assert_eq!(
            aifa_optional_value("Principi attivi", Some("INGREDIENT/RAW"), "non indicato"),
            "Principes actifs : INGREDIENT/RAW"
        );
        assert_eq!(
            aifa_optional_value("Forma", None, "non indicata"),
            "Forme : non indiquée"
        );
    }

    #[test]
    fn aifa_local_document_status_distinguishes_files_and_unknown_dates() {
        use super::aifa_local_documents;
        let _scope = LanguageScope::set(Language::French);
        assert_eq!(
            aifa_local_documents(true, false, Some("DATE-SYNTHETIC")),
            [
                "Notice locale : disponible · RCP local : absent".to_owned(),
                "Date de téléchargement : DATE-SYNTHETIC".to_owned(),
            ]
        );
        assert_eq!(
            aifa_local_documents(true, true, None)[1],
            "Date de téléchargement : non enregistrée"
        );
        assert_eq!(
            aifa_local_documents(false, false, None)[1],
            "Date de téléchargement : aucun document local"
        );
    }

    #[test]
    fn aifa_download_index_date_overrides_stale_metadata_date() {
        use super::aifa_download_date;
        assert_eq!(
            aifa_download_date(Some("INDEX-DATE"), Some("STALE-METADATA-DATE")),
            Some("INDEX-DATE".to_owned())
        );
        assert_eq!(
            aifa_download_date(None, Some("METADATA-DATE")),
            Some("METADATA-DATE".to_owned())
        );
    }

    #[test]
    fn aifa_templates_keep_italian_labels_and_private_values_unchanged() {
        let _scope = LanguageScope::set(Language::Italian);
        let schedule = vec!["SCHEDULE/RAW".to_owned()];

        assert_eq!(
            aifa_person_heading("PERSON/RAW", "ID/RAW", 2),
            "PERSON/RAW (ID/RAW) · 2 farmaci"
        );
        assert_eq!(
            aifa_therapy(Some("ROLE/RAW"), None, &schedule),
            "Terapia curata: ROLE/RAW · posologia non indicata · SCHEDULE/RAW"
        );
        assert_eq!(
            aifa_candidate_label("CANDIDATE/RAW", None, Some("FORM/RAW")),
            "CANDIDATE/RAW · dosaggio non indicato · FORM/RAW"
        );
        assert_eq!(aifa_category_label(true), "Candidati esatti");
        assert_eq!(
            aifa_labeled_value("Istruzioni", "INSTRUCTION/RAW"),
            "Istruzioni: INSTRUCTION/RAW"
        );
        assert_eq!(
            aifa_labeled_value("Identificativo AIFA", "MEDICATION-ID/RAW"),
            "Identificativo AIFA: MEDICATION-ID/RAW"
        );
    }

    #[test]
    fn aifa_mismatch_rendering_localizes_only_controlled_values_in_both_languages() {
        let mismatches = vec![
            "principio attivo".to_owned(),
            "forma".to_owned(),
            "opaque {arbitrary} value".to_owned(),
        ];

        let _scope = LanguageScope::set(Language::French);
        let french_summary = aifa_mismatch_summary(&mismatches);
        assert_eq!(
            aifa_labeled_value("Campi da verificare", &french_summary),
            "Champs à vérifier : principe actif, forme, opaque {arbitrary} value"
        );
        drop(_scope);

        let _scope = LanguageScope::set(Language::Italian);
        let italian_summary = aifa_mismatch_summary(&mismatches);
        assert_eq!(
            aifa_labeled_value("Campi da verificare", &italian_summary),
            "Campi da verificare: principio attivo, forma, opaque {arbitrary} value"
        );
    }

    #[test]
    fn progress_status_localizes_each_phase_and_keeps_counts_separate() {
        assert_eq!(
            progress_status(Language::Italian, ProgressLabel::Preparing, 2, Some(7)),
            "Preflight: 2 unità esaminate su 7 individuate (stima)."
        );
        assert_eq!(
            progress_status(Language::French, ProgressLabel::Preparing, 2, Some(7)),
            "Contrôle préalable : 2 unités examinées sur 7 identifiées (estimation)."
        );
        assert_eq!(
            progress_status(Language::French, ProgressLabel::Processing, 3, Some(5)),
            "Progression : 3/5"
        );
        assert_eq!(
            progress_status(Language::French, ProgressLabel::Processing, 3, None),
            "Progression : 3"
        );
        assert_eq!(
            progress_status(Language::French, ProgressLabel::Finalizing, 0, None),
            "Finalisation de la génération…"
        );
    }

    #[test]
    fn usb_detection_and_formatting_errors_localize_and_keep_details() {
        for (language, expected) in [
            (
                Language::French,
                "Échec de la recherche des périphériques USB : synthetic search error",
            ),
            (
                Language::English,
                "USB device search failed: synthetic search error",
            ),
            (
                Language::German,
                "Suche nach USB-Geräten fehlgeschlagen: synthetic search error",
            ),
            (
                Language::Spanish,
                "Error al buscar dispositivos USB: synthetic search error",
            ),
            (
                Language::Chinese,
                "搜索 USB 设备失败：synthetic search error",
            ),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(
                display("Ricerca USB fallita: synthetic search error"),
                expected
            );
            assert!(
                !display("Nessun dispositivo USB idoneo trovato.").contains("missing translation")
            );
        }
        for (language, expected) in [
            (
                Language::French,
                "Formatage USB interrompu. Le support peut avoir été partiellement modifié ; les étapes terminées sont indiquées dans l’erreur : synthetic phase error",
            ),
            (
                Language::English,
                "USB formatting interrupted. The device may be partially modified; completed stages are listed in the error: synthetic phase error",
            ),
            (
                Language::German,
                "USB-Formatierung unterbrochen. Das Medium kann teilweise verändert sein; abgeschlossene Schritte stehen in der Fehlermeldung: synthetic phase error",
            ),
            (
                Language::Spanish,
                "Formateo USB interrumpido. El dispositivo puede haberse modificado parcialmente; las etapas completadas se indican en el error: synthetic phase error",
            ),
            (
                Language::Chinese,
                "USB 格式化已中断。设备可能已被部分修改；错误详情中列出了已完成的阶段：synthetic phase error",
            ),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(
                display(
                    "Formattazione USB interrotta. Il supporto può essere parzialmente modificato; le fasi già completate sono riportate nell'errore: synthetic phase error"
                ),
                expected
            );
        }
    }

    #[test]
    fn windows_resume_disabled_explains_unverified_state_directory_acls() {
        let source = "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey.";
        for (language, expected) in [
            (Language::Italian, source),
            (
                Language::French,
                "Sous Windows, la reprise de la session est désactivée car SaniKey ne vérifie pas les ACL du dossier d’état.",
            ),
            (
                Language::English,
                "On Windows, session resume is disabled because SaniKey does not verify the ACLs of the state directory.",
            ),
            (
                Language::German,
                "Unter Windows ist das Fortsetzen der Sitzung deaktiviert, da SaniKey die ACLs des Statusverzeichnisses nicht überprüft.",
            ),
            (
                Language::Spanish,
                "En Windows, la reanudación de la sesión está deshabilitada porque SaniKey no verifica las ACL del directorio de estado.",
            ),
            (
                Language::Chinese,
                "在 Windows 上，因 SaniKey 不会验证状态目录的 ACL，会话恢复功能已禁用。",
            ),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(display(source), expected);
        }
    }

    #[test]
    fn usb_copy_cooperative_access_warning_is_localized() {
        let source = "Durante la copia, nessun altro processo deve modificare il volume.";
        for (language, expected) in [
            (Language::Italian, source),
            (
                Language::French,
                "Pendant la copie, aucun autre processus ne doit modifier le volume.",
            ),
            (
                Language::English,
                "While copying, no other process must modify the volume.",
            ),
            (
                Language::German,
                "Während des Kopiervorgangs darf kein anderer Prozess das Volume verändern.",
            ),
            (
                Language::Spanish,
                "Durante la copia, ningún otro proceso debe modificar el volumen.",
            ),
            (Language::Chinese, "复制期间，其他进程不得修改该卷。"),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(display(source), expected);
        }
    }

    #[test]
    fn build_cooperative_access_warning_is_localized() {
        let source = "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato.";
        for (language, expected) in [
            (Language::Italian, source),
            (
                Language::French,
                "Pendant la génération, ne modifiez pas le profil, les documents, les fichiers de configuration ni l’image d’arrière-plan ; toute modification détectée entraîne l’abandon du résultat.",
            ),
            (
                Language::English,
                "During the build, do not modify the profile, documents, configuration files, or background image; detected changes cause the result to be discarded.",
            ),
            (
                Language::German,
                "Ändern Sie während des Builds weder das Profil noch Dokumente, Konfigurationsdateien oder das Hintergrundbild; erkannte Änderungen führen dazu, dass das Ergebnis verworfen wird.",
            ),
            (
                Language::Spanish,
                "Durante la compilación, no modifique el perfil, los documentos, los archivos de configuración ni la imagen de fondo; los cambios detectados hacen que se descarte el resultado.",
            ),
            (
                Language::Chinese,
                "构建期间请勿修改配置文件、文档、参数文件或背景图像；检测到更改时，构建结果将被丢弃。",
            ),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(display(source), expected);
        }
    }

    #[test]
    fn profile_reload_build_error_is_localized_in_every_catalog() {
        let source = "Ricarica il profilo prima di avviare la build.";
        for (language, expected) in [
            (Language::Italian, source),
            (
                Language::French,
                "Rechargez le profil avant de lancer la génération.",
            ),
            (
                Language::English,
                "Reload the profile before starting the build.",
            ),
            (
                Language::German,
                "Laden Sie das Profil neu, bevor Sie den Build starten.",
            ),
            (
                Language::Spanish,
                "Vuelva a cargar el perfil antes de iniciar la compilación.",
            ),
            (Language::Chinese, "开始构建前请重新加载配置文件。"),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(display(source), expected);
        }
    }

    #[test]
    fn linux_root_copy_method_note_is_localized() {
        let source = "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile.";
        for (language, expected) in [
            (Language::Italian, source),
            (
                Language::French,
                "Avec rsync-preferred, rsync est utilisé s’il est disponible et si la vérification réussit ; sinon, la méthode portable est utilisée.",
            ),
            (
                Language::English,
                "With rsync-preferred, rsync is used when available and verification succeeds; otherwise, the portable method is used.",
            ),
            (
                Language::German,
                "Bei rsync-preferred wird rsync verwendet, wenn es verfügbar ist und die Prüfung erfolgreich ist; andernfalls wird die portable Methode verwendet.",
            ),
            (
                Language::Spanish,
                "Con rsync-preferred se usa rsync si está disponible y la verificación tiene éxito; en caso contrario, se usa el método portátil.",
            ),
            (
                Language::Chinese,
                "选择 rsync-preferred 时，如果 rsync 可用且验证成功，则使用 rsync；否则使用便携式方法。",
            ),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(display(source), expected);
        }
    }

    #[test]
    fn structured_messages_keep_dynamic_values_opaque_and_preflight_templates_localized() {
        let value = "synthetic {catalog_key}";
        let message = super::localized_message(
            "test.opaque",
            "Dettaglio: {value}",
            "Détail : {value}",
            [("value", value.to_owned())],
        );
        assert_eq!(
            super::render_message(&message, Language::Italian),
            "Dettaglio: synthetic {catalog_key}"
        );
        assert_eq!(
            super::render_message(&message, Language::French),
            "Détail : synthetic {catalog_key}"
        );
        assert_eq!(
            super::completed_builds_summary(Language::French, "Persona {private}"),
            "Générations terminées : Persona {private}"
        );
    }

    #[test]
    fn new_languages_render_catalogs_and_report_missing_dynamic_text() {
        for (language, expected, marker) in [
            (Language::English, "Save", "[en: missing translation]"),
            (Language::German, "Speichern", "[de: missing translation]"),
            (Language::Spanish, "Guardar", "[es: missing translation]"),
            (Language::Chinese, "保存", "[zh-Hans: missing translation]"),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(text("Salva"), expected);
            assert_eq!(
                display("__UNKNOWN_DYNAMIC_FIXTURE__"),
                format!("{marker} __UNKNOWN_DYNAMIC_FIXTURE__")
            );
        }
    }

    #[test]
    fn localized_operation_messages_have_exact_language_templates() {
        let message = super::localized_message(
            "test.catalog.complete",
            "Conflitti rilevati: {conflicts}",
            "Conflits détectés : {conflicts}",
            [("conflicts", "3".to_owned())],
        );
        assert_eq!(
            super::render_message(&message, Language::English),
            "Conflicts found: 3"
        );
        assert_eq!(
            super::render_message(&message, Language::German),
            "Erkannte Konflikte: 3"
        );
        assert_eq!(
            super::render_message(&message, Language::Spanish),
            "Conflictos detectados: 3"
        );
        assert_eq!(
            super::render_message(&message, Language::Chinese),
            "发现冲突：3"
        );
    }

    #[test]
    fn every_static_main_gui_text_has_a_french_catalog_entry() {
        let source = include_str!("main.rs");
        let mut texts = static_presented_texts(source);
        texts.extend(static_call_texts(source, "main_i18n::text("));
        for assignment in source.split("self.status =").skip(1) {
            let Some(literal) = assignment.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some((text, _)) = literal.split_once('"') {
                texts.push(text.to_owned());
            }
        }
        texts.sort();
        texts.dedup();
        assert!(
            texts.len() > 100,
            "inventario deterministico dei testi GUI statici: {} chiavi uniche",
            texts.len()
        );
        let missing = texts
            .into_iter()
            .filter(|italian| french(italian).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "testi GUI senza traduzione: {missing:?}"
        );
    }
}
