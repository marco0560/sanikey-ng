//! Catalogo dei testi generali della finestra desktop.

use super::settings::Language;
use sanikey_core::operation::{LocalizedMessage, OperationLocale, OperationMessageId};
use std::borrow::Cow;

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
    })
}

pub(crate) fn localized_message<const N: usize>(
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

pub(crate) fn render_message(message: &LocalizedMessage, language: Language) -> String {
    let locale = match language {
        Language::Italian => OperationLocale::ITALIAN,
        Language::French => OperationLocale::FRENCH,
    };
    message
        .render_for(locale)
        .or_else(|| message.render_for(OperationLocale::ITALIAN))
        .unwrap_or_default()
}

pub(crate) fn preflight_counts_summary(
    language: Language,
    people: usize,
    documents: usize,
    duplicate_groups: usize,
) -> String {
    match language {
        Language::Italian => format!(
            "Persone: {people} · Documenti: {documents} · Gruppi duplicati: {duplicate_groups}"
        ),
        Language::French => format!(
            "Personnes : {people} · Documents : {documents} · Groupes de doublons : {duplicate_groups}"
        ),
    }
}

pub(crate) fn preflight_person_document_count(
    language: Language,
    name: &str,
    count: usize,
) -> String {
    match language {
        Language::Italian => format!("{name}: {count} documenti esaminati"),
        Language::French => format!("{name} : {count} documents examinés"),
    }
}

pub(crate) fn duplicate_group_label(language: Language, person_name: &str, group: usize) -> String {
    match language {
        Language::Italian => format!("{person_name} · gruppo {group}"),
        Language::French => format!("{person_name} · groupe {group}"),
    }
}

pub(crate) fn completed_builds_summary(language: Language, people: &str) -> String {
    match language {
        Language::Italian => format!("Build completate: {people}"),
        Language::French => format!("Générations terminées : {people}"),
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
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento della cartella SaniKey." => {
            "Je confirme que le volume affiché est le bon et j’autorise la mise à jour du dossier SaniKey."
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
        "Cartella di export:" => "Dossier d’export :",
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
        "La copia aggiorna la cartella SaniKey nel volume e rimuove da quella cartella i file che non appartengono all'immagine. Gli altri file del volume restano intatti." => {
            "La copie met à jour le dossier SaniKey sur le volume et supprime de ce dossier les fichiers absents de l’image. Les autres fichiers du volume restent intacts."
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

    fn static_presented_texts(source: &str) -> Vec<String> {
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

    fn static_call_texts(source: &str, function: &str) -> Vec<String> {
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
            super::preflight_counts_summary(Language::Italian, 2, 7, 1),
            "Persone: 2 · Documenti: 7 · Gruppi duplicati: 1"
        );
        assert_eq!(
            super::preflight_counts_summary(Language::French, 2, 7, 1),
            "Personnes : 2 · Documents : 7 · Groupes de doublons : 1"
        );
        assert_eq!(
            super::preflight_person_document_count(Language::French, "Nom {exact}", 3,),
            "Nom {exact} : 3 documents examinés"
        );
        assert_eq!(
            super::completed_builds_summary(Language::French, "Persona {private}"),
            "Générations terminées : Persona {private}"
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
        assert!(
            texts.len() > 100,
            "la scansione copre i testi statici della GUI"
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
