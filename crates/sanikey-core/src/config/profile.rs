//! Importazione e copia verificata dei profili account esistenti.

use super::AccountsConfig;
use super::parse::{absolute_non_strict, load_accounts, path_base};
use super::trace::{
    trace_config_call, trace_operation_result, trace_path_result, trace_profile_result_paths,
};
use crate::logging::{Component, TraceField, TraceValue, trace_current};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Profilo account importato senza modificare il file sorgente.
#[derive(Clone, Debug)]
pub struct AccountsProfile {
    pub(super) accounts: AccountsConfig,
    pub(super) base_directory: PathBuf,
    pub(super) source_path: PathBuf,
    pub(super) source_contents: String,
}

/// Importa un profilo account TOML storico e ne conserva i byte originali.
impl AccountsProfile {
    /// Carica e valida un profilo dal percorso indicato.
    ///
    /// I percorsi relativi nel profilo vengono risolti rispetto alla base
    /// storica della configurazione. Il percorso sorgente viene conservato in
    /// forma assoluta, per consentire operazioni successive dopo un cambio di
    /// directory corrente.
    ///
    /// # Errors
    ///
    /// Restituisce `ErrorCode::Configuration` se il profilo non può essere
    /// letto, non è valido, il percorso non è assoluto o la sua base non può
    /// essere determinata.
    pub fn import(path: impl AsRef<Path>) -> Result<Self, OperationError> {
        let requested_path = path.as_ref();
        trace_config_call!(
            "config::AccountsProfile::import",
            [],
            paths ["requested_path" => requested_path],
            fields [],
            result_trace trace_profile,
            || {
        if !requested_path.is_absolute() {
            return Err(configuration_error(
                "il percorso del profilo da importare deve essere assoluto".to_owned(),
                profile_message(
                    "config.profile.import.path_must_be_absolute",
                    "il percorso del profilo da importare deve essere assoluto",
                    "le chemin du profil à importer doit être absolu",
                ),
            ));
        }
        let source_path = fs::canonicalize(requested_path).map_err(|cause| {
            let path = requested_path.display().to_string();
            let cause = cause.to_string();
            configuration_error(format!(
                "impossibile individuare il profilo account {path}: {cause}"
            ), profile_message(
                "config.profile.import.resolve_failed",
                "impossibile individuare il profilo account {path}: {cause}",
                "impossible de localiser le profil de comptes {path} : {cause}",
            ).with_argument("path", path).with_argument("cause", cause))
        })?;
        if !source_path.is_file() {
            let path = source_path.display().to_string();
            return Err(configuration_error(format!(
                "il profilo account non è un file: {path}"
            ), profile_message(
                "config.profile.import.not_a_file",
                "il profilo account non è un file: {path}",
                "le profil de comptes n’est pas un fichier : {path}",
            ).with_argument("path", path)));
        }
        let source_contents = fs::read_to_string(&source_path).map_err(|cause| {
            let path = source_path.display().to_string();
            let cause = cause.to_string();
            configuration_error(format!(
                "impossibile leggere il profilo account {path}: {cause}"
            ), profile_message(
                "config.profile.import.read_failed",
                "impossibile leggere il profilo account {path}: {cause}",
                "impossible de lire le profil de comptes {path} : {cause}",
            ).with_argument("path", path).with_argument("cause", cause))
        })?;
        let accounts = load_accounts(&source_path)?;
        let base_directory = path_base(&source_path)?;

        Ok(Self {
            accounts,
            base_directory,
            source_path,
            source_contents,
        })
            }
        )
    }

    /// Restituisce la configurazione validata importata.
    #[must_use]
    pub const fn accounts(&self) -> &AccountsConfig {
        &self.accounts
    }

    /// Restituisce la directory che ancora i percorsi relativi del profilo.
    #[must_use]
    pub fn base_directory(&self) -> &Path {
        let trace = trace_current(
            Component::Core,
            "config::AccountsProfile::base_directory",
            || {
                vec![TraceField::new(
                    "source_path",
                    TraceValue::path(&self.source_path),
                )]
            },
        );
        let result = &self.base_directory;
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::path(result));
        }
        result
    }

    /// Restituisce il percorso assoluto del file originale.
    #[must_use]
    pub fn source_path(&self) -> &Path {
        let trace = trace_current(
            Component::Core,
            "config::AccountsProfile::source_path",
            || {
                vec![TraceField::new(
                    "base_directory",
                    TraceValue::path(&self.base_directory),
                )]
            },
        );
        let result = &self.source_path;
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::path(result));
        }
        result
    }

    /// Esporta una copia verificata senza sovrascrivere file esistenti.
    ///
    /// La destinazione deve essere assoluta e condividere la stessa base del
    /// file importato. La copia conserva il contenuto TOML originale, inclusi
    /// alias storici e percorsi relativi. Dopo la scrittura il profilo viene
    /// ricaricato e confrontato con quello importato; in caso di errore la
    /// nuova copia viene rimossa.
    ///
    /// # Errors
    ///
    /// Restituisce `ErrorCode::Configuration` se la destinazione non è
    /// assoluta, cambia la base dei percorsi, esiste già o la copia non supera
    /// la riapertura e il confronto.
    pub fn export_copy(&self, destination: impl AsRef<Path>) -> Result<PathBuf, OperationError> {
        let requested_destination = destination.as_ref();
        trace_config_call!(
            "config::AccountsProfile::export_copy",
            [],
            paths ["destination" => requested_destination, "source_path" => &self.source_path, "base_directory" => &self.base_directory],
            result_paths trace_path_result,
            || {
        if !requested_destination.is_absolute() {
            return Err(configuration_error(
                "il percorso di esportazione del profilo deve essere assoluto".to_owned(),
                profile_message(
                    "config.profile.export.path_must_be_absolute",
                    "il percorso di esportazione del profilo deve essere assoluto",
                    "le chemin d’exportation du profil doit être absolu",
                ),
            ));
        }

        let destination = absolute_non_strict(requested_destination)?;
        if destination == self.source_path {
            return Err(configuration_error(
                "il profilo esportato deve avere un percorso distinto dall'originale".to_owned(),
                profile_message(
                    "config.profile.export.path_must_differ",
                    "il profilo esportato deve avere un percorso distinto dall'originale",
                    "le profil exporté doit avoir un chemin distinct de l’original",
                ),
            ));
        }
        let destination_base = path_base(&destination)?;
        if destination_base != self.base_directory {
            let base_directory = self.base_directory.display().to_string();
            return Err(configuration_error(format!(
                "la destinazione deve mantenere la base del profilo: {base_directory}"
            ), profile_message(
                "config.profile.export.base_mismatch",
                "la destinazione deve mantenere la base del profilo: {base_directory}",
                "la destination doit conserver le répertoire de base du profil : {base_directory}",
            ).with_argument("base_directory", base_directory)));
        }

        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination)
            .map_err(|cause| {
                let path = destination.display().to_string();
                let cause = cause.to_string();
                configuration_error(format!(
                    "impossibile creare il profilo esportato {path}: {cause}"
                ), profile_message(
                    "config.profile.export.create_failed",
                    "impossibile creare il profilo esportato {path}: {cause}",
                    "impossible de créer le profil exporté {path} : {cause}",
                ).with_argument("path", path).with_argument("cause", cause))
            })?;
        let write_result = output
            .write_all(self.source_contents.as_bytes())
            .and_then(|()| output.sync_all());
        drop(output);

        let result = write_result
            .map_err(|cause| {
                let path = destination.display().to_string();
                let cause = cause.to_string();
                configuration_error(format!(
                    "impossibile scrivere il profilo esportato {path}: {cause}"
                ), profile_message(
                    "config.profile.export.write_failed",
                    "impossibile scrivere il profilo esportato {path}: {cause}",
                    "impossible d’écrire le profil exporté {path} : {cause}",
                ).with_argument("path", path).with_argument("cause", cause))
            })
            .and_then(|()| verify_export(&self.accounts, &self.source_contents, &destination));

        if result.is_err() {
            let _ = fs::remove_file(&destination);
        }
        result.map(|()| destination)
            }
        )
    }
}

fn verify_export(
    expected: &AccountsConfig,
    expected_contents: &str,
    destination: &Path,
) -> Result<(), OperationError> {
    trace_config_call!(
        "config::verify_export",
        ["expected" => expected, "expected_contents" => &expected_contents],
        paths ["destination" => destination],
        result_trace trace_operation_result,
        || {
    let actual_contents = fs::read_to_string(destination).map_err(|cause| {
        let path = destination.display().to_string();
        let cause = cause.to_string();
        configuration_error(format!(
            "impossibile verificare il profilo esportato {path}: {cause}"
        ), profile_message(
            "config.profile.export.verify_read_failed",
            "impossibile verificare il profilo esportato {path}: {cause}",
            "impossible de relire le profil exporté {path} pour le vérifier : {cause}",
        ).with_argument("path", path).with_argument("cause", cause))
    })?;
    if actual_contents != expected_contents {
        let path = destination.display().to_string();
        return Err(configuration_error(format!(
            "il contenuto del profilo esportato differisce dall'originale: {path}"
        ), profile_message(
            "config.profile.export.contents_differ",
            "il contenuto del profilo esportato differisce dall'originale: {path}",
            "le contenu du profil exporté diffère de l’original : {path}",
        ).with_argument("path", path)));
    }
    let mut actual = load_accounts(destination)?;
    actual.path.clone_from(&expected.path);
    if actual != *expected {
        let path = destination.display().to_string();
        return Err(configuration_error(format!(
            "il profilo esportato non corrisponde all'originale: {path}"
        ), profile_message(
            "config.profile.export.accounts_differ",
            "il profilo esportato non corrisponde all'originale: {path}",
            "le profil exporté ne correspond pas à l’original : {path}",
        ).with_argument("path", path)));
    }
    Ok(())
        }
    )
}

fn configuration_error(message: String, localized: LocalizedMessage) -> OperationError {
    trace_config_call!("config::configuration_error", ["message" => &message], || {
        OperationError::new(ErrorCode::Configuration, message).with_localized_message(localized)
    })
}

fn profile_message(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
) -> LocalizedMessage {
    LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french)
}

fn trace_profile(result: &Result<AccountsProfile, OperationError>) -> crate::logging::TraceValue {
    let trace = trace_current(Component::Core, "config::trace_profile", || match result {
        Ok(profile) => vec![
            TraceField::new("state", TraceValue::Data(serde_json::json!("success"))),
            TraceField::new("accounts", super::trace::trace_debug(profile.accounts())),
            TraceField::new(
                "source_contents",
                crate::logging::trace_sensitive_text(&profile.source_contents),
            ),
            TraceField::new("source_path", TraceValue::path(&profile.source_path)),
            TraceField::new("base_directory", TraceValue::path(&profile.base_directory)),
            TraceField::new(
                "native_paths",
                super::trace::trace_accounts_paths(profile.accounts()),
            ),
        ],
        Err(error) => vec![
            TraceField::new("state", TraceValue::Data(serde_json::json!("error"))),
            TraceField::new(
                "error_code",
                TraceValue::Data(serde_json::json!(error.code().as_str())),
            ),
            TraceField::new("message", error.trace_message_projection()),
        ],
    });

    let value = match result {
        Ok(profile) => serde_json::json!({
            "format":"rust_debug_redacted",
            "accounts":super::trace::trace_debug(profile.accounts()).to_json(),
            "source_contents":crate::logging::trace_sensitive_text(&profile.source_contents).to_json(),
            "native_paths":trace_profile_result_paths(result).to_json(),
        }),
        Err(error) => serde_json::json!({
            "state":"error",
            "code":error.code().as_str(),
            "message":error.trace_message_projection().to_json(),
        }),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(crate::logging::TraceValue::Data(value.clone()));
    }
    crate::logging::TraceValue::Data(value)
}

#[cfg(test)]
mod tests;
