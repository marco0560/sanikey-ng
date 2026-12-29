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
        .with_template(OperationLocale::ENGLISH, match id {
            "config.profile.import.path_must_be_absolute" => "The account profile import path must be absolute",
            "config.profile.import.resolve_failed" => "Could not locate the account profile {path}: {cause}",
            "config.profile.import.not_a_file" => "The account profile is not a file: {path}",
            "config.profile.import.read_failed" => "Could not read the account profile {path}: {cause}",
            "config.profile.export.path_must_be_absolute" => "The profile export path must be absolute",
            "config.profile.export.path_must_differ" => "The exported profile must use a different path from the original",
            "config.profile.export.base_mismatch" => "The destination must retain the profile base directory: {base_directory}",
            "config.profile.export.create_failed" => "Could not create the exported profile {path}: {cause}",
            "config.profile.export.write_failed" => "Could not write the exported profile {path}: {cause}",
            "config.profile.export.verify_read_failed" => "Could not read back the exported profile {path} for verification: {cause}",
            "config.profile.export.contents_differ" => "The exported profile contents differ from the original: {path}",
            "config.profile.export.accounts_differ" => "The exported profile does not match the original: {path}",
            _ => unreachable!("profile message ID is covered"),
        })
        .with_template(OperationLocale::GERMAN, match id {
            "config.profile.import.path_must_be_absolute" => "Der Importpfad des Kontoprofils muss absolut sein",
            "config.profile.import.resolve_failed" => "Das Kontoprofil {path} konnte nicht gefunden werden: {cause}",
            "config.profile.import.not_a_file" => "Das Kontoprofil ist keine Datei: {path}",
            "config.profile.import.read_failed" => "Das Kontoprofil {path} konnte nicht gelesen werden: {cause}",
            "config.profile.export.path_must_be_absolute" => "Der Exportpfad des Profils muss absolut sein",
            "config.profile.export.path_must_differ" => "Das exportierte Profil muss einen anderen Pfad als das Original haben",
            "config.profile.export.base_mismatch" => "Das Ziel muss das Profilbasisverzeichnis beibehalten: {base_directory}",
            "config.profile.export.create_failed" => "Das exportierte Profil {path} konnte nicht erstellt werden: {cause}",
            "config.profile.export.write_failed" => "Das exportierte Profil {path} konnte nicht geschrieben werden: {cause}",
            "config.profile.export.verify_read_failed" => "Das exportierte Profil {path} konnte zur Prüfung nicht erneut gelesen werden: {cause}",
            "config.profile.export.contents_differ" => "Der Inhalt des exportierten Profils unterscheidet sich vom Original: {path}",
            "config.profile.export.accounts_differ" => "Das exportierte Profil stimmt nicht mit dem Original überein: {path}",
            _ => unreachable!("profile message ID is covered"),
        })
        .with_template(OperationLocale::SPANISH, match id {
            "config.profile.import.path_must_be_absolute" => "La ruta de importación del perfil de cuenta debe ser absoluta",
            "config.profile.import.resolve_failed" => "No se pudo localizar el perfil de cuenta {path}: {cause}",
            "config.profile.import.not_a_file" => "El perfil de cuenta no es un archivo: {path}",
            "config.profile.import.read_failed" => "No se pudo leer el perfil de cuenta {path}: {cause}",
            "config.profile.export.path_must_be_absolute" => "La ruta de exportación del perfil debe ser absoluta",
            "config.profile.export.path_must_differ" => "El perfil exportado debe usar una ruta distinta de la original",
            "config.profile.export.base_mismatch" => "El destino debe conservar la carpeta base del perfil: {base_directory}",
            "config.profile.export.create_failed" => "No se pudo crear el perfil exportado {path}: {cause}",
            "config.profile.export.write_failed" => "No se pudo escribir el perfil exportado {path}: {cause}",
            "config.profile.export.verify_read_failed" => "No se pudo volver a leer el perfil exportado {path} para verificarlo: {cause}",
            "config.profile.export.contents_differ" => "El contenido del perfil exportado difiere del original: {path}",
            "config.profile.export.accounts_differ" => "El perfil exportado no coincide con el original: {path}",
            _ => unreachable!("profile message ID is covered"),
        })
        .with_template(OperationLocale::CHINESE, match id {
            "config.profile.import.path_must_be_absolute" => "账户配置导入路径必须是绝对路径",
            "config.profile.import.resolve_failed" => "无法定位账户配置 {path}：{cause}",
            "config.profile.import.not_a_file" => "账户配置不是文件：{path}",
            "config.profile.import.read_failed" => "无法读取账户配置 {path}：{cause}",
            "config.profile.export.path_must_be_absolute" => "配置导出路径必须是绝对路径",
            "config.profile.export.path_must_differ" => "导出的配置必须使用与原配置不同的路径",
            "config.profile.export.base_mismatch" => "目标路径必须保留配置的基础目录：{base_directory}",
            "config.profile.export.create_failed" => "无法创建导出的配置 {path}：{cause}",
            "config.profile.export.write_failed" => "无法写入导出的配置 {path}：{cause}",
            "config.profile.export.verify_read_failed" => "无法重新读取导出的配置 {path} 以进行验证：{cause}",
            "config.profile.export.contents_differ" => "导出配置的内容与原配置不同：{path}",
            "config.profile.export.accounts_differ" => "导出的配置与原配置不一致：{path}",
            _ => unreachable!("profile message ID is covered"),
        })
        .with_template(OperationLocale::ARABIC, match id {
            "config.profile.import.path_must_be_absolute" => "يجب أن يكون مسار استيراد ملف الحساب مطلقًا",
            "config.profile.import.resolve_failed" => "تعذّر العثور على ملف الحساب {path}: {cause}",
            "config.profile.import.not_a_file" => "ملف الحساب ليس ملفًا عاديًا: {path}",
            "config.profile.import.read_failed" => "تعذّرت قراءة ملف الحساب {path}: {cause}",
            "config.profile.export.path_must_be_absolute" => "يجب أن يكون مسار تصدير الملف مطلقًا",
            "config.profile.export.path_must_differ" => "يجب أن يستخدم الملف المُصدّر مسارًا مختلفًا عن الأصل",
            "config.profile.export.base_mismatch" => "يجب أن يحتفظ الوجهة بمجلد أساس الملف: {base_directory}",
            "config.profile.export.create_failed" => "تعذّر إنشاء الملف المُصدّر {path}: {cause}",
            "config.profile.export.write_failed" => "تعذّرت كتابة الملف المُصدّر {path}: {cause}",
            "config.profile.export.verify_read_failed" => "تعذّرت إعادة قراءة الملف المُصدّر {path} للتحقق: {cause}",
            "config.profile.export.contents_differ" => "يختلف محتوى الملف المُصدّر عن الأصل: {path}",
            "config.profile.export.accounts_differ" => "لا يطابق الملف المُصدّر الملف الأصلي: {path}",
            _ => unreachable!("profile message ID is covered"),
        })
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
