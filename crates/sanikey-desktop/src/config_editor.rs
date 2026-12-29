//! Editor per documenti TOML di configurazione e regole.
//!
//! Ogni documento usa una sessione indipendente del core: le bozze non
//! modificano il file attivo finché la validazione semantica non riesce.

use super::presentation::{Classification, PresentedText};
use super::settings::{EditorMode, Settings};
#[path = "editor_i18n.rs"]
pub(crate) mod editor_i18n;
use editor_i18n::{Language, LanguageScope};
use eframe::egui;
use sanikey_core::config::{
    AccountsConfig, validate_accounts_draft, validate_parameter_rules_draft,
    validate_search_dictionary_draft,
};
use sanikey_core::editor::{EditorSession, PatientIdentity, SyntaxValidation};
use sanikey_core::logging::{
    Component, DisplayControl, Session, TraceField, TraceValue, trace_current,
};
use sanikey_core::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::str::FromStr;
use tempfile::{Builder as TempFileBuilder, NamedTempFile, TempDir};
use toml_edit::{Array, Document, InlineTable, Item, Table, Value};

macro_rules! trace_config_editor_call {
    ($function:literal, fields [$($name:literal => $value:expr),* $(,)?], output $projection:expr, $body:expr) => {{
        let trace = trace_current(Component::Desktop, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let result = run_config_editor_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish(($projection)(&result));
        }
        result
    }};
}

fn run_config_editor_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(
        Component::Desktop,
        "desktop::config_editor::run_config_editor_body",
        || vec![TraceField::new("body", TraceValue::data("closure"))],
    );
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::data("returned"));
    }
    result
}

fn trace_status(value: &'static str) -> TraceValue {
    trace_config_editor_call!("desktop::config_editor::trace_status", fields [
        "status" => TraceValue::data(value),
    ], output |result: &TraceValue| result.clone(), TraceValue::data(value))
}

#[derive(Clone, Copy)]
enum PresentationControl {
    Path,
    DictionaryCreationStatus,
    Error(&'static str),
}

fn show_presented(
    ui: &mut egui::Ui,
    text: &str,
    classification: Classification,
    projection: Option<&TraceValue>,
    session: Option<&Session>,
    capture_failed: &mut bool,
    presentation: PresentationControl,
) {
    let control = match presentation {
        PresentationControl::Path => "config_editor_path",
        PresentationControl::DictionaryCreationStatus => "config_editor_dictionary_creation_status",
        PresentationControl::Error(control) => control,
    };
    let localized_text = editor_i18n::display(text);
    trace_config_editor_call!("desktop::config_editor::show_presented", fields [
        "classification" => TraceValue::data(format!("{classification:?}")),
        "text" => TraceValue::Secret,
        "control" => TraceValue::data(control),
    ], output |_result: &()| TraceValue::data("shown"), {
        let presented = projection.map_or_else(
            || PresentedText::new(&localized_text, classification),
            |projection| PresentedText::with_trace_projection(&localized_text, projection),
        );
        let displayed = presented.capture(session, capture_failed, DisplayControl::new(control));
        match presentation {
            PresentationControl::Path | PresentationControl::DictionaryCreationStatus => {
                ui.label(displayed);
            }
            PresentationControl::Error(_) => { ui.label(crate::error_text(ui, displayed)); }
        }
    })
}

fn capture_presented(
    text: &str,
    classification: Classification,
    projection: Option<&TraceValue>,
    session: Option<&Session>,
    capture_failed: &mut bool,
    control: &'static str,
) {
    trace_config_editor_call!("desktop::config_editor::capture_presented", fields [
        "classification" => TraceValue::data(format!("{classification:?}")),
        "text" => TraceValue::Secret,
        "control" => TraceValue::data(control),
    ], output |_result: &()| TraceValue::data("captured"), {
        let presented = projection.map_or_else(
            || PresentedText::new(text, classification),
            |projection| PresentedText::with_trace_projection(text, projection),
        );
        let _ = presented.capture(session, capture_failed, DisplayControl::new(control));
    })
}

/// Categoria di file TOML che il pannello configura per il profilo selezionato.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigDocumentKind {
    /// Profilo account globale con override per ogni persona.
    Accounts,
    /// Dizionario effettivo della ricerca.
    SearchDictionary,
    /// Regole dei parametri condivise.
    CommonParameters,
    /// Regole dei parametri specifiche della persona.
    PatientParameters,
    /// Metadati clinici curati e punti osservati della persona.
    PatientMetadata,
    /// Manifest sorgente dell'importazione delle osservazioni.
    ObservationManifest,
    /// Stato di provenienza generato dall'importazione.
    ObservationState,
    /// Serie e punti generati dall'importazione isolata.
    ImportedObservations,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigDocumentScope {
    /// File globale condiviso tra tutte le persone.
    Global,
    /// File collegato alla sola persona selezionata.
    Person,
    /// File di profilo o condiviso tra più persone.
    Shared,
}

/// Documento scoperto dal profilo attivo, con la relativa descrizione italiana.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigDocumentInfo {
    /// Ruolo semantico del file.
    pub kind: ConfigDocumentKind,
    pub scope: ConfigDocumentScope,
    /// Percorso reale configurato dal profilo.
    pub path: PathBuf,
    /// Testo mostrato per distinguere documenti e ambiti.
    pub label: String,
}

struct ConfigDocument {
    info: ConfigDocumentInfo,
    session: Option<EditorSession>,
    patient_identity: Option<String>,
    initial_draft: Option<String>,
    persisted_draft: Option<String>,
    open_error: Option<OperationError>,
    action_error: Option<ConfigEditorError>,
    semantic_error: Option<OperationError>,
    syntax: SyntaxValidation,
    pending_form_inputs: Vec<PendingFormInput>,
    external_edit: Option<ExternalEdit>,
}

#[derive(Clone, Debug)]
pub(crate) enum ConfigEditorError {
    Operation(OperationError),
    Localized {
        fallback: String,
        message: LocalizedMessage,
    },
    Plain(String),
}

fn render_operation_error(error: &OperationError, language: Language) -> String {
    error
        .localized_message(operation_locale(language))
        .unwrap_or_else(|| {
            format!(
                "[{}: missing editor operation message]",
                operation_locale(language).as_str()
            )
        })
}

fn operation_locale(language: Language) -> OperationLocale {
    match language {
        Language::Italian => OperationLocale::ITALIAN,
        Language::Arabic => OperationLocale::ARABIC,
        Language::French => OperationLocale::FRENCH,
        Language::English => OperationLocale::ENGLISH,
        Language::German => OperationLocale::GERMAN,
        Language::Spanish => OperationLocale::SPANISH,
        Language::Chinese => OperationLocale::CHINESE,
    }
}

/// Converte gli errori interni dell'editor in messaggi localizzati per la GUI.
impl ConfigEditorError {
    pub(crate) fn render(&self, language: Language) -> String {
        let _language_scope = LanguageScope::set(language);
        match self {
            Self::Operation(error) => render_operation_error(error, language),
            Self::Localized { fallback, message } => message
                .render_for(operation_locale(language))
                .unwrap_or_else(|| {
                    if language == Language::Italian || language == Language::French {
                        fallback.clone()
                    } else {
                        format!(
                            "[{}: missing editor operation message]",
                            operation_locale(language).as_str()
                        )
                    }
                }),
            Self::Plain(message) => editor_i18n::display_catalog_message(message).into_owned(),
        }
    }
}

fn localized_editor_error<const N: usize>(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> ConfigEditorError {
    let message = arguments.into_iter().fold(
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
        |message, (name, value)| message.with_argument(name, value),
    );
    let message = [
        (Language::Arabic, OperationLocale::ARABIC),
        (Language::English, OperationLocale::ENGLISH),
        (Language::German, OperationLocale::GERMAN),
        (Language::Spanish, OperationLocale::SPANISH),
        (Language::Chinese, OperationLocale::CHINESE),
    ]
    .into_iter()
    .fold(message, |message, (language, locale)| {
        let gui_language = match language {
            Language::Italian => crate::settings::Language::Italian,
            Language::Arabic => crate::settings::Language::Arabic,
            Language::French => crate::settings::Language::French,
            Language::English => crate::settings::Language::English,
            Language::German => crate::settings::Language::German,
            Language::Spanish => crate::settings::Language::Spanish,
            Language::Chinese => crate::settings::Language::Chinese,
        };
        crate::main_i18n::operation_template(gui_language, italian)
            .map_or(message.clone(), |template| {
                message.with_template(locale, template)
            })
    });
    let fallback = message
        .render_for(OperationLocale::ITALIAN)
        .unwrap_or_else(|| italian.to_owned());
    ConfigEditorError::Localized { fallback, message }
}

/// Conserva come messaggio semplice un errore prodotto dalle operazioni UI.
impl From<String> for ConfigEditorError {
    fn from(message: String) -> Self {
        Self::Plain(message)
    }
}

/// Mantiene struttura, codice e proiezione Trace dell'errore operativo.
impl From<OperationError> for ConfigEditorError {
    fn from(error: OperationError) -> Self {
        Self::Operation(error)
    }
}

struct ExternalEdit {
    child: Option<Child>,
    temporary: NamedTempFile,
    // Field order drops the file before its private containing directory.
    _private_directory: TempDir,
    baseline: String,
    exit_status: Option<ExitStatus>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PendingFormInput {
    cache_key: String,
    path: String,
    span: Range<usize>,
    original: String,
    raw: String,
    message: String,
}

/// Stato isolato del pannello di configurazione per una persona.
pub struct ConfigEditorState {
    documents: Vec<ConfigDocument>,
    accounts: Option<AccountsConfig>,
    persisted_accounts: Option<AccountsConfig>,
    selected_person_id: Option<String>,
    selected_document: usize,
    advanced_mode: bool,
    reload_required: bool,
    no_dictionary: bool,
    new_observation_filename: String,
    new_dictionary_filename: String,
    dictionary_creation_status: Option<String>,
    save_all_error: Option<ConfigEditorError>,
    context_stale: bool,
    initial_editor_mode_applied: bool,
    external_editor_default: bool,
    language: Language,
    confirm_delete_selected: bool,
}

/// Esito della presentazione del pannello.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigEditorOutcome {
    /// Nessun file attivo è stato modificato.
    Unchanged,
    /// Un file è stato applicato: il chiamante deve ricaricare il profilo e
    /// invalidare i risultati derivati già in memoria.
    ReloadRequired,
}

impl ConfigEditorState {
    /// Elenca i file modificabili per la persona, senza aprire bozze o avviare I/O di scrittura.
    pub fn document_options(
        effective_accounts: &AccountsConfig,
        selected_person_id: &str,
    ) -> Result<Vec<ConfigDocumentInfo>, String> {
        let selected = effective_accounts
            .people
            .iter()
            .find(|person| person.id == selected_person_id)
            .ok_or_else(|| {
                "La persona selezionata non appartiene al profilo caricato.".to_owned()
            })?;
        discover_documents(
            effective_accounts,
            selected_person_id,
            &selected.search.dictionary,
            &selected.metadata_directory,
        )
        .map(|(documents, _)| documents)
    }

    /// Elenca i file globali e quelli effettivamente condivisi fra più persone.
    pub fn document_options_for_all(
        effective_accounts: &AccountsConfig,
    ) -> Result<Vec<ConfigDocumentInfo>, String> {
        let mut documents = vec![ConfigDocumentInfo {
            kind: ConfigDocumentKind::Accounts,
            scope: ConfigDocumentScope::Shared,
            path: effective_accounts.path.clone(),
            label: "Account globali e override persona".to_owned(),
        }];
        if let Some(path) = &effective_accounts.search.dictionary {
            documents.push(ConfigDocumentInfo {
                kind: ConfigDocumentKind::SearchDictionary,
                scope: ConfigDocumentScope::Global,
                path: path.clone(),
                label: "Dizionario globale".to_owned(),
            });
        }
        for person in &effective_accounts.people {
            for mut document in linked_configuration_documents(
                effective_accounts,
                &person.id,
                &person.search.dictionary,
                &person.metadata_directory,
            ) {
                if document.kind == ConfigDocumentKind::SearchDictionary
                    && document.scope == ConfigDocumentScope::Shared
                    && effective_accounts.search.dictionary.as_ref() != Some(&document.path)
                {
                    document.label = "Dizionario condiviso".to_owned();
                }
                if document.scope != ConfigDocumentScope::Person
                    && !documents.iter().any(|existing| {
                        existing.kind == document.kind && existing.path == document.path
                    })
                {
                    documents.push(document);
                }
            }
        }
        Ok(documents)
    }

    /// Individua il contesto persona necessario per aprire un file globale o condiviso.
    pub fn document_person_for_path(accounts: &AccountsConfig, path: &Path) -> Option<String> {
        accounts.people.iter().find_map(|person| {
            linked_configuration_documents(
                accounts,
                &person.id,
                &person.search.dictionary,
                &person.metadata_directory,
            )
            .iter()
            .any(|document| document.path == path)
            .then(|| person.id.clone())
        })
    }

    /// Seleziona un documento già scoperto tramite il suo percorso configurato.
    pub fn select_document_path(&mut self, path: &Path) -> bool {
        let Some(index) = self
            .documents
            .iter()
            .position(|document| document.info.path == path)
        else {
            return false;
        };
        self.selected_document = index;
        true
    }

    /// Percorso del documento effettivamente aperto nell'editor.
    #[must_use]
    pub fn selected_document_path(&self) -> Option<&Path> {
        self.documents
            .get(self.selected_document)
            .map(|document| document.info.path.as_path())
    }

    /// Restituisce i documenti noti all'editor senza esporre bozze o contenuti.
    #[must_use]
    pub fn document_infos(&self) -> Vec<ConfigDocumentInfo> {
        self.documents
            .iter()
            .map(|document| document.info.clone())
            .collect()
    }

    /// Avvia l'editor esterno configurato per il documento selezionato.
    pub fn start_external_editor(&mut self, settings: &Settings) -> Result<(), String> {
        let document = self
            .documents
            .get_mut(self.selected_document)
            .ok_or_else(|| {
                "Selezionare un file di configurazione prima di aprire l'editor.".to_owned()
            })?;
        begin_external_editor(document, settings)
    }

    fn delete_selected_document(&mut self) {
        let Some(document) = self.documents.get(self.selected_document) else {
            return;
        };
        if matches!(
            document.info.kind,
            ConfigDocumentKind::Accounts
                | ConfigDocumentKind::ObservationState
                | ConfigDocumentKind::ImportedObservations
        ) {
            self.save_all_error = Some(ConfigEditorError::Plain("Questo documento è un profilo account o un artefatto generato e non può essere eliminato da qui.".into()));
            return;
        }
        match remove_selected_document_file(&document.info.path) {
            Ok(()) => {
                self.documents.remove(self.selected_document);
                self.selected_document = self
                    .selected_document
                    .min(self.documents.len().saturating_sub(1));
                self.reload_required = true;
                self.save_all_error = None;
            }
            Err(error) => self.save_all_error = Some(ConfigEditorError::Plain(error)),
        }
    }

    /// Selects the display language for this editor instance.
    pub(crate) fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    /// Imposta la modalità iniziale dell'editor; la scelta manuale resta valida per la sessione.
    pub fn set_initial_editor_mode(&mut self, mode: EditorMode) {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::set_initial_editor_mode", fields [
            "mode" => TraceValue::data(match mode { EditorMode::Guided => "guided", EditorMode::AdvancedToml => "advanced_toml", EditorMode::External => "external" }),
        ], output |_result: &()| TraceValue::data("set"), {
            if self.initial_editor_mode_applied { return; }
            self.advanced_mode = mode == EditorMode::AdvancedToml;
            self.external_editor_default = mode == EditorMode::External;
            self.initial_editor_mode_applied = true;
        })
    }

    /// Scopre i file reali del profilo e apre una bozza separata per ciascuno.
    pub(crate) fn open(
        accounts: &AccountsConfig,
        selected_person_id: &str,
    ) -> Result<Self, ConfigEditorError> {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::open", fields [
            "accounts_path" => TraceValue::path(&accounts.path),
            "person_id" => TraceValue::Secret,
            "document_count" => TraceValue::data(accounts.people.len()),
        ], output |result: &Result<Self, ConfigEditorError>| trace_status(if result.is_ok() { "opened" } else { "error" }), {
            let selected = accounts
                .people
                .iter()
                .find(|person| person.id == selected_person_id)
                .ok_or_else(|| "La persona selezionata non appartiene al profilo caricato.".to_owned())?;
            let (specs, no_dictionary) = discover_documents(accounts, selected_person_id, &selected.search.dictionary, &selected.metadata_directory)?;
            let identity = Some(PatientIdentity::new(selected_person_id.to_owned()));
            let documents = specs
                .into_iter()
                .map(|info| {
                    let is_patient = matches!(info.kind, ConfigDocumentKind::PatientParameters | ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest | ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations);
                    let patient_identity = is_patient.then(|| selected_person_id.to_owned());
                    let document_identity = if is_patient { identity.clone() } else { None };
                    let result = EditorSession::open(&info.path, document_identity);
                    match result {
                        Ok(session) => {
                            let syntax = session.validate_syntax();
                            let initial_draft = Some(session.draft().to_owned());
                            ConfigDocument { info, session: Some(session), patient_identity, initial_draft, persisted_draft: None, open_error: None, action_error: None, semantic_error: None, syntax, pending_form_inputs: Vec::new(), external_edit: None }
                        }
                        Err(error) => ConfigDocument {
                            info,
                            session: None,
                            patient_identity,
                            initial_draft: None,
                            persisted_draft: None,
                            open_error: Some(error),
                            action_error: None,
                            semantic_error: None,
                            syntax: SyntaxValidation { valid: false, line: None, column: None, message: None },
                            pending_form_inputs: Vec::new(),
                            external_edit: None,
                        },
                    }
                })
                .collect();
            Ok(Self {
                documents,
                accounts: Some(accounts.clone()),
                persisted_accounts: Some(accounts.clone()),
                selected_person_id: Some(selected_person_id.to_owned()),
                selected_document: 0,
                advanced_mode: false,
                reload_required: false,
                no_dictionary,
                new_observation_filename: String::new(),
                new_dictionary_filename: String::new(),
                dictionary_creation_status: None,
                save_all_error: None,
                context_stale: false,
                initial_editor_mode_applied: false,
                external_editor_default: false,
                language: Language::Italian,
                confirm_delete_selected: false,
            })
        })
    }

    /// Apre il pannello distinguendo profilo persistito e valori effettivi della sessione.
    pub(crate) fn open_with_context(
        persisted_accounts: &AccountsConfig,
        effective_accounts: &AccountsConfig,
        selected_person_id: &str,
    ) -> Result<Self, ConfigEditorError> {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::open_with_context", fields [
            "same_path" => TraceValue::data(persisted_accounts.path == effective_accounts.path),
            "person_id" => TraceValue::Secret,
        ], output |result: &Result<Self, ConfigEditorError>| trace_status(if result.is_ok() { "opened" } else { "error" }), {
            let mut editor = Self::open(effective_accounts, selected_person_id)?;
            editor.persisted_accounts = Some(persisted_accounts.clone());
            Ok(editor)
        })
    }

    /// Apre il solo accounts TOML anche quando il profilo non è importabile.
    ///
    /// Questa modalità consente di correggere errori di schema o percorsi; i
    /// dizionari e le regole dipendenti restano nascosti finché il chiamante
    /// non ricarica un profilo valido.
    pub(crate) fn open_accounts_path(path: impl Into<PathBuf>) -> Result<Self, ConfigEditorError> {
        let path = path.into();
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::open_accounts_path", fields [
            "accounts_path" => TraceValue::path(&path),
        ], output |result: &Result<Self, ConfigEditorError>| trace_status(if result.is_ok() { "opened" } else { "error" }), {
            let session = EditorSession::open(&path, None)?;
            let syntax = session.validate_syntax();
            let initial_draft = Some(session.draft().to_owned());
            Ok(Self {
                documents: vec![ConfigDocument {
                    info: ConfigDocumentInfo { kind: ConfigDocumentKind::Accounts, scope: ConfigDocumentScope::Shared, label: "Account globali e override persona".to_owned(), path },
                    session: Some(session),
                    patient_identity: None,
                    initial_draft,
                    persisted_draft: None,
                    open_error: None,
                    action_error: None,
                    semantic_error: None,
                    syntax,
                    pending_form_inputs: Vec::new(),
                    external_edit: None,
                }],
                accounts: None,
                persisted_accounts: None,
                selected_person_id: None,
                selected_document: 0,
                advanced_mode: false,
                reload_required: false,
                no_dictionary: true,
                new_observation_filename: String::new(),
                new_dictionary_filename: String::new(),
                dictionary_creation_status: None,
                save_all_error: None,
                context_stale: false,
                initial_editor_mode_applied: false,
                external_editor_default: false,
                language: Language::Italian,
                confirm_delete_selected: false,
            })
        })
    }

    /// Aggiorna i documenti distinguendo il profilo persistito dal contesto effettivo.
    pub fn refresh_linked_documents_with_context(
        &mut self,
        persisted_accounts: &AccountsConfig,
        effective_accounts: &AccountsConfig,
        selected_person_id: &str,
    ) -> Result<(), String> {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::refresh_linked_documents_with_context", fields [
            "profile_path" => TraceValue::path(&effective_accounts.path),
            "person_id" => TraceValue::Secret,
        ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "refreshed" } else { "error" }), {
            if self.has_unsaved_drafts() {
                return Err("Salvare o scartare tutte le bozze modificate prima di cambiare il profilo selezionato.".to_owned());
            }
            if self.context_stale
                && self.accounts.as_ref() == Some(effective_accounts)
                && self.persisted_accounts.as_ref() == Some(persisted_accounts)
            {
                return Err("Ricaricare il profilo dal file aggiornato prima di riaprire i documenti dipendenti.".to_owned());
            }
            *self = Self::open_with_context(persisted_accounts, effective_accounts, selected_person_id)
                .map_err(|error| error.render(Language::Italian))?;
            Ok(())
        })
    }

    /// Indica se un cambio di profilo scarterebbe una bozza non salvata.
    #[must_use]
    pub fn has_unsaved_drafts(&self) -> bool {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::has_unsaved_drafts", fields [
            "document_count" => TraceValue::data(self.documents.len()),
        ], output |result: &bool| TraceValue::data(*result), {
            self.documents.iter().any(|document| document.external_edit.is_some() || !document.pending_form_inputs.is_empty() || match (&document.session, &document.initial_draft) {
                (Some(session), Some(initial)) => session.draft() != initial && document.persisted_draft.as_deref() != Some(session.draft()),
                _ => false,
            })
        })
    }

    /// Indica che account o dizionario di base richiede un reload semantico.
    #[must_use]
    pub fn requires_context_reload(&self) -> bool {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::requires_context_reload", fields [
            "context_stale" => TraceValue::data(self.context_stale),
        ], output |result: &bool| TraceValue::data(*result), self.context_stale)
    }

    /// Confronta profilo persistito, valori effettivi e persona selezionata.
    #[must_use]
    pub fn matches_context_with_context(
        &self,
        persisted_accounts: &AccountsConfig,
        effective_accounts: &AccountsConfig,
        selected_person_id: &str,
    ) -> bool {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::matches_context", fields [
            "accounts_path" => TraceValue::path(&effective_accounts.path),
            "person_id" => TraceValue::Secret,
        ], output |result: &bool| TraceValue::data(*result), {
            let Some(person) = effective_accounts.people.iter().find(|person| person.id == selected_person_id) else { return false; };
            let Ok((expected, _)) = discover_documents(effective_accounts, selected_person_id, &person.search.dictionary, &person.metadata_directory) else { return false; };
            self.selected_person_id.as_deref() == Some(selected_person_id)
                && self.accounts.as_ref() == Some(effective_accounts)
                && self.persisted_accounts.as_ref() == Some(persisted_accounts)
                && self.documents.iter().map(|document| &document.info).eq(expected.iter())
        })
    }

    /// Salva esplicitamente le bozze modificate prima di un cambio di contesto.
    fn save_all_drafts(&mut self) -> Result<(), ConfigEditorError> {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::save_all_drafts", fields [
            "document_count" => TraceValue::data(self.documents.len()),
        ], output |result: &Result<(), ConfigEditorError>| trace_status(if result.is_ok() { "saved" } else { "error" }), {
            for document in &mut self.documents {
                if let Some(session) = &mut document.session {
                    if !document.pending_form_inputs.is_empty() {
                        let materialized = materialize_pending_form_inputs(session.draft(), &document.pending_form_inputs)?;
                        session.set_draft(materialized);
                        document.pending_form_inputs.clear();
                    }
                    if document.initial_draft.as_deref() == Some(session.draft()) {
                        continue;
                    }
                    session.save_draft()?;
                    document.persisted_draft = Some(session.draft().to_owned());
                }
            }
            Ok(())
        })
    }

    /// Indica se un file è stato applicato e richiede ricaricamento del profilo.
    #[must_use]
    pub fn outcome(&self) -> ConfigEditorOutcome {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::outcome", fields [
            "reload_required" => TraceValue::data(self.reload_required),
        ], output |result: &ConfigEditorOutcome| TraceValue::data(match result {
            ConfigEditorOutcome::ReloadRequired => "reload_required",
            ConfigEditorOutcome::Unchanged => "unchanged",
        }), if self.reload_required { ConfigEditorOutcome::ReloadRequired } else { ConfigEditorOutcome::Unchanged })
    }

    /// Disegna navigazione, editor guidato e sorgente avanzata.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        operation_active: bool,
        context_stale: bool,
        log_session: Option<&Session>,
        capture_failed: &mut bool,
    ) -> ConfigEditorOutcome {
        trace_config_editor_call!("desktop::config_editor::ConfigEditorState::show", fields [
            "document_count" => TraceValue::data(self.documents.len()),
            "person_id" => self.selected_person_id.as_deref().map_or(TraceValue::Data(serde_json::Value::Null), |_| TraceValue::Secret),
            "advanced_mode" => TraceValue::data(self.advanced_mode),
            "external_editor_configured" => TraceValue::data(settings.external_editor.is_some()),
            "operation_active" => TraceValue::data(operation_active),
            "context_stale" => TraceValue::data(context_stale || self.context_stale),
        ], output |result: &ConfigEditorOutcome| TraceValue::data(match result {
            ConfigEditorOutcome::ReloadRequired => "reload_required",
            ConfigEditorOutcome::Unchanged => "unchanged",
        }), {
            let _language_scope = LanguageScope::set(self.language);
            if !self.initial_editor_mode_applied {
                self.set_initial_editor_mode(settings.editor_mode);
            }
            if self.reload_required {
                ui.colored_label(ui.visuals().text_color(), editor_i18n::text("Configurazione applicata. Ricaricare il profilo prima di continuare."));
            }
            if self.accounts.is_some() && self.no_dictionary {
                ui.label(editor_i18n::text("Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite."));
            }
            if self.documents.is_empty() {
                ui.label(editor_i18n::text("Nessun documento di configurazione modificabile è stato trovato."));
                return self.outcome();
            }
            if self.confirm_delete_selected {
                let mut confirm = false;
                let mut cancel = false;
                ui.ctx().show_viewport_immediate(
                    egui::ViewportId::from_hash_of("sanikey-config-delete-confirmation"),
                    crate::desktop_viewport()
                        .with_title(editor_i18n::text("Conferma eliminazione file"))
                        .with_inner_size([520.0, 200.0]),
                    |ui, _class| {
                    if ui.input(|input| input.viewport().close_requested()) {
                        cancel = true;
                        return;
                    }
                    egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(document) = self.documents.get(self.selected_document) {
                        ui.label(editor_i18n::interpolate("File selezionato: {name}", &[("name", &document.info.label)]));
                        capture_presented(&document.info.path.display().to_string(), Classification::Secret, None, log_session, capture_failed, "config_editor_delete_path");
                    }
                    ui.label(editor_i18n::text("Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare."));
                    ui.horizontal(|ui| {
                        confirm = ui.button(editor_i18n::text("Elimina il file selezionato")).clicked();
                        cancel = ui.button(editor_i18n::text("Annulla")).clicked();
                    });
                    });
                });
                if cancel { self.confirm_delete_selected = false; }
                if confirm {
                    self.confirm_delete_selected = false;
                    if self.has_unsaved_drafts() {
                        self.save_all_error = Some(ConfigEditorError::Plain("Salva o scarta tutte le bozze prima di eliminare un file.".into()));
                    } else {
                        self.delete_selected_document();
                    }
                }
            }
            let external_editor_active = self.documents.iter().any(|item| item.external_edit.is_some());
            if ui.add_enabled(!external_editor_active, egui::Button::new(editor_i18n::text("Salva tutte le bozze modificate"))).clicked() {
                self.save_all_error = self.save_all_drafts().err();
            }
            if let Some(error) = &self.save_all_error {
                ui.label(crate::error_text(ui, error.render(self.language)));
            }
            let current_pending_form_input = self.documents.get(self.selected_document).is_some_and(|document| {
                !document.pending_form_inputs.is_empty() || match (&document.session, &document.initial_draft) {
                    (Some(session), Some(initial)) => session.draft() != initial && document.persisted_draft.as_deref() != Some(session.draft()),
                    _ => false,
                }
            });
            ui.separator();
            if let (Some(accounts), Some(person_id)) = (&self.accounts, &self.selected_person_id)
                && let Some(person) = accounts.people.iter().find(|person| &person.id == person_id)
            {
                ui.horizontal(|ui| {
                    ui.label(editor_i18n::text("Nuovo dizionario nella cartella metadata"));
                    ui.text_edit_singleline(&mut self.new_dictionary_filename);
                    if ui.add_enabled(!operation_active && !context_stale && !self.context_stale && self.new_dictionary_filename.starts_with("dizionario-") && valid_observation_filename(&self.new_dictionary_filename), egui::Button::new(editor_i18n::text("Crea dizionario vuoto"))).clicked() {
                        let path = person.metadata_directory.join(&self.new_dictionary_filename);
                        self.dictionary_creation_status = Some(match create_empty_dictionary(&path) {
                            Ok(()) => editor_i18n::interpolate("Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo.", &[("path", &path.display().to_string())]),
                            Err(error) => editor_i18n::interpolate("Creazione dizionario fallita: {error}", &[("error", &error)]),
                        });
                    }
                });
                ui.label(editor_i18n::text("Il nome del dizionario deve iniziare con dizionario- e terminare con .toml."));
                if let Some(message) = &self.dictionary_creation_status {
                    show_presented(ui, message, Classification::Secret, None, log_session, capture_failed, PresentationControl::DictionaryCreationStatus);
                }
                ui.horizontal(|ui| {
                    ui.label(editor_i18n::text("Nuovo file punti osservazioni"));
                    ui.text_edit_singleline(&mut self.new_observation_filename);
                    if ui.add_enabled(!current_pending_form_input && !external_editor_active && !operation_active && valid_observation_filename(&self.new_observation_filename), egui::Button::new(editor_i18n::text("Aggiungi file"))).clicked() {
                        let path = person.metadata_directory.join("observations").join(&self.new_observation_filename);
                        if let Some(index) = self.documents.iter().position(|document| document.info.path == path) {
                            self.selected_document = index;
                        } else {
                            let info = ConfigDocumentInfo { kind: ConfigDocumentKind::PatientMetadata, scope: ConfigDocumentScope::Person, label: editor_i18n::interpolate("Punti osservazioni · {name}", &[("name", &self.new_observation_filename)]), path };
                            let patient_identity = Some(person_id.clone());
                            let opened = EditorSession::open(&info.path, patient_identity.clone().map(PatientIdentity::new));
                            let (session, initial_draft, syntax, open_error) = match opened {
                                Ok(session) => { let syntax = session.validate_syntax(); let draft = Some(session.draft().to_owned()); (Some(session), draft, syntax, None) },
                                Err(error) => (None, None, SyntaxValidation { valid: false, line: None, column: None, message: None }, Some(error)),
                            };
                            self.documents.push(ConfigDocument { info, session, patient_identity, initial_draft, persisted_draft: None, open_error, action_error: None, semantic_error: None, syntax, pending_form_inputs: Vec::new(), external_edit: None });
                            self.selected_document = self.documents.len() - 1;
                        }
                        self.new_observation_filename.clear();
                    }
                });
                ui.label(editor_i18n::text("Usa un nome .toml con lettere, numeri, trattini o underscore."));
            }
            ui.heading(editor_i18n::text("Scelta del file"));
            let selected_label = self.documents.get(self.selected_document).map_or_else(|| editor_i18n::text("Seleziona un file").into_owned(), |document| {
                let label = editor_i18n::display_label(&document.info.label);
                let filename = document.info.path.file_name().unwrap_or_default().to_string_lossy();
                format!("{label} · {filename}")
            });
            ui.add_enabled_ui(!current_pending_form_input && !external_editor_active, |ui| {
                egui::ComboBox::from_label(egui::RichText::new(editor_i18n::text("File da modificare")).italics())
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for (scope, heading) in [
                            (ConfigDocumentScope::Global, editor_i18n::text("File globali")),
                            (ConfigDocumentScope::Person, editor_i18n::text("File della persona")),
                            (ConfigDocumentScope::Shared, editor_i18n::text("File condivisi o misti")),
                        ] {
                            let mut group = self.documents.iter().enumerate().filter(|(_, document)| document.info.scope == scope).peekable();
                            if group.peek().is_some() {
                                ui.label(egui::RichText::new(heading.as_ref()).strong());
                                for (index, document) in group {
                                    let label = editor_i18n::display_label(&document.info.label);
                                    let filename = document.info.path.file_name().unwrap_or_default().to_string_lossy();
                                    ui.selectable_value(&mut self.selected_document, index, format!("{label} · {filename}"));
                                }
                            }
                        }
                    });
            });
            if current_pending_form_input {
                ui.label(editor_i18n::text("Salva la bozza o scarta le modifiche prima di scegliere un altro file."));
            }
            let index = self.selected_document.min(self.documents.len() - 1);
            let other_unsaved_drafts = self.documents.iter().enumerate().any(|(other_index, item)| {
                other_index != index && match (&item.session, &item.initial_draft) {
                    (Some(session), Some(initial)) => session.draft() != initial && item.persisted_draft.as_deref() != Some(session.draft()),
                    _ => false,
                }
            });
            let external_changes = self.documents.iter().map(|item| {
                item.session.as_ref().is_some_and(|session| session.has_external_modification().unwrap_or(true))
            }).collect::<Vec<_>>();
            let any_external_change = external_changes.iter().any(|changed| *changed);
            let mut action = UiAction::None;
            let document = &mut self.documents[index];
            if document.external_edit.is_some() {
                if let Err(error) = poll_external_editor(document) {
                    document.action_error = Some(localized_editor_error(
                        "config_editor.external_editor.poll_failed",
                        "Impossibile controllare l'editor esterno: {detail}",
                        "Impossible de vérifier l’éditeur externe : {detail}",
                        [("detail", error.to_string())],
                    ));
                }
                ui.separator();
                ui.heading(editor_i18n::text("Editor esterno"));
                ui.label(editor_i18n::text("Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche."));
                let running = document.external_edit.as_ref().is_some_and(|edit| edit.child.is_some());
                ui.label(editor_i18n::text(if running { "Processo editor attivo." } else { "Processo editor terminato; la bozza temporanea è ancora disponibile." }));
                if let Some(code) = document.external_edit.as_ref()
                    .and_then(|edit| edit.exit_status.as_ref())
                    .and_then(ExitStatus::code)
                {
                    ui.label(editor_i18n::text("Codice di uscita dell'editor: {code}.").replace("{code}", &code.to_string()));
                }
                let mut import_clicked = false;
                let mut close_clicked = false;
                ui.horizontal_wrapped(|ui| {
                    import_clicked = ui.button(editor_i18n::text("Importa modifiche dall'editor")).clicked();
                    close_clicked = ui.button(editor_i18n::text("Chiudi sessione editor")).clicked();
                });
                if import_clicked {
                    match import_external_editor_draft(document, self.persisted_accounts.as_ref(), self.accounts.as_ref(), self.selected_person_id.as_deref()) {
                        Ok(()) => document.action_error = None,
                        Err(error) => document.action_error = Some(error.into()),
                    }
                }
                if close_clicked {
                    document.external_edit = None;
                    document.action_error = None;
                }
                if let Some(error) = &document.action_error {
                    let rendered = error.render(self.language);
                    show_presented(ui, &rendered, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_external_error"));
                }
                ui.label(editor_i18n::text("Chiudere la sessione rimuove il file temporaneo e non termina il processo."));
                return self.outcome();
            }
            if matches!(document.info.kind, ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations) {
                ui.label(editor_i18n::text("File generato: una successiva importazione può sovrascrivere le modifiche."));
            }
            let pending_form_input = !document.pending_form_inputs.is_empty();
            ui.separator();
            ui.heading(editor_i18n::text("Modifica del file"));
            let path_text = editor_i18n::interpolate(
                "Percorso: {path}",
                &[("path", &document.info.path.display().to_string())],
            );
            show_presented(ui, &path_text, Classification::Secret, None, log_session, capture_failed, PresentationControl::Path);
            if let Some(error) = &document.open_error {
                let localized = render_operation_error(error, self.language);
                show_presented(ui, &localized, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_open_error"));
                if matches!(document.info.kind, ConfigDocumentKind::CommonParameters | ConfigDocumentKind::PatientParameters | ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest | ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations)
                    && let Some(parent) = document.info.path.parent()
                    && !parent.exists()
                    && ui.add_enabled(!operation_active, egui::Button::new(editor_i18n::text("Crea cartella metadata privata"))).clicked()
                {
                    match create_private_directory(parent) {
                        Ok(()) => match EditorSession::open(&document.info.path, document.patient_identity.clone().map(PatientIdentity::new)) {
                            Ok(session) => {
                                document.initial_draft = Some(session.draft().to_owned());
                                document.session = Some(session);
                                document.open_error = None;
                                document.action_error = None;
                            }
                            Err(error) => document.action_error = Some(error.into()),
                        },
                        Err(error) => document.action_error = Some(error.into()),
                    }
                }
                if matches!(document.info.kind, ConfigDocumentKind::SearchDictionary | ConfigDocumentKind::CommonParameters | ConfigDocumentKind::PatientParameters | ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest)
                    && document.info.path.parent().is_some_and(Path::is_dir)
                    && ui.add_enabled(!operation_active && !context_stale && !self.context_stale && !any_external_change, egui::Button::new(editor_i18n::text("Crea file vuoto selezionato"))).clicked()
                {
                    match create_empty_selected_config(&document.info.path) {
                        Ok(()) => match EditorSession::open(&document.info.path, document.patient_identity.clone().map(PatientIdentity::new)) {
                            Ok(session) => {
                                document.initial_draft = Some(session.draft().to_owned());
                                document.session = Some(session);
                                document.open_error = None;
                                document.action_error = None;
                            }
                            Err(error) => document.action_error = Some(error.into()),
                        },
                        Err(error) => document.action_error = Some(ConfigEditorError::Plain(error)),
                    }
                }
                if let Some(action_error) = &document.action_error {
                    let rendered = action_error.render(self.language);
                    show_presented(ui, &rendered, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_action_error"));
                }
                return self.outcome();
            }
            if matches!(document.info.kind, ConfigDocumentKind::SearchDictionary | ConfigDocumentKind::CommonParameters | ConfigDocumentKind::PatientParameters | ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest)
                && !document.info.path.exists()
                && document.info.path.parent().is_some_and(Path::is_dir)
                && ui.add_enabled(!operation_active && !context_stale && !self.context_stale && !any_external_change, egui::Button::new(editor_i18n::text("Crea file vuoto selezionato"))).clicked()
            {
                match create_empty_selected_config(&document.info.path) {
                    Ok(()) => match EditorSession::open(&document.info.path, document.patient_identity.clone().map(PatientIdentity::new)) {
                        Ok(session) => {
                            document.initial_draft = Some(session.draft().to_owned());
                            document.session = Some(session);
                            document.open_error = None;
                            document.action_error = None;
                        }
                        Err(error) => document.action_error = Some(error.into()),
                    },
                    Err(error) => document.action_error = Some(ConfigEditorError::Plain(error)),
                }
            }
            let Some(session) = document.session.as_mut() else { return self.outcome(); };
            capture_presented(session.draft(), Classification::Secret, None, log_session, capture_failed, "config_editor_draft");
            let saved_draft = session.has_saved_draft();
            let saved_draft_available = matches!(&saved_draft, Ok(true));
            let current_unsaved = document.initial_draft.as_deref() != Some(session.draft())
                && document.persisted_draft.as_deref() != Some(session.draft());
            document.syntax = session.validate_syntax();
            let external_change = external_changes[index];
            let stale_other_context = external_changes.iter().enumerate().any(|(other, changed)| other != index && *changed);
            document.semantic_error = if document.syntax.valid {
                validate_live(&document.info, session.draft(), self.persisted_accounts.as_ref(), self.accounts.as_ref(), self.selected_person_id.as_deref(), false).err()
            } else { None };
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!pending_form_input, egui::Button::new(editor_i18n::text("Editor guidato"))).clicked() { self.advanced_mode = false; }
                if ui.add_enabled(!pending_form_input, egui::Button::new(editor_i18n::text("TOML avanzato"))).clicked() { self.advanced_mode = true; }
                if ui.button(editor_i18n::text("Salva bozza privata")).clicked() { action = UiAction::Save; }
                let external_label = if self.external_editor_default { editor_i18n::text("Apri editor esterno (predefinito)") } else { editor_i18n::text("Apri editor esterno") };
                if ui.add_enabled(settings.external_editor.is_some() && !external_editor_active && !pending_form_input && !operation_active, egui::Button::new(external_label)).clicked() { action = UiAction::ExternalLaunch; }
                if ui.add_enabled(saved_draft_available && !current_unsaved && !pending_form_input, egui::Button::new(editor_i18n::text("Ripristina bozza"))).clicked() { action = UiAction::Restore; }
                if ui.add_enabled(document.initial_draft.as_deref() != Some(session.draft()) || pending_form_input, egui::Button::new(editor_i18n::text("Scarta modifiche in memoria"))).clicked() { action = UiAction::ResetDraft; }
                if ui.add_enabled(!pending_form_input && !operation_active && !context_stale && !self.context_stale && !any_external_change && !other_unsaved_drafts && document.syntax.valid && document.semantic_error.is_none(), egui::Button::new(editor_i18n::text("Applica"))).clicked() { action = UiAction::Apply; }
                if ui.add_enabled(saved_draft_available, egui::Button::new(editor_i18n::text("Scarta bozza salvata"))).clicked() { action = UiAction::Discard; }
                if !matches!(document.info.kind, ConfigDocumentKind::Accounts | ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations)
                    && ui.add_enabled(!operation_active && !current_unsaved && !pending_form_input && !any_external_change && !self.context_stale, egui::Button::new(editor_i18n::text("Elimina file selezionato…"))).clicked() { action = UiAction::RequestDelete; }
                if external_change && ui.add_enabled(!pending_form_input, egui::Button::new(editor_i18n::text("Ricarica base mantenendo la bozza"))).clicked() { action = UiAction::Rebase; }
            });
            if operation_active {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso."));
            }
            if external_change {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne."));
            }
            if stale_other_context {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare."));
            }
            if any_external_change && !external_change && !stale_other_context {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare."));
            }
            if context_stale || self.context_stale {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti."));
            }
            if other_unsaved_drafts {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo."));
            }
            if pending_form_input {
                ui.colored_label(super::warning_text_color(ui.visuals().panel_fill), editor_i18n::text("Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli."));
                for input in &document.pending_form_inputs {
                    ui.label(crate::error_text(ui, editor_i18n::display(&input.message)));
                }
            }
            if current_unsaved {
                ui.label(editor_i18n::text("Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata."));
            }
            match saved_draft {
                Ok(false) => { ui.label(editor_i18n::text("Nessuna bozza salvata da ripristinare o scartare.")); }
                Err(error) => { show_presented(ui, &render_operation_error(&error, self.language), Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_saved_draft_error")); }
                Ok(true) => {}
            }
            if let Some(error) = &document.action_error {
                let rendered = error.render(self.language);
                show_presented(ui, &rendered, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_action_error"));
            }
            if !document.syntax.valid {
                let location = match (document.syntax.line, document.syntax.column) {
                    (Some(line), Some(column)) => editor_i18n::interpolate(
                        " alla riga {line}, colonna {column}",
                        &[("line", &line.to_string()), ("column", &column.to_string())],
                    ),
                    (Some(line), None) => editor_i18n::interpolate(
                        " alla riga {line}",
                        &[("line", &line.to_string())],
                    ),
                    _ => String::new(),
                };
                ui.label(crate::error_text(ui, editor_i18n::text("Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta.").replace("{location}", &location)));
                if let Some(message) = &document.syntax.message { show_presented(ui, message, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_syntax_error")); }
            } else if let Some(message) = &document.semantic_error {
                let rendered = message
                    .localized_message(operation_locale(self.language))
                    .unwrap_or_else(|| {
                        if self.language == Language::Italian || self.language == Language::French {
                            message.message().to_owned()
                        } else {
                            format!("[{}: missing editor operation message]", operation_locale(self.language).as_str())
                        }
                    });
                let semantic_error = editor_i18n::interpolate(
                    "Validazione semantica: {message}",
                    &[("message", &rendered)],
                );
                show_presented(ui, &semantic_error, Classification::Secret, Some(&TraceValue::Secret), log_session, capture_failed, PresentationControl::Error("config_editor_semantic_error"));
            } else {
                let message = if matches!(document.info.kind, ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest | ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations) {
                    editor_i18n::text("Controllo preliminare valido; la verifica completa viene eseguita all'applicazione.")
                } else { editor_i18n::text("Sintassi e validazione semantica valide.") };
                ui.colored_label(ui.visuals().text_color(), editor_i18n::display(message.as_ref()));
            }
            if self.advanced_mode {
                let mut draft = session.draft().to_owned();
                let response = ui.add(
                    egui::TextEdit::multiline(&mut draft)
                        .code_editor()
                        .desired_rows(22)
                        .desired_width(f32::INFINITY)
                        .lock_focus(true),
                );
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, editor_i18n::text("Contenuto TOML avanzato")));
                if response.changed() { session.set_draft(draft); }
            } else if document.syntax.valid {
                ui.separator();
                ui.label(editor_i18n::text("Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni."));
                let form_scope = format!("{}::{:?}", document.info.path.display(), document.patient_identity);
                match show_document_form(ui, session.draft(), &form_scope, &mut document.pending_form_inputs) {
                    Ok(Some(updated)) => { session.set_draft(updated); document.action_error = None; },
                    Ok(None) => {},
                    Err(error) => { document.action_error = Some(error.into()); }
                }
            } else {
                ui.add_enabled(false, egui::Label::new(editor_i18n::text("Editor guidato non disponibile con sintassi non valida.")));
                if self.advanced_mode { /* invalid text remains editable above */ }
            }
            let mut rebased_session = None;
            match action {
                UiAction::Save => {
                    document.action_error = None;
                    if !document.pending_form_inputs.is_empty() {
                        match materialize_pending_form_inputs(session.draft(), &document.pending_form_inputs) {
                            Ok(materialized) => {
                                session.set_draft(materialized);
                                clear_pending_form_inputs(&mut document.pending_form_inputs);
                                if !session.validate_syntax().valid { self.advanced_mode = true; }
                            }
                            Err(error) => document.action_error = Some(error.into()),
                        }
                    }
                    if document.pending_form_inputs.is_empty() && document.action_error.is_none() {
                        match session.save_draft() {
                            Ok(()) => { document.persisted_draft = Some(session.draft().to_owned()); document.action_error = None; },
                            Err(error) => document.action_error = Some(error.into()),
                        }
                    }
                }
                UiAction::ExternalLaunch => match begin_external_editor(document, settings) {
                    Ok(()) => document.action_error = None,
                    Err(error) => document.action_error = Some(error.into()),
                },
                UiAction::Restore if document.initial_draft.as_deref() != Some(session.draft()) && document.persisted_draft.as_deref() != Some(session.draft()) => {
                    document.action_error = Some(localized_editor_error(
                        "config_editor.draft.restore_unsaved_changes",
                        "La bozza corrente è stata modificata. Salvala o scartala prima del ripristino.",
                        "Le brouillon actuel a été modifié. Enregistrez-le ou annulez-le avant la restauration.",
                        [],
                    ));
                }
                UiAction::Restore => match session.restore_saved_draft() {
                    Ok(true) => { document.persisted_draft = Some(session.draft().to_owned()); document.action_error = None; },
                    Ok(false) => document.action_error = Some(localized_editor_error(
                        "config_editor.draft.no_saved_draft",
                        "Non esiste una bozza salvata per questo documento.",
                        "Aucun brouillon enregistré n’existe pour ce document.",
                        [],
                    )),
                    Err(error) => document.action_error = Some(error.into()),
                },
                UiAction::ResetDraft => match document.initial_draft.clone() {
                    Some(active) => {
                        session.set_draft(active);
                        clear_pending_form_inputs(&mut document.pending_form_inputs);
                        document.action_error = None;
                        document.semantic_error = None;
                    }
                    None => document.action_error = Some(localized_editor_error(
                        "config_editor.draft.no_active_version",
                        "Non è disponibile una versione attiva da ripristinare.",
                        "Aucune version active n’est disponible pour la restauration.",
                        [],
                    )),
                },
                UiAction::Discard => match session.discard_saved_draft() {
                    Ok(false) => document.action_error = Some(localized_editor_error(
                        "config_editor.draft.no_saved_draft",
                        "Non esiste una bozza salvata per questo documento.",
                        "Aucun brouillon enregistré n’existe pour ce document.",
                        [],
                    )),
                    Err(error) => document.action_error = Some(error.into()),
                    Ok(true) => { document.persisted_draft = None; document.action_error = None; },
                },
                UiAction::Rebase => {
                    let draft = session.draft().to_owned();
                    match EditorSession::open(&document.info.path, document.patient_identity.clone().map(PatientIdentity::new)) {
                        Ok(mut rebased) => {
                            let new_baseline = rebased.draft().to_owned();
                            rebased.set_draft(draft);
                            document.initial_draft = Some(new_baseline);
                            document.open_error = None;
                            document.persisted_draft = None;
                            document.action_error = None;
                            if matches!(document.info.kind, ConfigDocumentKind::Accounts | ConfigDocumentKind::SearchDictionary) {
                                self.context_stale = true;
                            }
                            rebased_session = Some(rebased);
                        }
                        Err(error) => document.action_error = Some(error.into()),
                    }
                }
                UiAction::Apply => {
                    if !document.pending_form_inputs.is_empty() {
                        document.action_error = Some(localized_editor_error(
                            "config_editor.apply.incomplete_form_inputs",
                            "Correggere o scartare i campi numerici o data/ora incompleti prima di applicare.",
                            "Corrigez ou annulez les champs numériques ou date/heure incomplets avant l’application.",
                            [],
                        ));
                    } else if !session.validate_syntax().valid {
                        document.action_error = Some(localized_editor_error(
                            "config_editor.apply.invalid_toml_syntax",
                            "Correggere la sintassi TOML prima di applicare.",
                            "Corrigez la syntaxe TOML avant l’application.",
                            [],
                        ));
                    } else if operation_active || self.context_stale || any_external_change || other_unsaved_drafts {
                        document.action_error = Some(localized_editor_error(
                            "config_editor.apply.context_not_ready",
                            "Prima di applicare, ferma l'operazione attiva e risolvi i file di contesto.",
                            "Avant l’application, arrêtez l’opération active et résolvez les fichiers de contexte.",
                            [],
                        ));
                    } else {
                        let draft = session.draft().to_owned();
                        let info = document.info.clone();
                        let persisted_accounts = self.persisted_accounts.as_ref();
                        let accounts = self.accounts.as_ref();
                        let person_id = self.selected_person_id.as_deref();
                        match session.apply_with_operation_error(|_| validate_live(&info, &draft, persisted_accounts, accounts, person_id, true)) {
                            Ok(()) => {
                                document.initial_draft = Some(draft);
                                document.persisted_draft = None;
                                document.action_error = None;
                                self.reload_required = true;
                            }
                            Err(error) => document.action_error = Some(error.into()),
                        }
                    }
                }
                UiAction::RequestDelete => self.confirm_delete_selected = true,
                UiAction::None => {}
            }
            if let Some(rebased) = rebased_session {
                document.session = Some(rebased);
            }
            self.outcome()
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum UiAction {
    None,
    Save,
    ExternalLaunch,
    Restore,
    ResetDraft,
    Apply,
    Discard,
    Rebase,
    RequestDelete,
}

fn begin_external_editor(document: &mut ConfigDocument, settings: &Settings) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::begin_external_editor", fields [
        "kind" => TraceValue::data(format!("{:?}", document.info.kind)),
        "draft" => TraceValue::Secret,
        "editor_configured" => TraceValue::data(settings.external_editor.is_some()),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "started" } else { "error" }), {
        if document.external_edit.is_some() {
            return Err("Esiste già una sessione di editor esterno per questo documento.".to_owned());
        }
        let session = document.session.as_ref().ok_or_else(|| "La bozza non è disponibile.".to_owned())?;
        if !document.pending_form_inputs.is_empty() {
            return Err("Completa o scarta i campi guidati incompleti prima di aprire l'editor esterno.".to_owned());
        }
        let baseline = session.draft().to_owned();
        let private_directory = TempFileBuilder::new()
            .prefix("sanikey-external-")
            .tempdir()
            .map_err(|error| format!("Impossibile creare la directory privata dell'editor: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(private_directory.path(), fs::Permissions::from_mode(0o700))
                .map_err(|error| format!("Impossibile proteggere la directory privata dell'editor: {error}"))?;
        }
        let mut temporary = TempFileBuilder::new()
            .prefix("draft-")
            .suffix(".toml")
            .tempfile_in(private_directory.path())
            .map_err(|error| format!("Impossibile creare la bozza esterna privata: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temporary.as_file().set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Impossibile proteggere la bozza esterna privata: {error}"))?;
        }
        temporary.write_all(baseline.as_bytes()).and_then(|()| temporary.as_file().sync_all())
            .map_err(|error| format!("Impossibile preparare la bozza esterna privata: {error}"))?;
        let mut launch_settings = settings.clone();
        launch_settings.editor_mode = EditorMode::External;
        let child = launch_settings.launch_external_editor(temporary.path())
            .map_err(|error| format!("Impossibile avviare l'editor esterno configurato: {error}"))?;
        document.external_edit = Some(ExternalEdit { child: Some(child), temporary, _private_directory: private_directory, baseline, exit_status: None });
        Ok(())
    })
}

fn poll_external_editor(document: &mut ConfigDocument) -> io::Result<()> {
    trace_config_editor_call!("desktop::config_editor::poll_external_editor", fields [
        "has_external_edit" => TraceValue::data(document.external_edit.is_some()),
    ], output |result: &io::Result<()>| trace_status(if result.is_ok() { "checked" } else { "error" }), {
        let Some(edit) = document.external_edit.as_mut() else { return Ok(()); };
        if let Some(child) = edit.child.as_mut()
            && let Some(status) = child.try_wait()?
        {
            edit.exit_status = Some(status);
            edit.child = None;
        }
        Ok(())
    })
}

fn import_external_editor_draft(
    document: &mut ConfigDocument,
    persisted_accounts: Option<&AccountsConfig>,
    accounts: Option<&AccountsConfig>,
    selected_person_id: Option<&str>,
) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::import_external_editor_draft", fields [
        "kind" => TraceValue::data(format!("{:?}", document.info.kind)),
        "draft" => TraceValue::Secret,
        "has_external_edit" => TraceValue::data(document.external_edit.is_some()),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "imported" } else { "error" }), {
        let edit = document.external_edit.as_mut().ok_or_else(|| "Non c'è una bozza esterna da importare.".to_owned())?;
        let session = document.session.as_mut().ok_or_else(|| "La sessione della bozza non è disponibile.".to_owned())?;
        if session.draft() != edit.baseline {
            return Err("La bozza interna è cambiata dall'apertura dell'editor esterno. Chiudi la sessione e riaprila dalla bozza corrente.".to_owned());
        }
        if !document.pending_form_inputs.is_empty() {
            return Err("La bozza contiene campi guidati incompleti; importazione rifiutata.".to_owned());
        }
        let imported = fs::read_to_string(edit.temporary.path())
            .map_err(|error| format!("Impossibile leggere la bozza esterna privata: {error}"))?;
        session.set_draft(imported.clone());
        document.syntax = session.validate_syntax();
        document.semantic_error = if document.syntax.valid {
            validate_live(&document.info, &imported, persisted_accounts, accounts, selected_person_id, false).err()
        } else {
            None
        };
        edit.baseline = imported;
        document.persisted_draft = None;
        document.action_error = None;
        Ok(())
    })
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum NewValueKind {
    #[default]
    String,
    Integer,
    Float,
    Boolean,
    Array,
    Table,
    Datetime,
}

fn create_empty_dictionary(path: &Path) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::create_empty_dictionary", fields [
        "path" => TraceValue::path(path),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "created" } else { "error" }), {
        if !path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("dizionario-") && valid_observation_filename(name)) { return Err("Nome del dizionario non valido.".to_owned()); }
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(path).map_err(|error| error.to_string())?;
        Ok(())
    })
}

fn remove_selected_document_file(path: &Path) -> Result<(), String> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| format!("file non accessibile: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(
            "si può eliminare soltanto un file regolare, non un collegamento simbolico".into(),
        );
    }
    let candidate = fs::canonicalize(path)
        .map_err(|error| format!("percorso file non verificabile: {error}"))?;
    fs::remove_file(candidate).map_err(|error| format!("eliminazione file fallita: {error}"))
}

fn create_empty_selected_config(path: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "il file selezionato non ha una directory padre".to_owned())?;
    let metadata = fs::symlink_metadata(parent)
        .map_err(|error| format!("directory padre non accessibile: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("la directory padre del file selezionato non è una directory regolare".into());
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map(|_| ()).map_err(|error| {
        format!("creazione del file vuoto fallita senza sovrascrivere dati: {error}")
    })
}

fn valid_observation_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".toml") else {
        return false;
    };
    !stem.is_empty()
        && stem != "series"
        && stem != "import_state"
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn discover_documents(
    accounts: &AccountsConfig,
    person_id: &str,
    selected_dictionary: &Option<PathBuf>,
    metadata_directory: &Path,
) -> Result<(Vec<ConfigDocumentInfo>, bool), String> {
    trace_config_editor_call!("desktop::config_editor::discover_documents", fields [
        "accounts_path" => TraceValue::path(&accounts.path),
        "person_id" => TraceValue::Secret,
        "has_dictionary" => TraceValue::data(selected_dictionary.is_some()),
    ], output |result: &Result<(Vec<ConfigDocumentInfo>, bool), String>| trace_status(if result.is_ok() { "discovered" } else { "error" }), {
        let mut documents = linked_configuration_documents(accounts, person_id, selected_dictionary, metadata_directory);
        documents.push(ConfigDocumentInfo { kind: ConfigDocumentKind::PatientParameters, scope: ConfigDocumentScope::Person, path: metadata_directory.join("parameters.toml"), label: "Regole parametri della persona".to_owned() });
        for (relative, label) in [
            ("problems.toml", "Problemi"), ("medications.toml", "Farmaci"),
            ("medication_leaflets.toml", "Foglietti dei farmaci"), ("therapies.toml", "Terapie"),
            ("procedures.toml", "Procedure"), ("observations.toml", "Osservazioni"),
            ("observations/series.toml", "Serie osservazioni"), ("timeline_events.toml", "Eventi cronologia"),
            ("document_tags.toml", "Etichette documenti"), ("clinical_summary.toml", "Riepilogo clinico"),
        ] {
            documents.push(ConfigDocumentInfo { kind: ConfigDocumentKind::PatientMetadata, scope: ConfigDocumentScope::Person, path: metadata_directory.join(relative), label: editor_i18n::interpolate("Metadati · {label}", &[("label", label)]) });
        }
        let observations = metadata_directory.join("observations");
        match fs::read_dir(&observations) {
            Ok(entries) => {
                let mut paths = Vec::new();
                for entry in entries {
                    let entry = entry.map_err(|error| format!("Impossibile leggere la directory osservazioni: {error}"))?;
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "toml")
                        && path.file_name().is_some_and(|name| name != "series.toml" && name != "import_state.toml") {
                        paths.push(path);
                    }
                }
                paths.sort();
                for path in paths {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    documents.push(ConfigDocumentInfo { kind: ConfigDocumentKind::PatientMetadata, scope: ConfigDocumentScope::Person, label: editor_i18n::interpolate("Punti osservazioni · {name}", &[("name", name.as_ref())]), path: path.clone() });
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Impossibile leggere la directory osservazioni: {error}")),
        }
        for (relative, kind, label) in [
            ("observation_imports.toml", ConfigDocumentKind::ObservationManifest, "Importazione · manifest"),
            ("observations/imported/import_state.toml", ConfigDocumentKind::ObservationState, "Importazione · stato isolato"),
            ("observations/imported/series.toml", ConfigDocumentKind::ImportedObservations, "Importazione · serie generate"),
            ("observations/imported/points.toml", ConfigDocumentKind::ImportedObservations, "Importazione · punti generati"),
        ] {
            documents.push(ConfigDocumentInfo { kind, scope: ConfigDocumentScope::Person, path: metadata_directory.join(relative), label: label.to_owned() });
        }
        Ok((documents, dictionaries_is_empty(accounts)))
    })
}

fn linked_configuration_documents(
    accounts: &AccountsConfig,
    person_id: &str,
    selected_dictionary: &Option<PathBuf>,
    metadata_directory: &Path,
) -> Vec<ConfigDocumentInfo> {
    let mut documents = Vec::new();
    documents.push(ConfigDocumentInfo {
        kind: ConfigDocumentKind::Accounts,
        scope: ConfigDocumentScope::Shared,
        path: accounts.path.clone(),
        label: "Account globali e override persona".to_owned(),
    });
    let mut dictionaries = BTreeMap::<PathBuf, DictionaryScopes>::new();
    if let Some(path) = accounts.search.dictionary.as_ref() {
        let scopes = dictionaries.entry(path.clone()).or_default();
        scopes.global = true;
        scopes.labels.push("Dizionario globale".to_owned());
    }
    for person in &accounts.people {
        if let Some(path) = person.search.dictionary.as_ref() {
            let scopes = dictionaries.entry(path.clone()).or_default();
            if person.id == person_id {
                scopes.selected_person = true;
                scopes
                    .labels
                    .push("Dizionario della persona selezionata".to_owned());
            } else {
                scopes.other_people = true;
                scopes.labels.push("Dizionario condiviso".to_owned());
            }
        }
    }
    for (path, scopes) in dictionaries {
        if !scopes.global && !scopes.selected_person {
            continue;
        }
        documents.push(ConfigDocumentInfo {
            kind: ConfigDocumentKind::SearchDictionary,
            path,
            scope: dictionary_scope(&scopes),
            label: scopes.labels.join(" · "),
        });
    }
    let common_path = common_parameters_path(selected_dictionary.as_deref(), metadata_directory);
    let common_scope = if accounts
        .people
        .iter()
        .filter(|person| {
            common_parameters_path(
                person.search.dictionary.as_deref(),
                &person.metadata_directory,
            ) == common_path
        })
        .count()
        > 1
        || accounts
            .search
            .dictionary
            .as_ref()
            .and_then(|path| path.parent())
            .is_some_and(|directory| directory.join("parameters.toml") == common_path)
    {
        ConfigDocumentScope::Shared
    } else {
        ConfigDocumentScope::Person
    };
    documents.push(ConfigDocumentInfo {
        kind: ConfigDocumentKind::CommonParameters,
        scope: common_scope,
        path: common_path,
        label: "Regole parametri condivise".to_owned(),
    });
    documents
}

fn common_parameters_path(dictionary: Option<&Path>, metadata_directory: &Path) -> PathBuf {
    dictionary
        .and_then(Path::parent)
        .map(|directory| directory.join("parameters.toml"))
        .unwrap_or_else(|| metadata_directory.join("parameters.common.toml"))
}

#[derive(Default)]
struct DictionaryScopes {
    labels: Vec<String>,
    global: bool,
    selected_person: bool,
    other_people: bool,
}

fn dictionary_scope(scopes: &DictionaryScopes) -> ConfigDocumentScope {
    trace_config_editor_call!("desktop::config_editor::dictionary_scope", fields [
        "global_reference" => TraceValue::data(scopes.global),
        "selected_person_reference" => TraceValue::data(scopes.selected_person),
        "other_person_reference" => TraceValue::data(scopes.other_people),
    ], output |result: &ConfigDocumentScope| TraceValue::data(match result {
        ConfigDocumentScope::Global => "global",
        ConfigDocumentScope::Person => "person",
        ConfigDocumentScope::Shared => "shared",
    }), {
        if scopes.other_people || (scopes.global && scopes.selected_person) {
            ConfigDocumentScope::Shared
        } else if scopes.global {
            ConfigDocumentScope::Global
        } else if scopes.selected_person {
            ConfigDocumentScope::Person
        } else {
            ConfigDocumentScope::Shared
        }
    })
}

fn dictionaries_is_empty(accounts: &AccountsConfig) -> bool {
    trace_config_editor_call!("desktop::config_editor::dictionaries_is_empty", fields [
        "people" => TraceValue::data(accounts.people.len()),
    ], output |result: &bool| TraceValue::data(*result), {
        accounts.search.dictionary.is_none() && accounts.people.iter().all(|person| person.search.dictionary.is_none())
    })
}

fn validate_live(
    info: &ConfigDocumentInfo,
    draft: &str,
    persisted_accounts: Option<&AccountsConfig>,
    accounts: Option<&AccountsConfig>,
    person_id: Option<&str>,
    for_apply: bool,
) -> Result<(), OperationError> {
    trace_config_editor_call!("desktop::config_editor::validate_live", fields [
        "kind" => TraceValue::data(format!("{:?}", info.kind)),
        "path" => TraceValue::path(&info.path),
        "draft" => TraceValue::Secret,
        "person_id" => person_id.map_or(TraceValue::Data(serde_json::Value::Null), |_| TraceValue::Secret),
        "for_apply" => TraceValue::data(for_apply),
    ], output |result: &Result<(), OperationError>| trace_status(if result.is_ok() { "valid" } else { "invalid" }), {
        let mut candidate_accounts = None;
        let validation = match info.kind {
            ConfigDocumentKind::Accounts => {
                let parsed = match (persisted_accounts, accounts) {
                (Some(persisted), Some(effective)) => sanikey_core::config::validate_accounts_draft_with_session(
                    draft,
                    &info.path,
                    person_id,
                    persisted,
                    effective,
                ),
                _ => validate_accounts_draft(draft, &info.path, person_id),
                };
                match parsed {
                    Ok(parsed) => {
                        candidate_accounts = Some(parsed);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            ConfigDocumentKind::SearchDictionary => match accounts {
                Some(accounts) => validate_search_dictionary_draft(draft, &info.path, accounts).map(|_| ()),
                None => Err(plain_validation_error("Ricaricare un profilo valido prima di validare il dizionario.")),
            },
            ConfigDocumentKind::CommonParameters | ConfigDocumentKind::PatientParameters => {
                let Some(accounts) = accounts else { return Err(plain_validation_error("Ricaricare un profilo valido prima di validare le regole.")); };
                let Some(person_id) = person_id else { return Err(plain_validation_error("Selezionare una persona prima di validare le regole.")); };
                let target = if info.kind == ConfigDocumentKind::CommonParameters {
                    sanikey_core::config::ParameterRulesDraftTarget::Common
                } else { sanikey_core::config::ParameterRulesDraftTarget::Patient };
                validate_parameter_rules_draft(draft, target, accounts, person_id).map(|_| ())
            }
            ConfigDocumentKind::PatientMetadata | ConfigDocumentKind::ObservationManifest | ConfigDocumentKind::ObservationState | ConfigDocumentKind::ImportedObservations => {
                let accounts = accounts.ok_or_else(|| plain_validation_error("Ricaricare un profilo valido prima di modificare i metadati."))?;
                let selected = accounts.people.iter().find(|person| Some(person.id.as_str()) == person_id)
                    .ok_or_else(|| plain_validation_error("Selezionare una persona valida prima di modificare i metadati."))?;
                let candidate_path = canonical_file_path(&info.path)
                    .ok_or_else(|| plain_validation_error("Impossibile risolvere il percorso candidato metadata."))?;
                let selected_root = fs::canonicalize(&selected.metadata_directory)
                    .map_err(|_| plain_validation_error("Impossibile risolvere la directory metadata selezionata."))?;
                let relative = candidate_path.strip_prefix(selected_root)
                    .map_err(|_| plain_validation_error("Il file non appartiene alla directory metadata selezionata."))?;
                let roles = metadata_candidate_roles(relative);
                let expected_role = match info.kind {
                    ConfigDocumentKind::PatientMetadata => roles.contains(&MetadataCandidateRole::Curated),
                    ConfigDocumentKind::ObservationManifest | ConfigDocumentKind::ObservationState => roles.contains(&MetadataCandidateRole::Import),
                    ConfigDocumentKind::ImportedObservations => roles.contains(&MetadataCandidateRole::Curated) && roles.contains(&MetadataCandidateRole::Import),
                    _ => false,
                };
                if expected_role { Ok(()) } else {
                    Err(plain_validation_error("Il percorso metadata selezionato non corrisponde al ruolo del documento."))
                }
            }
        };
        validation?;
        if let Some(accounts) = accounts {
            let candidate_path = canonical_file_path(&info.path)
                .ok_or_else(|| plain_validation_error("Impossibile risolvere il percorso candidato."))?;
            validate_metadata_alias_roles(&candidate_path, draft, accounts, for_apply)?;
            validate_configuration_alias_roles(
                &candidate_path,
                draft,
                persisted_accounts,
                accounts,
                person_id,
                info.kind == ConfigDocumentKind::Accounts,
            )?;
        }
        if let Some(accounts) = candidate_accounts {
            let candidate_path = canonical_file_path(&info.path)
                .ok_or_else(|| plain_validation_error("Impossibile risolvere il percorso candidato."))?;
            validate_metadata_alias_roles(&candidate_path, draft, &accounts, for_apply)?;
            validate_configuration_alias_roles(
                &candidate_path,
                draft,
                None,
                &accounts,
                None,
                true,
            )?;
        }
        Ok(())
    })
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum MetadataCandidateRole {
    Curated,
    Import,
}

fn plain_validation_error(message: impl Into<String>) -> OperationError {
    OperationError::new_secret(ErrorCode::Configuration, message)
}

fn validate_metadata_alias_roles(
    candidate_path: &Path,
    draft: &str,
    accounts: &AccountsConfig,
    for_apply: bool,
) -> Result<(), OperationError> {
    trace_config_editor_call!("desktop::config_editor::validate_metadata_alias_roles", fields [
        "target" => TraceValue::path(candidate_path),
        "draft" => TraceValue::Secret,
        "person_count" => TraceValue::data(accounts.people.len()),
        "for_apply" => TraceValue::data(for_apply),
    ], output |result: &Result<(), OperationError>| trace_status(if result.is_ok() { "valid" } else { "invalid" }), {
        let validate_import = if for_apply {
            sanikey_core::observation_imports::validate_import_draft_for_apply
        } else {
            sanikey_core::observation_imports::validate_import_draft
        };
        let mut validated_roles = BTreeSet::new();
        for person in &accounts.people {
            let Some(metadata_root) = fs::canonicalize(&person.metadata_directory).ok() else { continue; };
            let Ok(relative) = candidate_path.strip_prefix(&metadata_root) else { continue; };
            let roles = metadata_candidate_roles(relative);
            for role in roles {
                if !validated_roles.insert((metadata_root.clone(), person.source_documents.clone(), role)) {
                    continue;
                }
                let target = metadata_root.join(relative);
                if role == MetadataCandidateRole::Curated {
                    let validation = if relative == Path::new("medications.toml") {
                        sanikey_core::metadata::validate_medications_draft(&metadata_root, &target, draft)
                    } else if for_apply {
                        sanikey_core::metadata::validate_metadata_draft(
                            &metadata_root,
                            &person.source_documents,
                            &target,
                            draft,
                        )
                    } else {
                        sanikey_core::metadata::validate_metadata_draft_live(
                            &metadata_root,
                            &target,
                            draft,
                        )
                    };
                    validation?;
                }
                if role == MetadataCandidateRole::Import {
                    validate_import(&metadata_root, &person.source_documents, &target, draft)?;
                }
            }
        }
        Ok(())
    })
}

fn validate_configuration_alias_roles(
    candidate_path: &Path,
    draft: &str,
    persisted_accounts: Option<&AccountsConfig>,
    accounts: &AccountsConfig,
    person_id: Option<&str>,
    skip_accounts_role: bool,
) -> Result<(), OperationError> {
    trace_config_editor_call!("desktop::config_editor::validate_configuration_alias_roles", fields [
        "target" => TraceValue::path(candidate_path),
        "draft" => TraceValue::Secret,
        "person_count" => TraceValue::data(accounts.people.len()),
    ], output |result: &Result<(), OperationError>| trace_status(if result.is_ok() { "valid" } else { "invalid" }), {
        if !skip_accounts_role && canonical_file_path(&accounts.path).as_deref() == Some(candidate_path) {
            if let Some(persisted) = persisted_accounts {
                sanikey_core::config::validate_accounts_draft_with_session(
                    draft,
                    &accounts.path,
                    person_id,
                    persisted,
                    accounts,
                )?;
            } else {
                validate_accounts_draft(draft, &accounts.path, person_id)?;
            }
        }

        let mut dictionary_targets = BTreeSet::new();
        if let Some(path) = accounts.search.dictionary.as_deref()
            && canonical_file_path(path).as_deref() == Some(candidate_path)
        {
            dictionary_targets.insert(path.to_path_buf());
        }
        let mut parameter_targets = Vec::<(PathBuf, sanikey_core::config::ParameterRulesDraftTarget, String)>::new();
        for person in &accounts.people {
            if let Some(path) = person.search.dictionary.as_deref()
                && canonical_file_path(path).as_deref() == Some(candidate_path)
            {
                dictionary_targets.insert(path.to_path_buf());
            }
            let common = person.search.dictionary.as_deref()
                .and_then(Path::parent)
                .map(|directory| directory.join("parameters.toml"))
                .unwrap_or_else(|| person.metadata_directory.join("parameters.common.toml"));
            let patient = person.metadata_directory.join("parameters.toml");
            for (path, target) in [
                (common, sanikey_core::config::ParameterRulesDraftTarget::Common),
                (patient, sanikey_core::config::ParameterRulesDraftTarget::Patient),
            ] {
                if canonical_file_path(&path).as_deref() != Some(candidate_path) {
                    continue;
                }
                if !parameter_targets.iter().any(|(existing, existing_target, _)| {
                    *existing_target == target && canonical_file_path(existing).as_deref() == Some(candidate_path)
                }) {
                    parameter_targets.push((path, target, person.id.clone()));
                }
            }
        }
        for path in dictionary_targets {
            validate_search_dictionary_draft(draft, &path, accounts)?;
        }
        for (_, target, consumer_id) in parameter_targets {
            validate_parameter_rules_draft(draft, target, accounts, &consumer_id)?;
        }
        Ok(())
    })
}

fn metadata_candidate_roles(relative: &Path) -> Vec<MetadataCandidateRole> {
    trace_config_editor_call!("desktop::config_editor::metadata_candidate_roles", fields [
        "relative_path" => TraceValue::Secret,
    ], output |result: &Vec<MetadataCandidateRole>| TraceValue::data(result.len()), {
        let components = relative.iter().filter_map(|component| component.to_str()).collect::<Vec<_>>();
        let mut roles = Vec::new();
        match components.as_slice() {
            ["observation_imports.toml"]
            | ["observations", "imported", "import_state.toml"] => roles.push(MetadataCandidateRole::Import),
            ["observations", "imported", "series.toml" | "points.toml"] => {
                roles.push(MetadataCandidateRole::Import);
                roles.push(MetadataCandidateRole::Curated);
            }
            ["problems.toml" | "medications.toml" | "medication_leaflets.toml" | "therapies.toml" | "procedures.toml" | "observations.toml" | "timeline_events.toml" | "document_tags.toml" | "clinical_summary.toml"] => roles.push(MetadataCandidateRole::Curated),
            ["observations", name] if name.ends_with(".toml") && *name != "import_state.toml" => roles.push(MetadataCandidateRole::Curated),
            _ => {}
        }
        roles
    })
}

fn canonical_file_path(path: &Path) -> Option<PathBuf> {
    trace_config_editor_call!("desktop::config_editor::canonical_file_path", fields [
        "path" => TraceValue::path(path),
    ], output |result: &Option<PathBuf>| result.as_ref().map_or(TraceValue::Data(serde_json::Value::Null), |path| TraceValue::path(path)), {
        let file_name = path.file_name()?;
        if let Ok(canonical) = fs::canonicalize(path) {
            return Some(canonical);
        }
        Some(fs::canonicalize(path.parent()?).ok()?.join(file_name))
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SourceEdit {
    Replace(Range<usize>, String),
    Insert(usize, String),
}

#[derive(Clone)]
struct PhysicalScope<'a> {
    table: &'a Table,
    header_span: Option<Range<usize>>,
    implicit_segments: Vec<String>,
}

pub(crate) fn show_document_form(
    ui: &mut egui::Ui,
    source: &str,
    scope: &str,
    pending: &mut Vec<PendingFormInput>,
) -> Result<Option<String>, String> {
    trace_config_editor_call!("desktop::config_editor::show_document_form", fields [
        "source" => TraceValue::Secret,
        "source_bytes" => TraceValue::data(source.len()),
    ], output |result: &Result<Option<String>, String>| trace_status(match result { Ok(Some(_)) => "changed", Ok(None) => "unchanged", Err(_) => "rejected" }), {
        let document = Document::parse(source.to_owned()).map_err(|_| "Il TOML non consente di aprire il modulo guidato.".to_owned())?;
        let mut edits = Vec::new();
        let root = document.as_table();
        let physical = PhysicalScope { table: root, header_span: None, implicit_segments: Vec::new() };
        show_table_form(ui, source, root, ("", scope, &physical), &mut edits, pending)?;
        if edits.is_empty() { return Ok(None); }
        apply_source_edits(source, edits).map(Some)
    })
}

fn show_table_form<'a>(
    ui: &mut egui::Ui,
    source: &str,
    table: &'a Table,
    context: (&str, &str, &PhysicalScope<'a>),
    edits: &mut Vec<SourceEdit>,
    pending: &mut Vec<PendingFormInput>,
) -> Result<(), String> {
    let (path, scope, physical) = context;
    trace_config_editor_call!("desktop::config_editor::show_table_form", fields [
        "path" => TraceValue::Secret,
        "field_count" => TraceValue::data(table.iter().count()),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "shown" } else { "error" }), {
        let mut render_error = None;
        let entries = table.iter().map(|(key, item)| (key.to_owned(), item)).collect::<Vec<_>>();
        for (key, item) in entries {
            let full_path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            ui.push_id((scope, &full_path), |ui| {
                ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&key).italics());
                        let help = config_field_help(&full_path, item);
                        let help_foreground = egui::Color32::from_rgb(0x00, 0x2F, 0x6C);
                        let help_background = egui::Color32::from_rgb(0xE8, 0xF0, 0xFA);
                        let help_button = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("i").color(help_foreground).strong(),
                                )
                                .fill(help_background)
                                .stroke(egui::Stroke::new(1.0, help_foreground)),
                            )
                            .on_hover_text(&help);
                        help_button.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                help_button.enabled(),
                                editor_i18n::text("Aiuto per {full_path}").replace("{full_path}", &full_path),
                            )
                        });
                        egui::Popup::from_toggle_button_response(&help_button).show(|ui| {
                            ui.set_max_width(320.0);
                            ui.label(help);
                        });
                    if item.is_table() {
                        if ui.small_button(editor_i18n::text("Rimuovi sezione")).clicked()
                            && let Some(child) = item.as_table()
                        {
                            match crate::guided_removal::table_section_removal(source, child) {
                                Ok(ranges) => edits.extend(ranges.into_iter().map(|range| SourceEdit::Replace(range, String::new()))),
                                Err(error) => render_error = Some(error),
                            }
                        }
                    } else if !item.is_array_of_tables() && ui.small_button(editor_i18n::text("Rimuovi voce")).clicked() {
                        match crate::guided_removal::table_entry_removal(source, table, &key) {
                            Ok(ranges) => edits.extend(ranges.into_iter().map(|range| SourceEdit::Replace(range, String::new()))),
                            Err(error) => render_error = Some(error),
                        }
                    }
                });
                if render_error.is_none()
                    && let Err(error) = show_item_form(
                        ui,
                        source,
                        item,
                        ItemFormContext { key: &key, path: &full_path, scope, physical },
                        edits,
                        pending,
                    )
                {
                    render_error = Some(error);
                }
            });
            if render_error.is_some() { break; }
        }
        if let Some(error) = render_error { return Err(error); }
        let mut new_key = persistent_form_text(ui, scope, ("table-key", path), "");
        let mut new_value = persistent_form_text(ui, scope, ("table-value", path), "");
        let mut addition_error = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(editor_i18n::text("Nuova chiave")).italics());
            ui.add(egui::TextEdit::singleline(&mut new_key).desired_width(responsive_field_width(ui, 12.0)).hint_text(editor_i18n::text("nome")));
            let value_kind = show_new_value_input(ui, scope, ("table-kind", path), &mut new_value);
            if ui.button(editor_i18n::text("Aggiungi voce")).clicked() {
                match typed_form_value(value_kind, &new_value) {
                    Ok(value) => match if table.is_dotted() || table.is_implicit() {
                        crate::guided_dotted::insert_implicit_table_value(source, &crate::guided_dotted::ImplicitTableScope {
                            table,
                            physical: crate::guided_dotted::PhysicalTableScope { table: physical.table, header_span: physical.header_span.clone() },
                            key_segments: &physical.implicit_segments,
                        }, &new_key, &value).map(|insert| SourceEdit::Insert(insert.offset, insert.text))
                    } else { table_insert_edit(source, table, path, &new_key, &value) } {
                        Ok(edit) => { edits.push(edit); new_key.clear(); new_value.clear(); },
                        Err(error) => { addition_error = Some(error); }
                    },
                    Err(error) => { addition_error = Some(error); }
                }
            }
        });
        save_form_text(ui, scope, ("table-key", path), &new_key);
        save_form_text(ui, scope, ("table-value", path), &new_value);
        if let Some(error) = addition_error { return Err(error); }
        Ok(())
    })
}

struct ItemFormContext<'scope, 'document> {
    key: &'scope str,
    path: &'scope str,
    scope: &'scope str,
    physical: &'scope PhysicalScope<'document>,
}

fn show_item_form<'scope, 'document>(
    ui: &mut egui::Ui,
    source: &str,
    item: &'document Item,
    context: ItemFormContext<'scope, 'document>,
    edits: &mut Vec<SourceEdit>,
    pending: &mut Vec<PendingFormInput>,
) -> Result<(), String> {
    let ItemFormContext {
        key,
        path,
        scope,
        physical,
    } = context;
    trace_config_editor_call!("desktop::config_editor::show_item_form", fields [
        "path" => TraceValue::Secret,
        "item_kind" => TraceValue::data(item_kind(item)),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "shown" } else { "error" }), {
        match item {
            Item::Value(value) => show_value_form(ui, source, value, path, scope, edits, pending),
            Item::Table(table) => {
                let child_physical = if table.is_dotted() || table.is_implicit() {
                    let mut child = physical.clone();
                    child.implicit_segments.push(key.to_owned());
                    child
                } else {
                    PhysicalScope { table, header_span: Some(table.span().ok_or_else(|| "Posizione della sezione TOML non disponibile.".to_owned())?), implicit_segments: Vec::new() }
                };
                let result = egui::CollapsingHeader::new(editor_i18n::text("Sezione {path}").replace("{path}", path))
                    .id_salt(path)
                    .default_open(false)
                    .show(ui, |ui| show_table_form(ui, source, table, (path, scope, &child_physical), edits, pending));
                if let Some(result) = result.body_returned { result?; }
                Ok(())
            }
            Item::ArrayOfTables(tables) => {
                for (index, table) in tables.iter().enumerate() {
                    let child = format!("{path}[{}]", index + 1);
                    let child_physical = PhysicalScope { table, header_span: Some(table.span().ok_or_else(|| "Posizione del record TOML non disponibile.".to_owned())?), implicit_segments: Vec::new() };
                    let mut child_error = None;
                    ui.horizontal(|ui| {
                        if ui.small_button(editor_i18n::text("Rimuovi record")).clicked() {
                            match crate::guided_removal::table_row_removal(source, table) {
                                Ok(ranges) => edits.extend(ranges.into_iter().map(|range| SourceEdit::Replace(range, String::new()))),
                                Err(error) => { child_error = Some(error); }
                            }
                        }
                        let response = egui::CollapsingHeader::new(child.clone()).id_salt((scope, &child)).show(ui, |ui| show_table_form(ui, source, table, (&child, scope, &child_physical), edits, pending));
                        if let Some(Err(error)) = response.body_returned { child_error = Some(error); }
                    });
                    if let Some(error) = child_error { return Err(error); }
                }
                if ui.button(editor_i18n::text("Aggiungi record vuoto")).clicked() {
                    match array_of_tables_append_edit(source, tables, path) {
                        Ok(edit) => edits.push(edit),
                        Err(error) => { ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&error))); }
                    }
                }
                Ok(())
            }
            Item::None => Ok(()),
        }
    })
}

fn array_of_tables_append_edit(
    source: &str,
    tables: &toml_edit::ArrayOfTables,
    _path: &str,
) -> Result<SourceEdit, String> {
    trace_config_editor_call!("desktop::config_editor::array_of_tables_append_edit", fields [
        "table_path" => TraceValue::Secret,
        "row_count" => TraceValue::data(tables.len()),
    ], output |result: &Result<SourceEdit, String>| trace_status(if result.is_ok() { "ready" } else { "rejected" }), {
        let last = tables.iter().last().ok_or_else(|| "Non è disponibile un record da cui ricavare il percorso.".to_owned())?;
        let header = last.span().ok_or_else(|| "La posizione del record TOML non è disponibile.".to_owned())?;
        let boundary = crate::guided_removal::table_row_insertion_boundary(source, last)?;
        let original_header = source.get(header).ok_or_else(|| "Intestazione TOML non valida.".to_owned())?.trim();
        if !original_header.starts_with("[[") || !original_header.ends_with("]]") { return Err("Intestazione TOML non valida.".to_owned()); }
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let prefix = if boundary > 0 && !source[..boundary].ends_with('\n') { newline } else { "" };
        let insertion = format!("{prefix}{original_header}{newline}");
        Ok(SourceEdit::Insert(boundary, insertion))
    })
}

fn record_pending_form_input(
    pending: &mut Vec<PendingFormInput>,
    cache_field: &'static str,
    path: &str,
    span: &Range<usize>,
    source: &str,
    raw: &str,
    message: Option<&str>,
) {
    trace_config_editor_call!("desktop::config_editor::record_pending_form_input", fields [
        "field" => TraceValue::data(cache_field),
        "path" => TraceValue::Secret,
        "raw" => TraceValue::Secret,
        "raw_bytes" => TraceValue::data(raw.len()),
        "valid" => TraceValue::data(message.is_none()),
    ], output |_result: &()| TraceValue::data(pending.len()), {
        let cache_key = format!("{cache_field}\0{path}");
        if let Some(message) = message {
            let original = source.get(span.clone()).unwrap_or_default().to_owned();
            let input = PendingFormInput {
                cache_key,
                path: path.to_owned(),
                span: span.clone(),
                original,
                raw: raw.to_owned(),
                message: message.to_owned(),
            };
            if let Some(existing) = pending.iter_mut().find(|item| item.cache_key == input.cache_key) {
                *existing = input;
            } else {
                pending.push(input);
            }
        } else {
            pending.retain(|input| input.cache_key != cache_key);
        }
    })
}

fn materialize_pending_form_inputs(
    source: &str,
    pending: &[PendingFormInput],
) -> Result<String, String> {
    trace_config_editor_call!("desktop::config_editor::materialize_pending_form_inputs", fields [
        "source_bytes" => TraceValue::data(source.len()),
        "pending_count" => TraceValue::data(pending.len()),
    ], output |result: &Result<String, String>| trace_status(if result.is_ok() { "materialized" } else { "rejected" }), {
        let mut edits = Vec::with_capacity(pending.len());
        for input in pending {
            if source.get(input.span.clone()) != Some(input.original.as_str()) {
                return Err(editor_i18n::interpolate(
                    "Il campo {path} è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza.",
                    &[("path", &input.path)],
                ));
            }
            edits.push(SourceEdit::Replace(input.span.clone(), input.raw.clone()));
        }
        apply_source_edits(source, edits)
    })
}

fn pending_form_text(
    pending: &[PendingFormInput],
    cache_field: &'static str,
    path: &str,
    default: &str,
) -> String {
    trace_config_editor_call!("desktop::config_editor::pending_form_text", fields [
        "field" => TraceValue::data(cache_field),
        "path" => TraceValue::Secret,
        "default_bytes" => TraceValue::data(default.len()),
    ], output |result: &String| TraceValue::data(result.len()), {
        let cache_key = format!("{cache_field}\0{path}");
        pending.iter().find(|input| input.cache_key == cache_key)
            .map(|input| input.raw.clone())
            .unwrap_or_else(|| default.to_owned())
    })
}

fn clear_pending_form_inputs(pending: &mut Vec<PendingFormInput>) {
    trace_config_editor_call!("desktop::config_editor::clear_pending_form_inputs", fields [
        "pending_count" => TraceValue::data(pending.len()),
    ], output |_result: &()| TraceValue::data("cleared"), {
        pending.clear();
    })
}

fn show_value_form(
    ui: &mut egui::Ui,
    source: &str,
    value: &Value,
    path: &str,
    scope: &str,
    edits: &mut Vec<SourceEdit>,
    pending: &mut Vec<PendingFormInput>,
) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::show_value_form", fields [
        "path" => TraceValue::Secret,
        "value_kind" => TraceValue::data(value_kind(value)),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "shown" } else { "error" }), {
        let span = value.span().ok_or_else(|| editor_i18n::interpolate(
            "Posizione TOML non disponibile per {path}.",
            &[("path", path)],
        ))?;
        match value {
            Value::String(value) => {
                let mut text = value.value().to_owned();
                if ui.add(egui::TextEdit::singleline(&mut text).desired_width(responsive_field_width(ui, 22.0)).hint_text(path)).changed() {
                    push_value_edit(source, span.clone(), Value::from(text), edits)?;
                }
            }
            Value::Integer(value) => {
                let mut text = pending_form_text(pending, "integer", path, &value.value().to_string());
                let changed = ui.add(egui::TextEdit::singleline(&mut text).desired_width(responsive_field_width(ui, 11.0))).changed();
                match text.trim().parse::<i64>() {
                    Ok(number) => {
                        record_pending_form_input(pending, "integer", path, &span, source, &text, None);
                        if changed { push_value_edit(source, span.clone(), Value::from(number), edits)?; }
                    }
                    Err(_) => {
                        let message = editor_i18n::interpolate(
                            "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato.",
                            &[("path", path)],
                        );
                        record_pending_form_input(pending, "integer", path, &span, source, &text, Some(&message));
                        ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&message)));
                    }
                }
            }
            Value::Float(value) => {
                let mut text = pending_form_text(pending, "float", path, &value.value().to_string());
                let changed = ui.add(egui::TextEdit::singleline(&mut text).desired_width(responsive_field_width(ui, 11.0))).changed();
                match text.trim().parse::<f64>().ok().filter(|number| number.is_finite()) {
                    Some(number) => {
                        record_pending_form_input(pending, "float", path, &span, source, &text, None);
                        if changed { push_value_edit(source, span.clone(), Value::from(number), edits)?; }
                    }
                    None => {
                        let message = editor_i18n::interpolate(
                            "Inserire un numero decimale valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato.",
                            &[("path", path)],
                        );
                        record_pending_form_input(pending, "float", path, &span, source, &text, Some(&message));
                        ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&message)));
                    }
                }
            }
            Value::Boolean(value) => {
                let mut checked = *value.value();
                if ui.checkbox(&mut checked, path).changed() { push_value_edit(source, span.clone(), Value::from(checked), edits)?; }
            }
            Value::Datetime(value) => {
                let mut text = pending_form_text(pending, "datetime", path, &value.to_string());
                let changed = ui.add(egui::TextEdit::singleline(&mut text).desired_width(responsive_field_width(ui, 19.0))).changed();
                match toml_edit::Datetime::from_str(&text) {
                    Ok(parsed) => {
                        record_pending_form_input(pending, "datetime", path, &span, source, &text, None);
                        if changed { push_value_edit(source, span.clone(), Value::from(parsed), edits)?; }
                    }
                    Err(_) => {
                        let message = editor_i18n::interpolate(
                            "Inserire una data/ora TOML valida per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato.",
                            &[("path", path)],
                        );
                        record_pending_form_input(pending, "datetime", path, &span, source, &text, Some(&message));
                        ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&message)));
                    }
                }
            }
            Value::Array(array) => show_array_form(ui, source, array, path, scope, edits, pending)?,
            Value::InlineTable(table) => show_inline_table_form(ui, source, table, path, scope, edits, pending)?,
        }
        Ok(())
    })
}

fn responsive_field_width(ui: &egui::Ui, em: f32) -> f32 {
    let available = ui.available_width().max(0.0);
    let em_width = ui.text_style_height(&egui::TextStyle::Body).max(1.0);
    (em * em_width).min(available)
}

fn show_array_form(
    ui: &mut egui::Ui,
    source: &str,
    array: &Array,
    path: &str,
    scope: &str,
    edits: &mut Vec<SourceEdit>,
    pending: &mut Vec<PendingFormInput>,
) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::show_array_form", fields [
        "path" => TraceValue::Secret,
        "length" => TraceValue::data(array.len()),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "shown" } else { "error" }), {
        let span = array.span().ok_or_else(|| editor_i18n::interpolate(
            "Posizione TOML non disponibile per {path}.",
            &[("path", path)],
        ))?;
        let values = array.iter().enumerate().collect::<Vec<_>>();
        for (index, value) in values {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{}[{}]", path, index + 1)).italics());
                if ui.small_button(editor_i18n::text("Rimuovi elemento")).clicked() {
                    match crate::guided_removal::array_element_removal(source, array, index) {
                        Ok(ranges) => edits.extend(ranges.into_iter().map(|range| SourceEdit::Replace(range, String::new()))),
                        Err(error) => { ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&error))); },
                    }
                }
            });
            show_value_form(ui, source, value, &format!("{path}[{}]", index + 1), scope, edits, pending)?;
        }
        let mut value_text = persistent_form_text(ui, scope, ("array-value", path), "");
        ui.horizontal(|ui| {
            let value_kind = show_new_value_input(ui, scope, ("array-kind", path), &mut value_text);
            if ui.button(editor_i18n::text("Aggiungi elemento")).clicked() {
                match typed_form_value(value_kind, &value_text).and_then(|value| array_append_edit(source, array, &span, &value)) {
                    Ok(edit) => { edits.push(edit); value_text.clear(); },
                    Err(error) => { ui.label(crate::error_text(ui, editor_i18n::display_catalog_message(&error))); }
                }
            }
        });
        save_form_text(ui, scope, ("array-value", path), &value_text);
        Ok(())
    })
}

fn persistent_form_text(
    ui: &egui::Ui,
    scope: &str,
    key: (&'static str, &str),
    default: &str,
) -> String {
    trace_config_editor_call!("desktop::config_editor::persistent_form_text", fields [
        "scope" => TraceValue::Secret,
        "field" => TraceValue::data(key.0),
        "value" => TraceValue::Secret,
    ], output |result: &String| TraceValue::data(serde_json::json!({"bytes": result.len()})), {
        let id = ui.make_persistent_id((scope, key.0, key.1));
        ui.ctx().data(|data| data.get_temp::<String>(id)).unwrap_or_else(|| default.to_owned())
    })
}

fn save_form_text(ui: &egui::Ui, scope: &str, key: (&'static str, &str), value: &str) {
    trace_config_editor_call!("desktop::config_editor::save_form_text", fields [
        "scope" => TraceValue::Secret,
        "field" => TraceValue::data(key.0),
        "value" => TraceValue::Secret,
        "value_bytes" => TraceValue::data(value.len()),
    ], output |_result: &()| TraceValue::data("stored"), {
        let id = ui.make_persistent_id((scope, key.0, key.1));
        ui.ctx().data_mut(|data| data.insert_temp(id, value.to_owned()));
    })
}

fn show_new_value_input(
    ui: &mut egui::Ui,
    scope: &str,
    key: (&'static str, &str),
    text: &mut String,
) -> NewValueKind {
    trace_config_editor_call!("desktop::config_editor::show_new_value_input", fields [
        "scope" => TraceValue::Secret,
        "field" => TraceValue::data(key.0),
        "value" => TraceValue::Secret,
    ], output |result: &NewValueKind| TraceValue::data(format!("{:?}", result)), {
        let id = ui.make_persistent_id((scope, key.0, key.1, "kind"));
        let mut kind = ui.ctx().data(|data| data.get_temp::<NewValueKind>(id)).unwrap_or_default();
        egui::ComboBox::from_id_salt(id).selected_text(match kind {
            NewValueKind::String => editor_i18n::text("Testo"),
            NewValueKind::Integer => editor_i18n::text("Intero"),
            NewValueKind::Float => editor_i18n::text("Numero decimale"),
            NewValueKind::Boolean => editor_i18n::text("Sì/No"),
            NewValueKind::Array => editor_i18n::text("Elenco"),
            NewValueKind::Table => editor_i18n::text("Tabella"),
            NewValueKind::Datetime => editor_i18n::text("Data/ora"),
        }).show_ui(ui, |ui| {
            ui.selectable_value(&mut kind, NewValueKind::String, editor_i18n::text("Testo"));
            ui.selectable_value(&mut kind, NewValueKind::Integer, editor_i18n::text("Intero"));
            ui.selectable_value(&mut kind, NewValueKind::Float, editor_i18n::text("Numero decimale"));
            ui.selectable_value(&mut kind, NewValueKind::Boolean, editor_i18n::text("Sì/No"));
            ui.selectable_value(&mut kind, NewValueKind::Array, editor_i18n::text("Elenco"));
            ui.selectable_value(&mut kind, NewValueKind::Table, editor_i18n::text("Tabella"));
            ui.selectable_value(&mut kind, NewValueKind::Datetime, editor_i18n::text("Data/ora"));
        });
        match kind {
            NewValueKind::Boolean => {
                let mut value = text == "true";
                ui.checkbox(&mut value, egui::RichText::new(editor_i18n::text("Valore")).italics());
                *text = value.to_string();
            }
            NewValueKind::Array | NewValueKind::Table => {
                ui.label(editor_i18n::text("Verrà creata una struttura vuota da compilare qui sotto."));
            }
            NewValueKind::String => { ui.add(egui::TextEdit::singleline(text).desired_width(responsive_field_width(ui, 13.0)).hint_text(editor_i18n::text("Testo"))); }
            NewValueKind::Integer => { ui.add(egui::TextEdit::singleline(text).desired_width(responsive_field_width(ui, 9.0)).hint_text(editor_i18n::text("Intero"))); }
            NewValueKind::Float => { ui.add(egui::TextEdit::singleline(text).desired_width(responsive_field_width(ui, 11.0)).hint_text(editor_i18n::text("Numero"))); }
            NewValueKind::Datetime => { ui.add(egui::TextEdit::singleline(text).desired_width(responsive_field_width(ui, 16.0)).hint_text(editor_i18n::text("Data e ora"))); }
        }
        ui.ctx().data_mut(|data| data.insert_temp(id, kind));
        kind
    })
}

fn typed_form_value(kind: NewValueKind, text: &str) -> Result<Value, String> {
    trace_config_editor_call!("desktop::config_editor::typed_form_value", fields [
        "kind" => TraceValue::data(format!("{:?}", kind)),
        "value" => TraceValue::Secret,
    ], output |result: &Result<Value, String>| trace_status(if result.is_ok() { "built" } else { "invalid" }), {
        match kind {
            NewValueKind::String => Ok(Value::from(text)),
            NewValueKind::Integer => text.trim().parse::<i64>().map(Value::from).map_err(|_| "Inserire un numero intero valido.".to_owned()),
            NewValueKind::Float => text.trim().parse::<f64>().map(Value::from).map_err(|_| "Inserire un numero decimale valido.".to_owned()),
            NewValueKind::Boolean => match text { "true" => Ok(Value::from(true)), "false" => Ok(Value::from(false)), _ => Err("Scegliere sì o no.".to_owned()) },
            NewValueKind::Array => Ok(Value::Array(Array::new())),
            NewValueKind::Table => Ok(Value::InlineTable(InlineTable::new())),
            NewValueKind::Datetime => toml_edit::Datetime::from_str(text).map(Value::from).map_err(|_| "Inserire una data/ora valida.".to_owned()),
        }
    })
}

fn show_inline_table_form(
    ui: &mut egui::Ui,
    source: &str,
    table: &InlineTable,
    path: &str,
    scope: &str,
    edits: &mut Vec<SourceEdit>,
    pending: &mut Vec<PendingFormInput>,
) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::show_inline_table_form", fields [
        "path" => TraceValue::Secret,
        "field_count" => TraceValue::data(table.iter().count()),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "shown" } else { "error" }), {
        let mut inline_edit = None;
        let mut inline_error = None;
        let entries = table.iter().map(|(key, value)| (key.to_owned(), value)).collect::<Vec<_>>();
        for (key, value) in entries {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&key).italics());
                if ui.small_button(editor_i18n::text("Rimuovi campo")).clicked() {
                    match crate::guided_inline::inline_table_remove_edits(source, table, &key) {
                        Ok(edits) => inline_edit = Some(inline_edits_to_source(edits)),
                        Err(error) => inline_error = Some(error),
                    }
                }
            });
            show_value_form(ui, source, value, &format!("{path}.{key}"), scope, edits, pending)?;
        }
        let mut new_key = persistent_form_text(ui, scope, ("inline-key", path), "");
        let mut new_value = persistent_form_text(ui, scope, ("inline-value", path), "");
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(editor_i18n::text("Nuovo campo")).italics());
            ui.add(egui::TextEdit::singleline(&mut new_key).desired_width(responsive_field_width(ui, 10.0)));
            let kind = show_new_value_input(ui, scope, ("inline-kind", path), &mut new_value);
            if ui.button(editor_i18n::text("Aggiungi")).clicked() {
                match typed_form_value(kind, &new_value) {
                    Ok(value) if !new_key.trim().is_empty() && !table.contains_key(&new_key) => {
                        match crate::guided_inline::inline_table_add_edit(source, table, &new_key, &value) {
                            Ok(edit) => {
                                inline_edit = Some(inline_edits_to_source(vec![edit]));
                                new_key.clear();
                                new_value.clear();
                            }
                            Err(error) => { inline_error = Some(error); }
                        }
                    }
                    Ok(_) => { inline_error = Some("Inserire una chiave nuova e non vuota.".to_owned()); }
                    Err(error) => { inline_error = Some(error); }
                }
            }
        });
        save_form_text(ui, scope, ("inline-key", path), &new_key);
        save_form_text(ui, scope, ("inline-value", path), &new_value);
        if let Some(error) = inline_error { return Err(error); }
        if let Some(inline_edits) = inline_edit { edits.extend(inline_edits); }
        Ok(())
    })
}

fn inline_edits_to_source(edits: Vec<crate::guided_inline::InlineEdit>) -> Vec<SourceEdit> {
    trace_config_editor_call!("desktop::config_editor::inline_edits_to_source", fields [
        "edit_count" => TraceValue::data(edits.len()),
    ], output |result: &Vec<SourceEdit>| TraceValue::data(result.len()), {
        edits.into_iter().map(|edit| {
            if edit.range.is_empty() {
                SourceEdit::Insert(edit.range.start, edit.replacement)
            } else {
                SourceEdit::Replace(edit.range, edit.replacement)
            }
        }).collect()
    })
}

fn push_value_edit(
    source: &str,
    span: Range<usize>,
    replacement: Value,
    edits: &mut Vec<SourceEdit>,
) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::push_value_edit", fields [
        "span_start" => TraceValue::data(span.start),
        "replacement" => TraceValue::Secret,
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "queued" } else { "error" }), {
        if span.end > source.len() || !source.is_char_boundary(span.start) || !source.is_char_boundary(span.end) {
            return Err("La posizione del valore TOML non è sicura per una modifica.".to_owned());
        }
        edits.push(SourceEdit::Replace(span, replacement.to_string()));
        Ok(())
    })
}

pub(crate) fn apply_source_edits(
    source: &str,
    mut edits: Vec<SourceEdit>,
) -> Result<String, String> {
    trace_config_editor_call!("desktop::config_editor::apply_source_edits", fields [
        "source_bytes" => TraceValue::data(source.len()),
        "edit_count" => TraceValue::data(edits.len()),
    ], output |result: &Result<String, String>| trace_status(if result.is_ok() { "applied" } else { "rejected" }), {
        edits.sort_by_key(|edit| match edit { SourceEdit::Replace(range, _) => range.start, SourceEdit::Insert(at, _) => *at });
        let mut previous_end = 0;
        for edit in &edits {
            let (start, end) = match edit { SourceEdit::Replace(range, _) => (range.start, range.end), SourceEdit::Insert(at, _) => (*at, *at) };
            if start < previous_end || end > source.len() || !source.is_char_boundary(start) || !source.is_char_boundary(end) {
                return Err("Le modifiche si sovrappongono o non corrispondono più al testo corrente.".to_owned());
            }
            previous_end = end;
        }
        let mut updated = source.to_owned();
        for edit in edits.into_iter().rev() {
            match edit {
                SourceEdit::Replace(range, replacement) => updated.replace_range(range, &replacement),
                SourceEdit::Insert(at, insertion) => updated.insert_str(at, &insertion),
            }
        }
        Ok(updated)
    })
}

fn create_private_directory(path: &Path) -> Result<(), String> {
    trace_config_editor_call!("desktop::config_editor::create_private_directory", fields [
        "path" => TraceValue::path(path),
    ], output |result: &Result<(), String>| trace_status(if result.is_ok() { "created" } else { "error" }), {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_symlink() => return Err("La cartella metadata è un collegamento simbolico; creazione rifiutata.".to_owned()),
            Ok(metadata) if metadata.is_dir() => return Ok(()),
            Ok(_) => return Err("Il percorso metadata esiste ma non è una cartella.".to_owned()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(_) => return Err("Impossibile controllare il percorso metadata.".to_owned()),
        }
        let parent = path.parent().ok_or_else(|| "La cartella metadata non ha una directory padre.".to_owned())?;
        if !parent.exists() { create_private_directory(parent)?; }
        std::fs::canonicalize(parent).map_err(|_| "La directory padre metadata non esiste o non è accessibile.".to_owned())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            builder.create(path).map_err(|_| "Impossibile creare la cartella metadata privata.".to_owned())?;
        }
        #[cfg(not(unix))]
        {
            std::fs::create_dir(path).map_err(|_| "Impossibile creare la cartella metadata. I permessi ACL sono ereditati dalla directory padre e non verificati.".to_owned())?;
        }
        Ok(())
    })
}

fn table_insert_edit(
    source: &str,
    table: &Table,
    path: &str,
    key: &str,
    value: &Value,
) -> Result<SourceEdit, String> {
    trace_config_editor_call!("desktop::config_editor::table_insert_edit", fields [
        "key" => TraceValue::Secret,
        "table_path" => TraceValue::Secret,
        "value" => TraceValue::Secret,
    ], output |result: &Result<SourceEdit, String>| trace_status(if result.is_ok() { "ready" } else { "rejected" }), {
        if key.trim().is_empty() { return Err("Inserire una chiave non vuota.".to_owned()); }
        if table.contains_key(key) { return Err("La chiave esiste già in questa sezione.".to_owned()); }
        if table.is_dotted() {
            return Err("Questa è una sezione implicita creata da chiavi puntate; aggiungere la voce dall'editor TOML avanzato per evitare di cambiare ambito.".to_owned());
        }
        let line = format!("{} = {}", toml_edit::Key::new(key), value);
        let current_span = table.span().filter(|span| span.start < span.end && span.end <= source.len());
        let (position, line) = if path.is_empty() {
            let first_section = table.iter().filter_map(|(_, item)| {
                if item.is_table() || item.is_array_of_tables() { item.span().map(|span| span.start) } else { None }
            }).min();
            let position = first_section.map_or(source.len(), |at| line_start(source, at));
            (position, line)
        } else if let Some(span) = current_span {
            (line_end(source, span.end), line)
        } else {
            return Err("Posizione della sezione TOML non disponibile.".to_owned());
        };
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let needs_prefix = position > 0 && !source[..position].ends_with('\n');
        let insertion = format!("{}{}{}", if needs_prefix { newline } else { "" }, line, newline);
        Ok(SourceEdit::Insert(position, insertion))
    })
}

fn array_append_edit(
    source: &str,
    array: &Array,
    span: &Range<usize>,
    value: &Value,
) -> Result<SourceEdit, String> {
    trace_config_editor_call!("desktop::config_editor::array_append_edit", fields [
        "array_length" => TraceValue::data(array.len()),
        "value" => TraceValue::Secret,
    ], output |result: &Result<SourceEdit, String>| trace_status(if result.is_ok() { "ready" } else { "rejected" }), {
        let close = span.end.checked_sub(1).ok_or_else(|| "Array TOML non valida.".to_owned())?;
        if source.as_bytes().get(close) != Some(&b']') { return Err("Posizione array TOML non valida.".to_owned()); }
        let insertion = if let Some(last) = array.get(array.len().saturating_sub(1)) {
            let last_span = last.span().ok_or_else(|| "Posizione elemento TOML non disponibile.".to_owned())?;
            // Insert directly after the last token. This keeps all original
            // whitespace and comments byte-for-byte, including trailing commas.
            SourceEdit::Insert(last_span.end, format!(", {value}"))
        } else {
            SourceEdit::Insert(span.start + 1, value.to_string())
        };
        Ok(insertion)
    })
}

fn line_start(source: &str, offset: usize) -> usize {
    trace_config_editor_call!("desktop::config_editor::line_start", fields [
        "offset" => TraceValue::data(offset),
    ], output |result: &usize| TraceValue::data(*result), {
        source[..offset.min(source.len())].rfind('\n').map_or(0, |index| index + 1)
    })
}

fn line_end(source: &str, offset: usize) -> usize {
    trace_config_editor_call!("desktop::config_editor::line_end", fields [
        "offset" => TraceValue::data(offset),
    ], output |result: &usize| TraceValue::data(*result), {
        source[offset.min(source.len())..].find('\n').map_or(source.len(), |index| offset + index + 1)
    })
}

fn item_kind(item: &Item) -> &'static str {
    trace_config_editor_call!("desktop::config_editor::item_kind", fields [
        "item" => TraceValue::data("toml_item"),
    ], output |result: &&'static str| TraceValue::data(*result), match item {
        Item::None => "none", Item::Value(_) => "value", Item::Table(_) => "table", Item::ArrayOfTables(_) => "array_of_tables",
    })
}

fn config_field_help(path: &str, item: &Item) -> String {
    trace_config_editor_call!("desktop::config_editor::config_field_help", fields [
        "path" => TraceValue::Secret,
        "item_kind" => TraceValue::data(item_kind(item)),
    ], output |_result: &String| TraceValue::Secret, {
        let (kind, guidance) = match item {
            Item::None => ("chiave vuota", "Completa il valore nel TOML avanzato."),
            Item::Value(value) => match value {
                Value::String(_) => ("testo", "Modifica il testo nel campo accanto."),
                Value::Integer(_) => ("intero", "Inserisci un numero intero."),
                Value::Float(_) => ("numero decimale", "Inserisci un numero decimale valido."),
                Value::Boolean(_) => ("booleano", "Seleziona o deseleziona il controllo."),
                Value::Datetime(_) => ("data/ora", "Inserisci una data/ora valida per TOML."),
                Value::Array(_) => ("elenco", "Modifica gli elementi uno alla volta."),
                Value::InlineTable(_) => ("tabella inline", "Modifica i campi della tabella."),
            },
            Item::Table(_) => ("sezione", "Espandi la sezione per modificare i campi."),
            Item::ArrayOfTables(_) => (
                "elenco di record",
                "Ogni record può essere modificato separatamente.",
            ),
        };
        format!(
            "{}: {path}\n{}: {}. {}",
            editor_i18n::text("Percorso TOML"),
            editor_i18n::text("Tipo"),
            editor_i18n::text(kind),
            editor_i18n::text(guidance),
        )
    })
}

fn value_kind(value: &Value) -> &'static str {
    trace_config_editor_call!("desktop::config_editor::value_kind", fields [
        "value" => TraceValue::data("toml_value"),
    ], output |result: &&'static str| TraceValue::data(*result), match value {
        Value::String(_) => "string", Value::Integer(_) => "integer", Value::Float(_) => "float", Value::Boolean(_) => "boolean", Value::Datetime(_) => "datetime", Value::Array(_) => "array", Value::InlineTable(_) => "inline_table",
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn observation_filenames_are_restricted_to_safe_new_files() {
        assert!(super::valid_observation_filename("misure-2026.toml"));
        for invalid in [
            "../points.toml",
            "series.toml",
            "import_state.toml",
            ".toml",
            "a/b.toml",
            "points.txt",
        ] {
            assert!(!super::valid_observation_filename(invalid));
        }
    }
    use super::{
        ConfigDocument, ConfigDocumentInfo, ConfigDocumentKind, ConfigDocumentScope,
        ConfigEditorError, ConfigEditorState, DictionaryScopes, EditorSession, Language, Settings,
        SyntaxValidation, apply_source_edits, array_append_edit, begin_external_editor,
        config_field_help, dictionary_scope, discover_documents, import_external_editor_draft,
        inline_edits_to_source, localized_editor_error, poll_external_editor, table_insert_edit,
        validate_live,
    };
    use eframe::egui::{self, accesskit};
    use sanikey_core::config::{
        AccountsConfig, IngestionConfig, PersonConfig, SearchConfig, SearchDictionary, UiConfig,
        UsbConfig,
    };
    use sanikey_core::operation::{
        ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
    };
    use std::path::PathBuf;
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use toml_edit::{Document, Item, Value};

    #[test]
    fn guided_form_field_names_have_a_distinct_typographic_style() {
        let context = egui::Context::default();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            let mut pending = Vec::new();
            super::show_document_form(ui, "name = \"sintetico\"\n", "test", &mut pending)
                .expect("modulo sintetico valido");
        });
        let field_format = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == "name" => text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.clone()),
                _ => None,
            })
            .expect("etichetta del campo visibile");
        assert!(field_format.italics);
        output.drop_without_applying_deltas();
    }

    /// Directory temporanea con percorsi sintetici usata dai test dell'editor.
    struct Fixture(PathBuf);

    /// Crea e popola la struttura di directory minima per i test.
    impl Fixture {
        fn new() -> Self {
            static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "sanikey-config-editor-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(path.join("source")).expect("cartella sorgente sintetica");
            fs::create_dir_all(path.join("metadata")).expect("cartella metadata sintetica");
            fs::create_dir_all(path.join("build")).expect("cartella build sintetica");
            Self(path)
        }

        fn account_path(&self) -> PathBuf {
            self.0.join("accounts.toml")
        }

        fn account_text(&self, name: &str) -> String {
            format!(
                "[global]\nconfig_version = 1\n[[person]]\nid = \"synthetic-patient\"\ndisplay_name = \"{name}\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"1A2B-3C4D\"\n",
                self.0.join("source").display(),
                self.0.join("metadata").display(),
                self.0.join("build").display(),
            )
        }
    }

    /// Rimuove la directory temporanea al termine del test.
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn save_all_draft_error_keeps_language_and_contrast_on_custom_backgrounds() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        fs::write(&path, fixture.account_text("Synthetic patient")).unwrap();
        let mut editor = ConfigEditorState::open_accounts_path(&path).unwrap();
        let session = editor.documents[0].session.as_mut().unwrap();
        session.set_draft(format!("{}\n# modifica", session.draft()));
        fs::create_dir(fixture.0.join(".accounts.toml.sanikey-editor.lock")).unwrap();
        editor.save_all_error = Some(editor.save_all_drafts().unwrap_err());

        for (language, expected) in [
            (Language::Italian, "Il lock deve essere un file regolare."),
            (
                Language::French,
                "Le verrou doit être un fichier ordinaire.",
            ),
        ] {
            editor.language = language;
            for background in [
                egui::Color32::WHITE,
                egui::Color32::BLACK,
                egui::Color32::from_gray(128),
            ] {
                let context = egui::Context::default();
                let mut visuals = egui::Visuals::light();
                visuals.panel_fill = background;
                context.set_visuals(visuals);
                let output = context.run_ui(egui::RawInput::default(), |ui| {
                    editor.show(ui, &Settings::default(), false, false, None, &mut false);
                });
                let format = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == expected => text
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|section| &section.format),
                        _ => None,
                    })
                    .expect("errore localizzato mostrato");
                assert!(super::super::color_contrast(format.color, format.background) >= 4.5);
                output.drop_without_applying_deltas();
            }
        }
    }

    #[test]
    fn saved_draft_inspection_error_is_localized_and_warnings_contrast() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        fs::write(&path, fixture.account_text("Synthetic patient")).unwrap();
        let mut editor = ConfigEditorState::open_accounts_path(&path).unwrap();
        editor.documents[0]
            .session
            .as_mut()
            .unwrap()
            .save_draft()
            .unwrap();
        let draft = fs::read_dir(&fixture.0)
            .unwrap()
            .map(Result::unwrap)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".sanikey-draft-")
            })
            .expect("bozza sintetica");
        fs::remove_file(&draft).unwrap();
        fs::create_dir(&draft).unwrap();
        for (language, expected, warning) in [
            (
                Language::Italian,
                "La bozza salvata deve essere un file regolare.",
                "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso.",
            ),
            (
                Language::French,
                "Le brouillon enregistré doit être un fichier ordinaire.",
                "La modification des fichiers actifs est désactivée pendant une opération.",
            ),
        ] {
            editor.language = language;
            for background in [
                egui::Color32::WHITE,
                egui::Color32::BLACK,
                egui::Color32::from_gray(128),
            ] {
                let context = egui::Context::default();
                context.enable_accesskit();
                let mut visuals = egui::Visuals::light();
                visuals.panel_fill = background;
                context.set_visuals(visuals);
                let mut body_size = 0.0;
                let output = context.run_ui(egui::RawInput::default(), |ui| {
                    body_size = egui::TextStyle::Body.resolve(ui.style()).size;
                    editor.show(ui, &Settings::default(), true, false, None, &mut false);
                });
                let format = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == expected => text
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|section| &section.format),
                        _ => None,
                    })
                    .expect("errore di ispezione non localizzato");
                assert!(super::super::color_contrast(format.color, format.background) >= 4.5);
                assert!(
                    format.font_id.size > body_size,
                    "errore non più grande del testo ordinario"
                );
                let tree = output
                    .platform_output
                    .accesskit_update
                    .as_ref()
                    .expect("albero accessibile");
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(expected)
                            || node.value() == Some(expected)),
                    "errore assente dall'albero accessibile"
                );
                let color = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == warning => text
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|section| section.format.color),
                        _ => None,
                    })
                    .expect("avviso operazione in corso");
                assert!(super::super::color_contrast(color, background) >= 4.5);
                output.drop_without_applying_deltas();
            }
        }
    }

    #[test]
    fn opening_accounts_retains_localized_operation_error() {
        let fixture = Fixture::new();
        let path = fixture.0.join("missing-parent").join("accounts.toml");
        let error = match ConfigEditorState::open_accounts_path(path) {
            Ok(_) => panic!("la cartella inesistente deve impedire l'apertura"),
            Err(error) => error,
        };
        assert_eq!(
            error.render(Language::Italian),
            "Impossibile risolvere la cartella del file."
        );
        assert_eq!(
            error.render(Language::French),
            "Impossible de résoudre le dossier du fichier."
        );
    }

    #[test]
    fn structured_editor_errors_follow_language_changes_without_weakening_trace_privacy() {
        let marker = "SYNTHETIC-CONFIG-DETAIL";
        let operation_error = OperationError::new_secret(
            ErrorCode::Configuration,
            format!("TOML non valido: {marker}"),
        )
        .with_localized_message(
            LocalizedMessage::new(OperationMessageId::new("test.config_error"))
                .with_template(OperationLocale::ITALIAN, "TOML non valido: {detail}")
                .with_template(OperationLocale::FRENCH, "TOML invalide : {detail}")
                .with_argument("detail", marker),
        );
        let editor_error = ConfigEditorError::Operation(operation_error.clone());

        assert_eq!(
            editor_error.render(Language::French),
            format!("TOML invalide : {marker}")
        );
        assert_eq!(
            super::render_operation_error(&operation_error, Language::French),
            format!("TOML invalide : {marker}")
        );
        assert_eq!(
            editor_error.render(Language::Italian),
            format!("TOML non valido: {marker}")
        );
        assert_eq!(
            operation_error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
        assert_eq!(
            operation_error.localized_message_id().map(|id| id.as_str()),
            Some("test.config_error")
        );
    }

    #[test]
    fn plain_editor_errors_keep_template_and_do_not_translate_arbitrary_text() {
        let detail = "synthetic {user_value}";
        let localized = localized_editor_error(
            "config_editor.external_editor.poll_failed",
            "Impossibile controllare l'editor esterno: {detail}",
            "Impossible de vérifier l’éditeur externe : {detail}",
            [("detail", detail.to_owned())],
        );
        assert_eq!(
            localized.render(Language::French),
            "Impossible de vérifier l’éditeur externe : synthetic {user_value}"
        );
        assert_eq!(
            localized.render(Language::Italian),
            "Impossibile controllare l'editor esterno: synthetic {user_value}"
        );
        let ConfigEditorError::Localized { message, .. } = localized else {
            panic!("errore localizzato strutturato atteso");
        };
        assert_eq!(
            message.id().as_str(),
            "config_editor.external_editor.poll_failed"
        );

        let typed = ConfigEditorError::Plain("Inserire un numero intero valido.".to_owned());
        assert_eq!(
            typed.render(Language::French),
            "Saisissez un nombre entier valide."
        );
        assert_eq!(
            typed.render(Language::Italian),
            "Inserire un numero intero valido."
        );
        let arbitrary = ConfigEditorError::Plain("User value {unchanged}".to_owned());
        assert_eq!(arbitrary.render(Language::French), "User value {unchanged}");
    }

    #[test]
    fn scalar_form_edit_preserves_unrelated_bytes_crlf_and_eof_style() {
        let source = "# fixture sintetica\r\n[global]\r\nconfig_version = 1\r\nui.accent_color = \"#123456\"\r\n# commento conservato\r\n[person]\r\nid = \"synthetic-patient\"\r\n# senza newline finale";
        let document = Document::parse(source.to_owned()).expect("TOML sintetico");
        let global = document
            .as_table()
            .get("global")
            .and_then(toml_edit::Item::as_table)
            .expect("sezione global");
        let value = global
            .get("config_version")
            .and_then(toml_edit::Item::as_value)
            .expect("versione");
        let span = value.span().expect("span valore");
        let changed = apply_source_edits(
            source,
            vec![super::SourceEdit::Replace(span.clone(), "2".to_owned())],
        )
        .expect("modifica locale");

        assert_eq!(&changed[..span.start], &source[..span.start]);
        assert_eq!(&changed[span.start + 1..], &source[span.end..]);
        assert!(changed.contains("ui.accent_color = \"#123456\"\r\n# commento conservato"));
        assert!(changed.contains("\r\n"));
        assert!(!changed.ends_with('\n'));
        Document::parse(changed).expect("TOML aggiornato");
    }

    #[test]
    fn field_help_identifies_toml_path_and_type_without_exposing_value() {
        let item = Item::Value(Value::from("private synthetic value"));

        let help = config_field_help("global.search.dictionary", &item);

        assert!(help.contains("Percorso TOML: global.search.dictionary"));
        assert!(help.contains("Tipo: testo"));
        assert!(help.contains("Modifica il testo nel campo accanto."));
        assert!(!help.contains("private synthetic value"));
    }

    #[test]
    fn field_help_button_is_accessible_and_opens_its_popup() {
        fn has_help(output: &egui::FullOutput) -> bool {
            output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => {
                    text.galley.text().contains("Percorso TOML: config_version")
                        && text.galley.text().contains("Tipo: intero")
                }
                _ => false,
            })
        }

        fn visible_text(output: &egui::FullOutput) -> Vec<String> {
            output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect()
        }

        fn render_form(context: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
            let mut pending = Vec::new();
            context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    super::show_document_form(
                        ui,
                        "config_version = 1\n",
                        "synthetic-scope",
                        &mut pending,
                    )
                    .expect("modulo sintetico");
                },
            )
        }

        let context = egui::Context::default();
        context.enable_accesskit();
        let output = render_form(&context, Vec::new());
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero accessibile del modulo");
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == accesskit::Role::Button
                    && node.label() == Some("Aiuto per config_version")
            })
            .map(|(node_id, _)| *node_id);
        let node_labels = tree
            .nodes
            .iter()
            .map(|(node_id, node)| {
                (
                    *node_id,
                    node.role(),
                    node.label().map(str::to_owned),
                    node.value().map(str::to_owned),
                )
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        let button =
            button.unwrap_or_else(|| panic!("pulsante aiuto non accessibile: {node_labels:?}"));
        let clicked = render_form(
            &context,
            vec![egui::Event::AccessKitActionRequest(
                accesskit::ActionRequest {
                    action: accesskit::Action::Click,
                    target_tree: accesskit::TreeId::ROOT,
                    target_node: button,
                    data: None,
                },
            )],
        );
        let opened_on_click = has_help(&clicked);
        clicked.drop_without_applying_deltas();
        let opened = render_form(&context, Vec::new());
        let popup_text = opened_on_click || has_help(&opened);
        let text = visible_text(&opened);
        opened.drop_without_applying_deltas();
        assert!(
            popup_text,
            "popup non visibile al click né al frame successivo: {text:?}"
        );
    }

    #[test]
    fn guided_additions_parse_and_keep_existing_document_bytes() {
        let source = "# test\n[global]\nconfig_version = 1\n[person]\nid = \"synthetic\"\n";
        let document = Document::parse(source.to_owned()).expect("TOML sintetico");
        let global = document
            .as_table()
            .get("global")
            .and_then(toml_edit::Item::as_table)
            .expect("sezione global");
        let insertion =
            table_insert_edit(source, global, "global", "extra", &Value::from("preserved"))
                .expect("punto inserimento");
        let changed = apply_source_edits(source, vec![insertion]).expect("aggiunta campo");
        assert!(changed.contains("[global]\nextra = \"preserved\"\nconfig_version = 1"));
        let remainder = changed.replace("extra = \"preserved\"\n", "");
        assert_eq!(remainder, source);
        Document::parse(changed).expect("TOML aggiornato");

        let array_source = "terms = [\"rx\",]\n";
        let array_doc = Document::parse(array_source.to_owned()).expect("array TOML");
        let array = array_doc
            .as_table()
            .get("terms")
            .and_then(toml_edit::Item::as_value)
            .and_then(Value::as_array)
            .expect("array espansioni");
        let array_span = array.span().expect("span array");
        let appended = array_append_edit(
            array_source,
            array,
            &array_span,
            &Value::from("diagnostica"),
        )
        .expect("aggiunta al dizionario");
        let changed_array =
            apply_source_edits(array_source, vec![appended]).expect("array aggiornato");
        assert!(changed_array.contains("\"rx\", \"diagnostica\","));
        Document::parse(changed_array).expect("TOML array aggiornato");
    }

    #[test]
    fn guided_record_append_keeps_quoted_header_and_nested_section_on_original_record() {
        let source =
            "[[\"patient.list\"]]\nid = 1\n[\"patient.list\".details]\nx = 2\n[other]\nz = 3\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let rows = document
            .as_table()
            .get("patient.list")
            .and_then(Item::as_array_of_tables)
            .expect("record");
        let edit = super::array_of_tables_append_edit(source, rows, "patient.list")
            .expect("aggiunta record");
        let updated = apply_source_edits(source, vec![edit]).expect("applicazione");
        let parsed = Document::parse(updated.clone()).expect("TOML risultante valido");
        let rows = parsed
            .as_table()
            .get("patient.list")
            .and_then(Item::as_array_of_tables)
            .expect("record aggiornati");
        assert_eq!(rows.len(), 2);
        assert!(rows.get(0).unwrap().get("details").is_some());
        assert!(rows.get(1).unwrap().get("details").is_none());
        assert_eq!(
            updated.replacen("[[\"patient.list\"]]\n[other]", "[other]", 1),
            source
        );
    }

    #[test]
    fn guided_edits_handle_root_dotted_tables_and_commented_arrays_safely() {
        let root_source = "root = 1\n[global]\nname = \"sintetico\"\n";
        let root_doc = Document::parse(root_source.to_owned()).expect("TOML sintetico");
        let root = root_doc.as_table();
        let root_edit = table_insert_edit(root_source, root, "", "extra", &Value::from(true))
            .expect("inserimento alla radice");
        let root_changed =
            apply_source_edits(root_source, vec![root_edit]).expect("radice aggiornata");
        assert!(root_changed.starts_with("root = 1\nextra = true\n[global]"));
        Document::parse(root_changed).expect("radice TOML valida");

        let dotted_source = "global.ui.density = 2\n";
        let dotted_doc = Document::parse(dotted_source.to_owned()).expect("chiave puntata");
        let dotted = dotted_doc
            .as_table()
            .get("global")
            .and_then(Item::as_table)
            .and_then(|global| global.get("ui"))
            .and_then(Item::as_table)
            .expect("tabella implicita puntata");
        let error = table_insert_edit(
            dotted_source,
            dotted,
            "global.ui",
            "accent",
            &Value::from("blue"),
        )
        .expect_err("non deve cambiare ambito implicitamente");
        assert!(error.contains("chiavi puntate"));
        assert_eq!(dotted_source, "global.ui.density = 2\n");

        let commented_source = "terms = [\n  \"rx\", # nota conservata\n]\n";
        let commented_doc =
            Document::parse(commented_source.to_owned()).expect("array con commento");
        let array = commented_doc
            .as_table()
            .get("terms")
            .and_then(Item::as_value)
            .and_then(Value::as_array)
            .expect("array");
        let append = array_append_edit(
            commented_source,
            array,
            &array.span().expect("span"),
            &Value::from("tc"),
        )
        .expect("append accanto a commento");
        let appended =
            apply_source_edits(commented_source, vec![append]).expect("append commentato");
        assert!(appended.contains("# nota conservata"));
        Document::parse(appended).expect("array commentato valido");

        let removal_source = "terms = [\"rx\", # nota associata al prossimo elemento\n  \"tc\"]\n";
        let removal_doc = Document::parse(removal_source.to_owned()).expect("array commentato");
        let removal_array = removal_doc
            .as_table()
            .get("terms")
            .and_then(Item::as_value)
            .and_then(Value::as_array)
            .expect("array");
        let removal_ranges =
            crate::guided_removal::array_element_removal(removal_source, removal_array, 1)
                .expect("intervalli di rimozione");
        let removed_comment =
            crate::guided_removal::apply_removal_ranges(removal_source, &removal_ranges)
                .expect("rimozione con commento");
        assert!(removed_comment.contains("# nota associata al prossimo elemento"));
        Document::parse(removed_comment).expect("array commentato valido");

        let trailing_source = "terms = [\"rx\",]\n";
        let trailing_doc =
            Document::parse(trailing_source.to_owned()).expect("array con virgola finale");
        let trailing = trailing_doc
            .as_table()
            .get("terms")
            .and_then(Item::as_value)
            .and_then(Value::as_array)
            .expect("array");
        let removal = crate::guided_removal::array_element_removal(trailing_source, trailing, 0)
            .expect("rimozione elemento");
        let removed = crate::guided_removal::apply_removal_ranges(trailing_source, &removal)
            .expect("rimozione elemento con virgola finale");
        assert!(removed.contains("terms = []"));
        Document::parse(removed).expect("array vuoto valido");
    }

    #[test]
    fn inline_guided_edits_keep_unrelated_tokens_and_comments() {
        let source = "settings = { keep = \"a,#\", remove = true, value = 3 } # preserve me\n";
        let document = Document::parse(source.to_owned()).expect("inline table source");
        let table = document
            .as_table()
            .get("settings")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("inline table");
        let removal = crate::guided_inline::inline_table_remove_edits(source, table, "remove")
            .expect("token-level removal");
        let removed = apply_source_edits(source, inline_edits_to_source(removal))
            .expect("remove inline field");
        assert!(removed.contains("keep = \"a,#\""));
        assert!(removed.contains("# preserve me"));
        assert!(!removed.contains("remove = true"));

        let document = Document::parse(removed.clone()).expect("inline table after removal");
        let table = document
            .as_table()
            .get("settings")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("inline table after removal");
        let addition = crate::guided_inline::inline_table_add_edit(
            &removed,
            table,
            "new key",
            &Value::from("x,#"),
        )
        .expect("span insertion");
        let added = apply_source_edits(&removed, inline_edits_to_source(vec![addition]))
            .expect("add inline field");
        assert!(added.contains("keep = \"a,#\""));
        assert!(added.contains("# preserve me"));
        let document = Document::parse(added).expect("inline table after addition");
        let value = document
            .as_table()
            .get("settings")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .and_then(|table| table.get("new key"))
            .and_then(Value::as_str);
        assert_eq!(value, Some("x,#"));
    }

    #[test]
    fn discovered_documents_follow_global_and_selected_profile_paths() {
        let global_dictionary = PathBuf::from("/synthetic/config/dictionary-global.toml");
        let patient_directory = PathBuf::from("/synthetic/private/patients/patient-a");
        let shared_directory = PathBuf::from("/synthetic/config");
        let person = PersonConfig {
            id: "patient-a".to_owned(),
            display_name: "Paziente sintetico".to_owned(),
            source_documents: PathBuf::from("/synthetic/source"),
            metadata_directory: patient_directory.clone(),
            local_build: PathBuf::from("/synthetic/build"),
            usb_uuid: "synthetic-uuid".to_owned(),
            enabled: true,
            ui: UiConfig::default(),
            search: SearchConfig {
                dictionary: Some(global_dictionary.clone()),
                dictionary_data: SearchDictionary::default(),
                advanced_index_warning_mb: 25,
            },
            ingestion: IngestionConfig::default(),
        };
        let accounts = AccountsConfig {
            config_version: 1,
            people: vec![person],
            path: PathBuf::from("/synthetic/config/accounts.toml"),
            ui: UiConfig::default(),
            search: SearchConfig {
                dictionary: Some(global_dictionary.clone()),
                dictionary_data: SearchDictionary::default(),
                advanced_index_warning_mb: 25,
            },
            ingestion: IngestionConfig::default(),
            usb: UsbConfig::default(),
        };
        let (documents, no_dictionary) = discover_documents(
            &accounts,
            "patient-a",
            &Some(global_dictionary.clone()),
            &patient_directory,
        )
        .expect("inventario sintetico");
        assert!(!no_dictionary);
        assert_eq!(
            documents
                .iter()
                .filter(|document| document.kind == ConfigDocumentKind::Accounts)
                .count(),
            1
        );
        assert_eq!(
            documents
                .iter()
                .find(|document| document.kind == ConfigDocumentKind::Accounts)
                .map(|document| document.scope),
            Some(ConfigDocumentScope::Shared)
        );
        assert_eq!(
            documents
                .iter()
                .filter(|document| document.kind == ConfigDocumentKind::SearchDictionary)
                .count(),
            1
        );
        assert_eq!(
            documents
                .iter()
                .find(|document| document.kind == ConfigDocumentKind::SearchDictionary)
                .map(|document| document.scope),
            Some(ConfigDocumentScope::Shared)
        );
        assert!(documents.iter().any(|document| document.path
            == shared_directory.join("parameters.toml")
            && document.kind == ConfigDocumentKind::CommonParameters
            && document.scope == ConfigDocumentScope::Shared));
        assert!(documents.iter().any(|document| document.path
            == patient_directory.join("parameters.toml")
            && document.kind == ConfigDocumentKind::PatientParameters
            && document.scope == ConfigDocumentScope::Person));
    }

    #[test]
    fn dictionary_scope_distinguishes_global_person_and_mixed_references() {
        assert_eq!(
            dictionary_scope(&DictionaryScopes {
                global: true,
                ..DictionaryScopes::default()
            }),
            ConfigDocumentScope::Global
        );
        assert_eq!(
            dictionary_scope(&DictionaryScopes {
                selected_person: true,
                ..DictionaryScopes::default()
            }),
            ConfigDocumentScope::Person
        );
        assert_eq!(
            dictionary_scope(&DictionaryScopes {
                global: true,
                selected_person: true,
                ..DictionaryScopes::default()
            }),
            ConfigDocumentScope::Shared
        );
        assert_eq!(
            dictionary_scope(&DictionaryScopes {
                selected_person: true,
                other_people: true,
                ..DictionaryScopes::default()
            }),
            ConfigDocumentScope::Shared
        );
        assert_eq!(
            dictionary_scope(&DictionaryScopes {
                other_people: true,
                ..DictionaryScopes::default()
            }),
            ConfigDocumentScope::Shared
        );
    }

    #[test]
    fn new_dictionary_is_valid_and_never_overwrites_existing_file() {
        let fixture = Fixture::new();
        let path = fixture.0.join("metadata/dizionario-test.toml");
        super::create_empty_dictionary(&path).expect("dizionario creato");
        let text = fixture.account_text("Synthetic patient").replace(
            "[[person]]",
            &format!(
                "[global.search]\ndictionary = '{}'
[[person]]",
                path.display()
            ),
        );
        super::validate_accounts_draft(&text, &fixture.account_path(), None)
            .expect("profilo con dizionario vuoto valido");
        fs::write(&path, "existing content").unwrap();
        assert!(super::create_empty_dictionary(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing content");
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = fixture.0.join("metadata/dizionario-link.toml");
            symlink(&path, &link).unwrap();
            assert!(super::create_empty_dictionary(&link).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), "existing content");
        }
    }

    #[test]
    fn selected_file_deletion_requires_regular_non_symlink_file() {
        let fixture = Fixture::new();
        let owned = fixture.0.join("metadata/synthetic.toml");
        fs::create_dir_all(owned.parent().unwrap()).unwrap();
        fs::write(&owned, "synthetic = true").unwrap();
        super::remove_selected_document_file(&owned).expect("selected file removed");
        assert!(!owned.exists());

        let directory = fixture.0.join("metadata/nested");
        fs::create_dir(&directory).unwrap();
        assert!(super::remove_selected_document_file(&directory).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let target = fixture.0.join("outside.toml");
            fs::write(&target, "preserve = true").unwrap();
            let link = fixture.0.join("metadata/link.toml");
            symlink(&target, &link).unwrap();
            assert!(super::remove_selected_document_file(&link).is_err());
            assert_eq!(fs::read_to_string(target).unwrap(), "preserve = true");
        }
    }

    #[test]
    fn selected_config_creation_never_overwrites_existing_content() {
        let fixture = Fixture::new();
        let path = fixture.0.join("metadata/parameters.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        super::create_empty_selected_config(&path).expect("file vuoto creato");
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        fs::write(&path, "preserve = true").unwrap();
        assert!(super::create_empty_selected_config(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "preserve = true");
    }

    #[test]
    fn patient_metadata_discovery_is_scoped_and_includes_dynamic_observations() {
        let fixture = Fixture::new();
        let metadata = fixture.0.join("metadata");
        let observations = metadata.join("observations");
        fs::create_dir(&observations).expect("osservazioni sintetiche");
        fs::write(observations.join("z.toml"), "").expect("punto sintetico");
        fs::write(observations.join("a.toml"), "").expect("punto sintetico");
        fs::write(observations.join("ignored.txt"), "").expect("altro file");
        let path = fixture.account_path();
        let accounts =
            super::validate_accounts_draft(&fixture.account_text("Synthetic patient"), &path, None)
                .expect("profilo sintetico");
        let editor = ConfigEditorState::open(&accounts, "synthetic-patient").expect("editor");
        let patient_docs: Vec<_> = editor
            .documents
            .iter()
            .filter(|document| document.info.kind == ConfigDocumentKind::PatientMetadata)
            .collect();
        assert!(
            patient_docs
                .iter()
                .any(|document| document.info.path == metadata.join("problems.toml"))
        );
        let points: Vec<_> = patient_docs
            .iter()
            .filter(|document| {
                document.info.path == observations.join("a.toml")
                    || document.info.path == observations.join("z.toml")
            })
            .collect();
        assert_eq!(points.len(), 2);
        assert!(points[0].info.path < points[1].info.path);
        assert!(
            patient_docs
                .iter()
                .all(|document| document.patient_identity.as_deref() == Some("synthetic-patient"))
        );
        assert!(
            !editor
                .documents
                .iter()
                .any(|document| document.info.path == observations.join("ignored.txt"))
        );
        assert!(editor.documents.iter().any(|document| document.info.kind
            == ConfigDocumentKind::ObservationState
            && document.info.path == observations.join("imported/import_state.toml")));
        assert!(
            !editor
                .documents
                .iter()
                .any(|document| { document.info.path == observations.join("import_state.toml") })
        );
        assert!(
            super::metadata_candidate_roles(Path::new("observations/import_state.toml")).is_empty()
        );
        assert!(editor.documents.iter().any(|document| document.info.kind
            == ConfigDocumentKind::ImportedObservations
            && document.info.path == observations.join("imported/points.toml")));
    }

    #[test]
    fn metadata_draft_validates_nested_roots_that_consume_the_same_file_in_other_roles() {
        let fixture = Fixture::new();
        let metadata = fixture.0.join("metadata");
        let observations = metadata.join("observations");
        fs::create_dir_all(&observations).expect("osservazioni sintetiche");
        fs::write(
            observations.join("series.toml"),
            "[[series]]\nid = 'weight'\nname = 'Peso'\nvalue_type = 'numeric'\nunit = 'kg'\nsynonyms = []\n",
        )
        .expect("serie sintetica");
        fs::create_dir_all(fixture.0.join("source-b")).expect("sorgenti seconda persona");
        fs::create_dir_all(fixture.0.join("build-b")).expect("build seconda persona");
        let accounts_text = format!(
            "{}\n[[person]]\nid = 'synthetic-patient-b'\ndisplay_name = 'Patient B'\nsource_documents = '{}'\nmetadata_directory = '{}'\nlocal_build = '{}'\nusb_uuid = '1A2B-3C4D'\nenabled = true\n",
            fixture.account_text("Synthetic patient"),
            fixture.0.join("source-b").display(),
            observations.display(),
            fixture.0.join("build-b").display(),
        );
        let accounts =
            super::validate_accounts_draft(&accounts_text, &fixture.account_path(), None)
                .expect("profilo con radice metadata annidata");
        let candidate_path = observations.join("problems.toml");
        let candidate = "[[point]]\nid = 'point-a'\nseries_id = 'weight'\nobservation_date = '2026-01-03'\nsource_type = 'manual'\nsource_reference = 'diario sintetico'\nnumeric_value = 70.5\n\n[[problem]]\nid = 'problem-a'\n";

        sanikey_core::metadata::validate_metadata_draft_live(&metadata, &candidate_path, candidate)
            .expect("candidato valido come punti osservazione per la prima persona");
        let info = super::ConfigDocumentInfo {
            kind: ConfigDocumentKind::PatientMetadata,
            scope: ConfigDocumentScope::Person,
            path: candidate_path,
            label: "Metadati sintetici".to_owned(),
        };

        let result = validate_live(
            &info,
            candidate,
            None,
            Some(&accounts),
            Some("synthetic-patient"),
            false,
        );

        assert!(
            result.is_err(),
            "la stessa destinazione è anche problems.toml per la radice annidata"
        );
        let error = result.expect_err("schema del secondo contesto rifiutato");
        assert!(
            error.message().contains("title"),
            "diagnostica schema seconda persona"
        );
        let french = error
            .localized_message(OperationLocale::FRENCH)
            .expect("descriptor metadata propagato dall'alias");
        assert!(french.contains("title"));
    }

    #[test]
    fn repair_workflow_saves_invalid_draft_then_validates_and_applies() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        let active = fixture.account_text("Synthetic patient");
        fs::write(&path, &active).expect("profilo sintetico");

        let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor riparazione");
        let invalid = format!("{active}\nmalformed = \"unterminated");
        let session = editor.documents[0]
            .session
            .as_mut()
            .expect("sessione account");
        session.set_draft(invalid.clone());
        assert!(!session.validate_syntax().valid);
        session.save_draft().expect("salvataggio bozza invalida");
        assert_eq!(fs::read_to_string(&path).expect("account attivo"), active);

        let mut recovered =
            ConfigEditorState::open_accounts_path(&path).expect("riapertura editor");
        let info = recovered.documents[0].info.clone();
        let recovery = recovered.documents[0]
            .session
            .as_mut()
            .expect("sessione ripristino");
        assert!(recovery.restore_saved_draft().expect("ripristino"));
        assert_eq!(recovery.draft(), invalid);
        assert!(!recovery.validate_syntax().valid);

        let corrected = fixture.account_text("Updated synthetic patient");
        recovery.set_draft(corrected.clone());
        assert!(recovery.validate_syntax().valid);
        assert!(validate_live(&info, &corrected, None, None, None, false).is_ok());
        recovery
            .apply_with_operation_error(|_| {
                validate_live(&info, &corrected, None, None, None, true)
            })
            .expect("validazione e applicazione esplicite");
        assert_eq!(
            fs::read_to_string(&path).expect("account aggiornato"),
            corrected
        );
        assert_eq!(recovery.path(), Path::new(&path));
    }

    #[test]
    fn apply_preserves_structured_validation_error_and_leaves_active_file_unchanged() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        let active = fixture.account_text("Synthetic patient");
        fs::write(&path, &active).expect("profilo sintetico");
        let mut session = EditorSession::open(&path, None).expect("editor session");
        session.set_draft(fixture.account_text("Candidate patient"));
        let expected =
            OperationError::new_secret(ErrorCode::Configuration, "errore di validazione sintetico")
                .with_localized_message(
                    LocalizedMessage::new(OperationMessageId::new("test.validation.rejected"))
                        .with_template(OperationLocale::ITALIAN, "Errore: {detail}")
                        .with_template(OperationLocale::FRENCH, "Erreur : {detail}")
                        .with_argument("detail", "détail synthétique"),
                );

        let error = session
            .apply_with_operation_error(|_| Err(expected.clone()))
            .expect_err("validazione semantica rifiuta l'applicazione");

        assert_eq!(error.message(), "errore di validazione sintetico");
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("Erreur : détail synthétique")
        );
        assert_eq!(
            error.localized_message_id().map(|id| id.as_str()),
            Some("test.validation.rejected")
        );
        assert_eq!(
            error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
        assert_eq!(fs::read_to_string(path).expect("profilo attivo"), active);
    }

    #[test]
    fn malformed_draft_trace_omits_unclassifiable_secret_text() {
        use sanikey_core::logging::{Component, Level, Session};

        let fixture = Fixture::new();
        let path = fixture.account_path();
        let marker = "SYNTHETIC-EDITOR-SECRET-MARKER";
        let malformed = format!("api_key = \"{marker}");
        let info = super::ConfigDocumentInfo {
            kind: ConfigDocumentKind::Accounts,
            scope: ConfigDocumentScope::Shared,
            path,
            label: "Account sintetico".to_owned(),
        };
        let trace_directory = std::env::temp_dir().join(format!(
            "sanikey-config-editor-trace-{}",
            std::process::id()
        ));
        let (session, trace_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Desktop,
            Level::Trace,
        )
        .expect("sessione trace sintetica");
        let result = session.scoped(|| validate_live(&info, &malformed, None, None, None, false));
        assert!(result.is_err());
        drop(session);
        let trace = fs::read_to_string(&trace_path).expect("trace sintetico");
        assert!(trace.contains("config_editor::validate_live"));
        assert!(!trace.contains(marker));
        let _ = fs::remove_file(trace_path);
        let _ = fs::remove_dir(trace_directory);
    }

    #[cfg(unix)]
    #[test]
    fn external_editor_imports_only_into_the_memory_draft_and_trace_omits_private_values() {
        use sanikey_core::logging::{Component, Level, Session};
        use std::{os::unix::fs::PermissionsExt, thread, time::Duration};

        let fixture = Fixture::new();
        let active_path = fixture.account_path();
        let original = fixture.account_text("Synthetic patient");
        fs::write(&active_path, &original).expect("account fixture");
        let session = EditorSession::open(&active_path, None).expect("editor session fixture");
        let mut document = ConfigDocument {
            info: ConfigDocumentInfo {
                kind: ConfigDocumentKind::Accounts,
                scope: ConfigDocumentScope::Global,
                path: active_path.clone(),
                label: "Account sintetico".to_owned(),
            },
            session: Some(session),
            patient_identity: None,
            initial_draft: Some(original.clone()),
            persisted_draft: None,
            open_error: None,
            action_error: None,
            semantic_error: None,
            syntax: SyntaxValidation {
                valid: true,
                line: None,
                column: None,
                message: None,
            },
            pending_form_inputs: Vec::new(),
            external_edit: None,
        };

        let script = fixture.0.join("external-editor.sh");
        fs::write(
            &script,
            "#!/bin/sh\nfor attempt in $(seq 1 500); do [ -e \"$1.release\" ] && break; sleep 0.01; done\n[ -e \"$1.release\" ] || exit 1\nprintf '%s' '# EXTERNAL-PRIVATE-SYNTHETIC' > \"$1.new\"\nchmod 0666 \"$1.new\"\nmv \"$1.new\" \"$1\"\n",
        )
        .expect("synthetic editor executable");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
            .expect("permissions synthetic editor");
        let settings = Settings::with_external_editor(script.clone());

        let trace_directory = fixture.0.join("trace");
        fs::create_dir(&trace_directory).expect("trace fixture directory");
        let (trace_session, trace_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Desktop,
            Level::Trace,
        )
        .expect("trace session fixture");
        trace_session.scoped(|| {
            begin_external_editor(&mut document, &settings).expect("start external editor");
            let private_path = document
                .external_edit
                .as_ref()
                .expect("external edit")
                .temporary
                .path()
                .to_owned();
            let private_directory = document
                .external_edit
                .as_ref()
                .expect("external edit")
                ._private_directory
                .path()
                .to_owned();
            let metadata = fs::metadata(&private_path).expect("private draft metadata");
            assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
            assert_eq!(
                fs::metadata(&private_directory)
                    .expect("private directory metadata")
                    .permissions()
                    .mode()
                    & 0o777,
                0o700
            );
            let mut release_path = private_path.as_os_str().to_os_string();
            release_path.push(".release");
            fs::write(PathBuf::from(release_path), "").expect("release synthetic editor");
            for _ in 0..100 {
                poll_external_editor(&mut document).expect("poll synthetic editor");
                if document
                    .external_edit
                    .as_ref()
                    .is_some_and(|edit| edit.child.is_none())
                {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            assert!(
                document
                    .external_edit
                    .as_ref()
                    .is_some_and(|edit| edit.child.is_none())
            );
            assert_eq!(
                fs::metadata(&private_path)
                    .expect("renamed editor draft metadata")
                    .permissions()
                    .mode()
                    & 0o777,
                0o666
            );
            assert_eq!(
                fs::metadata(&private_directory)
                    .expect("private directory remains private")
                    .permissions()
                    .mode()
                    & 0o777,
                0o700
            );
            assert_eq!(
                fs::read_to_string(&active_path).expect("active file unchanged"),
                original
            );
            import_external_editor_draft(&mut document, None, None, None)
                .expect("explicitly import draft");
            assert_eq!(
                document.session.as_ref().expect("editor session").draft(),
                "# EXTERNAL-PRIVATE-SYNTHETIC"
            );
            assert!(document.syntax.valid);
            assert!(document.semantic_error.is_some());
            assert_eq!(
                fs::read_to_string(&active_path).expect("active file still unchanged"),
                original
            );
            assert!(document.persisted_draft.is_none());
        });
        trace_session
            .finish(Component::Desktop)
            .expect("finish trace");
        let trace = fs::read_to_string(trace_path).expect("trace fixture contents");
        assert!(trace.contains("config_editor::begin_external_editor"));
        assert!(trace.contains("config_editor::import_external_editor_draft"));
        assert!(!trace.contains("EXTERNAL-PRIVATE-SYNTHETIC"));
        assert!(!trace.contains("external-editor.sh"));
        assert_eq!(
            fs::read_to_string(&active_path).expect("active file unchanged after trace"),
            original
        );
    }

    #[cfg(unix)]
    #[test]
    fn external_editor_conflict_keeps_both_drafts_and_active_file_untouched() {
        use std::{os::unix::fs::PermissionsExt, thread, time::Duration};

        let fixture = Fixture::new();
        let active_path = fixture.account_path();
        let original = fixture.account_text("Synthetic patient");
        fs::write(&active_path, &original).expect("account fixture");
        let session = EditorSession::open(&active_path, None).expect("editor session fixture");
        let mut document = ConfigDocument {
            info: ConfigDocumentInfo {
                kind: ConfigDocumentKind::Accounts,
                scope: ConfigDocumentScope::Global,
                path: active_path.clone(),
                label: "Account sintetico".to_owned(),
            },
            session: Some(session),
            patient_identity: None,
            initial_draft: Some(original.clone()),
            persisted_draft: None,
            open_error: None,
            action_error: None,
            semantic_error: None,
            syntax: SyntaxValidation {
                valid: true,
                line: None,
                column: None,
                message: None,
            },
            pending_form_inputs: Vec::new(),
            external_edit: None,
        };
        let script = fixture.0.join("external-editor.sh");
        fs::write(&script, "#!/bin/sh\nprintf '%s' '# external' > \"$1\"\n")
            .expect("script fixture");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
            .expect("permissions fixture");
        let settings = Settings::with_external_editor(script);
        begin_external_editor(&mut document, &settings).expect("start external editor");
        for _ in 0..100 {
            poll_external_editor(&mut document).expect("poll synthetic editor");
            if document
                .external_edit
                .as_ref()
                .is_some_and(|edit| edit.child.is_none())
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        document
            .session
            .as_mut()
            .expect("session")
            .set_draft("# internal change");
        assert!(import_external_editor_draft(&mut document, None, None, None).is_err());
        assert_eq!(
            document.session.as_ref().expect("session").draft(),
            "# internal change"
        );
        assert_eq!(
            fs::read_to_string(&active_path).expect("active file unchanged"),
            original
        );
        assert!(document.external_edit.is_some());
    }

    #[test]
    fn repair_ui_renders_accessible_edit_save_restore_and_apply_actions() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        fs::write(&path, fixture.account_text("Synthetic patient")).expect("profilo sintetico");
        let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor riparazione");
        let context = eframe::egui::Context::default();
        context.enable_accesskit();
        let mut capture_failed = false;
        let output = context.run_ui(eframe::egui::RawInput::default(), |ui| {
            editor.show(
                ui,
                &Settings::default(),
                false,
                false,
                None,
                &mut capture_failed,
            );
        });
        let tree = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("albero AccessKit editor");
        let labels = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .collect::<Vec<_>>();
        assert!(labels.contains(&"Salva bozza privata"));
        assert!(labels.contains(&"Ripristina bozza"));
        assert!(labels.contains(&"Scarta modifiche in memoria"));
        assert!(labels.contains(&"Applica"));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.role() == eframe::egui::accesskit::Role::TextInput)
        );
        output.drop_without_applying_deltas();
    }

    #[test]
    fn dictionary_creation_status_and_selected_path_have_distinct_log_controls() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        fs::write(&path, fixture.account_text("Synthetic patient")).expect("profilo sintetico");
        let accounts =
            sanikey_core::config::load_accounts(&path).expect("profilo sintetico caricato");
        let mut editor =
            ConfigEditorState::open(&accounts, "synthetic-patient").expect("editor sintetico");
        editor.dictionary_creation_status = Some("Esito sintetico".to_owned());

        let log_directory = fixture.0.join("logs");
        let (session, log_path) = sanikey_core::logging::Session::create_in_directory_with_level(
            &log_directory,
            sanikey_core::logging::Component::Desktop,
            sanikey_core::logging::Level::Diagnostic,
        )
        .expect("sessione diagnostica sintetica");
        session
            .begin_display_frame()
            .expect("inizio frame diagnostico");
        let context = egui::Context::default();
        let mut capture_failed = false;
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            editor.show(
                ui,
                &Settings::default(),
                false,
                false,
                Some(&session),
                &mut capture_failed,
            );
        });
        session.end_display_frame().expect("fine frame diagnostico");
        output.drop_without_applying_deltas();
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        assert!(log.contains("config_editor_dictionary_creation_status"));
        assert!(log.contains("config_editor_path"));
        assert!(!log.contains("Esito sintetico"));
    }

    #[test]
    fn opening_and_action_errors_have_distinct_log_controls() {
        let fixture = Fixture::new();
        let path = fixture.account_path();
        fs::write(&path, fixture.account_text("Synthetic patient")).expect("profilo sintetico");
        let mut editor = ConfigEditorState::open_accounts_path(&path).expect("editor sintetico");
        let document = &mut editor.documents[0];
        document.open_error = Some(OperationError::new(
            ErrorCode::Configuration,
            "errore sintetico apertura",
        ));
        document.action_error = Some(ConfigEditorError::Plain("errore sintetico azione".into()));

        let log_directory = fixture.0.join("logs");
        let (session, log_path) = sanikey_core::logging::Session::create_in_directory_with_level(
            &log_directory,
            sanikey_core::logging::Component::Desktop,
            sanikey_core::logging::Level::Diagnostic,
        )
        .expect("sessione diagnostica sintetica");
        session
            .begin_display_frame()
            .expect("inizio frame diagnostico");
        let context = egui::Context::default();
        let mut capture_failed = false;
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            editor.show(
                ui,
                &Settings::default(),
                false,
                false,
                Some(&session),
                &mut capture_failed,
            );
        });
        session.end_display_frame().expect("fine frame diagnostico");
        output.drop_without_applying_deltas();
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        assert!(log.contains("config_editor_open_error"));
        assert!(log.contains("config_editor_action_error"));
        assert!(!log.contains("errore sintetico apertura"));
        assert!(!log.contains("errore sintetico azione"));
    }

    #[test]
    fn document_options_distinguish_global_shared_and_person_files_and_keep_drafts() {
        let fixture = Fixture::new();
        let account_path = fixture.account_path();
        fs::write(&account_path, fixture.account_text("Synthetic patient"))
            .expect("profilo sintetico");
        let mut accounts =
            sanikey_core::config::load_accounts(&account_path).expect("profilo sintetico caricato");
        let global_dictionary = fixture.0.join("global-dictionary.toml");
        let person_dictionary = fixture.0.join("person-dictionary.toml");
        accounts.search.dictionary = Some(global_dictionary.clone());
        accounts.people[0].search.dictionary = Some(person_dictionary.clone());

        let options = ConfigEditorState::document_options(&accounts, "synthetic-patient")
            .expect("catalogo sintetico file");
        assert!(options.iter().any(|option| {
            option.path == global_dictionary && option.scope == super::ConfigDocumentScope::Global
        }));
        assert!(options.iter().any(|option| {
            option.path == person_dictionary && option.scope == super::ConfigDocumentScope::Person
        }));
        assert!(
            options
                .iter()
                .any(|option| option.scope == super::ConfigDocumentScope::Shared)
        );

        let mut editor =
            ConfigEditorState::open(&accounts, "synthetic-patient").expect("editor sintetico");
        let retained_draft = format!(
            "{}\n# bozza sintetica",
            editor.documents[0].session.as_ref().unwrap().draft()
        );
        editor.documents[0]
            .session
            .as_mut()
            .expect("bozza account sintetica")
            .set_draft(retained_draft.clone());
        assert!(editor.select_document_path(&person_dictionary));
        assert_eq!(
            editor.documents[0]
                .session
                .as_ref()
                .expect("bozza ancora disponibile")
                .draft(),
            retained_draft
        );
    }

    #[test]
    fn document_options_limit_people_and_identify_effectively_shared_parameters() {
        let fixture = Fixture::new();
        let account_path = fixture.account_path();
        fs::write(&account_path, fixture.account_text("Synthetic patient"))
            .expect("profilo sintetico");
        let mut accounts =
            sanikey_core::config::load_accounts(&account_path).expect("profilo sintetico caricato");
        let template = accounts.people[0].clone();
        let global_dictionary = fixture.0.join("global/dictionary.toml");
        let exclusive_dictionary = fixture.0.join("exclusive/dictionary.toml");
        let shared_dictionary = fixture.0.join("shared/dictionary-b.toml");
        let same_directory_dictionary = fixture.0.join("shared/dictionary-c.toml");
        accounts.search.dictionary = Some(global_dictionary.clone());
        accounts.people = [
            ("a", Some(exclusive_dictionary.clone())),
            ("b", Some(shared_dictionary.clone())),
            ("c", Some(same_directory_dictionary.clone())),
            ("d", Some(shared_dictionary.clone())),
            ("e", None),
        ]
        .into_iter()
        .map(|(id, dictionary)| {
            let mut person = template.clone();
            person.id = id.to_owned();
            person.metadata_directory = fixture.0.join(format!("metadata-{id}"));
            person.search.dictionary = dictionary;
            person
        })
        .collect();

        let person_a = ConfigEditorState::document_options(&accounts, "a").expect("file persona a");
        assert!(
            person_a
                .iter()
                .any(|document| document.path == global_dictionary)
        );
        assert!(
            person_a
                .iter()
                .any(|document| document.path == exclusive_dictionary)
        );
        assert!(!person_a.iter().any(|document| {
            document.path == shared_dictionary || document.path == same_directory_dictionary
        }));
        assert!(person_a.iter().any(|document| {
            document.path == fixture.0.join("exclusive/parameters.toml")
                && document.scope == ConfigDocumentScope::Person
        }));

        let person_c = ConfigEditorState::document_options(&accounts, "c").expect("file persona c");
        assert!(
            !person_c
                .iter()
                .any(|document| document.path == shared_dictionary)
        );
        assert!(person_c.iter().any(|document| {
            document.path == same_directory_dictionary
                && document.scope == ConfigDocumentScope::Person
        }));
        assert!(person_c.iter().any(|document| {
            document.path == fixture.0.join("shared/parameters.toml")
                && document.scope == ConfigDocumentScope::Shared
        }));

        fs::create_dir_all(fixture.0.join("metadata-a")).expect("metadata persona a");
        fs::write(fixture.0.join("metadata-a/observations"), "not a directory")
            .expect("ostacolo sintetico alla scansione osservazioni");
        let all = ConfigEditorState::document_options_for_all(&accounts)
            .expect("file globali e condivisi");
        assert!(all.iter().any(|document| document.path == shared_dictionary
            && document.label == "Dizionario condiviso"));
        fs::create_dir_all(fixture.0.join("shared")).expect("directory condivisa");
        fs::write(&shared_dictionary, "[terms]\nrx = ['radiografia']\n")
            .expect("dizionario condiviso sintetico");
        for selected_path in [
            shared_dictionary.clone(),
            fixture.0.join("shared/parameters.toml"),
        ] {
            let person_id = ConfigEditorState::document_person_for_path(&accounts, &selected_path)
                .expect("persona che usa il file condiviso");
            assert_eq!(person_id, "b");
            let mut editor = ConfigEditorState::open(&accounts, &person_id)
                .expect("editor aperto nel contesto corretto");
            assert!(editor.select_document_path(&selected_path));
            assert_eq!(
                editor.documents[editor.selected_document].info.path,
                selected_path
            );
            if selected_path == shared_dictionary {
                assert!(editor.documents[editor.selected_document].session.is_some());
            }
        }
        for expected in [
            account_path,
            global_dictionary,
            shared_dictionary,
            fixture.0.join("shared/parameters.toml"),
        ] {
            assert_eq!(
                all.iter()
                    .filter(|document| document.path == expected)
                    .count(),
                1,
                "file globale o condiviso presente una sola volta: {expected:?}"
            );
        }
        for excluded in [
            exclusive_dictionary,
            same_directory_dictionary,
            fixture.0.join("exclusive/parameters.toml"),
            fixture.0.join("metadata-e/parameters.common.toml"),
            fixture.0.join("global/parameters.toml"),
        ] {
            assert!(
                !all.iter().any(|document| document.path == excluded),
                "file esclusivo o non referenziato assente da Tutti: {excluded:?}"
            );
        }
        assert!(
            all.iter()
                .all(|document| document.scope != ConfigDocumentScope::Person)
        );
    }
}
