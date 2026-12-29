//! String catalog for the guided configuration editor.

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Language {
    #[default]
    Italian,
    Arabic,
    French,
    English,
    German,
    Spanish,
    Chinese,
}

use crate::main_i18n::{
    arabic_catalog, chinese_catalog, english_catalog, german_catalog, spanish_catalog,
};

thread_local! {
    static ACTIVE_LANGUAGE: std::cell::Cell<Language> = const { std::cell::Cell::new(Language::Italian) };
}

/// Applica una lingua al catalogo dell'editor durante un singolo rendering.
pub(crate) struct LanguageScope(Language);

/// Gestisce la lingua attiva e ripristina automaticamente quella precedente.
impl LanguageScope {
    pub(crate) fn set(language: Language) -> Self {
        let previous = ACTIVE_LANGUAGE.with(|active| active.replace(language));
        Self(previous)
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
        Language::Arabic => editor_catalog(arabic_catalog::lookup(italian), italian, "ar"),
        Language::French => Cow::Borrowed(french(italian).unwrap_or(italian)),
        Language::English => editor_catalog(english_catalog::lookup(italian), italian, "en"),
        Language::German => editor_catalog(german_catalog::lookup(italian), italian, "de"),
        Language::Spanish => editor_catalog(spanish_catalog::lookup(italian), italian, "es"),
        Language::Chinese => editor_catalog(chinese_catalog::lookup(italian), italian, "zh-Hans"),
    })
}

fn editor_catalog(
    value: Option<&'static str>,
    source: &'static str,
    locale: &str,
) -> Cow<'static, str> {
    value.map_or_else(
        || Cow::Owned(format!("[{locale}: missing editor translation] {source}")),
        Cow::Borrowed,
    )
}

pub(crate) fn interpolate(template: &'static str, values: &[(&str, &str)]) -> String {
    let localized_template = text(template);
    let mut output = String::with_capacity(localized_template.len());
    let mut remaining = localized_template.as_ref();
    while let Some(open) = remaining.find('{') {
        output.push_str(&remaining[..open]);
        let placeholder = &remaining[open..];
        let Some(close_offset) = placeholder.find('}') else {
            output.push_str(placeholder);
            return output;
        };
        let token = &placeholder[..=close_offset];
        let name = &placeholder[1..close_offset];
        if let Some((_, value)) = values.iter().find(|(key, _)| *key == name) {
            output.push_str(value);
        } else {
            output.push_str(token);
        }
        remaining = &placeholder[close_offset + 1..];
    }
    output.push_str(remaining);
    output
}

pub(crate) fn display(message: &str) -> Cow<'_, str> {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => Cow::Borrowed(message),
        Language::Arabic => catalog_or_marker(arabic_catalog::lookup(message), message, "ar"),
        Language::French => translate_known_prefix(message),
        Language::English => catalog_or_marker(english_catalog::lookup(message), message, "en"),
        Language::German => catalog_or_marker(german_catalog::lookup(message), message, "de"),
        Language::Spanish => catalog_or_marker(spanish_catalog::lookup(message), message, "es"),
        Language::Chinese => {
            catalog_or_marker(chinese_catalog::lookup(message), message, "zh-Hans")
        }
    })
}

/// Localizes a static editor error or a known safe prefix plus its detail.
pub(crate) fn display_catalog_message(message: &str) -> Cow<'_, str> {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => Cow::Borrowed(message),
        Language::Arabic => catalog_or_marker(arabic_catalog::lookup(message), message, "ar"),
        Language::French => french(message)
            .map(Cow::Borrowed)
            .unwrap_or_else(|| translate_known_prefix(message)),
        Language::English => catalog_or_marker(english_catalog::lookup(message), message, "en"),
        Language::German => catalog_or_marker(german_catalog::lookup(message), message, "de"),
        Language::Spanish => catalog_or_marker(spanish_catalog::lookup(message), message, "es"),
        Language::Chinese => {
            catalog_or_marker(chinese_catalog::lookup(message), message, "zh-Hans")
        }
    })
}

/// Localizes generated document labels while preserving dynamic filenames.
pub(crate) fn display_label(label: &str) -> Cow<'_, str> {
    ACTIVE_LANGUAGE.with(|active| match active.get() {
        Language::Italian => Cow::Borrowed(label),
        Language::Arabic => localized_label(
            label,
            arabic_catalog::lookup,
            "ar",
            ["البيانات الوصفية · ", "نقاط الملاحظات · ", "استيراد · "],
        ),
        Language::French => {
            for (prefix, translated_prefix, localize_suffix) in [
                ("Metadati · ", "Métadonnées · ", true),
                ("Punti osservazioni · ", "Points d’observation · ", false),
                ("Importazione · ", "Importation · ", true),
            ] {
                if let Some(suffix) = label.strip_prefix(prefix) {
                    if localize_suffix && let Some(value) = french(suffix) {
                        return Cow::Owned(format!("{translated_prefix}{value}"));
                    }
                    return Cow::Owned(format!("{translated_prefix}{suffix}"));
                }
            }
            french(label).map_or(Cow::Borrowed(label), Cow::Borrowed)
        }
        Language::English => localized_label(
            label,
            english_catalog::lookup,
            "en",
            ["Metadata · ", "Observation points · ", "Import · "],
        ),
        Language::German => localized_label(
            label,
            german_catalog::lookup,
            "de",
            ["Metadaten · ", "Beobachtungspunkte · ", "Import · "],
        ),
        Language::Spanish => localized_label(
            label,
            spanish_catalog::lookup,
            "es",
            ["Metadatos · ", "Puntos de observación · ", "Importación · "],
        ),
        Language::Chinese => localized_label(
            label,
            chinese_catalog::lookup,
            "zh-Hans",
            ["元数据 · ", "观察点 · ", "导入 · "],
        ),
    })
}

fn localized_label<'a>(
    label: &'a str,
    lookup: fn(&str) -> Option<&'static str>,
    locale: &str,
    prefixes: [&str; 3],
) -> Cow<'a, str> {
    for (source, translated) in ["Metadati · ", "Punti osservazioni · ", "Importazione · "]
        .into_iter()
        .zip(prefixes)
    {
        if let Some(suffix) = label.strip_prefix(source) {
            return Cow::Owned(format!("{translated}{}", lookup(suffix).unwrap_or(suffix)));
        }
    }
    catalog_or_marker(lookup(label), label, locale)
}

fn catalog_or_marker<'a>(
    translated: Option<&'static str>,
    source: &'a str,
    locale: &str,
) -> Cow<'a, str> {
    if let Some(value) = translated {
        return Cow::Borrowed(value);
    }
    if let Some(value) = translate_known_prefix_for_locale(source, locale) {
        return Cow::Owned(value);
    }
    Cow::Owned(format!("[{locale}: missing editor translation] {source}"))
}

fn translate_known_prefix(message: &str) -> Cow<'_, str> {
    translate_known_prefix_for_locale(message, "fr")
        .map_or_else(|| Cow::Borrowed(message), Cow::Owned)
}

fn translate_known_prefix_for_locale(message: &str, locale: &str) -> Option<String> {
    let pairs: &[(&str, &str)] = match locale {
        "fr" => &[
            (
                "Impossibile controllare l'editor esterno: ",
                "Impossible de vérifier l’éditeur externe : ",
            ),
            ("Validazione semantica: ", "Validation sémantique : "),
            (
                "Codice di uscita dell'editor: ",
                "Code de sortie de l’éditeur : ",
            ),
            ("Percorso: ", "Chemin : "),
            (
                "Impossibile creare la directory privata dell'editor: ",
                "Impossible de créer le dossier privé de l’éditeur : ",
            ),
            (
                "Impossibile proteggere la directory privata dell'editor: ",
                "Impossible de protéger le dossier privé de l’éditeur : ",
            ),
            (
                "Impossibile creare la bozza esterna privata: ",
                "Impossible de créer le brouillon externe privé : ",
            ),
            (
                "Impossibile proteggere la bozza esterna privata: ",
                "Impossible de protéger le brouillon externe privé : ",
            ),
            (
                "Impossibile preparare la bozza esterna privata: ",
                "Impossible de préparer le brouillon externe privé : ",
            ),
            (
                "Impossibile avviare l'editor esterno configurato: ",
                "Impossible de démarrer l’éditeur externe configuré : ",
            ),
            (
                "Impossibile leggere la bozza esterna privata: ",
                "Impossible de lire le brouillon externe privé : ",
            ),
            (
                "Impossibile leggere la directory osservazioni: ",
                "Impossible de lire le dossier des observations : ",
            ),
        ],
        "en" => &[
            (
                "Impossibile controllare l'editor esterno: ",
                "Cannot check the external editor: ",
            ),
            (
                "Impossibile creare la directory privata dell'editor: ",
                "Cannot create the editor's private directory: ",
            ),
            (
                "Impossibile proteggere la directory privata dell'editor: ",
                "Cannot protect the editor's private directory: ",
            ),
            (
                "Impossibile creare la bozza esterna privata: ",
                "Cannot create the private external draft: ",
            ),
            (
                "Impossibile proteggere la bozza esterna privata: ",
                "Cannot protect the private external draft: ",
            ),
            (
                "Impossibile preparare la bozza esterna privata: ",
                "Cannot prepare the private external draft: ",
            ),
            (
                "Impossibile avviare l'editor esterno configurato: ",
                "Cannot start the configured external editor: ",
            ),
            (
                "Impossibile leggere la bozza esterna privata: ",
                "Cannot read the private external draft: ",
            ),
            (
                "Impossibile leggere la directory osservazioni: ",
                "Cannot read the observations directory: ",
            ),
            ("Validazione semantica: ", "Semantic validation: "),
            ("Codice di uscita dell'editor: ", "Editor exit code: "),
            ("Percorso: ", "Path: "),
        ],
        "de" => &[
            (
                "Impossibile controllare l'editor esterno: ",
                "Externer Editor kann nicht geprüft werden: ",
            ),
            (
                "Impossibile creare la directory privata dell'editor: ",
                "Privates Verzeichnis des Editors kann nicht erstellt werden: ",
            ),
            (
                "Impossibile proteggere la directory privata dell'editor: ",
                "Privates Verzeichnis des Editors kann nicht geschützt werden: ",
            ),
            (
                "Impossibile creare la bozza esterna privata: ",
                "Privater externer Entwurf kann nicht erstellt werden: ",
            ),
            (
                "Impossibile proteggere la bozza esterna privata: ",
                "Privater externer Entwurf kann nicht geschützt werden: ",
            ),
            (
                "Impossibile preparare la bozza esterna privata: ",
                "Privater externer Entwurf kann nicht vorbereitet werden: ",
            ),
            (
                "Impossibile avviare l'editor esterno configurato: ",
                "Konfigurierter externer Editor kann nicht gestartet werden: ",
            ),
            (
                "Impossibile leggere la bozza esterna privata: ",
                "Privater externer Entwurf kann nicht gelesen werden: ",
            ),
            (
                "Impossibile leggere la directory osservazioni: ",
                "Beobachtungsverzeichnis kann nicht gelesen werden: ",
            ),
            ("Validazione semantica: ", "Semantische Validierung: "),
            ("Codice di uscita dell'editor: ", "Exit-Code des Editors: "),
            ("Percorso: ", "Pfad: "),
        ],
        "es" => &[
            (
                "Impossibile controllare l'editor esterno: ",
                "No se puede comprobar el editor externo: ",
            ),
            (
                "Impossibile creare la directory privata dell'editor: ",
                "No se puede crear el directorio privado del editor: ",
            ),
            (
                "Impossibile proteggere la directory privata dell'editor: ",
                "No se puede proteger el directorio privado del editor: ",
            ),
            (
                "Impossibile creare la bozza esterna privata: ",
                "No se puede crear el borrador externo privado: ",
            ),
            (
                "Impossibile proteggere la bozza esterna privata: ",
                "No se puede proteger el borrador externo privado: ",
            ),
            (
                "Impossibile preparare la bozza esterna privata: ",
                "No se puede preparar el borrador externo privado: ",
            ),
            (
                "Impossibile avviare l'editor esterno configurato: ",
                "No se puede iniciar el editor externo configurado: ",
            ),
            (
                "Impossibile leggere la bozza esterna privata: ",
                "No se puede leer el borrador externo privado: ",
            ),
            (
                "Impossibile leggere la directory osservazioni: ",
                "No se puede leer el directorio de observaciones: ",
            ),
            ("Validazione semantica: ", "Validación semántica: "),
            (
                "Codice di uscita dell'editor: ",
                "Código de salida del editor: ",
            ),
            ("Percorso: ", "Ruta: "),
        ],
        "zh-Hans" => &[
            (
                "Impossibile controllare l'editor esterno: ",
                "无法检查外部编辑器：",
            ),
            (
                "Impossibile creare la directory privata dell'editor: ",
                "无法创建编辑器的私有目录：",
            ),
            (
                "Impossibile proteggere la directory privata dell'editor: ",
                "无法保护编辑器的私有目录：",
            ),
            (
                "Impossibile creare la bozza esterna privata: ",
                "无法创建私有外部草稿：",
            ),
            (
                "Impossibile proteggere la bozza esterna privata: ",
                "无法保护私有外部草稿：",
            ),
            (
                "Impossibile preparare la bozza esterna privata: ",
                "无法准备私有外部草稿：",
            ),
            (
                "Impossibile avviare l'editor esterno configurato: ",
                "无法启动已配置的外部编辑器：",
            ),
            (
                "Impossibile leggere la bozza esterna privata: ",
                "无法读取私有外部草稿：",
            ),
            (
                "Impossibile leggere la directory osservazioni: ",
                "无法读取观察目录：",
            ),
            ("Validazione semantica: ", "语义验证："),
            ("Codice di uscita dell'editor: ", "编辑器退出代码："),
            ("Percorso: ", "路径："),
        ],
        _ => return None,
    };
    for (prefix, translated_prefix) in pairs {
        if let Some(suffix) = message.strip_prefix(prefix) {
            return Some(format!("{translated_prefix}{suffix}"));
        }
    }
    None
}

pub(crate) fn french(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "Configuration appliquée. Rechargez le profil avant de continuer."
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "Le profil ne définit pas de dictionnaire de recherche : la recherche utilise les extensions par défaut."
        }
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "Aucun document de configuration modifiable n’a été trouvé."
        }
        "Salva tutte le bozze modificate" => "Enregistrer tous les brouillons modifiés",
        "Scelta del file" => "Choix du fichier",
        "Conferma eliminazione file" => "Confirmer la suppression du fichier",
        "File selezionato: {name}" => "Fichier sélectionné : {name}",
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "Le fichier sélectionné sera définitivement supprimé. Vérifiez le contexte et le chemin avant de confirmer."
        }
        "Elimina il file selezionato" => "Supprimer le fichier sélectionné",
        "Elimina file selezionato…" => "Supprimer le fichier sélectionné…",
        "Crea file vuoto selezionato" => "Créer le fichier sélectionné vide",
        "Annulla" => "Annuler",
        "Nuovo dizionario nella cartella metadata" => {
            "Nouveau dictionnaire dans le dossier des métadonnées"
        }
        "Crea dizionario vuoto" => "Créer un dictionnaire vide",
        "Nome del dizionario non valido." => "Nom du dictionnaire invalide.",
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "Le nom du dictionnaire doit commencer par dizionario- et se terminer par .toml."
        }
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "Dictionnaire créé : {path}. Ajoutez ce chemin au fichier des comptes et appliquez le profil."
        }
        "Creazione dizionario fallita: {error}" => "Échec de la création du dictionnaire : {error}",
        "Nuovo file punti osservazioni" => "Nouveau fichier de points d’observation",
        "Aggiungi file" => "Ajouter un fichier",
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "Utilisez un nom .toml avec lettres, chiffres, tirets ou underscores."
        }
        "Seleziona un file" => "Sélectionnez un fichier",
        "File da modificare" => "Fichier à modifier",
        "File globali" => "Fichiers globaux",
        "File della persona" => "Fichiers de la personne",
        "File condivisi o misti" => "Fichiers partagés ou mixtes",
        "Percorso TOML" => "Chemin TOML",
        "Tipo" => "Type",
        "chiave vuota" => "clé vide",
        "testo" => "texte",
        "intero" => "entier",
        "numero decimale" => "nombre décimal",
        "booleano" => "booléen",
        "data/ora" => "date/heure",
        "elenco" => "liste",
        "tabella inline" => "table inline",
        "sezione" => "section",
        "elenco di record" => "liste d’enregistrements",
        "Account globali e override persona" => "Comptes globaux et dérogations par personne",
        "Dizionario globale" => "Dictionnaire global",
        "Dizionario della persona selezionata" => "Dictionnaire de la personne sélectionnée",
        "Dizionario condiviso" => "Dictionnaire partagé",
        "Regole parametri condivise" => "Règles de paramètres partagées",
        "Regole parametri della persona" => "Règles de paramètres de la personne",
        "Problemi" => "Problèmes",
        "Farmaci" => "Médicaments",
        "Foglietti dei farmaci" => "Notices des médicaments",
        "Terapie" => "Traitements",
        "Procedure" => "Procédures",
        "Osservazioni" => "Observations",
        "Serie osservazioni" => "Séries d’observations",
        "Eventi cronologia" => "Événements de la chronologie",
        "Etichette documenti" => "Étiquettes des documents",
        "Riepilogo clinico" => "Résumé clinique",
        "Importazione · manifest" => "Importation · manifeste",
        "Importazione · stato isolato" => "Importation · état isolé",
        "Importazione · serie generate" => "Importation · séries générées",
        "Importazione · punti generati" => "Importation · points générés",
        "manifest" => "manifeste",
        "stato isolato" => "état isolé",
        "serie generate" => "séries générées",
        "punti generati" => "points générés",
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "Enregistrez le brouillon ou annulez les modifications avant de choisir un autre fichier."
        }
        "Impossibile controllare l'editor esterno: {error}" => {
            "Impossible de vérifier l’éditeur externe : {error}"
        }
        "Impossibile creare la directory privata dell'editor: {error}" => {
            "Impossible de créer le dossier privé de l’éditeur : {error}"
        }
        "Impossibile proteggere la directory privata dell'editor: {error}" => {
            "Impossible de protéger le dossier privé de l’éditeur : {error}"
        }
        "Impossibile creare la bozza esterna privata: {error}" => {
            "Impossible de créer le brouillon externe privé : {error}"
        }
        "Impossibile proteggere la bozza esterna privata: {error}" => {
            "Impossible de protéger le brouillon externe privé : {error}"
        }
        "Impossibile preparare la bozza esterna privata: {error}" => {
            "Impossible de préparer le brouillon externe privé : {error}"
        }
        "Impossibile avviare l'editor esterno configurato: {error}" => {
            "Impossible de démarrer l’éditeur externe configuré : {error}"
        }
        "Impossibile leggere la bozza esterna privata: {error}" => {
            "Impossible de lire le brouillon externe privé : {error}"
        }
        "Impossibile leggere la directory osservazioni: {error}" => {
            "Impossible de lire le dossier des observations : {error}"
        }
        "Metadati · {label}" => "Métadonnées · {label}",
        "Punti osservazioni · {name}" => "Points d’observation · {name}",
        "Percorso: {path}" => "Chemin : {path}",
        "Validazione semantica: {message}" => "Validation sémantique : {message}",
        "Editor esterno" => "Éditeur externe",
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "Modifiez le brouillon privé dans l’éditeur externe, enregistrez-le, puis importez explicitement les modifications."
        }
        "Processo editor attivo." => "Processus de l’éditeur en cours.",
        "Processo editor terminato; la bozza temporanea è ancora disponibile." => {
            "Processus de l’éditeur terminé ; le brouillon temporaire reste disponible."
        }
        "Importa modifiche dall'editor" => "Importer les modifications de l’éditeur",
        "Chiudi sessione editor" => "Fermer la session de l’éditeur",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "La fermeture de la session supprime le fichier temporaire sans arrêter le processus."
        }
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "Fichier généré : une prochaine importation peut remplacer les modifications."
        }
        "Modifica del file" => "Modification du fichier",
        "Crea cartella metadata privata" => "Créer le dossier de métadonnées privé",
        "Editor guidato" => "Éditeur guidé",
        "TOML avanzato" => "TOML avancé",
        "Salva bozza privata" => "Enregistrer le brouillon privé",
        "Apri editor esterno (predefinito)" => "Ouvrir l’éditeur externe (par défaut)",
        "Apri editor esterno" => "Ouvrir l’éditeur externe",
        "Ripristina bozza" => "Restaurer le brouillon",
        "Scarta modifiche in memoria" => "Annuler les modifications en mémoire",
        "Scarta bozza salvata" => "Supprimer le brouillon enregistré",
        "Ricarica base mantenendo la bozza" => {
            "Recharger la version de base en conservant le brouillon"
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "La modification des fichiers actifs est désactivée pendant une opération."
        }
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "Enregistrez le brouillon courant ou annulez les modifications en mémoire avant de restaurer le brouillon enregistré."
        }
        "Nessuna bozza salvata da ripristinare o scartare." => {
            "Aucun brouillon enregistré à restaurer ou supprimer."
        }
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "Syntaxe TOML invalide{location}. L’éditeur guidé reste désactivé tant que le brouillon n’est pas corrigé."
        }
        " alla riga {line}, colonna {column}" => " à la ligne {line}, colonne {column}",
        " alla riga {line}" => " à la ligne {line}",
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "Contrôle préliminaire valide ; la vérification complète sera effectuée lors de l’application."
        }
        "Sintassi e validazione semantica valide." => "Syntaxe et validation sémantique valides.",
        "Contenuto TOML avanzato" => "Contenu TOML avancé",
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "Modifiez les valeurs et les entrées en conservant les octets des autres sections."
        }
        "Editor guidato non disponibile con sintassi non valida." => {
            "L’éditeur guidé n’est pas disponible si la syntaxe est invalide."
        }
        "Apri l'aiuto per questo campo" => "Ouvrir l’aide de ce champ",
        "Aiuto per {full_path}" => "Aide pour {full_path}",
        "Rimuovi sezione" => "Supprimer la section",
        "Rimuovi voce" => "Supprimer l’entrée",
        "Nuova chiave" => "Nouvelle clé",
        "nome" => "nom",
        "Aggiungi voce" => "Ajouter une entrée",
        "Sezione {path}" => "Section {path}",
        "Testo" => "Texte",
        "Intero" => "Entier",
        "Numero decimale" => "Nombre décimal",
        "Sì/No" => "Oui/Non",
        "Elenco" => "Liste",
        "Tabella" => "Tableau",
        "Data/ora" => "Date/heure",
        "Valore" => "Valeur",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "Une structure vide à remplir sera créée ci-dessous."
        }
        "Numero" => "Nombre",
        "Data e ora" => "Date et heure",
        "Nuovo campo" => "Nouveau champ",
        "Aggiungi record vuoto" => "Ajouter un enregistrement vide",
        "Aggiungi elemento" => "Ajouter un élément",
        "Rimuovi campo" => "Supprimer le champ",
        "Aggiungi" => "Ajouter",
        "Rimuovi elemento" => "Supprimer l’élément",
        "Rimuovi record" => "Supprimer l’enregistrement",
        "La chiave esiste già in questa sezione." => "Cette clé existe déjà dans cette section.",
        "L'inserimento puntato richiede una tabella TOML implicita." => {
            "L’insertion par clé pointée nécessite une table TOML implicite."
        }
        "Il percorso della tabella implicita è vuoto." => {
            "Le chemin de la table implicite est vide."
        }
        "I limiti della sezione fisica non sono validi." => {
            "Les limites de la section physique sont invalides."
        }
        "La posizione di inserimento TOML non è valida." => {
            "La position d’insertion TOML est invalide."
        }
        "Lo span dell'intestazione fisica non è valido." => {
            "La plage de l’en-tête physique est invalide."
        }
        "L'intestazione fisica non appartiene al documento TOML." => {
            "L’en-tête physique n’appartient pas au document TOML."
        }
        "La posizione del campo finale non è disponibile." => {
            "L’emplacement du dernier champ n’est pas disponible."
        }
        "La posizione del campo finale non è coerente con la tabella." => {
            "L’emplacement du dernier champ ne correspond pas à la table."
        }
        "La virgola finale della tabella inline non è riconoscibile." => {
            "La virgule finale de la table inline n’est pas identifiable."
        }
        "Il campo selezionato non esiste nella tabella inline." => {
            "Le champ sélectionné n’existe pas dans la table inline."
        }
        "La posizione della chiave inline non è disponibile." => {
            "L’emplacement de la clé inline n’est pas disponible."
        }
        "La posizione del valore inline non è disponibile." => {
            "L’emplacement de la valeur inline n’est pas disponible."
        }
        "Le posizioni del campo non appartengono alla tabella inline." => {
            "Les emplacements du champ n’appartiennent pas à la table inline."
        }
        "Non è possibile individuare in sicurezza il segno uguale del campo." => {
            "Impossible d’identifier sûrement le signe égal du champ."
        }
        "La posizione del campo inline successivo non è disponibile." => {
            "L’emplacement du prochain champ inline n’est pas disponible."
        }
        "Non è possibile individuare in sicurezza la virgola dopo il campo." => {
            "Impossible d’identifier sûrement la virgule après le champ."
        }
        "La posizione del campo inline precedente non è disponibile." => {
            "L’emplacement du champ inline précédent n’est pas disponible."
        }
        "Non è possibile individuare in sicurezza la virgola prima del campo." => {
            "Impossible d’identifier sûrement la virgule avant le champ."
        }
        "Le virgole finali della tabella inline non sono riconoscibili." => {
            "Les virgules finales de la table inline ne sont pas identifiables."
        }
        "Gli intervalli TOML si sovrappongono o hanno inserimenti ambigui." => {
            "Les plages TOML se chevauchent ou contiennent des insertions ambiguës."
        }
        "La posizione non corrisponde al testo TOML corrente." => {
            "La position ne correspond pas au texte TOML actuel."
        }
        "L'elemento TOML selezionato non esiste o non ha una posizione valida." => {
            "L’élément TOML sélectionné n’existe pas ou sa position est invalide."
        }
        "La posizione dell'array TOML non è disponibile." => {
            "La position du tableau TOML n’est pas disponible."
        }
        "La posizione dell'array TOML non è valida." => {
            "La position du tableau TOML est invalide."
        }
        "L'array contiene separatori non riconoscibili; usare l'editor TOML avanzato." => {
            "Le tableau contient des séparateurs non identifiables ; utilisez l’éditeur TOML avancé."
        }
        "La posizione dell'elemento TOML successivo non è disponibile." => {
            "La position du prochain élément TOML n’est pas disponible."
        }
        "La posizione dell'elemento TOML precedente non è disponibile." => {
            "La position de l’élément TOML précédent n’est pas disponible."
        }
        "Non è possibile individuare in sicurezza la virgola dell'elemento." => {
            "Impossible d’identifier sûrement la virgule de l’élément."
        }
        "La voce TOML selezionata non esiste." => "L’entrée TOML sélectionnée n’existe pas.",
        "La voce è una sezione o un record; usare la rimozione della sezione." => {
            "L’entrée est une section ou un enregistrement ; utilisez la suppression de section."
        }
        "La posizione della chiave TOML non è disponibile." => {
            "La position de la clé TOML n’est pas disponible."
        }
        "La posizione del valore TOML non è disponibile." => {
            "La position de la valeur TOML n’est pas disponible."
        }
        "Le posizioni della chiave e del valore TOML non sono coerenti." => {
            "Les positions de la clé et de la valeur TOML ne correspondent pas."
        }
        "La posizione della sezione TOML non è disponibile." => {
            "La position de la section TOML n’est pas disponible."
        }
        "I limiti della sezione TOML non sono coerenti." => {
            "Les limites de la section TOML ne correspondent pas."
        }
        "La posizione del record TOML non è disponibile." => {
            "La position de l’enregistrement TOML n’est pas disponible."
        }
        "La posizione del record TOML non è valida." => {
            "La position de l’enregistrement TOML est invalide."
        }
        "La sezione selezionata non è un record di array-of-tables." => {
            "La section sélectionnée n’est pas un enregistrement de tableau de tables."
        }
        "Gli intervalli di rimozione si sovrappongono." => {
            "Les plages de suppression se chevauchent."
        }
        "La posizione TOML non corrisponde al testo corrente." => {
            "La position TOML ne correspond pas au texte actuel."
        }
        "La posizione dell'intestazione TOML non è valida." => {
            "La position de l’en-tête TOML est invalide."
        }
        "La posizione del valore TOML non è sicura per una modifica." => {
            "La position de la valeur TOML ne permet pas une modification sûre."
        }
        "Le modifiche si sovrappongono o non corrispondono più al testo corrente." => {
            "Les modifications se chevauchent ou ne correspondent plus au texte actuel."
        }
        "La cartella metadata è un collegamento simbolico; creazione rifiutata." => {
            "Le dossier de métadonnées est un lien symbolique ; création refusée."
        }
        "Il percorso metadata esiste ma non è una cartella." => {
            "Le chemin des métadonnées existe mais n’est pas un dossier."
        }
        "Impossibile controllare il percorso metadata." => {
            "Impossible de vérifier le chemin des métadonnées."
        }
        "La cartella metadata non ha una directory padre." => {
            "Le dossier de métadonnées n’a pas de dossier parent."
        }
        "La directory padre metadata non esiste o non è accessibile." => {
            "Le dossier parent des métadonnées n’existe pas ou n’est pas accessible."
        }
        "Impossibile creare la cartella metadata privata." => {
            "Impossible de créer le dossier de métadonnées privé."
        }
        "Impossibile creare la cartella metadata. I permessi ACL sono ereditati dalla directory padre e non verificati." => {
            "Impossible de créer le dossier de métadonnées. Les autorisations ACL sont héritées du dossier parent et ne sont pas vérifiées."
        }
        "Inserire un numero intero valido." => "Saisissez un nombre entier valide.",
        "Inserire un numero decimale valido." => "Saisissez un nombre décimal valide.",
        "Scegliere sì o no." => "Choisissez oui ou non.",
        "Inserire una data/ora valida." => "Saisissez une date/heure valide.",
        "Inserire una chiave nuova e non vuota." => "Saisissez une nouvelle clé non vide.",
        "Questa è una sezione implicita creata da chiavi puntate; aggiungere la voce dall'editor TOML avanzato per evitare di cambiare ambito." => {
            "Cette section implicite a été créée par des clés pointées ; ajoutez l’entrée dans l’éditeur TOML avancé pour éviter de modifier sa portée."
        }
        "Il TOML non consente di individuare la sezione fisica." => {
            "Le TOML ne permet pas d’identifier la section physique."
        }
        "L'intestazione della sezione TOML non è riconoscibile." => {
            "L’en-tête de la section TOML n’est pas identifiable."
        }
        "Il percorso della sezione TOML non è valido." => {
            "Le chemin de la section TOML est invalide."
        }
        "Applica" => "Appliquer",
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "Le fichier actif a changé depuis son ouverture. Le brouillon reste inchangé. Le rechargement de la base conserve le brouillon sans fusion automatique ; son application remplacera les modifications externes."
        }
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "Un autre fichier dont dépendent ces règles a changé. Ouvrez-le et rechargez la base en conservant le brouillon avant d’appliquer."
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "Un fichier de contexte ne peut plus être vérifié. Rouvrez le profil avant d’appliquer."
        }
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "La base des comptes ou le dictionnaire a été rechargé. Rechargez le profil et le contexte avant d’appliquer les fichiers dépendants."
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "Enregistrez ou annulez les brouillons des autres documents avant d’appliquer et de recharger le profil."
        }
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "Complétez ou corrigez les champs numériques et date/heure incomplets. Vous pouvez utiliser « Annuler les modifications en mémoire » pour les supprimer."
        }
        "Codice di uscita dell'editor: {code}." => "Code de sortie de l’éditeur : {code}.",
        "La persona selezionata non appartiene al profilo caricato." => {
            "La personne sélectionnée ne fait pas partie du profil chargé."
        }
        "Salvare o scartare tutte le bozze modificate prima di cambiare il profilo selezionato." => {
            "Enregistrez ou annulez tous les brouillons modifiés avant de changer le profil sélectionné."
        }
        "Ricaricare il profilo dal file aggiornato prima di riaprire i documenti dipendenti." => {
            "Rechargez le profil depuis le fichier mis à jour avant de rouvrir les documents dépendants."
        }
        "La bozza corrente è stata modificata. Salvala o scartala prima del ripristino." => {
            "Le brouillon courant a été modifié. Enregistrez-le ou annulez les modifications avant de le restaurer."
        }
        "Non esiste una bozza salvata per questo documento." => {
            "Aucun brouillon enregistré n’existe pour ce document."
        }
        "Non è disponibile una versione attiva da ripristinare." => {
            "Aucune version active n’est disponible pour la restauration."
        }
        "Correggere o scartare i campi numerici o data/ora incompleti prima di applicare." => {
            "Corrigez ou annulez les champs numériques ou date/heure incomplets avant d’appliquer."
        }
        "Correggere la sintassi TOML prima di applicare." => {
            "Corrigez la syntaxe TOML avant d’appliquer."
        }
        "Prima di applicare, ferma l'operazione attiva e risolvi i file di contesto." => {
            "Avant d’appliquer, arrêtez l’opération active et résolvez les fichiers de contexte."
        }
        "Esiste già una sessione di editor esterno per questo documento." => {
            "Une session d’éditeur externe existe déjà pour ce document."
        }
        "La bozza non è disponibile." => "Le brouillon n’est pas disponible.",
        "Completa o scarta i campi guidati incompleti prima di aprire l'editor esterno." => {
            "Complétez ou annulez les champs guidés incomplets avant d’ouvrir l’éditeur externe."
        }
        "Non c'è una bozza esterna da importare." => "Aucun brouillon externe à importer.",
        "La sessione della bozza non è disponibile." => {
            "La session du brouillon n’est pas disponible."
        }
        "La bozza interna è cambiata dall'apertura dell'editor esterno. Chiudi la sessione e riaprila dalla bozza corrente." => {
            "Le brouillon interne a changé depuis l’ouverture de l’éditeur externe. Fermez la session et rouvrez-la depuis le brouillon actuel."
        }
        "La bozza contiene campi guidati incompleti; importazione rifiutata." => {
            "Le brouillon contient des champs guidés incomplets ; importation refusée."
        }
        "Ricaricare un profilo valido prima di validare il dizionario." => {
            "Rechargez un profil valide avant de valider le dictionnaire."
        }
        "Ricaricare un profilo valido prima di validare le regole." => {
            "Rechargez un profil valide avant de valider les règles."
        }
        "Selezionare una persona prima di validare le regole." => {
            "Sélectionnez une personne avant de valider les règles."
        }
        "Ricaricare un profilo valido prima di modificare i metadati." => {
            "Rechargez un profil valide avant de modifier les métadonnées."
        }
        "Selezionare una persona valida prima di modificare i metadati." => {
            "Sélectionnez une personne valide avant de modifier les métadonnées."
        }
        "Impossibile risolvere il percorso candidato metadata." => {
            "Impossible de résoudre le chemin candidat des métadonnées."
        }
        "Impossibile risolvere la directory metadata selezionata." => {
            "Impossible de résoudre le dossier de métadonnées sélectionné."
        }
        "Il file non appartiene alla directory metadata selezionata." => {
            "Le fichier n’appartient pas au dossier de métadonnées sélectionné."
        }
        "Il percorso metadata selezionato non corrisponde al ruolo del documento." => {
            "Le chemin de métadonnées sélectionné ne correspond pas au rôle du document."
        }
        "Impossibile risolvere il percorso candidato." => {
            "Impossible de résoudre le chemin candidat."
        }
        "Il TOML non consente di aprire il modulo guidato." => {
            "Le TOML ne permet pas d’ouvrir le formulaire guidé."
        }
        "Il campo {path} è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza." => {
            "Le champ {path} a changé alors qu’il était incomplet. Rouvrez la section et enregistrez le brouillon."
        }
        "Posizione TOML non disponibile per {path}." => "Position TOML non disponible pour {path}.",
        "Errore in {path} alla riga {line}." => "Erreur dans {path} à la ligne {line}.",
        "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Saisissez un nombre entier valide pour {path}, ou enregistrez le brouillon privé pour poursuivre la correction dans le TOML avancé."
        }
        "Inserire un numero decimale valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Saisissez un nombre décimal valide pour {path}, ou enregistrez le brouillon privé pour poursuivre la correction dans le TOML avancé."
        }
        "Inserire una data/ora TOML valida per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "Saisissez une date/heure TOML valide pour {path}, ou enregistrez le brouillon privé pour poursuivre la correction dans le TOML avancé."
        }
        "Posizione della sezione TOML non disponibile." => {
            "Position de la section TOML non disponible."
        }
        "Non è disponibile un record da cui ricavare il percorso." => {
            "Aucun enregistrement disponible pour déterminer le chemin."
        }
        "Posizione del record TOML non disponibile." => {
            "Position de l’enregistrement TOML non disponible."
        }
        "Intestazione TOML non valida." => "En-tête TOML invalide.",
        "Il valore è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza." => {
            "La valeur a changé alors qu’elle était incomplète. Rouvrez la section et enregistrez le brouillon."
        }
        "Array TOML non valida." => "Tableau TOML invalide.",
        "Posizione array TOML non valida." => "Position du tableau TOML invalide.",
        "Posizione elemento TOML non disponibile." => "Position de l’élément TOML non disponible.",
        "Completa il valore nel TOML avanzato." => "Complétez la valeur dans le TOML avancé.",
        "Modifica il testo nel campo accanto." => "Modifiez le texte dans le champ adjacent.",
        "Inserisci un numero intero." => "Saisissez un nombre entier.",
        "Inserisci un numero decimale valido." => "Saisissez un nombre décimal valide.",
        "Seleziona o deseleziona il controllo." => "Cochez ou décochez la case.",
        "Inserisci una data/ora valida per TOML." => "Saisissez une date/heure TOML valide.",
        "Modifica gli elementi uno alla volta." => "Modifiez les éléments un par un.",
        "Modifica i campi della tabella." => "Modifiez les champs de la table.",
        "Espandi la sezione per modificare i campi." => {
            "Développez la section pour modifier ses champs."
        }
        "Ogni record può essere modificato separatamente." => {
            "Chaque enregistrement peut être modifié séparément."
        }
        "Inserire una chiave non vuota." => "Saisissez une clé non vide.",
        "Il campo esiste già nella tabella inline." => {
            "Ce champ existe déjà dans la table inline."
        }
        "La posizione della tabella inline non è disponibile." => {
            "L’emplacement de la table inline n’est pas disponible."
        }
        "La posizione della tabella inline non è valida." => {
            "L’emplacement de la table inline n’est pas valide."
        }
        "La chiave selezionata non esiste nella tabella inline." => {
            "La clé sélectionnée n’existe pas dans la table inline."
        }
        "Il TOML corrente non consente di individuare il record." => {
            "Le TOML actuel ne permet pas de localiser l’enregistrement."
        }
        "Il TOML corrente non consente di individuare la sezione." => {
            "Le TOML actuel ne permet pas de localiser la section."
        }
        "La tabella implicita selezionata non appartiene al testo corrente." => {
            "La table implicite sélectionnée n’appartient pas au texte actuel."
        }
        "Le voci della tabella puntata non sono separabili in sicurezza." => {
            "Les entrées de la table à clés pointées ne peuvent pas être séparées de manière sûre."
        }
        "La sezione selezionata non appartiene al testo corrente." => {
            "La section sélectionnée n’appartient pas au texte actuel."
        }
        "La posizione della chiave puntata non è disponibile." => {
            "La position de la clé pointée n’est pas disponible."
        }
        "La posizione del valore puntato non è disponibile." => {
            "La position de la valeur pointée n’est pas disponible."
        }
        "Il record selezionato non appartiene al testo corrente." => {
            "L’enregistrement sélectionné n’appartient pas au texte actuel."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Language, LanguageScope, text};

    fn literal_arguments<'a>(source: &'a str, marker: &str) -> Vec<&'a str> {
        let mut arguments = Vec::new();
        let mut offset = 0;
        while let Some(relative) = source[offset..].find(marker) {
            let start = offset + relative + marker.len();
            let bytes = source.as_bytes();
            let mut end = start;
            let mut escaped = false;
            while end < bytes.len() {
                match (bytes[end], escaped) {
                    (b'\\', false) => escaped = true,
                    (b'"', false) => break,
                    (_, _) => escaped = false,
                }
                end += 1;
            }
            assert!(end < bytes.len(), "unterminated string after {marker}");
            arguments.push(&source[start..end]);
            offset = end + 1;
        }
        arguments
    }

    #[test]
    fn uses_french_only_inside_the_selected_scope() {
        let source = "Scelta del file";
        assert_eq!(text(source), source);
        {
            let _scope = LanguageScope::set(Language::French);
            assert_eq!(text(source), "Choix du fichier");
        }
        assert_eq!(text(source), source);
    }

    #[test]
    fn new_languages_translate_static_text_and_report_unknown_details() {
        for language in [
            Language::Arabic,
            Language::English,
            Language::German,
            Language::Spanish,
            Language::Chinese,
        ] {
            let _scope = LanguageScope::set(language);
            assert_ne!(text("Salva"), "Salva");
            let missing = super::display_catalog_message("__UNKNOWN_EDITOR_FIXTURE__");
            assert!(missing.starts_with('['), "{missing}");
        }
    }

    #[test]
    fn translates_guided_editor_errors_and_dynamic_labels() {
        let _scope = LanguageScope::set(Language::French);
        assert_eq!(
            super::display_catalog_message("La posizione della tabella inline non è disponibile."),
            "L’emplacement de la table inline n’est pas disponible."
        );
        assert_eq!(
            super::display_label("Metadati · Problemi"),
            "Métadonnées · Problèmes"
        );
    }

    #[test]
    fn dynamic_filenames_remain_visible_in_new_languages() {
        for (language, prefix) in [
            (Language::English, "Observation points · "),
            (Language::German, "Beobachtungspunkte · "),
            (Language::Spanish, "Puntos de observación · "),
            (Language::Chinese, "观察点 · "),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(
                super::display_label("Punti osservazioni · example.toml"),
                format!("{prefix}example.toml")
            );
        }
    }

    #[test]
    fn english_editor_error_preserves_external_details() {
        let _scope = LanguageScope::set(Language::English);
        assert_eq!(
            super::display("Impossibile leggere la directory osservazioni: access denied"),
            "Cannot read the observations directory: access denied"
        );
    }

    #[test]
    fn dynamic_editor_errors_translate_known_prefixes_and_keep_details() {
        for (language, expected) in [
            (
                Language::French,
                "Impossible de lire le brouillon externe privé : access denied",
            ),
            (
                Language::English,
                "Cannot read the private external draft: access denied",
            ),
            (
                Language::German,
                "Privater externer Entwurf kann nicht gelesen werden: access denied",
            ),
            (
                Language::Spanish,
                "No se puede leer el borrador externo privado: access denied",
            ),
            (Language::Chinese, "无法读取私有外部草稿：access denied"),
        ] {
            let _scope = LanguageScope::set(language);
            assert_eq!(
                super::display("Impossibile leggere la bozza esterna privata: access denied"),
                expected
            );
        }
    }

    #[test]
    fn interpolates_editor_paths_after_localizing_the_template() {
        let template = "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato.";
        let path = "rules.threshold";
        assert_eq!(
            super::interpolate(template, &[("path", path)]),
            "Inserire un numero intero valido per rules.threshold, oppure salvare la bozza privata per continuare la correzione in TOML avanzato."
        );
        let _scope = LanguageScope::set(Language::French);
        assert_eq!(
            super::interpolate(template, &[("path", path)]),
            "Saisissez un nombre entier valide pour rules.threshold, ou enregistrez le brouillon privé pour poursuivre la correction dans le TOML avancé."
        );
        assert_eq!(
            super::interpolate(
                "Posizione TOML non disponibile per {path}.",
                &[("path", path)]
            ),
            "Position TOML non disponible pour rules.threshold."
        );
    }

    #[test]
    fn interpolation_does_not_rewrite_placeholder_tokens_inside_values() {
        let template = "Errore in {path} alla riga {line}.";
        let path = "/tmp/{line}/config.toml";
        assert_eq!(
            super::interpolate(template, &[("path", path), ("line", "4")]),
            "Errore in /tmp/{line}/config.toml alla riga 4."
        );

        let _scope = LanguageScope::set(Language::French);
        assert_eq!(
            super::interpolate(template, &[("path", path), ("line", "4")]),
            "Erreur dans /tmp/{line}/config.toml à la ligne 4."
        );
    }

    #[test]
    fn every_static_editor_catalog_call_has_a_french_entry() {
        let source = include_str!("config_editor.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        let catalog_calls = literal_arguments(production, "editor_i18n::text(\"")
            .into_iter()
            .chain(literal_arguments(production, "editor_i18n::interpolate(\""));
        let error_literals = [
            "return Err(\"",
            "Err(\"",
            "ok_or_else(|| \"",
            "map_err(|_| \"",
            "action_error = Some(\"",
            "format!(\"",
        ]
        .into_iter()
        .flat_map(|marker| literal_arguments(production, marker))
        .filter(|value| value.chars().next().is_some_and(char::is_uppercase));
        let keys = catalog_calls.chain(error_literals);
        let missing = keys
            .filter(|key| super::french(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "French catalog missing static editor text: {missing:?}"
        );
    }

    #[test]
    fn every_static_editor_label_has_an_english_entry() {
        let source = include_str!("config_editor.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        let keys = literal_arguments(production, "editor_i18n::text(\"")
            .into_iter()
            .chain(literal_arguments(production, "editor_i18n::interpolate(\""));
        let missing: Vec<_> = keys
            .filter(|key| super::english_catalog::lookup(key).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "English editor catalog missing: {missing:?}"
        );
    }

    #[test]
    fn static_widget_labels_use_the_catalog() {
        let source = include_str!("config_editor.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production editor source exists");
        for marker in [
            "ui.label(\"",
            "ui.heading(\"",
            "ui.button(\"",
            "ui.small_button(\"",
            "ui.checkbox(&mut value, \"",
            "ui.selectable_value(&mut kind, NewValueKind::String, \"",
            "ui.colored_label(egui::Color32::DARK_GREEN, \"",
            "ui.colored_label(egui::Color32::DARK_RED, \"",
            "ui.colored_label(egui::Color32::RED, \"",
            "egui::Button::new(\"",
            "egui::Label::new(\"",
            "egui::WidgetInfo::labeled(egui::Role::TextInput, true, \"",
            "egui::ComboBox::from_label(\"",
            ".selected_text(\"",
            ".hint_text(\"",
            ".on_hover_text(\"",
            "egui::CollapsingHeader::new(\"",
        ] {
            assert!(
                !source.contains(marker),
                "static widget text bypasses the catalog: {marker}"
            );
        }
        // The literal `i` is an icon glyph, not a translatable label. Paths,
        // TOML keys, values, and indexes are runtime data and stay untouched.
    }
}
