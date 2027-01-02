//! Comandi CLI per le build locali SaniKey.

#![forbid(unsafe_code)]

mod commands;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sanikey_core::build::{BuildMode, BuildOptions, PatientBuildResult, build_all, build_patient};
use sanikey_core::config::{AccountsConfig, PersonConfig, default_accounts_path, load_accounts};
use sanikey_core::logging::{
    Activity, Component, FailureCategory, Level, Outcome, Session, TraceField, TraceOmission,
    TraceValue, redact_secret_assignments, trace_current,
};
use sanikey_core::metadata::{
    DocumentRecord, MedicationLeaflet, MedicationLeafletExclusion, load_curated_metadata,
};
use sanikey_core::operation::{OperationError, OperationOutcome};
use sanikey_core::privacy::validate_runtime_privacy;
use sanikey_core::{
    aifa::{
        confirm_aifa_candidate, lookup_aifa_candidate_search, medication_fingerprint,
        probe_leaflet_documents, write_confirmed_references,
    },
    containers::stage_container_documents,
    dicom::catalog_dicom_studies,
    frontend::build_frontend,
    integrity::{check_source_snapshots, write_source_snapshot},
    inventory::{
        excluded_source_files, find_duplicate_documents, scan_document_inventory, scan_documents,
    },
    metadata::prepare_people_metadata,
    observation_imports::import_observations,
    usb_image::{assemble_usb_image, validate_usb_image},
};
use sanikey_core::{project_info, version};

const HELP: &str = "Uso: sanikey [opzioni-log] [--version] [comando] [opzioni]\n\nComandi disponibili:\n  info                         Mostra le informazioni essenziali del progetto\n  validate-config [config]     Valida configurazione, metadati e privacy\n  list-patients [config]       Elenca i pazienti configurati\n  scan-documents [config]      Scansiona i documenti sorgente\n  document-integrity           Crea o verifica snapshot di integrità\n  process-dicom [config]       Cataloga supporti e studi DICOM\n  import-observations [config] Importa le misurazioni dichiarate\n  resolve-medication-leaflets  Cerca e conferma riferimenti AIFA\n  build-web [config]           Genera il frontend statico\n  build-patient <persona>      Costruisce gli artefatti locali di una persona\n  build-all [config.toml]      Costruisce gli artefatti locali di tutte le persone abilitate\n  update-archive [config]      Aggiorna incrementalmente l'archivio\n  export-usb <target>          Assembla l'immagine dai build esistenti\n  deploy-usb <target>          Aggiorna i build e assembla l'immagine USB\n  validate-usb <target>        Verifica manifest e checksum dell'immagine USB\n\nOpzioni log per il solo processo, disattivate per default:\n  --log-level <livello>        events, diagnostic o trace\n  --log-dir <directory>        Directory log (default: directory locale SaniKey-ng)\n  --confirm-sensitive-logging  Consenso esplicito richiesto per diagnostic e trace\n\nDiagnostic e trace possono includere dati sanitari o privati. La traccia delle\nchiamate e dei dati è parziale; gli elementi non strumentati non vengono registrati.\n\nOpzioni build:\n  -c, --config <file>          File account per build-patient\n  -m, --mode <modalita>        full, incremental (default) o validation\n  -O, --force-pdf-ocr          Forza una nuova estrazione OCR dei PDF\n  -q, --no-progress            Sopprime la nota sull'avanzamento non disponibile\n  -r, --repo-root <directory>  Root per controlli privacy (default: directory corrente)\n\nQuesta versione non riceve eventi di avanzamento dettagliato dal core; senza -q\nlo segnala su stderr prima della build.\n";

const EXTRA_COMMAND_HELP: &str = "\nAltri comandi:\n  extract-text [config]        Estrae testo dai documenti supportati\n  discover-parameters         Genera proposte deterministiche di parametri\n  build-parameter-slices      Applica le regole curate ai testi in cache\n  build-database [config]     Costruisce il database SQLite di archivio\n  generate-exports [config]   Genera export JSON statici\n";

const BUILD_PATIENT_HELP: &str = "Uso: sanikey build-patient <persona> [-c|--config <file>] [-m|--mode full|incremental|validation] [-O|--force-pdf-ocr] [-q|--no-progress] [-r|--repo-root <directory>]\n\nEsegue la pipeline di build locale per una sola persona abilitata.\n";

const BUILD_ALL_HELP: &str = "Uso: sanikey build-all [config.toml] [-m|--mode full|incremental|validation] [-O|--force-pdf-ocr] [-q|--no-progress] [-r|--repo-root <directory>]\n\nEsegue la pipeline di build locale per tutte le persone abilitate.\n";

thread_local! {
    static CLI_REDACTION: RefCell<Option<CliRedactionClassification>> = const { RefCell::new(None) };
}

#[derive(Clone, Default)]
struct CliRedactionClassification {
    secret_values: Vec<String>,
    secret_options: Vec<String>,
    classified_options: Vec<String>,
    classified_assignments: Vec<String>,
    redacted_arguments: std::collections::HashMap<String, String>,
}

struct CliRedactionContext(Option<CliRedactionClassification>);

/// Installs the current command's classified secrets for nested trace redaction.
impl CliRedactionContext {
    #[cfg(test)]
    fn enter(args: &[String]) -> Self {
        Self::enter_classification(classify_cli_secrets(args))
    }

    fn enter_classification(classification: CliRedactionClassification) -> Self {
        let summary = serde_json::json!({
            "secret_value_count": classification.secret_values.len(),
            "secret_option_count": classification.secret_options.len(),
            "classified_option_count": classification.classified_options.len(),
            "classified_assignment_count": classification.classified_assignments.len(),
        });
        trace_cli_call(
            "cli::CliRedactionContext::enter_classification",
            || vec![TraceField::new("classification", TraceValue::data(summary))],
            || {
                let previous = CLI_REDACTION.with(|current| current.replace(Some(classification)));
                Self(previous)
            },
            |context| TraceValue::data(context.0.is_some()),
        )
    }
}

/// Restores the previous redaction context when the command exits or unwinds.
impl Drop for CliRedactionContext {
    fn drop(&mut self) {
        let had_previous = self.0.is_some();
        trace_cli_call(
            "cli::CliRedactionContext::drop",
            || {
                vec![TraceField::new(
                    "had_previous_context",
                    TraceValue::data(had_previous),
                )]
            },
            || {
                CLI_REDACTION.with(|current| {
                    current.replace(self.0.take());
                });
            },
            |_| TraceValue::data("restored"),
        );
    }
}

struct CommandResult {
    stdout: String,
    stderr: String,
    status: u8,
    trace_error_projection: Option<TraceValue>,
    trace_stdout_projection: Option<TraceValue>,
}

/// Formats the operator-facing result without the Trace-only sidecar.
impl std::fmt::Debug for CommandResult {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        trace_cli_call(
            "cli::CommandResult::Debug::fmt",
            || {
                vec![
                    TraceField::new("stdout", trace_text(&self.stdout)),
                    TraceField::new("stderr", trace_text(&self.stderr)),
                    TraceField::new("status", TraceValue::data(u64::from(self.status))),
                ]
            },
            || {
                formatter
                    .debug_struct("CommandResult")
                    .field("stdout", &self.stdout)
                    .field("stderr", &self.stderr)
                    .field("status", &self.status)
                    .finish()
            },
            |result| TraceValue::data(result.is_ok()),
        )
    }
}

/// Compares the operator-facing output and status independently of Trace metadata.
impl PartialEq for CommandResult {
    fn eq(&self, other: &Self) -> bool {
        trace_cli_call(
            "cli::CommandResult::eq",
            || {
                vec![
                    TraceField::new("left", command_result_trace(self, &[])),
                    TraceField::new("right", command_result_trace(other, &[])),
                ]
            },
            || {
                self.stdout == other.stdout
                    && self.stderr == other.stderr
                    && self.status == other.status
            },
            |equal| TraceValue::data(*equal),
        )
    }
}

/// Completes equality for operator-facing command results.
impl Eq for CommandResult {}

/// Costruisce le risposte testuali e lo status del comando CLI.
impl CommandResult {
    fn success(stdout: String, stderr: String) -> Self {
        let stdout_len = stdout.len() as u64;
        let stderr_len = stderr.len() as u64;
        trace_cli_call(
            "cli::CommandResult::success",
            || {
                vec![
                    TraceField::new("stdout_bytes", TraceValue::data(stdout_len)),
                    TraceField::new("stderr_bytes", TraceValue::data(stderr_len)),
                ]
            },
            || Self {
                stdout,
                stderr,
                status: 0,
                trace_error_projection: None,
                trace_stdout_projection: None,
            },
            |result| TraceValue::data(u64::from(result.status)),
        )
    }

    fn usage_error(message: impl AsRef<str>) -> Self {
        trace_cli_call(
            "cli::CommandResult::usage_error",
            || {
                vec![TraceField::new(
                    "message",
                    TraceValue::data(trace_cli_text(message.as_ref())),
                )]
            },
            || Self {
                stdout: String::new(),
                stderr: format!("sanikey: errore: {}\n", message.as_ref()),
                status: 2,
                trace_error_projection: None,
                trace_stdout_projection: None,
            },
            |result| TraceValue::data(u64::from(result.status)),
        )
    }

    fn operation_error(message: impl CommandOperationError) -> Self {
        let text = message.message().to_owned();
        let trace_error_projection = message.trace_projection();
        trace_cli_call(
            "cli::CommandResult::operation_error",
            || {
                vec![TraceField::new(
                    "message",
                    trace_error_projection.as_ref().map_or_else(
                        || TraceValue::data(trace_cli_text(&text)),
                        TraceValue::clone,
                    ),
                )]
            },
            || Self {
                stdout: format!("ERRORE: {text}\n"),
                stderr: String::new(),
                status: 1,
                trace_error_projection: trace_error_projection.clone(),
                trace_stdout_projection: None,
            },
            |result| {
                if result.trace_error_projection.is_none() {
                    return TraceValue::data(u64::from(result.status));
                }
                let mut fields = vec![TraceField::new(
                    "status",
                    TraceValue::data(u64::from(result.status)),
                )];
                if let Some(projection) = &result.trace_error_projection {
                    fields.push(TraceField::new("operation_error", projection.clone()));
                }
                TraceValue::record(&fields)
            },
        )
    }
}

/// Supplies a displayed error and, when available, its classified Trace projection.
trait CommandOperationError {
    fn message(&self) -> &str;

    fn trace_projection(&self) -> Option<TraceValue> {
        trace_cli_call(
            "cli::CommandOperationError::trace_projection",
            || {
                vec![TraceField::new(
                    "self",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                )]
            },
            || None,
            |_| TraceValue::Omitted(TraceOmission::UnsupportedType),
        )
    }
}

/// Preserves the classified projection of an owned operation error.
impl CommandOperationError for OperationError {
    fn message(&self) -> &str {
        trace_cli_call(
            "cli::OperationError::message",
            || vec![TraceField::new("message", self.trace_message_projection())],
            || OperationError::message(self),
            |_| self.trace_message_projection(),
        )
    }

    fn trace_projection(&self) -> Option<TraceValue> {
        trace_cli_call(
            "cli::OperationError::trace_projection",
            || vec![TraceField::new("message", self.trace_message_projection())],
            || Some(self.trace_message_projection()),
            |value| {
                value
                    .clone()
                    .unwrap_or(TraceValue::Omitted(TraceOmission::UnsupportedType))
            },
        )
    }
}

/// Preserves the classified projection of a borrowed operation error.
impl CommandOperationError for &OperationError {
    fn message(&self) -> &str {
        trace_cli_call(
            "cli::BorrowedOperationError::message",
            || vec![TraceField::new("message", self.trace_message_projection())],
            || OperationError::message(self),
            |_| self.trace_message_projection(),
        )
    }

    fn trace_projection(&self) -> Option<TraceValue> {
        trace_cli_call(
            "cli::BorrowedOperationError::trace_projection",
            || vec![TraceField::new("message", self.trace_message_projection())],
            || Some(self.trace_message_projection()),
            |value| {
                value
                    .clone()
                    .unwrap_or(TraceValue::Omitted(TraceOmission::UnsupportedType))
            },
        )
    }
}

/// Uses ordinary text when no classified projection is available.
impl CommandOperationError for String {
    fn message(&self) -> &str {
        trace_cli_call(
            "cli::String::message",
            || vec![TraceField::new("message", trace_text(self))],
            || self.as_str(),
            |value| trace_text(value),
        )
    }
}

/// Uses borrowed text when no classified projection is available.
impl CommandOperationError for &str {
    fn message(&self) -> &str {
        trace_cli_call(
            "cli::BorrowedStr::message",
            || vec![TraceField::new("message", trace_text(self))],
            || *self,
            |value| trace_text(value),
        )
    }
}

/// Uses a borrowed string when no classified projection is available.
impl CommandOperationError for &String {
    fn message(&self) -> &str {
        trace_cli_call(
            "cli::BorrowedString::message",
            || vec![TraceField::new("message", trace_text(self))],
            || self.as_str(),
            |value| trace_text(value),
        )
    }
}

fn command_result_trace(result: &CommandResult, args: &[String]) -> TraceValue {
    trace_cli_call(
        "cli::command_result_trace",
        || {
            vec![
                TraceField::new("result", TraceValue::data("CommandResult")),
                TraceField::new("args", TraceValue::data(redact_cli_arguments(args))),
            ]
        },
        || {
            let stdout = result.trace_stdout_projection.clone().unwrap_or_else(|| {
                match &result.trace_error_projection {
                    Some(projection) => match safe_error_message_from_projection(projection) {
                        Ok(Some(message)) => {
                            TraceValue::data(redact_cli_text(&format!("ERRORE: {message}\n"), args))
                        }
                        Ok(None) => TraceValue::Secret,
                        Err(()) => TraceValue::Omitted(TraceOmission::UnsupportedType),
                    },
                    None => TraceValue::data(redact_cli_text(&result.stdout, args)),
                }
            });
            let mut fields = vec![
                TraceField::new("stdout", stdout),
                TraceField::new(
                    "stderr",
                    TraceValue::data(redact_cli_text(&result.stderr, args)),
                ),
                TraceField::new("status", TraceValue::data(u64::from(result.status))),
            ];
            if let Some(projection) = &result.trace_error_projection {
                fields.push(TraceField::new("operation_error", projection.clone()));
            }
            TraceValue::record(&fields)
        },
        Clone::clone,
    )
}

fn safe_error_message_from_projection(projection: &TraceValue) -> Result<Option<String>, ()> {
    trace_cli_call(
        "cli::safe_error_message_from_projection",
        || vec![TraceField::new("projection", projection.clone())],
        || match projection {
            TraceValue::Secret => Ok(None),
            TraceValue::Omitted(_) => Err(()),
            TraceValue::Data(value) => {
                if let Some(parts) = value["parts"].as_array() {
                    let mut message = String::new();
                    for part in parts {
                        match part["kind"].as_str() {
                            Some("secret_omitted") => message.push_str("[secret_omitted]"),
                            Some("data") => {
                                let value = &part["value"];
                                let text = if value["format"]
                                    == "text_redacted_known_secret_assignments"
                                {
                                    value["value"].as_str()
                                } else {
                                    value.as_str()
                                }
                                .ok_or(())?;
                                message.push_str(text);
                            }
                            _ => return Err(()),
                        }
                    }
                    Ok(Some(message))
                } else if value["format"] == "text_redacted_known_secret_assignments" {
                    Ok(Some(value["value"].as_str().ok_or(())?.to_owned()))
                } else if let Some(text) = value.as_str() {
                    Ok(Some(text.to_owned()))
                } else {
                    Err(())
                }
            }
        },
        |result| match result {
            Ok(Some(message)) => trace_text(message),
            Ok(None) => TraceValue::Secret,
            Err(()) => TraceValue::Omitted(TraceOmission::UnsupportedType),
        },
    )
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct BuildArguments {
    mode: BuildMode,
    force_pdf_ocr: bool,
    no_progress: bool,
    repo_root: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct LogArguments {
    level: Option<Level>,
    directory: Option<PathBuf>,
    confirmed_sensitive: bool,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Nel processo reale la sessione viene creata più avanti: senza un contesto
    // attivo questa span resta assente, quindi il bootstrap non viene simulato.
    trace_cli_call(
        "cli::main",
        || {
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("arguments", TraceValue::Secret),
            ]
        },
        || {
            let result = execute_with_progress_notice(&args, |notice| eprint!("{notice}"));
            print!("{}", result.stdout);
            eprint!("{}", result.stderr);
            result.status
        },
        |status| TraceValue::data(u64::from(*status)),
    )
    .into()
}

#[cfg(test)]
fn execute(args: &[String]) -> CommandResult {
    let mut progress_messages = String::new();
    let mut result =
        execute_with_progress_notice(args, |notice| progress_messages.push_str(notice));
    progress_messages.push_str(&result.stderr);
    result.stderr = progress_messages;
    result
}

fn execute_with_progress_notice(
    args: &[String],
    mut report_progress_notice: impl FnMut(&str),
) -> CommandResult {
    trace_cli_call(
        "cli::execute_with_progress_notice",
        || {
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("arguments", TraceValue::Secret),
                TraceField::new(
                    "report_progress_notice",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            // Il parsing delle opzioni log e l'apertura della sessione sono bootstrap:
            // nessun contesto Session è attivo finché Session non è stata creata.
            let (log_args, command_args) = match parse_log_arguments(args) {
                Ok(parsed) => parsed,
                Err(error) => return CommandResult::usage_error(error),
            };
            let Some(level) = log_args.level else {
                return execute_command(command_args, &mut report_progress_notice);
            };

            let directory = match log_args.directory {
                Some(directory) => Ok(directory),
                None => sanikey_core::logging::default_log_directory(),
            };
            let directory = match directory {
                Ok(directory) => directory,
                Err(error) => {
                    let mut result = execute_command(command_args, &mut report_progress_notice);
                    result.stderr.push_str(&format!(
                        "sanikey: registrazione non avviata; log incompleto: {error}\n"
                    ));
                    return result;
                }
            };
            let (session, path) =
                match Session::create_in_directory_with_level(&directory, Component::Cli, level) {
                    Ok(created) => created,
                    Err(error) => {
                        let mut result = execute_command(command_args, &mut report_progress_notice);
                        result.stderr.push_str(&format!(
                            "sanikey: registrazione non avviata; log incompleto: {error}\n"
                        ));
                        return result;
                    }
                };
            let activity = match command_args.first().map(String::as_str) {
                Some("info") => Activity::CliInfo,
                Some("build-patient") => Activity::CliBuildPatient,
                Some("build-all") => Activity::CliBuildAll,
                Some("--version" | "-V") => Activity::CliVersion,
                Some("--help" | "-h") | None => Activity::CliHelp,
                _ => Activity::Command,
            };
            let operation = session.start_operation(Component::Cli, activity);
            let mut result =
                match &operation {
                    Ok(operation) => operation
                        .scoped(|| execute_command(command_args, &mut report_progress_notice)),
                    Err(_) => session
                        .scoped(|| execute_command(command_args, &mut report_progress_notice)),
                };
            match operation {
                Ok(operation) => {
                    let outcome = match result.status {
                        0 => Outcome::Succeeded,
                        2 => Outcome::FailedWith(FailureCategory::Usage),
                        _ => Outcome::FailedWith(FailureCategory::Other),
                    };
                    if let Err(error) = operation.finish(outcome) {
                        result.stderr.push_str(&format!(
                            "sanikey: errore di scrittura del log; log incompleto: {error}\n"
                        ));
                    }
                }
                Err(error) => result.stderr.push_str(&format!(
                    "sanikey: errore di scrittura del log; log incompleto: {error}\n"
                )),
            }
            if let Err(error) = session.finish(Component::Cli) {
                result.stderr.push_str(&format!(
                    "sanikey: errore di scrittura del log; log incompleto: {error}\n"
                ));
            }
            if session.has_failed() && !result.stderr.contains("log incompleto") {
                result
                    .stderr
                    .push_str("sanikey: registrazione interrotta; log incompleto\n");
            }
            result
                .stderr
                .push_str(&format!("sanikey: log sessione: {}\n", path.display()));
            #[cfg(not(unix))]
    result.stderr.push_str(
        "sanikey: i permessi del log dipendono dalle ACL ereditate; verificarli prima della condivisione.\n",
    );
            result
        },
        |result| {
            TraceValue::data(serde_json::json!({
                "status": result.status,
            }))
        },
    )
}

fn execute_command(
    args: &[String],
    report_progress_notice: &mut impl FnMut(&str),
) -> CommandResult {
    let mut classified_arguments = None;
    let trace = trace_current(Component::Cli, "cli::execute_command", || {
        let (redacted_args, classification) = classify_cli_arguments(args);
        classified_arguments = Some(classification);
        vec![
            TraceField::new("args", TraceValue::data(redacted_args)),
            TraceField::new(
                "report_progress_notice",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ]
    });
    let _redaction_context = trace.as_ref().map(|_| {
        CliRedactionContext::enter_classification(classified_arguments.unwrap_or_default())
    });
    let result = match args {
        [] => CommandResult::success(format!("{HELP}{EXTRA_COMMAND_HELP}"), String::new()),
        [flag] if flag == "--help" || flag == "-h" => {
            CommandResult::success(format!("{HELP}{EXTRA_COMMAND_HELP}"), String::new())
        }
        [flag] if flag == "--version" || flag == "-V" => {
            CommandResult::success(format!("sanikey {}\n", version()), String::new())
        }
        [command] if command == "info" => match project_info().outcome {
            OperationOutcome::Succeeded(output) => CommandResult::success(output, String::new()),
            OperationOutcome::Failed(error) => CommandResult::operation_error(error),
            OperationOutcome::Cancelled => CommandResult::operation_error("operazione annullata"),
        },
        [command, ..] if command == "build-patient" && has_help_flag(&args[1..]) => {
            CommandResult::success(BUILD_PATIENT_HELP.to_owned(), String::new())
        }
        [command, ..] if command == "build-all" && has_help_flag(&args[1..]) => {
            CommandResult::success(BUILD_ALL_HELP.to_owned(), String::new())
        }
        [command, ..] if command == "build-patient" => {
            execute_build_patient(&args[1..], report_progress_notice)
        }
        [command, ..] if command == "build-all" => {
            execute_build_all(&args[1..], report_progress_notice)
        }
        [command, ..] if command == "validate-config" => {
            commands::execute_validate_config(&args[1..])
        }
        [command, ..] if command == "list-patients" => commands::execute_list_patients(&args[1..]),
        [command, ..] if command == "scan-documents" => {
            commands::execute_scan_documents(&args[1..])
        }
        [command, ..] if command == "process-dicom" => commands::execute_process_dicom(&args[1..]),
        [command, ..] if command == "extract-text" => commands::execute_extract_text(&args[1..]),
        [command, ..] if command == "discover-parameters" => {
            commands::execute_discover_parameters(&args[1..])
        }
        [command, ..] if command == "build-parameter-slices" => {
            commands::execute_build_parameter_slices(&args[1..])
        }
        [command, ..] if command == "build-database" => {
            commands::execute_build_database(&args[1..])
        }
        [command, ..] if command == "generate-exports" => {
            commands::execute_generate_exports(&args[1..])
        }
        [command, ..] if command == "document-integrity" => {
            commands::execute_document_integrity(&args[1..])
        }
        [command, ..] if command == "import-observations" => {
            commands::execute_import_observations(&args[1..])
        }
        [command, ..] if command == "resolve-medication-leaflets" => {
            commands::execute_resolve_medication_leaflets(&args[1..])
        }
        [command, ..] if command == "build-web" => commands::execute_build_web(&args[1..]),
        [command, ..] if command == "update-archive" => {
            commands::execute_update_archive(&args[1..], report_progress_notice)
        }
        [command, ..] if command == "export-usb" => commands::execute_export_usb(&args[1..]),
        [command, ..] if command == "deploy-usb" => {
            commands::execute_deploy_usb(&args[1..], report_progress_notice)
        }
        [command, ..] if command == "validate-usb" => commands::execute_validate_usb(&args[1..]),
        [command, ..] if command == "info" => {
            CommandResult::usage_error("il comando info non accetta argomenti")
        }
        [command, ..] => CommandResult::usage_error(format!("comando non supportato: {command}")),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(command_result_trace(&result, args));
    }
    result
}

fn trace_cli_call<T>(
    function: &'static str,
    arguments: impl FnOnce() -> Vec<TraceField>,
    action: impl FnOnce() -> T,
    result: impl FnOnce(&T) -> TraceValue,
) -> T {
    let wrapper_trace = trace_current(Component::Cli, "cli::trace_cli_call", || {
        vec![
            TraceField::new("function", TraceValue::data(function)),
            TraceField::new(
                "arguments",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "action",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "result_projector",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ]
    });
    let trace = trace_current(Component::Cli, function, arguments);
    let value = action();
    match (trace, wrapper_trace) {
        (Some(trace), Some(wrapper_trace)) => {
            let projected = result(&value);
            let _ = trace.finish(projected.clone());
            let _ = wrapper_trace.finish(projected);
        }
        (Some(trace), None) => {
            let _ = trace.finish(result(&value));
        }
        (None, Some(wrapper_trace)) => {
            let _ = wrapper_trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
        }
        (None, None) => {}
    }
    value
}

/// Redacts recognized secret assignments and option values from CLI arguments.
pub(crate) fn redact_cli_arguments(args: &[String]) -> Vec<String> {
    trace_cli_call(
        "cli::redact_cli_arguments",
        || vec![TraceField::new("args", TraceValue::Secret)],
        || {
            CLI_REDACTION.with(|current| {
                let mut active = current.borrow_mut();
                match active.as_mut() {
                    Some(classification) => {
                        classify_additional_cli_arguments(args, classification);
                        redact_cli_arguments_with_classification(args, classification)
                    }
                    None => {
                        let classification = classify_cli_secrets(args);
                        redact_cli_arguments_with_classification(args, &classification)
                    }
                }
            })
        },
        |redacted| {
            TraceValue::data(serde_json::json!({
                "argument_count": redacted.len(),
                "redacted_count": redacted.iter().filter(|item| item.as_str() == "[secret_omitted]").count(),
            }))
        },
    )
}

fn classify_cli_arguments(args: &[String]) -> (Vec<String>, CliRedactionClassification) {
    trace_cli_call(
        "cli::classify_cli_arguments",
        || vec![TraceField::new("args", TraceValue::Secret)],
        || {
            let classification = classify_cli_secrets(args);
            (
                redact_cli_arguments_with_classification(args, &classification),
                classification,
            )
        },
        |(redacted, classification)| {
            TraceValue::data(serde_json::json!({
                "argument_count": redacted.len(),
                "redacted_count": redacted.iter().filter(|item| item.as_str() == "[secret_omitted]").count(),
                "secret_value_count": classification.secret_values.len(),
                "secret_option_count": classification.secret_options.len(),
            }))
        },
    )
}

fn redact_cli_arguments_with_classification(
    args: &[String],
    classification: &CliRedactionClassification,
) -> Vec<String> {
    trace_cli_call(
        "cli::redact_cli_arguments_with_classification",
        || {
            vec![
                TraceField::new("args", TraceValue::Secret),
                TraceField::new("classification", TraceValue::Secret),
            ]
        },
        || {
            let mut redacted = Vec::with_capacity(args.len());
            let mut redact_next_value = false;
            for argument in args {
                if std::mem::take(&mut redact_next_value) {
                    redacted.push("[secret_omitted]".to_owned());
                    continue;
                }
                redact_next_value = classification
                    .secret_options
                    .iter()
                    .any(|option| option == argument);
                let preclassified = classification
                    .redacted_arguments
                    .get(argument)
                    .map_or(argument.as_str(), String::as_str);
                redacted.push(redact_known_cli_secrets(
                    preclassified,
                    &classification.secret_values,
                ));
            }
            redacted
        },
        |redacted| {
            TraceValue::data(serde_json::json!({
                "argument_count": redacted.len(),
                "redacted_count": redacted.iter().filter(|item| item.as_str() == "[secret_omitted]").count(),
            }))
        },
    )
}

/// Redacts secrets identified by the CLI arguments from a textual result.
pub(crate) fn redact_cli_text(text: &str, args: &[String]) -> String {
    trace_cli_call(
        "cli::redact_cli_text",
        || {
            vec![
                TraceField::new("text", TraceValue::Secret),
                TraceField::new("args", TraceValue::Secret),
            ]
        },
        || {
            CLI_REDACTION.with(|current| {
                let mut active = current.borrow_mut();
                match active.as_mut() {
                    Some(classification) => {
                        classify_additional_cli_arguments(args, classification);
                        redact_cli_text_with_secrets(text, &classification.secret_values)
                    }
                    None => {
                        let classification = classify_cli_secrets(args);
                        redact_cli_text_with_secrets(text, &classification.secret_values)
                    }
                }
            })
        },
        |redacted| {
            TraceValue::data(serde_json::json!({
                "bytes": redacted.len(),
                "contains_redaction_marker": redacted.contains("[secret_omitted]"),
            }))
        },
    )
}

fn classify_cli_secrets(args: &[String]) -> CliRedactionClassification {
    trace_cli_call(
        "cli::classify_cli_secrets",
        || vec![TraceField::new("args", TraceValue::Secret)],
        || {
            let mut classification = CliRedactionClassification::default();
            classify_additional_cli_arguments(args, &mut classification);
            classification
        },
        |classification| {
            TraceValue::data(serde_json::json!({
                "secret_value_count": classification.secret_values.len(),
                "secret_option_count": classification.secret_options.len(),
                "classified_option_count": classification.classified_options.len(),
                "classified_assignment_count": classification.classified_assignments.len(),
            }))
        },
    )
}

fn classify_additional_cli_arguments(
    args: &[String],
    classification: &mut CliRedactionClassification,
) {
    trace_cli_call(
        "cli::classify_additional_cli_arguments",
        || vec![TraceField::new("args", TraceValue::Secret)],
        || {
            let mut index = 0;
            while index < args.len() {
                let argument = &args[index];
                classification
                    .redacted_arguments
                    .entry(argument.clone())
                    .or_insert_with(|| redact_secret_assignments(argument));
                let is_option = !argument.contains(['=', ':']) && argument.starts_with('-');
                let known_option = is_option
                    && classification
                        .classified_options
                        .iter()
                        .any(|known| known == argument);
                let is_secret_option = if known_option {
                    classification
                        .secret_options
                        .iter()
                        .any(|option| option == argument)
                } else if is_option {
                    let probe = format!("{argument}=synthetic");
                    let is_secret = redact_secret_assignments(&probe).contains("[secret_omitted]");
                    classification.classified_options.push(argument.clone());
                    if is_secret {
                        classification.secret_options.push(argument.clone());
                    }
                    is_secret
                } else {
                    false
                };
                let secret = if is_secret_option {
                    let value = args.get(index + 1).map(String::as_str);
                    index += 2;
                    value
                } else {
                    index += 1;
                    if argument.contains(['=', ':'])
                        && !classification.classified_assignments.contains(argument)
                    {
                        classification.classified_assignments.push(argument.clone());
                        secret_assignment_value(argument)
                    } else {
                        None
                    }
                };
                if let Some(secret) = secret.filter(|secret| !secret.is_empty())
                    && !classification
                        .secret_values
                        .iter()
                        .any(|known| known == secret)
                {
                    classification.secret_values.push(secret.to_owned());
                }
            }
            (
                classification.secret_values.len(),
                classification.secret_options.len(),
                classification.classified_options.len(),
                classification.classified_assignments.len(),
            )
        },
        |(secret_values, secret_options, classified_options, classified_assignments)| {
            TraceValue::data(serde_json::json!({
                "secret_value_count": secret_values,
                "secret_option_count": secret_options,
                "classified_option_count": classified_options,
                "classified_assignment_count": classified_assignments,
            }))
        },
    );
}

fn redact_cli_text_with_secrets(text: &str, secrets: &[String]) -> String {
    trace_cli_call(
        "cli::redact_cli_text_with_secrets",
        || {
            vec![
                TraceField::new("text", TraceValue::Secret),
                TraceField::new("secrets", TraceValue::Secret),
            ]
        },
        || redact_known_cli_secrets(&redact_secret_assignments(text), secrets),
        |redacted| {
            TraceValue::data(serde_json::json!({
                "bytes": redacted.len(),
                "contains_redaction_marker": redacted.contains("[secret_omitted]"),
            }))
        },
    )
}

fn redact_known_cli_secrets(text: &str, secrets: &[String]) -> String {
    trace_cli_call(
        "cli::redact_known_cli_secrets",
        || {
            vec![
                TraceField::new("text", TraceValue::Secret),
                TraceField::new("secret_count", TraceValue::data(secrets.len() as u64)),
            ]
        },
        || {
            secrets
                .iter()
                .filter(|secret| !secret.is_empty())
                .fold(text.to_owned(), |redacted, secret| {
                    redacted.replace(secret, "[secret_omitted]")
                })
        },
        |redacted| {
            TraceValue::data(serde_json::json!({
                "bytes": redacted.len(),
                "contains_redaction_marker": redacted.contains("[secret_omitted]"),
            }))
        },
    )
}

fn secret_assignment_value(argument: &str) -> Option<&str> {
    trace_cli_call(
        "cli::secret_assignment_value",
        || vec![TraceField::new("argument", TraceValue::Secret)],
        || {
            let value = argument.char_indices().find_map(|(index, delimiter)| {
                if !matches!(delimiter, '=' | ':') {
                    return None;
                }
                let probe = format!("{}=synthetic", &argument[..index]);
                redact_secret_assignments(&probe)
                    .contains("[secret_omitted]")
                    .then_some(&argument[index + delimiter.len_utf8()..])
            })?;
            let value = value.trim();
            match value.as_bytes().first().copied() {
                Some(quote @ (b'\'' | b'"')) if value.as_bytes().last() == Some(&quote) => {
                    value.get(1..value.len() - 1)
                }
                _ => Some(value),
            }
        },
        |value| {
            if value.is_some() {
                TraceValue::Secret
            } else {
                TraceValue::data(serde_json::Value::Null)
            }
        },
    )
}

fn parse_log_arguments(args: &[String]) -> Result<(LogArguments, &[String]), String> {
    trace_cli_call(
        "cli::parse_log_arguments",
        || {
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("arguments", TraceValue::Secret),
            ]
        },
        || {
            let mut parsed = LogArguments::default();
            let mut index = 0;
            while let Some(argument) = args.get(index) {
                if argument == "--log-level" {
                    index += 1;
                    parsed.level = Some(parse_log_level(
                        args.get(index).map(String::as_str).ok_or_else(|| {
                            "--log-level: atteso events, diagnostic o trace".to_owned()
                        })?,
                    )?);
                } else if let Some(value) = argument.strip_prefix("--log-level=") {
                    parsed.level = Some(parse_log_level(value)?);
                } else if argument == "--log-dir" {
                    index += 1;
                    let value = args
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or_else(|| "--log-dir: atteso un percorso".to_owned())?;
                    parsed.directory = Some(PathBuf::from(value));
                } else if let Some(value) = argument.strip_prefix("--log-dir=") {
                    ensure_value(value, "--log-dir")?;
                    parsed.directory = Some(PathBuf::from(value));
                } else if argument == "--confirm-sensitive-logging" {
                    parsed.confirmed_sensitive = true;
                } else {
                    break;
                }
                index += 1;
            }
            if parsed.directory.is_some() && parsed.level.is_none() {
                return Err("--log-dir richiede --log-level".to_owned());
            }
            if parsed.confirmed_sensitive && parsed.level.is_none() {
                return Err("--confirm-sensitive-logging richiede --log-level".to_owned());
            }
            if matches!(parsed.level, Some(Level::Diagnostic | Level::Trace))
                && !parsed.confirmed_sensitive
            {
                return Err(
                    "Diagnostic e trace possono contenere dati sanitari o privati; aggiungere --confirm-sensitive-logging per acconsentire".to_owned(),
                );
            }
            Ok((parsed, &args[index..]))
        },
        |result| match result {
            Ok((parsed, command_args)) => TraceValue::data(serde_json::json!({
                "level": parsed.level.map(|level| match level {
                    Level::Events => "events",
                    Level::Diagnostic => "diagnostic",
                    Level::Trace => "trace",
                }),
                "directory_provided": parsed.directory.is_some(),
                "confirmed_sensitive": parsed.confirmed_sensitive,
                "command_argument_count": command_args.len(),
            })),
            Err(_) => TraceValue::data("error"),
        },
    )
}

fn parse_log_level(value: &str) -> Result<Level, String> {
    trace_cli_call(
        "cli::parse_log_level",
        || vec![TraceField::new("value", TraceValue::Secret)],
        || match value {
            "events" => Ok(Level::Events),
            "diagnostic" => Ok(Level::Diagnostic),
            "trace" => Ok(Level::Trace),
            _ => Err("livello log non valido: scegliere events, diagnostic o trace".to_owned()),
        },
        |result| match result {
            Ok(Level::Events) => TraceValue::data("events"),
            Ok(Level::Diagnostic) => TraceValue::data("diagnostic"),
            Ok(Level::Trace) => TraceValue::data("trace"),
            Err(_) => TraceValue::data("invalid"),
        },
    )
}

fn has_help_flag(args: &[String]) -> bool {
    trace_cli_call(
        "cli::has_help_flag",
        || {
            vec![TraceField::new(
                "argument_count",
                TraceValue::data(args.len() as u64),
            )]
        },
        || {
            args.iter()
                .take_while(|argument| argument.as_str() != "--")
                .any(|argument| argument == "--help" || argument == "-h")
        },
        |found| TraceValue::data(*found),
    )
}

fn execute_build_patient(
    args: &[String],
    report_progress_notice: &mut impl FnMut(&str),
) -> CommandResult {
    trace_cli_call(
        "cli::execute_build_patient",
        || {
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new(
                    "progress_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            let (person_id, config_path, build_args) = match parse_build_patient_args(args) {
                Ok(parsed) => parsed,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config_path = match config_path {
                Some(path) => path,
                None => match default_accounts_path(None) {
                    Ok(path) => path,
                    Err(error) => return CommandResult::operation_error(error),
                },
            };
            let config = match load_accounts(&config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let repo_root = match resolved_repo_root(build_args.repo_root.as_deref()) {
                Ok(path) => path,
                Err(error) => return CommandResult::operation_error(error),
            };
            if let Err(error) = validate_runtime_privacy(&config, repo_root) {
                return CommandResult::operation_error(error);
            }
            let Some(person) = config
                .enabled_people()
                .find(|person| person.id == person_id)
            else {
                return CommandResult::operation_error(format!(
                    "paziente non trovato o disabilitato: {person_id}"
                ));
            };

            if let Some(notice) = progress_limit_notice(
                &format!("build-patient {}", person.id),
                build_args.no_progress,
            ) {
                report_progress_notice(&notice);
            }
            match build_patient(person, build_options(&build_args)) {
                Ok(result) => CommandResult::success(format_build_result(&result), String::new()),
                Err(error) => CommandResult::operation_error(error),
            }
        },
        |result| TraceValue::data(u64::from(result.status)),
    )
}

fn execute_build_all(
    args: &[String],
    report_progress_notice: &mut impl FnMut(&str),
) -> CommandResult {
    trace_cli_call(
        "cli::execute_build_all",
        || {
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new(
                    "progress_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            let (config_path, build_args) = match parse_build_all_args(args) {
                Ok(parsed) => parsed,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config_path = match config_path {
                Some(path) => path,
                None => match default_accounts_path(None) {
                    Ok(path) => path,
                    Err(error) => return CommandResult::operation_error(error),
                },
            };
            let config = match load_accounts(&config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let repo_root = match resolved_repo_root(build_args.repo_root.as_deref()) {
                Ok(path) => path,
                Err(error) => return CommandResult::operation_error(error),
            };
            if let Err(error) = validate_runtime_privacy(&config, repo_root) {
                return CommandResult::operation_error(error);
            }
            let enabled_people: Vec<_> = config
                .enabled_people()
                .map(|person| person.id.as_str())
                .collect();
            if !enabled_people.is_empty()
                && let Some(notice) = progress_limit_notice("build-all", build_args.no_progress)
            {
                report_progress_notice(&notice);
            }
            match build_all(&config, build_options(&build_args)) {
                Ok(results) => CommandResult::success(
                    results
                        .iter()
                        .map(format_build_result)
                        .collect::<Vec<_>>()
                        .concat(),
                    String::new(),
                ),
                Err(error) => CommandResult::operation_error(error),
            }
        },
        |result| TraceValue::data(u64::from(result.status)),
    )
}

fn parse_build_patient_args(
    args: &[String],
) -> Result<(String, Option<PathBuf>, BuildArguments), String> {
    trace_cli_call(
        "cli::parse_build_patient_args",
        || {
            let traced_args = redact_cli_arguments(args);
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("args", TraceValue::data(traced_args)),
            ]
        },
        || {
            let mut patient_id = None;
            let mut config_path = None;
            let mut build = BuildArguments::default();
            let mut index = 0;
            let mut positional_only = false;
            while index < args.len() {
                let argument = &args[index];
                if positional_only {
                    set_patient_id(&mut patient_id, argument)?;
                } else if argument == "--" {
                    positional_only = true;
                } else if argument == "-c" || argument == "--config" {
                    config_path = Some(PathBuf::from(next_value(args, &mut index, argument)?));
                } else if let Some(value) = argument.strip_prefix("--config=") {
                    ensure_value(value, "--config")?;
                    config_path = Some(PathBuf::from(value));
                } else if argument == "-m" || argument == "--mode" {
                    build.mode = parse_mode(next_value(args, &mut index, argument)?)?;
                } else if let Some(value) = argument.strip_prefix("--mode=") {
                    build.mode = parse_mode(value)?;
                } else if argument == "-O" || argument == "--force-pdf-ocr" {
                    build.force_pdf_ocr = true;
                } else if argument == "-q" || argument == "--no-progress" {
                    build.no_progress = true;
                } else if argument == "-r" || argument == "--repo-root" {
                    build.repo_root = Some(PathBuf::from(next_value(args, &mut index, argument)?));
                } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                    ensure_value(value, "--repo-root")?;
                    build.repo_root = Some(PathBuf::from(value));
                } else if argument.starts_with('-') {
                    return Err(format!(
                        "opzione non riconosciuta per build-patient: {argument}"
                    ));
                } else {
                    set_patient_id(&mut patient_id, argument)?;
                }
                index += 1;
            }
            let patient_id =
                patient_id.ok_or_else(|| "argomento obbligatorio mancante: persona".to_owned())?;
            Ok((patient_id, config_path, build))
        },
        |result| match result {
            Ok((person_id, config_path, build)) => {
                let mut fields = vec![
                    TraceField::new("state", TraceValue::data("success")),
                    TraceField::new("person_id", trace_text(person_id.as_str())),
                    TraceField::new("mode", TraceValue::data(format!("{:?}", build.mode))),
                    TraceField::new("force_pdf_ocr", TraceValue::data(build.force_pdf_ocr)),
                    TraceField::new("no_progress", TraceValue::data(build.no_progress)),
                ];
                if let Some(path) = config_path {
                    fields.push(TraceField::new("config_path", TraceValue::path(path)));
                }
                if let Some(path) = &build.repo_root {
                    fields.push(TraceField::new("repo_root", TraceValue::path(path)));
                }
                TraceValue::record(&fields)
            }
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error", trace_text(&redact_cli_text(error, args))),
            ]),
        },
    )
}

fn parse_build_all_args(args: &[String]) -> Result<(Option<PathBuf>, BuildArguments), String> {
    trace_cli_call(
        "cli::parse_build_all_args",
        || {
            let traced_args = redact_cli_arguments(args);
            vec![
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("args", TraceValue::data(traced_args)),
            ]
        },
        || {
            let mut config_path = None;
            let mut build = BuildArguments::default();
            let mut index = 0;
            let mut positional_only = false;
            while index < args.len() {
                let argument = &args[index];
                if positional_only {
                    set_config_path(&mut config_path, argument)?;
                } else if argument == "--" {
                    positional_only = true;
                } else if argument == "-m" || argument == "--mode" {
                    build.mode = parse_mode(next_value(args, &mut index, argument)?)?;
                } else if let Some(value) = argument.strip_prefix("--mode=") {
                    build.mode = parse_mode(value)?;
                } else if argument == "-O" || argument == "--force-pdf-ocr" {
                    build.force_pdf_ocr = true;
                } else if argument == "-q" || argument == "--no-progress" {
                    build.no_progress = true;
                } else if argument == "-r" || argument == "--repo-root" {
                    build.repo_root = Some(PathBuf::from(next_value(args, &mut index, argument)?));
                } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                    ensure_value(value, "--repo-root")?;
                    build.repo_root = Some(PathBuf::from(value));
                } else if argument.starts_with('-') {
                    return Err(format!(
                        "opzione non riconosciuta per build-all: {argument}"
                    ));
                } else {
                    set_config_path(&mut config_path, argument)?;
                }
                index += 1;
            }
            Ok((config_path, build))
        },
        |result| match result {
            Ok((config_path, build)) => {
                let mut fields = vec![
                    TraceField::new("state", TraceValue::data("success")),
                    TraceField::new("mode", TraceValue::data(format!("{:?}", build.mode))),
                    TraceField::new("force_pdf_ocr", TraceValue::data(build.force_pdf_ocr)),
                    TraceField::new("no_progress", TraceValue::data(build.no_progress)),
                ];
                if let Some(path) = config_path {
                    fields.push(TraceField::new("config_path", TraceValue::path(path)));
                }
                if let Some(path) = &build.repo_root {
                    fields.push(TraceField::new("repo_root", TraceValue::path(path)));
                }
                TraceValue::record(&fields)
            }
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error", trace_text(&redact_cli_text(error, args))),
            ]),
        },
    )
}

fn set_patient_id(target: &mut Option<String>, value: &str) -> Result<(), String> {
    let trace = trace_current(Component::Cli, "cli::set_patient_id", || {
        vec![
            TraceField::new("person_id", trace_text(value)),
            TraceField::new(
                "target_state",
                TraceValue::data(if target.is_some() { "set" } else { "empty" }),
            ),
            TraceField::new(
                "target_value",
                TraceValue::data(target.as_deref().map(redact_secret_assignments)),
            ),
        ]
    });
    let result = if target.is_some() {
        Err("è consentito un solo argomento persona".to_owned())
    } else {
        target.replace(value.to_owned());
        Ok(())
    };
    if let Some(trace) = trace {
        let result_value = match &result {
            Ok(()) => TraceValue::data(true),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("success", TraceValue::data(false)),
                TraceField::new("error", trace_text(error)),
            ]),
        };
        let _ = trace.finish(result_value);
    }
    result
}

fn set_config_path(target: &mut Option<PathBuf>, value: &str) -> Result<(), String> {
    let trace = trace_current(Component::Cli, "cli::set_config_path", || {
        vec![
            TraceField::new("config_path", trace_text(value)),
            TraceField::new(
                "target_state",
                TraceValue::data(if target.is_some() { "set" } else { "empty" }),
            ),
            TraceField::new(
                "target_value",
                TraceValue::data(
                    target
                        .as_deref()
                        .map(|path| redact_secret_assignments(&path.display().to_string())),
                ),
            ),
        ]
    });
    let result = if target.is_some() {
        Err("è consentito un solo percorso di configurazione".to_owned())
    } else {
        target.replace(PathBuf::from(value));
        Ok(())
    };
    if let Some(trace) = trace {
        let result_value = match &result {
            Ok(()) => TraceValue::data(true),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("success", TraceValue::data(false)),
                TraceField::new("error", trace_text(error)),
            ]),
        };
        let _ = trace.finish(result_value);
    }
    result
}

fn next_value<'a>(args: &'a [String], index: &mut usize, option: &str) -> Result<&'a str, String> {
    let index_before = *index;
    trace_cli_call(
        "cli::next_value",
        || {
            let traced_args = redact_cli_arguments(args);
            vec![
                TraceField::new("option", TraceValue::data(option)),
                TraceField::new("argument_count", TraceValue::data(args.len() as u64)),
                TraceField::new("index", TraceValue::data(index_before as u64)),
                TraceField::new("args", TraceValue::data(traced_args)),
            ]
        },
        || {
            *index += 1;
            args.get(*index)
                .map(String::as_str)
                .filter(|value| !value.starts_with('-'))
                .ok_or_else(|| format!("{option}: atteso un argomento"))
        },
        |result| match result {
            Ok(value) => trace_text(value),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("success", TraceValue::data(false)),
                TraceField::new("error", trace_text(&redact_cli_text(error, args))),
            ]),
        },
    )
}

fn ensure_value(value: &str, option: &str) -> Result<(), String> {
    trace_cli_call(
        "cli::ensure_value",
        || {
            vec![
                TraceField::new("option", TraceValue::data(option)),
                TraceField::new("value", trace_text(value)),
            ]
        },
        || {
            if value.is_empty() {
                Err(format!("{option}: atteso un argomento"))
            } else {
                Ok(())
            }
        },
        |result| match result {
            Ok(()) => TraceValue::data(true),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("success", TraceValue::data(false)),
                TraceField::new("error", trace_text(error)),
            ]),
        },
    )
}

fn parse_mode(value: &str) -> Result<BuildMode, String> {
    trace_cli_call(
        "cli::parse_mode",
        || vec![TraceField::new("mode", trace_text(value))],
        || match value {
            "full" => Ok(BuildMode::Full),
            "incremental" => Ok(BuildMode::Incremental),
            "validation" => Ok(BuildMode::Validation),
            _ => Err(format!(
                "modalità non valida: {value}; scegliere full, incremental o validation"
            )),
        },
        |result| match result {
            Ok(mode) => TraceValue::data(format!("{mode:?}")),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("success", TraceValue::data(false)),
                TraceField::new("error", trace_text(error)),
            ]),
        },
    )
}

fn build_options(arguments: &BuildArguments) -> BuildOptions {
    trace_cli_call(
        "cli::build_options",
        || {
            vec![
                TraceField::new("mode", TraceValue::data(format!("{:?}", arguments.mode))),
                TraceField::new("force_pdf_ocr", TraceValue::data(arguments.force_pdf_ocr)),
            ]
        },
        || BuildOptions {
            mode: arguments.mode,
            force_pdf_ocr: arguments.force_pdf_ocr,
            parameter_debug: false,
        },
        |options| {
            TraceValue::record(&[
                TraceField::new("mode", TraceValue::data(format!("{:?}", options.mode))),
                TraceField::new("force_pdf_ocr", TraceValue::data(options.force_pdf_ocr)),
            ])
        },
    )
}

fn resolved_repo_root(path: Option<&Path>) -> Result<PathBuf, String> {
    trace_cli_call(
        "cli::resolved_repo_root",
        || {
            vec![TraceField::new(
                "repo_root",
                path.map_or(TraceValue::data(false), TraceValue::path),
            )]
        },
        || match path {
            Some(path) => Ok(path.to_path_buf()),
            None => std::env::current_dir()
                .map_err(|error| format!("directory corrente non disponibile: {error}")),
        },
        |result| match result {
            Ok(path) => TraceValue::path(path),
            Err(_) => TraceValue::data(false),
        },
    )
}

fn progress_limit_notice(command: &str, no_progress: bool) -> Option<String> {
    trace_cli_call(
        "cli::progress_limit_notice",
        || {
            vec![
                TraceField::new("command", trace_text(command)),
                TraceField::new("no_progress", TraceValue::data(no_progress)),
            ]
        },
        || {
            if no_progress {
                None
            } else {
                Some(format!(
                    "sanikey: {command}: avanzamento dettagliato non disponibile in questa versione\n"
                ))
            }
        },
        |notice| match notice {
            Some(value) => trace_text(value.as_str()),
            None => TraceValue::data(false),
        },
    )
}

fn format_build_result(result: &PatientBuildResult) -> String {
    trace_cli_call(
        "cli::format_build_result",
        || {
            vec![
                TraceField::new("person_id", trace_text(&result.patient_id)),
                TraceField::new("build_root", TraceValue::path(&result.build_root)),
                TraceField::new(
                    "counts",
                    TraceValue::record(&[
                        TraceField::new(
                            "documents",
                            TraceValue::data(result.counts.documents as u64),
                        ),
                        TraceField::new(
                            "derived_documents",
                            TraceValue::data(result.counts.derived_documents as u64),
                        ),
                        TraceField::new(
                            "dicom_instances",
                            TraceValue::data(result.counts.dicom_instances as u64),
                        ),
                        TraceField::new(
                            "total_records",
                            TraceValue::data(result.counts.total_records as u64),
                        ),
                        TraceField::new(
                            "extracted_documents",
                            TraceValue::data(result.counts.extracted_documents as u64),
                        ),
                        TraceField::new(
                            "cached_documents",
                            TraceValue::data(result.counts.cached_documents as u64),
                        ),
                    ]),
                ),
                TraceField::new("duplicates", TraceValue::data(result.duplicates as u64)),
                TraceField::new("warning_count", TraceValue::data(result.warnings as u64)),
                TraceField::new(
                    "warning_messages",
                    TraceValue::record(
                        &result
                            .warning_messages
                            .iter()
                            .map(|warning| TraceField::new("warning", trace_text(warning)))
                            .collect::<Vec<_>>(),
                    ),
                ),
                TraceField::new("database", TraceValue::path(&result.database)),
                TraceField::new("manifest", TraceValue::path(&result.manifest)),
                TraceField::new("checksums", TraceValue::path(&result.checksums)),
                TraceField::new("report", TraceValue::path(&result.report)),
            ]
        },
        || {
            let mut output = String::new();
            output.push_str(&format!("paziente={} stato=ok\n", result.patient_id));
            output.push_str(&format!(
                "documenti={} duplicati={} avvisi={}\n",
                result.counts.documents, result.duplicates, result.warnings
            ));
            output.push_str(&format!(
                "documenti_derivati={} istanze_dicom={} record_totali={}\n",
                result.counts.derived_documents,
                result.counts.dicom_instances,
                result.counts.total_records
            ));
            output.push_str(&format!(
                "documenti_estratti={} documenti_cached={}\n",
                result.counts.extracted_documents, result.counts.cached_documents
            ));
            output.push_str(&format!(
                "build_root={}\n",
                display_path(&result.build_root)
            ));
            output.push_str(&format!("database={}\n", display_path(&result.database)));
            output.push_str(&format!("manifest={}\n", display_path(&result.manifest)));
            output.push_str(&format!("checksums={}\n", display_path(&result.checksums)));
            output.push_str(&format!("report={}\n", display_path(&result.report)));
            for warning in &result.warning_messages {
                if should_print_build_warning(warning) {
                    output.push_str(&format!("AVVISO: {}\n", relative_text(warning)));
                }
            }
            if result.warnings > 0 {
                output.push_str("Avvisi=vedi report\n");
            }
            output
        },
        |output| trace_text(output),
    )
}

fn should_print_build_warning(warning: &str) -> bool {
    trace_cli_call(
        "cli::should_print_build_warning",
        || vec![TraceField::new("warning", trace_text(warning))],
        || warning.starts_with("contenuto documento duplicato saltato.") || warning.contains("PDF"),
        |should_print| TraceValue::data(*should_print),
    )
}

fn display_path(path: &Path) -> String {
    trace_cli_call(
        "cli::display_path",
        || vec![TraceField::new("path", TraceValue::path(path))],
        || {
            let Ok(current_directory) = std::env::current_dir() else {
                return path.display().to_string();
            };
            let absolute = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let root = std::fs::canonicalize(&current_directory).unwrap_or(current_directory);
            absolute
                .strip_prefix(&root)
                .map(|relative| relative.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.display().to_string())
        },
        |display| trace_text(display),
    )
}

fn relative_text(value: &str) -> String {
    trace_cli_call(
        "cli::relative_text",
        || vec![TraceField::new("text", trace_text(value))],
        || {
            let Ok(current_directory) = std::env::current_dir() else {
                return value.to_owned();
            };
            let root = format!("{}/", current_directory.display());
            value.replace(&root, "")
        },
        |text| trace_text(text),
    )
}

fn trace_text(value: &str) -> TraceValue {
    trace_cli_call(
        "cli::trace_text",
        || vec![TraceField::new("value", TraceValue::Secret)],
        || TraceValue::data(trace_cli_text(value)),
        TraceValue::clone,
    )
}

fn trace_cli_text(value: &str) -> String {
    let trace = trace_current(Component::Cli, "cli::trace_cli_text", || {
        vec![TraceField::new("value", TraceValue::Secret)]
    });
    let result = CLI_REDACTION.with(|current| {
        current.borrow().as_ref().map_or_else(
            || redact_secret_assignments(value),
            |classification| redact_cli_text_with_secrets(value, &classification.secret_values),
        )
    });
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::data(result.clone()));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        BuildOptions, CommandResult, Component, Level, MedicationLeaflet, PatientBuildResult,
        Session, build_patient, commands, execute, format_build_result, load_accounts,
        validate_usb_image,
    };
    use serde_json::{Value, json};

    /// Finds the nearest parent outside the CLI tracing helper.
    fn application_parent(records: &[Value], entry: &Value) -> Option<u64> {
        let mut parent = entry["parent_call_id"].as_u64();
        while let Some(id) = parent {
            let Some(span) = records.iter().find(|record| {
                record["type"] == "function_enter" && record["call_id"].as_u64() == Some(id)
            }) else {
                break;
            };
            if span["function"] != "cli::trace_cli_call" {
                break;
            }
            parent = span["parent_call_id"].as_u64();
        }
        parent
    }
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    /// Gestisce una directory temporanea isolata per i test CLI.
    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "sanikey-cli-build-test-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("directory temporanea sintetica");
            Self(path)
        }
    }

    /// Elimina la directory temporanea alla fine del test.
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_config(root: &Path, people: &[(&str, bool)]) -> PathBuf {
        let mut config = String::from("[global]\nconfig_version = 1\n\n");
        for (id, enabled) in people {
            let base = root.join("patients").join(id);
            config.push_str(&format!(
                "[[person]]\nid = \"{id}\"\ndisplay_name = \"Persona {id}\"\nenabled = {enabled}\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"SYNTHETIC-UUID\"\n\n",
                base.join("documents").display(),
                base.join("metadata").display(),
                root.join("generated").join(id).display(),
            ));
            fs::create_dir_all(base.join("documents")).expect("directory documenti sintetici");
            fs::write(
                base.join("documents/report.txt"),
                format!("Referto sintetico {id}"),
            )
            .expect("documento sintetico");
        }
        let config_directory = root.join("config");
        fs::create_dir_all(&config_directory).expect("directory configurazione sintetica");
        let path = config_directory.join("accounts.toml");
        fs::write(&path, config).expect("configurazione sintetica");
        path
    }

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn read_log(root: &Path) -> String {
        let path = fs::read_dir(root)
            .expect("directory sintetica")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().ends_with(".sanikey-log.jsonl"))
            })
            .expect("file log sintetico");
        fs::read_to_string(path).expect("log sintetico leggibile")
    }

    #[test]
    fn info_command_preserves_project_identity_output() {
        let result = execute(&args(&["info"]));

        assert_eq!(
            result,
            CommandResult::success(
                "progetto=sanikey\npackage=sanikey\ncli=sanikey\nversione=0.9.1\n".to_owned(),
                String::new(),
            )
        );
    }

    #[test]
    fn version_flag_preserves_package_version_output() {
        let result = execute(&args(&["--version"]));

        assert_eq!(
            result,
            CommandResult::success("sanikey 0.9.1\n".to_owned(), String::new())
        );
    }

    #[test]
    fn logging_is_off_by_default_and_sensitive_levels_need_consent() {
        let default = execute(&args(&["--version"]));
        assert_eq!(default.status, 0);
        assert!(default.stderr.is_empty());

        for level in ["diagnostic", "trace"] {
            let result = execute(&args(&["--log-level", level, "info"]));
            assert_eq!(result.status, 2);
            assert!(result.stderr.contains("--confirm-sensitive-logging"));
        }

        let temp = TestDirectory::new();
        let result = execute(&args(&[
            "--confirm-sensitive-logging",
            "--log-level",
            "events",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            "info",
        ]));
        assert_eq!(result.status, 0);
        let log = read_log(&temp.0);
        assert!(log.contains("\"activity\":\"cli_info\""));
    }

    #[test]
    fn events_log_records_only_fixed_cli_lifecycle_fields() {
        let temp = TestDirectory::new();
        let private_argument = "PRIVATE-CLI-ARGUMENT-SYNTHETIC";
        let result = execute(&args(&[
            "--log-level=events",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            private_argument,
        ]));

        assert_eq!(result.status, 2);
        assert!(result.stderr.contains("log sessione:"));
        let entries: Vec<_> = fs::read_dir(&temp.0)
            .expect("directory log sintetica")
            .collect();
        assert_eq!(entries.len(), 1);
        let log = fs::read_to_string(entries[0].as_ref().unwrap().path())
            .expect("log sintetico leggibile");
        assert!(log.contains("\"component\":\"cli\""));
        assert!(log.contains("\"activity\":\"command\""));
        assert!(log.contains("\"failure_category\":\"usage\""));
        assert!(!log.contains(private_argument));
        assert!(!log.contains("comando non supportato"));
    }

    #[test]
    fn trace_level_reaches_instrumented_core_from_cli() {
        let temp = TestDirectory::new();
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            "info",
        ]));
        assert_eq!(result.status, 0);
        let log = read_log(&temp.0);
        assert!(log.contains("\"function\":\"cli::execute_command\""));
        assert!(log.contains("\"function\":\"project_info\""));
        assert!(log.contains("\"function\":\"operation::run_operation_with_trace_result\""));
        assert!(log.contains("\"parent_call_id\":2"));
        assert!(log.contains("\"parent_operation_id\":1"));
    }

    #[test]
    fn trace_build_records_cli_parser_and_build_helpers() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("synthetic-person", true)]);
        let config_option = format!("--config={}", config_path.display());
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            "build-patient",
            "synthetic-person",
            &config_option,
            "--mode",
            "full",
            "--no-progress",
        ]));

        assert_eq!(result.status, 0);
        assert!(result.stdout.contains("paziente=synthetic-person stato=ok"));
        let log = read_log(&temp.0);
        for function in [
            "cli::execute_build_patient",
            "cli::parse_build_patient_args",
            "cli::set_patient_id",
            "cli::next_value",
            "cli::ensure_value",
            "cli::parse_mode",
            "cli::resolved_repo_root",
            "cli::build_options",
            "cli::progress_limit_notice",
            "cli::format_build_result",
            "cli::display_path",
            "cli::CommandResult::success",
        ] {
            assert!(
                log.contains(&format!("\"function\":\"{function}\"")),
                "{function}"
            );
        }
    }

    #[test]
    fn build_cli_log_levels_preserve_database_and_redact_synthetic_credentials() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("synthetic-person", true)]);
        let source_path = temp
            .0
            .join("patients/synthetic-person/documents/report.txt");
        let assignment_secret = "CLI-BUILD-ASSIGNMENT-SECRET-SYNTHETIC";
        let url_username = "cli-build-user-synthetic";
        let url_password = "CLI-BUILD-URL-CREDENTIAL-SYNTHETIC";
        fs::write(
            &source_path,
            format!(
                "api_key={assignment_secret}\nhttps://{url_username}:{url_password}@example.invalid/report\n"
            ),
        )
        .expect("sorgente sintetica con marker privati");

        let database_path = temp
            .0
            .join("generated/synthetic-person/database/medical_archive.db");
        let log_root = temp.0.join("logs");
        fs::create_dir_all(&log_root).expect("directory log sintetica");

        let mut baseline_database = None;
        for (name, level) in [
            ("off", None),
            ("events", Some("events")),
            ("diagnostic", Some("diagnostic")),
            ("trace", Some("trace")),
        ] {
            let log_directory = log_root.join(name);
            let mut command = Vec::new();
            if let Some(level) = level {
                command.extend(args(&[
                    "--log-level",
                    level,
                    "--log-dir",
                    log_directory.to_str().expect("log directory UTF-8"),
                ]));
                if matches!(level, "diagnostic" | "trace") {
                    command.push("--confirm-sensitive-logging".to_owned());
                }
            }
            command.extend(args(&[
                "build-patient",
                "synthetic-person",
                "--config",
                config_path.to_str().expect("config UTF-8"),
                "--mode",
                "full",
                "--no-progress",
            ]));

            let result = execute(&command);
            assert_eq!(result.status, 0, "livello {name}: {}", result.stderr);
            assert!(
                result.stdout.contains("paziente=synthetic-person stato=ok"),
                "livello {name}: {}",
                result.stdout
            );
            let database = fs::read(&database_path).expect("database build sintetica");
            assert!(!database.is_empty(), "database vuoto al livello {name}");
            if let Some(expected) = &baseline_database {
                assert_eq!(
                    &database, expected,
                    "il database cambia al livello di log {name}"
                );
            } else {
                baseline_database = Some(database);
            }

            if level.is_some() {
                let log = read_log(&log_directory);
                for marker in [assignment_secret, url_username, url_password] {
                    assert!(
                        !log.contains(marker),
                        "marker {marker:?} presente nel log {name}"
                    );
                }
                for record in log.lines() {
                    let value: Value =
                        serde_json::from_str(record).expect("record di log JSON valido");
                    assert_json_has_no_secret_markers(
                        &value,
                        &[assignment_secret, url_username, url_password],
                        name,
                    );
                }
            }
        }
    }

    fn assert_json_has_no_secret_markers(value: &Value, markers: &[&str], level: &str) {
        match value {
            Value::String(text) => {
                for marker in markers {
                    assert!(
                        !text.contains(marker),
                        "marker {marker:?} presente in stringa JSON al livello {level}"
                    );
                }
            }
            Value::Array(values) => {
                let bytes = values
                    .iter()
                    .map(Value::as_u64)
                    .collect::<Option<Vec<_>>>()
                    .and_then(|numbers| {
                        numbers
                            .into_iter()
                            .map(u8::try_from)
                            .collect::<Result<Vec<_>, _>>()
                            .ok()
                    });
                if let Some(bytes) = bytes {
                    let decoded = String::from_utf8_lossy(&bytes);
                    for marker in markers {
                        assert!(
                            !decoded.contains(marker),
                            "marker {marker:?} presente in array JSON di byte al livello {level}"
                        );
                    }
                }
                for item in values {
                    assert_json_has_no_secret_markers(item, markers, level);
                }
            }
            Value::Object(fields) => {
                for item in fields.values() {
                    assert_json_has_no_secret_markers(item, markers, level);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    #[test]
    fn trace_build_all_records_its_parser_and_positional_config() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("synthetic-person", true)]);
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            "build-all",
            config_path.to_str().expect("config UTF-8"),
            "--mode=full",
            "-q",
        ]));

        assert_eq!(result.status, 0);
        assert!(result.stdout.contains("paziente=synthetic-person stato=ok"));
        let log = read_log(&temp.0);
        for function in [
            "cli::execute_build_all",
            "cli::parse_build_all_args",
            "cli::set_config_path",
            "cli::parse_mode",
            "cli::build_options",
            "cli::format_build_result",
        ] {
            assert!(
                log.contains(&format!("\"function\":\"{function}\"")),
                "{function}"
            );
        }
    }

    #[test]
    fn trace_build_dispatch_wrappers_record_structured_spans() {
        let temp = TestDirectory::new();
        let config_path = write_config(
            &temp.0,
            &[("synthetic-patient", true), ("synthetic-all", true)],
        );
        let config_path_text = config_path.to_str().expect("config UTF-8");
        let patient_success_args = args(&[
            "synthetic-patient",
            "--config",
            config_path_text,
            "--mode",
            "full",
            "--no-progress",
        ]);
        let patient_parse_error_args = args(&["synthetic-patient", "--mode"]);
        let all_success_args = args(&[config_path_text, "--mode=full", "--no-progress"]);
        let all_parse_error_args = args(&["--mode=unknown-synthetic-mode"]);

        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");
        let patient_success =
            session.scoped(|| super::execute_build_patient(&patient_success_args, &mut |_| {}));
        assert_eq!(patient_success.status, 0);
        assert!(
            patient_success
                .stdout
                .contains("paziente=synthetic-patient stato=ok")
        );

        let patient_parse_error =
            session.scoped(|| super::execute_build_patient(&patient_parse_error_args, &mut |_| {}));
        assert_eq!(patient_parse_error.status, 2);
        assert!(
            patient_parse_error
                .stderr
                .contains("--mode: atteso un argomento")
        );

        let all_success =
            session.scoped(|| super::execute_build_all(&all_success_args, &mut |_| {}));
        assert_eq!(all_success.status, 0);
        assert!(
            all_success
                .stdout
                .contains("paziente=synthetic-patient stato=ok")
        );
        assert!(
            all_success
                .stdout
                .contains("paziente=synthetic-all stato=ok")
        );

        let all_parse_error =
            session.scoped(|| super::execute_build_all(&all_parse_error_args, &mut |_| {}));
        assert_eq!(all_parse_error.status, 2);
        assert!(all_parse_error.stderr.contains("modalità non valida"));

        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);
        let records: Vec<Value> = fs::read_to_string(log_path)
            .expect("log Trace leggibile")
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();

        let assert_span = |function: &str,
                           expected_arguments: Value,
                           expected_result: Option<Value>,
                           parent: Option<u64>| {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(entries.len(), 1, "entry univoca {function}");
            let entry = entries[0];
            match parent {
                Some(parent_id) => assert_eq!(
                    application_parent(&records, entry),
                    Some(parent_id),
                    "parent di {function}"
                ),
                None => assert_eq!(application_parent(&records, entry), None),
            }
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect();
            assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
            assert_eq!(exits[0]["outcome"], "returned");
            assert!(exits[0]["duration_ms"].as_u64().is_some());
            if let Some(expected_result) = expected_result {
                assert_eq!(exits[0]["result"], expected_result);
            }
            call_id
        };
        let wrapper_arguments = |count| {
            json!([
                {"name":"argument_count", "content":{"kind":"data", "value":count}},
                {"name":"progress_callback", "content":{"kind":"omitted", "reason":"unsupported_type"}},
            ])
        };
        let parser_arguments = |input: &[String]| {
            json!([
                {"name":"argument_count", "content":{"kind":"data", "value":input.len()}},
                {"name":"args", "content":{"kind":"data", "value":input}},
            ])
        };
        let patient_success_id = assert_span(
            "cli::execute_build_patient",
            wrapper_arguments(patient_success_args.len()),
            Some(json!({"kind":"data", "value":0})),
            None,
        );
        let patient_parser_success_id = assert_span(
            "cli::parse_build_patient_args",
            parser_arguments(&patient_success_args),
            None,
            Some(patient_success_id),
        );
        let patient_error_id = assert_span(
            "cli::execute_build_patient",
            wrapper_arguments(patient_parse_error_args.len()),
            Some(json!({"kind":"data", "value":2})),
            None,
        );
        let patient_parser_error_id = assert_span(
            "cli::parse_build_patient_args",
            parser_arguments(&patient_parse_error_args),
            None,
            Some(patient_error_id),
        );
        let all_success_id = assert_span(
            "cli::execute_build_all",
            wrapper_arguments(all_success_args.len()),
            Some(json!({"kind":"data", "value":0})),
            None,
        );
        let all_parser_success_id = assert_span(
            "cli::parse_build_all_args",
            parser_arguments(&all_success_args),
            None,
            Some(all_success_id),
        );
        let all_error_id = assert_span(
            "cli::execute_build_all",
            wrapper_arguments(all_parse_error_args.len()),
            Some(json!({"kind":"data", "value":2})),
            None,
        );
        let all_parser_error_id = assert_span(
            "cli::parse_build_all_args",
            parser_arguments(&all_parse_error_args),
            None,
            Some(all_error_id),
        );

        let call_ids = [
            patient_success_id,
            patient_parser_success_id,
            patient_error_id,
            patient_parser_error_id,
            all_success_id,
            all_parser_success_id,
            all_error_id,
            all_parser_error_id,
        ];
        assert_eq!(
            call_ids
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            call_ids.len(),
            "call_id distinti per wrapper e parser"
        );
    }

    #[test]
    fn trace_command_boundaries_capture_arguments_results_and_parent() {
        let temp = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione sintetica");
        let arguments = args(&["scan-documents", "--help"]);
        let result = session.scoped(|| super::execute_command(&arguments, &mut |_| {}));
        assert_eq!(result.status, 0);
        session.finish(Component::Cli).expect("chiusura");
        let records: Vec<Value> = fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::commands::execute_scan_documents"
            })
            .unwrap();
        assert_eq!(entry["arguments"][0]["content"]["value"], json!(["--help"]));
        assert!(entry["parent_call_id"].is_number());
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
            })
            .unwrap();
        assert!(exit["duration_ms"].is_number());
        assert!(exit["result"].to_string().contains("scan-documents"));
        let helper = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::trace_cli_call"
                    && record["call_id"] == entry["parent_call_id"]
            })
            .expect("span helper correlata");
        assert!(
            records
                .iter()
                .any(|record| record["type"] == "function_exit"
                    && record["call_id"] == helper["call_id"])
        );
        let wrapper = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::commands::trace_command_call_extra"
                    && record["call_id"].as_u64() == application_parent(&records, entry)
            })
            .expect("wrapper interno correlato");
        let outer = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::commands::trace_command_call"
                    && record["call_id"].as_u64() == application_parent(&records, wrapper)
            })
            .expect("wrapper esterno correlato");
        for parent in [wrapper, outer] {
            assert!(
                records
                    .iter()
                    .any(|record| record["type"] == "function_exit"
                        && record["call_id"] == parent["call_id"])
            );
        }
    }

    #[test]
    fn cli_argument_redactor_handles_pairs_assignments_and_echoed_errors() {
        let arguments = args(&[
            "--api-key",
            "PAIR-SECRET-SYNTHETIC",
            "--mode=api_key=EQUAL-SECRET-SYNTHETIC",
            "--patient",
            "visible-person",
        ]);
        assert_eq!(
            super::redact_cli_arguments(&arguments),
            [
                "--api-key",
                "[secret_omitted]",
                "--mode=api_key=[secret_omitted]",
                "--patient",
                "visible-person",
            ]
        );
        let error = "errore: PAIR-SECRET-SYNTHETIC; EQUAL-SECRET-SYNTHETIC; visible-person";
        let redacted = super::redact_cli_text(error, &arguments);
        assert!(!redacted.contains("PAIR-SECRET-SYNTHETIC"));
        assert!(!redacted.contains("EQUAL-SECRET-SYNTHETIC"));
        assert!(redacted.contains("visible-person"));
        assert_eq!(
            super::redact_cli_text("errore: abc=def", &args(&["--api-key=abc=def"])),
            "errore: [secret_omitted]"
        );
    }

    #[test]
    fn cli_scoped_secret_classification_is_reused_and_restored_when_nested() {
        let outer_secret = "OUTER-SCOPED-SECRET-SYNTHETIC";
        let outer_args = args(&[
            "scan-documents",
            "--api-key",
            outer_secret,
            "--patient",
            "visible-person",
        ]);
        let _outer = super::CliRedactionContext::enter(&outer_args);

        assert_eq!(
            super::redact_cli_text(&format!("errore: {outer_secret}; visible-person"), &[],),
            "errore: [secret_omitted]; visible-person"
        );
        assert_eq!(
            super::redact_cli_arguments(&args(&[outer_secret, "visible-person"])),
            ["[secret_omitted]", "visible-person"]
        );

        let inner_secret = "INNER-SCOPED-SECRET-SYNTHETIC";
        {
            let _inner = super::CliRedactionContext::enter(&args(&["--token", inner_secret]));
            let redacted =
                super::redact_cli_text(&format!("outer={outer_secret}; inner={inner_secret}"), &[]);
            assert!(redacted.contains(outer_secret));
            assert!(!redacted.contains(inner_secret));
        }

        let restored =
            super::redact_cli_text(&format!("outer={outer_secret}; inner={inner_secret}"), &[]);
        assert!(!restored.contains(outer_secret));
        assert!(restored.contains(inner_secret));
    }

    #[test]
    fn cli_scoped_redaction_classifies_new_options_from_each_argument_vector() {
        let _context = super::CliRedactionContext::enter(&args(&["info"]));
        let password = "NEW-PASSWORD-SECRET-SYNTHETIC";
        let password_args = args(&["--password", password, "--patient", "visible-person"]);

        assert_eq!(
            super::redact_cli_arguments(&password_args),
            [
                "--password",
                "[secret_omitted]",
                "--patient",
                "visible-person"
            ]
        );
        let repeated_password = "REPEATED-PASSWORD-SECRET-SYNTHETIC";
        assert_eq!(
            super::redact_cli_arguments(&args(&["--password", repeated_password])),
            ["--password", "[secret_omitted]"]
        );

        let token = "NEW-TOKEN-SECRET-SYNTHETIC";
        let redacted = super::redact_cli_text(
            &format!("errore: {token}; {password}; visible-person"),
            &args(&["--token", token, "--patient", "visible-person"]),
        );
        assert!(!redacted.contains(token));
        assert!(!redacted.contains(password));
        assert!(redacted.contains("visible-person"));

        super::CLI_REDACTION.with(|current| {
            let active = current.borrow();
            let classification = active.as_ref().expect("contesto CLI attivo");
            assert!(
                classification
                    .classified_options
                    .iter()
                    .any(|option| option == "--password")
            );
            assert!(
                classification
                    .classified_options
                    .iter()
                    .any(|option| option == "--token")
            );
            assert_eq!(
                classification
                    .classified_options
                    .iter()
                    .filter(|option| *option == "--password")
                    .count(),
                1
            );
        });
    }

    #[test]
    fn traced_error_echo_redacts_secret_value_from_active_cli_arguments() {
        let temp = TestDirectory::new();
        let secret = "ERROR-ECHO-SECRET-SYNTHETIC";
        let arguments = args(&["--api-key", secret]);
        let (session, path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");
        let result = session.scoped(|| {
            let _redaction_context = super::CliRedactionContext::enter(&arguments);
            CommandResult::usage_error(format!("opzione rifiutata: {secret}"))
        });
        assert!(result.stderr.contains(secret));
        session.finish(Component::Cli).expect("chiusura sessione");
        let log = fs::read_to_string(path).expect("log sintetico leggibile");
        assert!(!log.contains(secret));
        assert!(log.contains("secret_omitted"));
    }

    #[test]
    fn trace_help_and_error_redact_separate_secret_values_without_events_markers() {
        let trace_dir = TestDirectory::new();
        let secret_help = "HELP-SECRET-SYNTHETIC";
        let help_result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            trace_dir.0.to_str().unwrap(),
            "scan-documents",
            "--help",
            "--api-key",
            secret_help,
        ]));
        assert_eq!(help_result.status, 0);
        let help_log = read_log(&trace_dir.0);
        assert!(!help_log.contains(secret_help));
        assert!(help_log.contains("secret_omitted"));

        let error_dir = TestDirectory::new();
        let secret_error = "ERROR-SECRET-SYNTHETIC";
        let error_result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            error_dir.0.to_str().unwrap(),
            "build-patient",
            "--api-key",
            secret_error,
        ]));
        assert_eq!(error_result.status, 2);
        let error_log = read_log(&error_dir.0);
        assert!(!error_log.contains(secret_error));
        assert!(error_log.contains("secret_omitted"));

        let events_dir = TestDirectory::new();
        let secret_events = "EVENTS-SECRET-SYNTHETIC";
        let events_result = execute(&args(&[
            "--log-level=events",
            "--log-dir",
            events_dir.0.to_str().unwrap(),
            "scan-documents",
            "--help",
            "--api-key",
            secret_events,
        ]));
        assert_eq!(events_result.status, 0);
        let events_log = read_log(&events_dir.0);
        assert!(!events_log.contains(secret_events));
        assert!(!events_log.contains("secret_omitted"));

        let diagnostic_dir = TestDirectory::new();
        let secret_diagnostic = "DIAGNOSTIC-SECRET-SYNTHETIC";
        let diagnostic_result = execute(&args(&[
            "--log-level=diagnostic",
            "--confirm-sensitive-logging",
            "--log-dir",
            diagnostic_dir.0.to_str().unwrap(),
            "scan-documents",
            "--help",
            "--api-key",
            secret_diagnostic,
        ]));
        assert_eq!(diagnostic_result.status, 0);
        let diagnostic_log = read_log(&diagnostic_dir.0);
        assert!(!diagnostic_log.contains(secret_diagnostic));
        assert!(!diagnostic_log.contains("secret_omitted"));
    }

    #[test]
    fn trace_redacts_url_userinfo_across_cli_and_core_config_boundaries() {
        let directory = TestDirectory::new();
        let credential = "URL-CLI-CORE-SECRET-SYNTHETIC";
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            directory.0.to_str().unwrap(),
            "validate-config",
            &format!("https://synthetic-user:{credential}@example.invalid/config.toml"),
        ]));
        assert_ne!(result.status, 0);
        let log = read_log(&directory.0);
        assert!(!log.contains(credential));
        assert!(log.contains("secret_omitted"));
        assert!(log.contains("config::load_accounts"));
        assert!(log.contains("cli::commands::execute_validate_config"));
    }

    #[test]
    fn trace_command_help_boundaries_redact_secrets_across_flows() {
        let temp = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione sintetica");
        let commands = [
            ("extract-text", "execute_extract_text"),
            ("discover-parameters", "execute_discover_parameters"),
            ("build-parameter-slices", "execute_build_parameter_slices"),
            ("build-database", "execute_build_database"),
            ("generate-exports", "execute_generate_exports"),
            ("validate-config", "execute_validate_config"),
            ("list-patients", "execute_list_patients"),
            ("scan-documents", "execute_scan_documents"),
            ("document-integrity", "execute_document_integrity"),
            ("import-observations", "execute_import_observations"),
            ("process-dicom", "execute_process_dicom"),
            (
                "resolve-medication-leaflets",
                "execute_resolve_medication_leaflets",
            ),
            ("build-web", "execute_build_web"),
            ("export-usb", "execute_export_usb"),
            ("validate-usb", "execute_validate_usb"),
        ];
        let mut results = Vec::new();
        for (command, function) in commands {
            let arguments = args(&[command, "--help", "api_key=SECRET-SYNTHETIC-CLI"]);
            let result = session.scoped(|| super::execute_command(&arguments, &mut |_| {}));
            results.push((function, result));
        }
        for arguments in [
            args(&[
                "discover-parameters",
                "--config",
                "/missing-synthetic-config",
            ]),
            args(&[
                "resolve-medication-leaflets",
                "-c",
                "/missing-synthetic-config",
                "patient",
            ]),
            args(&["update-archive", "-c", "/missing-synthetic-config"]),
            args(&["deploy-usb", "--help"]),
        ] {
            session.scoped(|| super::execute_command(&arguments, &mut |_| {}));
        }
        session.finish(Component::Cli).expect("chiusura");
        let log = fs::read_to_string(path).unwrap();
        assert!(!log.contains("SECRET-SYNTHETIC-CLI"));
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        for (function, result) in results {
            let name = format!("cli::commands::{function}");
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == name)
                .unwrap_or_else(|| panic!("span mancante: {name}"));
            assert!(entry["arguments"].to_string().contains("secret_omitted"));
            assert_eq!(entry["arguments"][0]["content"]["value"][0], "--help");
            assert!(entry["parent_call_id"].is_number());
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                })
                .expect("uscita correlata");
            assert!(exit["duration_ms"].is_number());
            assert_eq!(exit["outcome"], "returned");
            assert_eq!(
                exit["result"],
                json!({"kind":"data", "value":[
                    {"name":"stdout", "content":{"kind":"data", "value":result.stdout}},
                    {"name":"stderr", "content":{"kind":"data", "value":result.stderr}},
                    {"name":"status", "content":{"kind":"data", "value":result.status}},
                ]})
            );
        }
        for function in [
            "execute_parameter_command",
            "execute_resolve_medication_leaflets_with_aifa",
            "execute_update_archive",
            "execute_deploy_usb",
        ] {
            let name = format!("cli::commands::{function}");
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == name)
                .unwrap_or_else(|| panic!("span mancante: {name}"));
            assert!(
                records
                    .iter()
                    .any(|record| record["type"] == "function_exit"
                        && record["call_id"] == entry["call_id"])
            );
        }
        let (events, events_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Events)
                .expect("sessione eventi sintetica");
        let private_args = args(&["scan-documents", "PRIVATE-SYNTHETIC-PATH"]);
        events.scoped(|| super::execute_command(&private_args, &mut |_| {}));
        events.finish(Component::Cli).expect("chiusura eventi");
        let events_log = fs::read_to_string(events_path).unwrap();
        assert!(!events_log.contains("PRIVATE-SYNTHETIC-PATH"));
        assert!(!events_log.contains("cli::commands::execute_scan_documents"));
    }

    #[test]
    fn trace_usb_path_safety_decisions_are_correlated_and_redact_secret_paths() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let protected = temp.0.join("patients/patient-a/documents");
        let secret_target = protected.join("api_key=SECRET-SYNTHETIC-USB");
        let target = secret_target.to_string_lossy().into_owned();
        let arguments = args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            &target,
        ]);

        let (session, path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace USB sintetica");
        let result = session.scoped(|| super::execute_command(&arguments, &mut |_| {}));
        let secret_option_arguments =
            args(&["export-usb", "--api-key", "SECRET-SYNTHETIC-USB-OPTION"]);
        let invalid =
            session.scoped(|| super::execute_command(&secret_option_arguments, &mut |_| {}));
        session.finish(Component::Cli).expect("chiusura trace USB");
        assert_eq!(result.status, 1);
        assert!(result.stdout.contains("sovrapposta a un percorso protetto"));
        assert_eq!(invalid.status, 2);

        let log = fs::read_to_string(path).expect("log Trace USB");
        assert!(!log.contains("SECRET-SYNTHETIC-USB"));
        assert!(!log.contains("SECRET-SYNTHETIC-USB-OPTION"));
        assert!(log.contains("secret_omitted"));
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();
        for function in [
            "cli::commands::parse_usb_target_arguments",
            "cli::commands::validate_usb_output_paths",
            "cli::commands::paths_overlap",
            "cli::commands::normalized_absolute_path",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .unwrap_or_else(|| panic!("span mancante: {function}"));
            assert!(entry["parent_call_id"].is_number(), "{function}");
            assert!(
                records.iter().any(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                }),
                "uscita correlata assente: {function}"
            );
        }
        let overlap_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "cli::commands::validate_usb_output_paths"
            })
            .expect("risultato validazione USB");
        assert!(overlap_exit["result"].to_string().contains("sovrapposta"));

        let (events, events_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Events)
                .expect("sessione Eventi USB sintetica");
        events.scoped(|| super::execute_command(&arguments, &mut |_| {}));
        events.finish(Component::Cli).expect("chiusura Eventi USB");
        let events_log = fs::read_to_string(events_path).expect("log Eventi USB");
        assert!(!events_log.contains("SECRET-SYNTHETIC-USB"));
        assert!(!events_log.contains("cli::commands::validate_usb_output_paths"));
    }

    #[test]
    fn trace_cli_dispatch_and_command_result_factories_record_structured_spans() {
        let temp = TestDirectory::new();
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");

        let help_args = args(&["--help"]);
        let help_result = session.scoped(|| super::execute_command(&help_args, &mut |_| {}));
        assert_eq!(help_result.status, 0);
        assert_eq!(
            help_result.stdout,
            format!("{}{}", super::HELP, super::EXTRA_COMMAND_HELP)
        );
        assert!(help_result.stderr.is_empty());

        let unknown_args = args(&["COMANDO-SINTETICO-UNKNOWN"]);
        let usage_result = session.scoped(|| super::execute_command(&unknown_args, &mut |_| {}));
        assert_eq!(usage_result.status, 2);
        assert!(usage_result.stdout.is_empty());
        assert_eq!(
            usage_result.stderr,
            "sanikey: errore: comando non supportato: COMANDO-SINTETICO-UNKNOWN\n"
        );
        assert!(session.scoped(|| help_result != usage_result));
        const SECRET: &str = "synthetic-comparison-secret";
        let secret_result = session.scoped(|| {
            CommandResult::operation_error(super::OperationError::new_secret(
                sanikey_core::operation::ErrorCode::Configuration,
                SECRET,
            ))
        });
        assert!(session.scoped(|| secret_result != help_result));
        session.scoped(|| {
            let error = super::OperationError::new_secret(
                sanikey_core::operation::ErrorCode::Configuration,
                SECRET,
            );
            let text = String::from("errore sintetico");
            assert_eq!(super::CommandOperationError::message(&error), SECRET);
            assert_eq!(super::CommandOperationError::message(&&error), SECRET);
            assert!(super::CommandOperationError::trace_projection(&&error).is_some());
            assert_eq!(super::CommandOperationError::message(&text), text);
            assert_eq!(super::CommandOperationError::message(&&text), text);
            assert_eq!(
                super::CommandOperationError::message(&"errore sintetico"),
                text
            );
        });

        let operation_result =
            session.scoped(|| CommandResult::operation_error("errore sintetico operativo"));
        assert_eq!(operation_result.status, 1);
        assert_eq!(
            operation_result.stdout,
            "ERRORE: errore sintetico operativo\n"
        );
        assert!(operation_result.stderr.is_empty());

        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);
        let log = fs::read_to_string(log_path).expect("log Trace leggibile");
        let records: Vec<Value> = log
            .lines()
            .map(|record| serde_json::from_str(record).expect("record JSON valido"))
            .collect();
        assert!(!log.contains(SECRET));
        for function in [
            "cli::OperationError::message",
            "cli::BorrowedOperationError::message",
            "cli::String::message",
            "cli::BorrowedString::message",
            "cli::BorrowedStr::message",
            "cli::CommandOperationError::trace_projection",
            "cli::OperationError::trace_projection",
            "cli::BorrowedOperationError::trace_projection",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .expect("ingresso messaggio CLI");
            assert!(
                records.iter().any(|record| {
                    record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                }),
                "uscita correlata {function}"
            );
        }
        let equality_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter" && record["function"] == "cli::CommandResult::eq"
            })
            .expect("ingresso confronto risultati");
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["call_id"] == equality_entry["call_id"]
                && record["result"] == json!({"kind":"data","value":false})
        }));

        let assert_span = |function: &str,
                           expected_arguments: Value,
                           expected_result: Value,
                           parent: Option<u64>| {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(entries.len(), 1, "entry univoca {function}");
            let entry = entries[0];
            match parent {
                Some(parent_id) => assert_eq!(
                    application_parent(&records, entry),
                    Some(parent_id),
                    "parent di {function}"
                ),
                None => assert_eq!(application_parent(&records, entry), None),
            }
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect();
            assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
            assert_eq!(exits[0]["outcome"], "returned");
            assert!(exits[0]["duration_ms"].as_u64().is_some());
            assert_eq!(exits[0]["result"], expected_result);
            call_id
        };

        let help_id = assert_span(
            "cli::execute_command",
            json!([
                {"name":"args", "content":{"kind":"data", "value":["--help"]}},
                {"name":"report_progress_notice", "content":{"kind":"omitted", "reason":"unsupported_type"}},
            ]),
            json!({
                "kind":"data",
                "value":[
                    {"name":"stdout", "content":{"kind":"data", "value":format!("{}{}", super::HELP, super::EXTRA_COMMAND_HELP)}},
                    {"name":"stderr", "content":{"kind":"data", "value":""}},
                    {"name":"status", "content":{"kind":"data", "value":0}},
                ]
            }),
            None,
        );
        let success_id = assert_span(
            "cli::CommandResult::success",
            json!([
                {"name":"stdout_bytes", "content":{"kind":"data", "value":super::HELP.len() + super::EXTRA_COMMAND_HELP.len()}},
                {"name":"stderr_bytes", "content":{"kind":"data", "value":0}},
            ]),
            json!({"kind":"data", "value":0}),
            Some(help_id),
        );
        let unknown_id = assert_span(
            "cli::execute_command",
            json!([
                {"name":"args", "content":{"kind":"data", "value":["COMANDO-SINTETICO-UNKNOWN"]}},
                {"name":"report_progress_notice", "content":{"kind":"omitted", "reason":"unsupported_type"}},
            ]),
            json!({
                "kind":"data",
                "value":[
                    {"name":"stdout", "content":{"kind":"data", "value":""}},
                    {"name":"stderr", "content":{"kind":"data", "value":"sanikey: errore: comando non supportato: COMANDO-SINTETICO-UNKNOWN\n"}},
                    {"name":"status", "content":{"kind":"data", "value":2}},
                ]
            }),
            None,
        );
        let usage_id = assert_span(
            "cli::CommandResult::usage_error",
            json!([{
                "name":"message",
                "content":{"kind":"data", "value":"comando non supportato: COMANDO-SINTETICO-UNKNOWN"},
            }]),
            json!({"kind":"data", "value":2}),
            Some(unknown_id),
        );
        let operation_id = assert_span(
            "cli::CommandResult::operation_error",
            json!([{
                "name":"message",
                "content":{"kind":"data", "value":"errore sintetico operativo"},
            }]),
            json!({"kind":"data", "value":1}),
            None,
        );
        let call_ids = [help_id, success_id, unknown_id, usage_id, operation_id];
        assert_eq!(
            call_ids
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            call_ids.len(),
            "call_id distinti per tutti gli span sintetici"
        );
    }

    #[test]
    fn trace_build_argument_parsers_record_redacted_inputs_and_errors() {
        let temp = TestDirectory::new();
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");

        let patient_success_args = args(&[
            "synthetic-person",
            "--config",
            "/synthetic/accounts.toml",
            "--mode",
            "full",
            "--repo-root",
            "/synthetic/repository",
            "-O",
            "-q",
        ]);
        let patient_success = session
            .scoped(|| super::parse_build_patient_args(&patient_success_args))
            .expect("argomenti build-patient validi");
        assert_eq!(patient_success.0, "synthetic-person");
        assert_eq!(
            patient_success.1.as_deref(),
            Some(Path::new("/synthetic/accounts.toml"))
        );
        assert_eq!(patient_success.2.mode, super::BuildMode::Full);
        assert!(patient_success.2.force_pdf_ocr);
        assert!(patient_success.2.no_progress);
        assert_eq!(
            patient_success.2.repo_root.as_deref(),
            Some(Path::new("/synthetic/repository"))
        );

        let patient_error_args = args(&["--api-key", "PRIVATE-SYNTHETIC-PARSER-SECRET"]);
        let patient_error = session.scoped(|| super::parse_build_patient_args(&patient_error_args));
        assert!(
            patient_error
                .as_ref()
                .expect_err("opzione build-patient non riconosciuta")
                .contains("opzione non riconosciuta")
        );

        let all_success_args = args(&[
            "/synthetic/accounts-all.toml",
            "--mode=incremental",
            "--repo-root=/synthetic/repository-all",
            "-O",
        ]);
        let all_success = session
            .scoped(|| super::parse_build_all_args(&all_success_args))
            .expect("argomenti build-all validi");
        assert_eq!(
            all_success.0.as_deref(),
            Some(Path::new("/synthetic/accounts-all.toml"))
        );
        assert_eq!(all_success.1.mode, super::BuildMode::Incremental);
        assert!(all_success.1.force_pdf_ocr);
        assert_eq!(
            all_success.1.repo_root.as_deref(),
            Some(Path::new("/synthetic/repository-all"))
        );

        let all_error_args = args(&["--mode=api_key=PRIVATE-SYNTHETIC-PARSER-SECRET"]);
        let all_error = session.scoped(|| super::parse_build_all_args(&all_error_args));
        assert!(
            all_error
                .as_ref()
                .expect_err("modalità build-all non valida")
                .contains("modalità non valida")
        );

        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);
        let log = fs::read_to_string(log_path).expect("log Trace leggibile");
        assert!(!log.contains("PRIVATE-SYNTHETIC-PARSER-SECRET"));
        assert!(log.contains("api_key=[secret_omitted]"));

        let records: Vec<Value> = log
            .lines()
            .map(|record| serde_json::from_str(record).expect("record JSON valido"))
            .collect();
        let assert_span = |function: &str, arguments: &[&str], expected_result: Value| {
            let expected_arguments = json!([
                {
                    "name":"argument_count",
                    "content":{"kind":"data", "value":arguments.len()},
                },
                {
                    "name":"args",
                    "content":{"kind":"data", "value":arguments},
                },
            ]);
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(entries.len(), 1, "entry univoca {function}");
            let entry = entries[0];
            assert_eq!(application_parent(&records, entry), None);
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect();
            assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
            let exit = exits[0];
            assert_eq!(exit["outcome"], "returned");
            assert!(exit["duration_ms"].as_u64().is_some());
            assert_eq!(exit["result"], expected_result);
            call_id
        };
        let patient_success_args = [
            "synthetic-person",
            "--config",
            "/synthetic/accounts.toml",
            "--mode",
            "full",
            "--repo-root",
            "/synthetic/repository",
            "-O",
            "-q",
        ];
        let patient_success_id = assert_span(
            "cli::parse_build_patient_args",
            &patient_success_args,
            json!({
                "kind":"data",
                "value":[
                    {"name":"state", "content":{"kind":"data", "value":"success"}},
                    {"name":"person_id", "content":{"kind":"data", "value":"synthetic-person"}},
                    {"name":"mode", "content":{"kind":"data", "value":"Full"}},
                    {"name":"force_pdf_ocr", "content":{"kind":"data", "value":true}},
                    {"name":"no_progress", "content":{"kind":"data", "value":true}},
                    {"name":"config_path", "content":{"kind":"data", "value":{"encoding":"utf8", "value":"/synthetic/accounts.toml"}}},
                    {"name":"repo_root", "content":{"kind":"data", "value":{"encoding":"utf8", "value":"/synthetic/repository"}}},
                ]
            }),
        );
        let patient_error_args = ["--api-key", "[secret_omitted]"];
        let patient_error_id = assert_span(
            "cli::parse_build_patient_args",
            &patient_error_args,
            json!({
                "kind":"data",
                "value":[
                    {"name":"state", "content":{"kind":"data", "value":"error"}},
                    {"name":"error", "content":{"kind":"data", "value":"opzione non riconosciuta per build-patient: --api-key"}},
                ]
            }),
        );
        let all_success_args = [
            "/synthetic/accounts-all.toml",
            "--mode=incremental",
            "--repo-root=/synthetic/repository-all",
            "-O",
        ];
        let all_success_id = assert_span(
            "cli::parse_build_all_args",
            &all_success_args,
            json!({
                "kind":"data",
                "value":[
                    {"name":"state", "content":{"kind":"data", "value":"success"}},
                    {"name":"mode", "content":{"kind":"data", "value":"Incremental"}},
                    {"name":"force_pdf_ocr", "content":{"kind":"data", "value":true}},
                    {"name":"no_progress", "content":{"kind":"data", "value":false}},
                    {"name":"config_path", "content":{"kind":"data", "value":{"encoding":"utf8", "value":"/synthetic/accounts-all.toml"}}},
                    {"name":"repo_root", "content":{"kind":"data", "value":{"encoding":"utf8", "value":"/synthetic/repository-all"}}},
                ]
            }),
        );
        let all_error_args = ["--mode=api_key=[secret_omitted]"];
        let all_error_id = assert_span(
            "cli::parse_build_all_args",
            &all_error_args,
            json!({
                "kind":"data",
                "value":[
                    {"name":"state", "content":{"kind":"data", "value":"error"}},
                    {"name":"error", "content":{"kind":"data", "value":"modalità non valida: api_key=[secret_omitted]; scegliere full, incremental o validation"}},
                ]
            }),
        );
        let mut parser_ids = vec![
            patient_success_id,
            patient_error_id,
            all_success_id,
            all_error_id,
        ];
        parser_ids.sort_unstable();
        parser_ids.dedup();
        assert_eq!(parser_ids.len(), 4, "call_id parser distinti");

        for (parent_id, expected_mode, expected_result) in [
            (
                patient_success_id,
                "full",
                json!({"kind":"data", "value":"Full"}),
            ),
            (
                all_success_id,
                "incremental",
                json!({"kind":"data", "value":"Incremental"}),
            ),
            (
                all_error_id,
                "api_key=[secret_omitted]",
                json!({
                    "kind":"data",
                    "value":[
                        {"name":"state", "content":{"kind":"data", "value":"error"}},
                        {"name":"success", "content":{"kind":"data", "value":false}},
                        {"name":"error", "content":{"kind":"data", "value":"modalità non valida: api_key=[secret_omitted]; scegliere full, incremental o validation"}},
                    ]
                }),
            ),
        ] {
            let mode_entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == "cli::parse_mode"
                        && application_parent(&records, record) == Some(parent_id)
                        && record["arguments"]
                            == json!([{
                                "name":"mode",
                                "content":{"kind":"data", "value":expected_mode}
                            }])
                })
                .collect();
            assert_eq!(mode_entries.len(), 1, "parse_mode figlio di #{parent_id}");
            let mode_id = mode_entries[0]["call_id"]
                .as_u64()
                .expect("call_id parse_mode numerico");
            let mode_exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "cli::parse_mode"
                        && record["call_id"].as_u64() == Some(mode_id)
                })
                .collect();
            assert_eq!(mode_exits.len(), 1, "exit correlata parse_mode#{mode_id}");
            assert_eq!(mode_exits[0]["outcome"], "returned");
            assert!(mode_exits[0]["duration_ms"].as_u64().is_some());
            assert_eq!(mode_exits[0]["result"], expected_result);
        }
    }

    #[test]
    fn trace_cli_argument_helpers_record_inputs_errors_and_parent_links() {
        let temp = TestDirectory::new();
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");

        let patient_success_args = args(&[
            "synthetic-person",
            "--config=/synthetic/accounts.toml",
            "--mode",
            "full",
        ]);
        session
            .scoped(|| super::parse_build_patient_args(&patient_success_args))
            .expect("argomenti validi");

        let patient_duplicate_args = args(&["synthetic-first", "synthetic-second"]);
        assert!(
            session
                .scoped(|| super::parse_build_patient_args(&patient_duplicate_args))
                .is_err()
        );

        let config_empty_args = args(&["synthetic-person", "--config="]);
        assert!(
            session
                .scoped(|| super::parse_build_patient_args(&config_empty_args))
                .is_err()
        );

        let mode_error_args = args(&["synthetic-person", "--mode=unknown-synthetic-mode"]);
        assert!(
            session
                .scoped(|| super::parse_build_patient_args(&mode_error_args))
                .is_err()
        );

        let next_value_error_args = args(&["synthetic-person", "--mode"]);
        assert!(
            session
                .scoped(|| super::parse_build_patient_args(&next_value_error_args))
                .is_err()
        );

        let config_duplicate_args = args(&["/synthetic/first.toml", "/synthetic/second.toml"]);
        assert!(
            session
                .scoped(|| super::parse_build_all_args(&config_duplicate_args))
                .is_err()
        );

        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);
        let log = fs::read_to_string(log_path).expect("log Trace leggibile");
        let records: Vec<Value> = log
            .lines()
            .map(|record| serde_json::from_str(record).expect("record JSON valido"))
            .collect();

        let root_call = |function: &str, input: &[&str]| {
            let expected_arguments = json!([
                {"name":"argument_count", "content":{"kind":"data", "value":input.len()}},
                {"name":"args", "content":{"kind":"data", "value":input}},
            ]);
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(
                entries.len(),
                1,
                "entry parser univoca {function} {input:?}; actual: {:?}",
                records
                    .iter()
                    .filter(|record| record["type"] == "function_enter"
                        && record["function"] == function)
                    .map(|record| &record["arguments"])
                    .collect::<Vec<_>>()
            );
            assert_eq!(application_parent(&records, entries[0]), None);
            entries[0]["call_id"]
                .as_u64()
                .expect("call_id parser numerico")
        };
        let helper_call =
            |function: &str, expected_arguments: Value, expected_result: Value, parent_id: u64| {
                let entries: Vec<_> = records
                    .iter()
                    .filter(|record| {
                        record["type"] == "function_enter"
                            && record["function"] == function
                            && record["arguments"] == expected_arguments
                            && application_parent(&records, record) == Some(parent_id)
                    })
                    .collect();
                assert_eq!(
                    entries.len(),
                    1,
                    "entry figlia univoca {function}#{parent_id}"
                );
                let call_id = entries[0]["call_id"]
                    .as_u64()
                    .expect("call_id helper numerico");
                let exits: Vec<_> = records
                    .iter()
                    .filter(|record| {
                        record["type"] == "function_exit"
                            && record["function"] == function
                            && record["call_id"].as_u64() == Some(call_id)
                    })
                    .collect();
                assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
                assert_eq!(exits[0]["outcome"], "returned");
                assert!(exits[0]["duration_ms"].as_u64().is_some());
                assert_eq!(exits[0]["result"], expected_result);
                call_id
            };
        let error_result = |message: &str| {
            json!({"kind":"data", "value":[
                {"name":"state", "content":{"kind":"data", "value":"error"}},
                {"name":"success", "content":{"kind":"data", "value":false}},
                {"name":"error", "content":{"kind":"data", "value":message}},
            ]})
        };

        let patient_success_id = root_call(
            "cli::parse_build_patient_args",
            &[
                "synthetic-person",
                "--config=/synthetic/accounts.toml",
                "--mode",
                "full",
            ],
        );
        let patient_duplicate_id = root_call(
            "cli::parse_build_patient_args",
            &["synthetic-first", "synthetic-second"],
        );
        let config_empty_id = root_call(
            "cli::parse_build_patient_args",
            &["synthetic-person", "--config="],
        );
        let mode_error_id = root_call(
            "cli::parse_build_patient_args",
            &["synthetic-person", "--mode=unknown-synthetic-mode"],
        );
        let next_value_error_id = root_call(
            "cli::parse_build_patient_args",
            &["synthetic-person", "--mode"],
        );
        let config_duplicate_id = root_call(
            "cli::parse_build_all_args",
            &["/synthetic/first.toml", "/synthetic/second.toml"],
        );

        let mut ids = vec![
            patient_success_id,
            patient_duplicate_id,
            config_empty_id,
            mode_error_id,
            next_value_error_id,
            config_duplicate_id,
        ];
        ids.push(helper_call(
            "cli::set_patient_id",
            json!([
                {"name":"person_id", "content":{"kind":"data", "value":"synthetic-person"}},
                {"name":"target_state", "content":{"kind":"data", "value":"empty"}},
                {"name":"target_value", "content":{"kind":"data", "value":null}},
            ]),
            json!({"kind":"data", "value":true}),
            patient_success_id,
        ));
        ids.push(helper_call(
            "cli::ensure_value",
            json!([
                {"name":"option", "content":{"kind":"data", "value":"--config"}},
                {"name":"value", "content":{"kind":"data", "value":"/synthetic/accounts.toml"}},
            ]),
            json!({"kind":"data", "value":true}),
            patient_success_id,
        ));
        ids.push(helper_call(
            "cli::next_value",
            json!([
                {"name":"option", "content":{"kind":"data", "value":"--mode"}},
                {"name":"argument_count", "content":{"kind":"data", "value":4}},
                {"name":"index", "content":{"kind":"data", "value":2}},
                {"name":"args", "content":{"kind":"data", "value":["synthetic-person", "--config=/synthetic/accounts.toml", "--mode", "full"]}},
            ]),
            json!({"kind":"data", "value":"full"}),
            patient_success_id,
        ));
        ids.push(helper_call(
            "cli::parse_mode",
            json!([{"name":"mode", "content":{"kind":"data", "value":"full"}}]),
            json!({"kind":"data", "value":"Full"}),
            patient_success_id,
        ));
        ids.push(helper_call(
            "cli::set_patient_id",
            json!([
                {"name":"person_id", "content":{"kind":"data", "value":"synthetic-second"}},
                {"name":"target_state", "content":{"kind":"data", "value":"set"}},
                {"name":"target_value", "content":{"kind":"data", "value":"synthetic-first"}},
            ]),
            error_result("è consentito un solo argomento persona"),
            patient_duplicate_id,
        ));
        ids.push(helper_call(
            "cli::ensure_value",
            json!([
                {"name":"option", "content":{"kind":"data", "value":"--config"}},
                {"name":"value", "content":{"kind":"data", "value":""}},
            ]),
            error_result("--config: atteso un argomento"),
            config_empty_id,
        ));
        ids.push(helper_call(
            "cli::parse_mode",
            json!([{"name":"mode", "content":{"kind":"data", "value":"unknown-synthetic-mode"}}]),
            error_result("modalità non valida: unknown-synthetic-mode; scegliere full, incremental o validation"),
            mode_error_id,
        ));
        ids.push(helper_call(
            "cli::next_value",
            json!([
                {"name":"option", "content":{"kind":"data", "value":"--mode"}},
                {"name":"argument_count", "content":{"kind":"data", "value":2}},
                {"name":"index", "content":{"kind":"data", "value":1}},
                {"name":"args", "content":{"kind":"data", "value":["synthetic-person", "--mode"]}},
            ]),
            error_result("--mode: atteso un argomento"),
            next_value_error_id,
        ));
        ids.push(helper_call(
            "cli::set_config_path",
            json!([
                {"name":"config_path", "content":{"kind":"data", "value":"/synthetic/second.toml"}},
                {"name":"target_state", "content":{"kind":"data", "value":"set"}},
                {"name":"target_value", "content":{"kind":"data", "value":"/synthetic/first.toml"}},
            ]),
            error_result("è consentito un solo percorso di configurazione"),
            config_duplicate_id,
        ));
        ids.push(helper_call(
            "cli::set_config_path",
            json!([
                {"name":"config_path", "content":{"kind":"data", "value":"/synthetic/first.toml"}},
                {"name":"target_state", "content":{"kind":"data", "value":"empty"}},
                {"name":"target_value", "content":{"kind":"data", "value":null}},
            ]),
            json!({"kind":"data", "value":true}),
            config_duplicate_id,
        ));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 16, "call_id univoci tra parser e helper");
    }

    #[test]
    fn trace_records_unclassified_command_text_with_explicit_consent() {
        let temp = TestDirectory::new();
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            temp.0.to_str().unwrap(),
            "COMANDO-PRIVATO-SINTETICO",
        ]));
        assert_eq!(result.status, 2);
        let entry = fs::read_dir(&temp.0).unwrap().next().unwrap().unwrap();
        let log = fs::read_to_string(entry.path()).unwrap();
        assert!(log.contains("COMANDO-PRIVATO-SINTETICO"));
        assert!(log.contains("\"function\":\"cli::execute_command\""));
    }

    #[test]
    fn trace_redacts_identified_secrets_but_preserves_cli_output() {
        let temp = TestDirectory::new();
        let secret = "SECRET-SYNTHETIC-CLI";
        let argument = format!("api_key={secret}");
        let result = execute(&[
            "--log-level=trace".to_owned(),
            "--confirm-sensitive-logging".to_owned(),
            "--log-dir".to_owned(),
            temp.0.to_str().expect("path UTF-8").to_owned(),
            argument.clone(),
        ]);

        assert_eq!(result.status, 2);
        assert!(result.stderr.contains(&argument));
        let log = read_log(&temp.0);
        assert!(!log.contains(secret));
        assert!(log.contains("secret_omitted"));
        assert!(log.contains("cli::CommandResult::usage_error"));
    }

    #[test]
    fn trace_cli_redaction_helpers_are_nested_without_relogging_secrets() {
        let temp = TestDirectory::new();
        let secret = "SECRET-SYNTHETIC-REENTRANT-CLI";
        let secret_argument = format!("api_key={secret}");
        let secret_args = vec![secret_argument.clone()];
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace per helper CLI");

        session.scoped(|| {
            let (_, classification) = super::classify_cli_arguments(&secret_args);
            let context = super::CliRedactionContext::enter_classification(classification);
            let redacted_args = super::redact_cli_arguments(&secret_args);
            assert!(!redacted_args.join(" ").contains(secret));
            let redacted_text = super::redact_cli_text(&secret_argument, &secret_args);
            assert!(!redacted_text.contains(secret));
            let projected = super::trace_text(&secret_argument).to_json();
            assert!(!projected.to_string().contains(secret));

            let result = CommandResult::success(format!("password = \"{secret}\""), String::new());
            let debug = format!("{result:?}");
            assert!(debug.contains(secret), "la formattazione CLI non cambia");
            drop(context);
        });
        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);

        let log = fs::read_to_string(&log_path).expect("log Trace dei helper CLI");
        assert!(
            !log.contains(secret),
            "un segreto sintetico è finito nel log"
        );
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();
        for function in [
            "cli::classify_cli_arguments",
            "cli::classify_cli_secrets",
            "cli::classify_additional_cli_arguments",
            "cli::secret_assignment_value",
            "cli::CliRedactionContext::enter_classification",
            "cli::CliRedactionContext::drop",
            "cli::redact_cli_arguments",
            "cli::redact_cli_arguments_with_classification",
            "cli::redact_cli_text",
            "cli::redact_cli_text_with_secrets",
            "cli::redact_known_cli_secrets",
            "cli::trace_text",
            "cli::trace_cli_text",
            "cli::CommandResult::Debug::fmt",
        ] {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter" && record["function"] == function
                })
                .collect();
            assert!(!entries.is_empty(), "entry mancante per {function}");
            for entry in entries {
                let call_id = entry["call_id"].as_u64().expect("call id numerico");
                assert!(
                    records.iter().any(|record| {
                        record["type"] == "function_exit"
                            && record["function"] == function
                            && record["call_id"].as_u64() == Some(call_id)
                            && record["outcome"] == "returned"
                    }),
                    "exit mancante per {function}#{call_id}"
                );
            }
        }
    }

    #[test]
    fn trace_option_parsers_remain_outside_the_session_bootstrap_boundary() {
        let temp = TestDirectory::new();
        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            temp.0.to_str().expect("path UTF-8"),
            "info",
        ]));
        assert_eq!(result.status, 0);

        let log = read_log(&temp.0);
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();
        for function in [
            "cli::execute_with_progress_notice",
            "cli::parse_log_arguments",
            "cli::parse_log_level",
        ] {
            assert!(
                !records.iter().any(|record| {
                    record["type"] == "function_enter" && record["function"] == function
                }),
                "bootstrap fuori sessione inatteso: {function}"
            );
        }
        assert!(records.iter().any(|record| {
            record["type"] == "function_enter" && record["function"] == "cli::execute_command"
        }));
    }

    #[test]
    fn scoped_log_option_parsers_trace_only_redacted_summaries() {
        let temp = TestDirectory::new();
        let (session, path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");
        let private_directory = temp.0.join("PRIVATE-CLI-LOG-DIRECTORY");
        let raw_args = vec![
            "--log-level=trace".to_owned(),
            "--confirm-sensitive-logging".to_owned(),
            "--log-dir".to_owned(),
            private_directory.to_string_lossy().into_owned(),
            "build-patient".to_owned(),
            "PRIVATE-PATIENT-ID".to_owned(),
        ];

        session.scoped(|| {
            let (parsed, command_args) =
                super::parse_log_arguments(&raw_args).expect("opzioni log valide");
            assert_eq!(parsed.level, Some(Level::Trace));
            assert_eq!(
                parsed.directory.as_deref(),
                Some(private_directory.as_path())
            );
            assert!(parsed.confirmed_sensitive);
            assert_eq!(command_args, ["build-patient", "PRIVATE-PATIENT-ID"]);
            assert_eq!(super::parse_log_level("diagnostic"), Ok(Level::Diagnostic));
            assert_eq!(
                super::parse_log_arguments(&args(&["--log-level=PRIVATE-INVALID-LEVEL"])),
                Err("livello log non valido: scegliere events, diagnostic o trace".to_owned())
            );
            let result = super::execute_with_progress_notice(&args(&["info"]), |_| {});
            assert_eq!(result.status, 0);
            assert!(result.stdout.contains("progetto=sanikey\n"));
        });
        session
            .finish(Component::Cli)
            .expect("chiudi sessione Trace");

        let log = fs::read_to_string(&path).expect("leggi Trace sintetico");
        assert!(!log.contains("PRIVATE-CLI-LOG-DIRECTORY"));
        assert!(!log.contains("PRIVATE-PATIENT-ID"));
        assert!(!log.contains("PRIVATE-INVALID-LEVEL"));
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect();
        for function in ["cli::parse_log_arguments", "cli::parse_log_level"] {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter" && record["function"] == function
                })
                .collect();
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit" && record["function"] == function
                })
                .collect();
            assert!(!entries.is_empty(), "manca entry Trace per {function}");
            assert_eq!(
                entries.len(),
                exits.len(),
                "span sbilanciata per {function}"
            );
            for entry in entries {
                assert!(exits.iter().any(|exit| exit["call_id"] == entry["call_id"]));
            }
        }
        assert!(records.iter().any(|record| {
            record["type"] == "function_enter"
                && record["function"] == "cli::execute_with_progress_notice"
        }));
        drop(session);
        fs::remove_file(path).expect("rimuovi Trace sintetico");
    }

    #[test]
    fn trace_redacts_secret_assignment_in_build_result_patient_id() {
        let temp = TestDirectory::new();
        let secret = "SECRET-SYNTHETIC-PATIENT-ID";
        let patient_id = format!("api_key={secret}");
        let result = PatientBuildResult {
            patient_id: patient_id.clone(),
            build_root: temp.0.join("build"),
            counts: Default::default(),
            duplicates: 0,
            warnings: 0,
            warning_messages: Vec::new(),
            database: temp.0.join("build/database.sqlite"),
            manifest: temp.0.join("build/manifest.json"),
            checksums: temp.0.join("build/checksums.json"),
            report: temp.0.join("build/report.json"),
        };
        let (session, _) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione sintetica");

        let stdout = session.scoped(|| format_build_result(&result));
        session.finish(Component::Cli).expect("chiusura sessione");

        assert!(stdout.contains(&patient_id));
        let log = read_log(&temp.0);
        assert!(!log.contains(secret));
        assert!(log.contains("secret_omitted"));
        assert!(log.contains("cli::format_build_result"));
    }

    #[test]
    fn trace_format_build_result_records_complete_input_and_helper_results() {
        let temp = TestDirectory::new();
        let secret = "SECRET-SYNTHETIC-FORMAT-WARNING";
        let warning = format!("PDF sintetico api_key={secret}");
        let result = PatientBuildResult {
            patient_id: "synthetic-person".to_owned(),
            build_root: temp.0.join("synthetic-build"),
            counts: sanikey_core::build::BuildCounts {
                documents: 7,
                derived_documents: 2,
                dicom_instances: 3,
                total_records: 12,
                extracted_documents: 5,
                cached_documents: 4,
            },
            duplicates: 1,
            warnings: 2,
            warning_messages: vec![warning.clone(), "avviso sintetico non mostrato".to_owned()],
            database: temp.0.join("synthetic-build/database.sqlite"),
            manifest: temp.0.join("synthetic-build/manifest.json"),
            checksums: temp.0.join("synthetic-build/checksums.json"),
            report: temp.0.join("synthetic-build/report.json"),
        };
        let expected_output = format!(
            "paziente=synthetic-person stato=ok\n\
             documenti=7 duplicati=1 avvisi=2\n\
             documenti_derivati=2 istanze_dicom=3 record_totali=12\n\
             documenti_estratti=5 documenti_cached=4\n\
             build_root={}\n\
             database={}\n\
             manifest={}\n\
             checksums={}\n\
             report={}\n\
             AVVISO: {warning}\n\
             Avvisi=vedi report\n",
            result.build_root.display(),
            result.database.display(),
            result.manifest.display(),
            result.checksums.display(),
            result.report.display(),
        );
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");

        let output = session.scoped(|| format_build_result(&result));
        assert_eq!(output, expected_output);
        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);

        let log = fs::read_to_string(log_path).expect("log Trace leggibile");
        assert!(!log.contains(secret), "il segreto non deve entrare nel log");
        let records: Vec<Value> = log
            .lines()
            .map(|record| serde_json::from_str(record).expect("record JSON valido"))
            .collect();
        let assert_span = |function: &str,
                           expected_arguments: Value,
                           expected_result: Value,
                           parent: Option<u64>| {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(entries.len(), 1, "entry univoca {function}");
            let entry = entries[0];
            match parent {
                Some(parent_id) => {
                    assert_eq!(application_parent(&records, entry), Some(parent_id))
                }
                None => assert_eq!(application_parent(&records, entry), None),
            }
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect();
            assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
            assert_eq!(exits[0]["outcome"], "returned");
            assert!(exits[0]["duration_ms"].as_u64().is_some());
            assert_eq!(exits[0]["result"], expected_result);
            call_id
        };
        let path_value = |path: &Path| {
            json!({
                "kind":"data",
                "value":{"encoding":"utf8", "value":path.display().to_string()},
            })
        };
        let counts_value = json!({
            "kind":"data",
            "value":[
                {"name":"documents", "content":{"kind":"data", "value":7}},
                {"name":"derived_documents", "content":{"kind":"data", "value":2}},
                {"name":"dicom_instances", "content":{"kind":"data", "value":3}},
                {"name":"total_records", "content":{"kind":"data", "value":12}},
                {"name":"extracted_documents", "content":{"kind":"data", "value":5}},
                {"name":"cached_documents", "content":{"kind":"data", "value":4}},
            ],
        });
        let format_id = assert_span(
            "cli::format_build_result",
            json!([
                {"name":"person_id", "content":{"kind":"data", "value":"synthetic-person"}},
                {"name":"build_root", "content":path_value(&result.build_root)},
                {"name":"counts", "content":counts_value},
                {"name":"duplicates", "content":{"kind":"data", "value":1}},
                {"name":"warning_count", "content":{"kind":"data", "value":2}},
                {"name":"warning_messages", "content":{"kind":"data", "value":[
                    {"name":"warning", "content":{"kind":"data", "value":"PDF sintetico api_key=[secret_omitted]"}},
                    {"name":"warning", "content":{"kind":"data", "value":"avviso sintetico non mostrato"}},
                ]}},
                {"name":"database", "content":path_value(&result.database)},
                {"name":"manifest", "content":path_value(&result.manifest)},
                {"name":"checksums", "content":path_value(&result.checksums)},
                {"name":"report", "content":path_value(&result.report)},
            ]),
            json!({
                "kind":"data",
                "value":super::redact_secret_assignments(&expected_output),
            }),
            None,
        );

        for path in [
            &result.build_root,
            &result.database,
            &result.manifest,
            &result.checksums,
            &result.report,
        ] {
            assert_span(
                "cli::display_path",
                json!([{"name":"path", "content":path_value(path)}]),
                json!({"kind":"data", "value":path.display().to_string()}),
                Some(format_id),
            );
        }
        let hidden_warning = "avviso sintetico non mostrato";
        for (message, expected_print) in [(warning.as_str(), true), (hidden_warning, false)] {
            assert_span(
                "cli::should_print_build_warning",
                json!([{
                    "name":"warning",
                    "content":{"kind":"data", "value":super::redact_secret_assignments(message)},
                }]),
                json!({"kind":"data", "value":expected_print}),
                Some(format_id),
            );
        }
        assert_span(
            "cli::relative_text",
            json!([{
                "name":"text",
                "content":{"kind":"data", "value":"PDF sintetico api_key=[secret_omitted]"},
            }]),
            json!({"kind":"data", "value":"PDF sintetico api_key=[secret_omitted]"}),
            Some(format_id),
        );
    }

    #[test]
    fn logging_options_require_a_level_and_recognized_values() {
        for options in [
            vec!["--log-dir", "/synthetic/logs", "info"],
            vec!["--log-level", "verbose", "info"],
            vec!["--confirm-sensitive-logging", "info"],
        ] {
            let result = execute(&args(&options));
            assert_eq!(result.status, 2);
            assert!(result.stdout.is_empty());
        }
    }

    #[test]
    fn unknown_commands_fail_with_usage_status() {
        let result = execute(&args(&["unknown-synthetic-command"]));

        assert_eq!(result.status, 2);
        assert!(result.stdout.is_empty());
        assert!(
            result
                .stderr
                .contains("comando non supportato: unknown-synthetic-command")
        );
    }

    #[test]
    fn validate_config_and_list_patients_use_synthetic_accounts() {
        let temp = TestDirectory::new();
        let config_path = write_config(
            &temp.0,
            &[
                ("patient-b", true),
                ("disabled", false),
                ("patient-a", true),
            ],
        );
        let validation = execute(&args(&[
            "validate-config",
            config_path.to_str().expect("config UTF-8"),
            "--repo-root",
            temp.0.to_str().expect("root UTF-8"),
        ]));
        assert_eq!(validation.status, 0);
        assert!(
            validation
                .stdout
                .contains("pazienti=3\nabilitati=2\nstato=ok")
        );

        let listing = execute(&args(&[
            "list-patients",
            config_path.to_str().expect("config UTF-8"),
            "--all",
        ]));
        assert_eq!(listing.status, 0);
        let first = listing.stdout.find("patient-a").expect("patient-a");
        let second = listing.stdout.find("patient-b").expect("patient-b");
        let disabled = listing.stdout.find("disabled").expect("disabled");
        assert!(first < second && second < disabled);
        assert!(listing.stdout.contains("disabilitato"));
    }

    #[test]
    fn scan_documents_writes_synthetic_csv_and_verbose_inventory() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let output_path = temp.0.join("reports/scan.csv");
        let result = execute(&args(&[
            "scan-documents",
            config_path.to_str().expect("config UTF-8"),
            "--no-stage-containers",
            "--verbose",
            "--output",
            output_path.to_str().expect("output UTF-8"),
            "--format",
            "csv",
        ]));
        assert_eq!(result.status, 0, "{}", result.stdout);
        assert!(
            result
                .stdout
                .contains("paziente=patient-a files=1 documenti=1")
        );
        assert!(result.stdout.contains("documenti_acquisiti=1"));
        assert!(result.stdout.contains("report.txt"));
        assert!(
            !result
                .stdout
                .contains(&temp.0.to_string_lossy().to_string())
        );
        let csv = fs::read_to_string(output_path).expect("CSV sintetico");
        assert!(csv.starts_with("paziente,tipo,categoria,data,titolo,sha256,path\n"));
        assert!(csv.contains("patient-a"));
    }

    #[test]
    fn scan_reports_staged_archive_counts_only_when_enabled() {
        use std::io::Write;

        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let archive = temp.0.join("patients/patient-a/documents/example.zip");
        let file = fs::File::create(archive).expect("archivio sintetico");
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("report.txt", zip::write::SimpleFileOptions::default())
            .expect("membro sintetico");
        writer.write_all(b"Synthetic report").expect("contenuto");
        writer.finish().expect("archivio completo");

        let staged = execute(&args(&[
            "scan-documents",
            config_path.to_str().expect("config UTF-8"),
        ]));
        assert_eq!(staged.status, 0, "{}", staged.stdout);
        assert!(
            staged
                .stdout
                .contains("archivi_preparati=1 membri_in_archivi=1 documenti_derivati=1")
        );

        let skipped = execute(&args(&[
            "scan-documents",
            config_path.to_str().expect("config UTF-8"),
            "--no-stage-containers",
        ]));
        assert_eq!(skipped.status, 0, "{}", skipped.stdout);
        assert!(!skipped.stdout.contains("archivi_preparati="));
    }

    #[test]
    fn scan_documents_preflights_broken_synthetic_archive_without_persisted_staging() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let archive = temp.0.join("patients/patient-a/documents/broken.zip");
        fs::write(&archive, b"not a zip archive").expect("archivio sintetico corrotto");
        let result = execute(&args(&[
            "scan-documents",
            config_path.to_str().expect("config UTF-8"),
            "--preflight",
            "--no-stage-containers",
        ]));
        assert_eq!(result.status, 0, "{}", result.stdout);
        assert!(result.stdout.contains("avvisi=1"));
        assert!(result.stdout.contains("AVVISO:"));
        assert!(!temp.0.join("generated/patient-a").exists());
    }

    #[test]
    fn process_dicom_reports_empty_synthetic_catalog() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let result = execute(&args(&[
            "process-dicom",
            config_path.to_str().expect("config UTF-8"),
            "--no-stage-containers",
            "--verbose",
        ]));
        assert_eq!(result.status, 0);
        assert!(result.stdout.contains("paziente=patient-a studi_dicom=0"));
    }

    #[test]
    fn process_dicom_nonverbose_lists_source_containers_and_omits_loose_files() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let documents = temp.0.join("patients/patient-a/documents");
        let archive = documents.join("records.zip");
        let file = fs::File::create(&archive).expect("archivio sintetico");
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("readme.txt", zip::write::SimpleFileOptions::default())
            .expect("membro sintetico");
        writer
            .write_all(b"No DICOM here")
            .expect("contenuto sintetico");
        writer.finish().expect("archivio completo");
        fs::write(documents.join("loose.dcm"), b"not a DICOM file")
            .expect("file sciolto sintetico");

        let result = execute(&args(&[
            "process-dicom",
            config_path.to_str().expect("config UTF-8"),
            "--no-progress",
        ]));

        assert_eq!(result.status, 0, "{}", result.stdout);
        let row = format!(
            "patient-a\tarchive\tnessuno studio DICOM\t{}",
            archive
                .strip_prefix(std::env::current_dir().expect("cwd"))
                .unwrap_or(&archive)
                .display()
        );
        assert!(
            result.stdout.lines().any(|line| line == row),
            "{}",
            result.stdout
        );
        assert!(!result.stdout.contains("loose.dcm"), "{}", result.stdout);
    }

    #[test]
    fn scan_and_extract_deduplicate_and_report_exclusions_and_warnings() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let config_text = fs::read_to_string(&config_path).expect("config sintetica leggibile");
        fs::write(
            &config_path,
            format!("{config_text}\n[global.ingestion]\nexclude_patterns = [\"ignored/**\"]\n"),
        )
        .expect("config con esclusione sintetica");
        let documents = temp.0.join("patients/patient-a/documents");
        fs::copy(
            documents.join("report.txt"),
            documents.join("duplicate.txt"),
        )
        .expect("duplicato sintetico");
        fs::write(documents.join("table.csv"), "a,b\n1,2\n").expect("CSV sintetico");
        fs::create_dir_all(documents.join("ignored")).expect("directory esclusa");
        fs::write(documents.join("ignored/skip.txt"), "excluded").expect("file escluso");
        let output_path = temp.0.join("scan.csv");

        let scan = execute(&args(&[
            "scan-documents",
            config_path.to_str().expect("config UTF-8"),
            "--no-stage-containers",
            "--no-progress",
            "--output",
            output_path.to_str().expect("output UTF-8"),
            "--format",
            "csv",
        ]));
        assert_eq!(scan.status, 0, "{}", scan.stdout);
        assert!(
            scan.stdout
                .contains("files=3 documenti=2 duplicati=1 avvisi=2 esclusi=1"),
            "{}",
            scan.stdout
        );
        assert!(
            scan.stdout
                .contains("contenuto documento duplicato saltato")
        );
        assert!(
            scan.stdout
                .contains("estrazione testo non supportata per .csv")
        );
        let csv = fs::read_to_string(&output_path).expect("CSV scansione leggibile");
        assert_eq!(csv.lines().count(), 3, "header più due documenti distinti");
        assert_ne!(csv.contains("duplicate.txt"), csv.contains("report.txt"));

        let extract = execute(&args(&[
            "extract-text",
            config_path.to_str().expect("config UTF-8"),
            "--patient",
            "patient-a",
        ]));
        assert_eq!(extract.status, 0, "{}", extract.stdout);
        assert_eq!(extract.stdout.matches("pagine=").count(), 2);
        assert!(
            extract
                .stdout
                .contains("estrazione testo non supportata per .csv")
        );
        assert_ne!(
            extract.stdout.contains("duplicate.txt"),
            extract.stdout.contains("report.txt")
        );
    }

    #[test]
    fn document_integrity_cli_writes_and_compares_synthetic_snapshots() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let snapshots = temp.0.join("snapshots");
        let snapshot_args = [
            "document-integrity",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "before",
            "--output-dir",
            snapshots.to_str().expect("snapshot dir UTF-8"),
        ];
        let before = execute(&args(&snapshot_args));
        assert_eq!(before.status, 0, "{}", before.stdout);
        assert!(snapshots.join("patient-a-before.sha256").is_file());

        let after = execute(&args(&[
            "document-integrity",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "after",
            "--output-dir",
            snapshots.to_str().expect("snapshot dir UTF-8"),
        ]));
        assert_eq!(after.status, 0);
        let check = execute(&args(&[
            "document-integrity",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "check",
            "--output-dir",
            snapshots.to_str().expect("snapshot dir UTF-8"),
        ]));
        assert_eq!(check.status, 0);

        fs::write(
            temp.0.join("patients/patient-a/documents/report.txt"),
            "Documento aggiornato",
        )
        .expect("modifica sintetica");
        let changed = execute(&args(&[
            "document-integrity",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "after",
            "--output-dir",
            snapshots.to_str().expect("snapshot dir UTF-8"),
        ]));
        assert_eq!(changed.status, 0);
        let check_changed = execute(&args(&[
            "document-integrity",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "check",
            "--output-dir",
            snapshots.to_str().expect("snapshot dir UTF-8"),
        ]));
        assert_eq!(check_changed.status, 1);
        assert!(check_changed.stdout.contains("stato=changed"));
    }

    #[test]
    fn resolve_aifa_handles_empty_synthetic_metadata_and_rejects_bad_options() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let result = execute(&args(&[
            "resolve-medication-leaflets",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "patient-a",
        ]));
        assert_eq!(result.status, 0);
        assert!(result.stdout.is_empty());

        let invalid = execute(&args(&[
            "resolve-medication-leaflets",
            "--select",
            "medication=zero",
            "patient-a",
        ]));
        assert_eq!(invalid.status, 2);
        assert!(invalid.stderr.contains("selezione AIFA non valida"));
    }

    #[test]
    fn aifa_review_candidates_require_selection_and_failed_query_preserves_reference() {
        assert_eq!(commands::automatic_aifa_candidate_choice(0, None), None);
        assert_eq!(commands::automatic_aifa_candidate_choice(1, None), Some(1));
        assert_eq!(
            commands::automatic_aifa_candidate_choice(0, Some(1)),
            Some(1)
        );

        let reference = MedicationLeaflet {
            medication_id: "medication-a".to_owned(),
            codice_sis: "sis-a".to_owned(),
            aic6: "123456".to_owned(),
            downloaded_at: None,
            source_fingerprint: None,
        };
        let mut references = vec![reference.clone()];
        assert!(!commands::refresh_aifa_reference_after_query(
            &mut references,
            "medication-a",
            true,
            false,
        ));
        assert_eq!(references.as_slice(), std::slice::from_ref(&reference));
        assert!(commands::refresh_aifa_reference_after_query(
            &mut references,
            "medication-a",
            true,
            true,
        ));
        assert!(references.is_empty());
    }

    #[test]
    fn aifa_interactive_review_input_matches_baseline_actions() {
        use commands::AifaReviewDecision;

        assert_eq!(
            commands::parse_aifa_review_input("2\n", 2),
            Some(AifaReviewDecision::Select(2))
        );
        assert_eq!(
            commands::parse_aifa_review_input("s", 2),
            Some(AifaReviewDecision::ManualSearch(String::new()))
        );
        assert_eq!(
            commands::parse_aifa_review_input("n", 0),
            Some(AifaReviewDecision::MarkNonAifa)
        );
        assert_eq!(
            commands::parse_aifa_review_input("r", 0),
            Some(AifaReviewDecision::Reject)
        );
        for command in ["q", "x", "esc"] {
            assert_eq!(
                commands::parse_aifa_review_input(command, 2),
                Some(AifaReviewDecision::Exit)
            );
        }
        assert_eq!(commands::parse_aifa_review_input("3", 2), None);
        assert_eq!(commands::parse_aifa_review_input("1", 0), None);
    }

    #[test]
    fn aifa_interactive_review_uses_pty_for_selection_and_exit_without_saving() {
        const MODE: &str = "SANIKEY_AIFA_PTY_TEST_MODE";
        const ROOT: &str = "SANIKEY_AIFA_PTY_TEST_ROOT";
        fn synthetic_search(
            _medication: &sanikey_core::metadata::Medication,
            _query: Option<&str>,
        ) -> Option<sanikey_core::aifa::AifaCandidateSearch> {
            let candidates = vec![
                sanikey_core::aifa::AifaCandidate {
                    title: "Farmaco sintetico 10 mg".to_owned(),
                    codice_sis: "123".to_owned(),
                    aic6: "000001".to_owned(),
                    active_ingredients: vec!["principio sintetico".to_owned()],
                    form: Some("compressa".to_owned()),
                    strength: Some("10 mg".to_owned()),
                    company: None,
                    atc: Vec::new(),
                    routes: Vec::new(),
                    packages: Vec::new(),
                    mismatches: vec!["dosaggio".to_owned()],
                },
                sanikey_core::aifa::AifaCandidate {
                    title: "Farmaco sintetico 20 mg".to_owned(),
                    codice_sis: "123".to_owned(),
                    aic6: "000002".to_owned(),
                    active_ingredients: vec!["principio sintetico".to_owned()],
                    form: Some("compressa".to_owned()),
                    strength: Some("20 mg".to_owned()),
                    company: None,
                    atc: Vec::new(),
                    routes: Vec::new(),
                    packages: Vec::new(),
                    mismatches: vec!["dosaggio".to_owned()],
                },
            ];
            Some(sanikey_core::aifa::AifaCandidateSearch {
                exact: Vec::new(),
                review: candidates.clone(),
                all_candidates: candidates,
            })
        }

        if let Ok(mode) = std::env::var(MODE) {
            assert_eq!(
                commands::has_interactive_terminal(),
                mode != "pipe",
                "rilevamento TTY per modalità {mode}"
            );
            let config_path = PathBuf::from(std::env::var_os(ROOT).expect("root test PTY"))
                .join("config/accounts.toml");
            let trace_directory = config_path
                .parent()
                .expect("directory config")
                .join("trace");
            let (session, trace_path) = Session::create_in_directory_with_level(
                &trace_directory,
                Component::Cli,
                Level::Trace,
            )
            .expect("sessione Trace sintetica");
            let result = session.scoped(|| {
                commands::execute_resolve_medication_leaflets_with_aifa(
                    &args(&[
                        "--config",
                        config_path.to_str().expect("config UTF-8"),
                        "patient-a",
                    ]),
                    synthetic_search,
                    |_| Vec::new(),
                )
            });
            session.finish(Component::Cli).expect("chiusura trace");
            assert_eq!(result.status, 0, "{}{}", result.stdout, result.stderr);
            let trace_log = fs::read_to_string(trace_path).expect("log Trace AIFA");
            if mode == "pipe" {
                assert!(!trace_log.contains("cli::commands::interactive_aifa_review"));
            } else {
                assert!(trace_log.contains("cli::commands::interactive_aifa_review"));
                assert!(trace_log.contains("displayed_text"));
                assert!(trace_log.contains("cli::commands::parse_aifa_review_input"));
            }
            assert!(!trace_log.contains("SECRET-SYNTHETIC-AIFA"));
            if mode == "manual" {
                assert!(trace_log.contains("cli::commands::read_aifa_manual_search_query"));
                assert!(trace_log.contains("secret_omitted"));
            }
            if mode == "pipe" {
                assert!(result.stdout.contains("candidati=2"));
                assert!(
                    !config_path
                        .parent()
                        .expect("directory config")
                        .parent()
                        .expect("directory root")
                        .join("patients/patient-a/metadata/medication_leaflets.toml")
                        .exists()
                );
            } else if mode == "exit" || mode == "manual" {
                assert!(result.stdout.contains("operazione interrotta"));
                assert!(
                    !config_path
                        .parent()
                        .expect("directory config")
                        .parent()
                        .expect("directory root")
                        .join("patients/patient-a/metadata/medication_leaflets.toml")
                        .exists()
                );
            } else {
                assert!(result.stdout.contains("riferimenti_confermati=1"));
                assert!(
                    config_path
                        .parent()
                        .expect("directory config")
                        .parent()
                        .expect("directory root")
                        .join("patients/patient-a/metadata/medication_leaflets.toml")
                        .is_file()
                );
            }
            print!("{}", result.stdout);
            return;
        }

        let non_tty = TestDirectory::new();
        write_config(&non_tty.0, &[("patient-a", true)]);
        let non_tty_metadata = non_tty.0.join("patients/patient-a/metadata");
        fs::create_dir_all(&non_tty_metadata).expect("directory metadati sintetici");
        fs::write(
            non_tty_metadata.join("medications.toml"),
            "[[medication]]\nid = \"drug-a\"\nname = \"Farmaco sintetico\"\n",
        )
        .expect("farmaco sintetico");
        let executable = std::env::current_exe().expect("test executable");
        let non_tty_command = std::process::Command::new(&executable)
            .args([
                "--exact",
                "tests::aifa_interactive_review_uses_pty_for_selection_and_exit_without_saving",
                "--nocapture",
            ])
            .env(MODE, "pipe")
            .env(ROOT, &non_tty.0)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .output()
            .expect("avvio del controllo senza TTY");
        assert!(
            non_tty_command.status.success(),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&non_tty_command.stdout),
            String::from_utf8_lossy(&non_tty_command.stderr)
        );
        let non_tty_output = String::from_utf8_lossy(&non_tty_command.stdout);
        for expected in [
            "farmaco=drug-a nome=Farmaco sintetico candidati=2",
            "1. Farmaco sintetico 10 mg AIFA=123/000001 da verificare: dosaggio",
            "2. Farmaco sintetico 20 mg AIFA=123/000002 da verificare: dosaggio",
            "usare --select FARMACO=NUMERO per confermare",
            "usare --query FARMACO=TESTO per una ricerca manuale",
            "usare --mark-non-aifa FARMACO se il farmaco non ha un FI AIFA applicabile",
        ] {
            assert!(non_tty_output.contains(expected), "manca: {expected}");
        }
        assert!(!non_tty_metadata.join("medication_leaflets.toml").exists());

        #[cfg(target_os = "linux")]
        for (mode, input) in [
            ("select", "2\n"),
            ("exit", "q\n"),
            ("manual", "s\napi_key=SECRET-SYNTHETIC-AIFA\nq\n"),
        ] {
            let temp = TestDirectory::new();
            write_config(&temp.0, &[("patient-a", true)]);
            let metadata = temp.0.join("patients/patient-a/metadata");
            fs::create_dir_all(&metadata).expect("directory metadati sintetici");
            fs::write(
                metadata.join("medications.toml"),
                "[[medication]]\nid = \"drug-a\"\nname = \"Farmaco sintetico\"\nactive_ingredient = \"principio sintetico\"\n",
            )
            .expect("farmaco sintetico");
            let command = format!(
                "exec '{}' --exact tests::aifa_interactive_review_uses_pty_for_selection_and_exit_without_saving --nocapture",
                executable.display()
            );
            let mut child = match std::process::Command::new("script")
                .args(["-q", "-e", "-c", &command, "/dev/null"])
                .env(MODE, mode)
                .env(ROOT, &temp.0)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    eprintln!("test pseudo-TTY saltato: comando `script` non disponibile");
                    return;
                }
                Err(error) => panic!("avvio terminale pseudo-TTY: {error}"),
            };
            use std::io::Write;
            child
                .stdin
                .take()
                .expect("stdin pseudo-TTY")
                .write_all(input.as_bytes())
                .expect("invio scelta interattiva");
            let output = child.wait_with_output().expect("esito pseudo-TTY");
            assert!(
                output.status.success(),
                "stdout={} stderr={}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let terminal_output = String::from_utf8_lossy(&output.stdout);
            assert!(terminal_output.contains("Farmaco sintetico 20 mg"));
            if mode == "select" {
                assert!(terminal_output.contains("riferimenti_confermati=1"));
                let saved = fs::read_to_string(metadata.join("medication_leaflets.toml"))
                    .expect("riferimento selezionato salvato");
                assert!(saved.contains("aic6 = \"000002\""));
            } else {
                assert!(terminal_output.contains("operazione interrotta"));
                assert!(!metadata.join("medication_leaflets.toml").exists());
            }
        }
    }

    #[test]
    fn baseline_extraction_parameter_database_and_export_commands_use_synthetic_data() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let metadata = temp.0.join("patients/patient-a/metadata");
        fs::create_dir_all(&metadata).expect("directory metadati sintetici");
        fs::write(metadata.join("parameters.common.toml"), "").expect("regole comuni sintetiche");
        fs::write(metadata.join("parameters.toml"), "").expect("regole paziente sintetiche");
        let config = load_accounts(&config_path).expect("configurazione sintetica");
        build_patient(&config.people[0], BuildOptions::default()).expect("cache testo sintetica");

        let extract = execute(&args(&[
            "extract-text",
            config_path.to_str().expect("config UTF-8"),
            "--patient",
            "patient-a",
            "--verbose",
        ]));
        assert_eq!(extract.status, 0, "{}", extract.stdout);
        assert!(extract.stdout.contains("patient-a"));
        assert!(extract.stdout.contains("sha256="));
        assert!(extract.stdout.contains("pagine=    1"));

        let discover = execute(&args(&[
            "discover-parameters",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "patient-a",
        ]));
        assert_eq!(discover.status, 0, "{}", discover.stdout);
        assert!(
            discover
                .stdout
                .contains("paziente=patient-a righe_analizzate=")
        );
        assert!(
            temp.0
                .join("generated/patient-a/reports/parameter-candidates.json")
                .is_file()
        );

        let slices = execute(&args(&[
            "build-parameter-slices",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "patient-a",
        ]));
        assert_eq!(slices.status, 0, "{}", slices.stdout);
        assert!(slices.stdout.contains("punti_accettati=0"));

        let database = execute(&args(&[
            "build-database",
            config_path.to_str().expect("config UTF-8"),
            "--patient",
            "patient-a",
        ]));
        assert_eq!(database.status, 0, "{}", database.stdout);
        assert!(database.stdout.contains("documenti=1 studi_dicom=0"));
        assert!(
            temp.0
                .join("generated/patient-a/database/medical_archive.db")
                .is_file()
        );

        let exports = execute(&args(&[
            "generate-exports",
            config_path.to_str().expect("config UTF-8"),
            "--patient",
            "patient-a",
        ]));
        assert_eq!(exports.status, 0, "{}", exports.stdout);
        assert!(exports.stdout.contains("paziente=patient-a dati="));
        assert!(temp.0.join("generated/patient-a/web/data").is_dir());
    }

    #[test]
    fn import_observations_cli_uses_synthetic_manifest_and_csv() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let metadata = temp.0.join("patients/patient-a/metadata");
        let documents = temp.0.join("patients/patient-a/documents");
        fs::create_dir_all(&metadata).expect("directory metadati sintetici");
        fs::write(
            metadata.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\nunit='kg'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Peso'\n",
        )
        .expect("manifest import sintetico");
        fs::write(documents.join("input.csv"), "Data,Peso\n2026-01-02,72.5\n")
            .expect("CSV import sintetico");

        let result = execute(&args(&[
            "import-observations",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            "patient-a",
        ]));
        assert_eq!(result.status, 0, "{}", result.stdout);
        assert!(result.stdout.contains("paziente=patient-a serie=1 punti=1"));
        assert!(metadata.join("observations/imported/series.toml").is_file());
        assert!(metadata.join("observations/imported/points.toml").is_file());
    }

    #[test]
    fn trace_import_observation_error_keeps_classification_through_cli_results() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true), ("patient-b", true)]);
        let metadata = temp.0.join("patients/patient-a/metadata");
        let documents = temp.0.join("patients/patient-a/documents");
        fs::create_dir_all(&metadata).expect("directory metadati sintetici");
        let secret = "synthetic-invalid-api-token-cli-5831";
        let ordinary = "nota privata ordinaria CLI 2746";
        fs::write(
            metadata.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='api_key'\nnote='Nota'\n",
        )
        .expect("manifest import sintetico");
        fs::write(
            documents.join("input.csv"),
            format!("Data,api_key,Nota\n2026-01-02,{secret},{ordinary}\n"),
        )
        .expect("CSV import sintetico");
        let log_directory = temp.0.join("logs");

        let result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            log_directory.to_str().expect("log path UTF-8"),
            "import-observations",
            "--config",
            config_path.to_str().expect("config path UTF-8"),
            "patient-a",
        ]));

        assert_eq!(result.status, 1);
        assert_eq!(
            result.stdout,
            format!("ERRORE: valore numerico osservazione non valido: {secret}\n")
        );
        assert!(result.stderr.contains("log sessione:"));
        let log = read_log(&log_directory);
        assert!(!log.contains(secret));
        assert!(log.contains(ordinary));
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON Trace"))
            .collect();
        for function in [
            "cli::CommandResult::operation_error",
            "cli::commands::execute_import_observations",
            "cli::execute_command",
        ] {
            let exit = records
                .iter()
                .find(|record| record["type"] == "function_exit" && record["function"] == function)
                .unwrap_or_else(|| panic!("uscita Trace mancante: {function}"));
            let result_fields = exit["result"]["value"]
                .as_array()
                .expect("result CLI strutturato");
            let operation_error = result_fields
                .iter()
                .find(|field| field["name"] == "operation_error")
                .expect("sidecar errore operation");
            assert!(
                operation_error["content"]
                    .to_string()
                    .contains("secret_omitted")
            );
            assert!(
                operation_error["content"]
                    .to_string()
                    .contains("valore numerico")
            );
            if function != "cli::CommandResult::operation_error" {
                let stdout = result_fields
                    .iter()
                    .find(|field| field["name"] == "stdout")
                    .expect("stdout finale");
                assert_eq!(stdout["content"]["kind"], "data");
                assert_eq!(
                    stdout["content"]["value"],
                    "ERRORE: valore numerico osservazione non valido: [secret_omitted]\n"
                );
            }
        }

        let ordinary_metadata = temp.0.join("patients/patient-b/metadata");
        let ordinary_documents = temp.0.join("patients/patient-b/documents");
        fs::create_dir_all(&ordinary_metadata).expect("directory metadati ordinari");
        fs::write(
            ordinary_metadata.join("observation_imports.toml"),
            "[[series]]\nid='peso'\nname='Peso'\nvalue_type='numeric'\n\n[[source]]\npath='input.csv'\nseries_id='peso'\n[source.columns]\ndate='Data'\nnumeric_value='Valore'\nnote='Nota'\n",
        )
        .expect("manifest import ordinario");
        let ordinary_value = "not-a-number-ordinary-CLI";
        fs::write(
            ordinary_documents.join("input.csv"),
            format!("Data,Valore,Nota\n2026-01-02,{ordinary_value},nota ordinaria 2746\n"),
        )
        .expect("CSV import ordinario");
        let ordinary_baseline = execute(&args(&[
            "import-observations",
            "--config",
            config_path.to_str().expect("config path UTF-8"),
            "patient-b",
        ]));
        let ordinary_log_directory = temp.0.join("ordinary-logs");
        let ordinary_result = execute(&args(&[
            "--log-level=trace",
            "--confirm-sensitive-logging",
            "--log-dir",
            ordinary_log_directory.to_str().expect("log path UTF-8"),
            "import-observations",
            "--config",
            config_path.to_str().expect("config path UTF-8"),
            "patient-b",
        ]));
        assert_eq!(ordinary_result.status, ordinary_baseline.status);
        assert_eq!(ordinary_result.stdout, ordinary_baseline.stdout);
        assert_eq!(ordinary_baseline.status, 1);
        assert!(ordinary_result.stdout.contains(ordinary_value));
        let ordinary_log = read_log(&ordinary_log_directory);
        assert!(ordinary_log.contains(ordinary_value));
        let ordinary_records: Vec<Value> = ordinary_log
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON Trace ordinario"))
            .collect();
        let ordinary_exit = ordinary_records
            .iter()
            .find(|record| {
                record["type"] == "function_exit" && record["function"] == "cli::execute_command"
            })
            .expect("uscita comando CLI ordinario");
        let ordinary_fields = ordinary_exit["result"]["value"]
            .as_array()
            .expect("result CLI ordinario");
        let ordinary_error = ordinary_fields
            .iter()
            .find(|field| field["name"] == "operation_error")
            .expect("sidecar errore ordinario");
        assert_eq!(ordinary_error["content"]["kind"], "data");
        assert!(
            ordinary_error["content"]
                .to_string()
                .contains(ordinary_value)
        );
        let ordinary_stdout = ordinary_fields
            .iter()
            .find(|field| field["name"] == "stdout")
            .expect("stdout ordinario");
        assert_eq!(ordinary_stdout["content"]["kind"], "data");
        assert!(
            ordinary_stdout["content"]["value"]
                .as_str()
                .expect("testo stdout ordinario")
                .contains(ordinary_value)
        );
    }

    #[test]
    fn database_and_export_commands_preserve_unrecognized_observation_state() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let metadata = temp.0.join("patients/patient-a/metadata/observations");
        fs::create_dir_all(metadata.join("imported")).expect("directory importazioni");
        fs::write(metadata.join("import_state.toml"), "stato sintetico")
            .expect("stato non utilizzato");
        fs::write(metadata.join("imported/import_state.toml"), "").expect("stato importazioni");

        for command in ["build-database", "generate-exports"] {
            let result = execute(&args(&[
                command,
                config_path.to_str().expect("config UTF-8"),
                "--patient",
                "patient-a",
            ]));
            assert_eq!(result.status, 0, "{}: {}", command, result.stdout);
        }
        assert_eq!(
            fs::read_to_string(metadata.join("import_state.toml")).unwrap(),
            "stato sintetico"
        );
        assert_eq!(
            fs::read_to_string(metadata.join("imported/import_state.toml")).unwrap(),
            ""
        );
        assert!(
            temp.0
                .join("generated/patient-a/database/medical_archive.db")
                .exists()
        );
        assert!(temp.0.join("generated/patient-a/web/data").exists());
    }

    #[test]
    fn build_web_and_usb_commands_use_existing_core_apis() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let config = load_accounts(&config_path).expect("configurazione sintetica");
        let built =
            build_patient(&config.people[0], BuildOptions::default()).expect("build sintetica");
        let web = execute(&args(&[
            "build-web",
            config_path.to_str().expect("config UTF-8"),
            "--patient",
            "patient-a",
        ]));
        assert_eq!(web.status, 0);
        assert!(web.stdout.contains("paziente=patient-a web="));
        assert!(
            config.people[0]
                .local_build
                .join("web/index.html")
                .is_file()
        );

        let target = temp.0.join("usb-image");
        fs::create_dir_all(&target).expect("directory USB simulata");
        fs::write(target.join("obsolete.txt"), "file obsoleto").expect("file obsoleto");
        let exported = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(exported.status, 0, "{}", exported.stdout);
        assert!(exported.stdout.contains("pazienti=1"));
        assert!(!target.join("obsolete.txt").exists());
        assert!(
            temp.0
                .join("exports/usb-image/SANIKEY-MANIFEST.json")
                .is_file()
        );
        assert!(validate_usb_image(&target).is_ok());

        let canonical = temp.0.join("exports/usb-image");
        for overlapping_target in [
            canonical.join("nested-target"),
            canonical.parent().unwrap().to_path_buf(),
        ] {
            let rejected_overlap = execute(&args(&[
                "export-usb",
                "--config",
                config_path.to_str().expect("config UTF-8"),
                overlapping_target.to_str().expect("target UTF-8"),
            ]));
            assert_eq!(rejected_overlap.status, 1);
            assert!(
                rejected_overlap
                    .stdout
                    .contains("sovrapposta all'immagine canonica")
            );
            assert!(validate_usb_image(&canonical).is_ok());
        }
        assert!(!canonical.join("nested-target").exists());

        let source_target = temp.0.join("patients/patient-a/documents");
        let source_sentinel = source_target.join("preserve.txt");
        fs::write(&source_sentinel, "sorgente protetta").expect("sentinel sorgente");
        let rejected_source_target = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            source_target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected_source_target.status, 1);
        assert!(rejected_source_target.stdout.contains("percorso protetto"));
        assert_eq!(
            fs::read_to_string(&source_sentinel).expect("sorgente intatta"),
            "sorgente protetta"
        );
        #[cfg(unix)]
        {
            let source_link = temp.0.join("source-link");
            std::os::unix::fs::symlink(&source_target, &source_link)
                .expect("link sintetico alla sorgente");
            let linked_target = source_link.join("usb-output");
            let rejected_linked_target = execute(&args(&[
                "export-usb",
                "--config",
                config_path.to_str().expect("config UTF-8"),
                linked_target.to_str().expect("target UTF-8"),
            ]));
            assert_eq!(rejected_linked_target.status, 1);
            assert!(source_sentinel.is_file());
            assert!(!source_target.join("usb-output").exists());
        }

        let config_directory = config_path.parent().expect("directory config");
        let config_sentinel = config_directory.join("preserve.txt");
        fs::write(&config_sentinel, "config protetta").expect("sentinel config");
        let rejected_config_target = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            config_directory.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected_config_target.status, 1);
        assert_eq!(
            fs::read_to_string(&config_sentinel).expect("config intatta"),
            "config protetta"
        );

        let metadata_target = temp.0.join("patients/patient-a/metadata");
        fs::create_dir_all(&metadata_target).expect("directory metadati");
        let metadata_sentinel = metadata_target.join("preserve.txt");
        fs::write(&metadata_sentinel, "metadati protetti").expect("sentinel metadati");
        let rejected_metadata_target = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            metadata_target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected_metadata_target.status, 1);
        assert_eq!(
            fs::read_to_string(&metadata_sentinel).expect("metadati intatti"),
            "metadati protetti"
        );

        let build_target = temp.0.join("generated/patient-a");
        let build_sentinel = build_target.join("preserve.txt");
        fs::create_dir_all(&build_target).expect("directory build");
        fs::write(&build_sentinel, "build protetto").expect("sentinel build");
        let rejected_build_target = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            build_target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected_build_target.status, 1);
        assert_eq!(
            fs::read_to_string(&build_sentinel).expect("build intatto"),
            "build protetto"
        );

        let wrong_uuid_config = fs::read_to_string(&config_path)
            .expect("config sintetica leggibile")
            .replace("SYNTHETIC-UUID", "MISMATCH-UUID");
        fs::write(
            &config_path,
            format!("{wrong_uuid_config}\n[global.usb]\nusb_uuid = \"MISMATCH-UUID\"\n"),
        )
        .expect("config UUID sintetico discordante");
        let rejected_target = temp.0.join("wrong-usb");
        fs::create_dir_all(&rejected_target).expect("target discordante sintetico");
        let rejected = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            rejected_target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected.status, 1);
        assert!(rejected.stdout.contains("target USB Linux non valido"));
        assert_eq!(
            fs::read_dir(&rejected_target)
                .expect("target esistente")
                .count(),
            0,
            "un target con UUID errato non deve ricevere file"
        );

        let validated = execute(&args(&[
            "validate-usb",
            target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(validated.stdout, "stato=ok\n");
        assert_eq!(validated.status, 0);
        drop(built);
    }

    #[test]
    fn export_usb_rejects_canonical_image_overlapping_source_without_touching_it() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let canonical = temp.0.join("exports/usb-image");
        fs::create_dir_all(&canonical).expect("directory canonica sintetica");
        let sentinel = canonical.join("source-preserve.txt");
        fs::write(&sentinel, "source canonica protetta").expect("sentinel canonica");
        let old_source = temp.0.join("patients/patient-a/documents");
        let replacement = fs::read_to_string(&config_path)
            .expect("config sintetica leggibile")
            .replace(
                &old_source.display().to_string(),
                &canonical.display().to_string(),
            );
        fs::write(&config_path, replacement).expect("source configurata nella canonica");

        let target = temp.0.join("external-usb-target");
        let rejected = execute(&args(&[
            "export-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            target.to_str().expect("target UTF-8"),
        ]));
        assert_eq!(rejected.status, 1);
        assert!(rejected.stdout.contains("percorso protetto"));
        assert_eq!(
            fs::read_to_string(&sentinel).expect("source canonica intatta"),
            "source canonica protetta"
        );
        assert!(!target.exists());
    }

    #[test]
    fn export_usb_uses_the_configured_copy_strategy() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let config_text = fs::read_to_string(&config_path).expect("config sintetica leggibile");
        fs::write(
            &config_path,
            format!("{config_text}\n[global.usb]\ncopy_strategy = \"portable\"\n"),
        )
        .expect("strategia di copia portabile");
        let built = load_accounts(&config_path).expect("configurazione strategia valida");
        build_patient(&built.people[0], BuildOptions::default()).expect("build sintetica");

        for (strategy, target_name) in [
            ("portable", "usb-portable"),
            ("rsync-preferred", "usb-rsync-preferred"),
        ] {
            let config_text = fs::read_to_string(&config_path).expect("config leggibile");
            let config_text = config_text.replace(
                "copy_strategy = \"portable\"",
                &format!("copy_strategy = \"{strategy}\""),
            );
            fs::write(&config_path, config_text).expect("strategia aggiornata");
            let target = temp.0.join(target_name);
            let exported = execute(&args(&[
                "export-usb",
                "--config",
                config_path.to_str().expect("config UTF-8"),
                target.to_str().expect("target UTF-8"),
            ]));
            assert_eq!(exported.status, 0, "{}", exported.stdout);
            assert!(validate_usb_image(&target).is_ok());
        }
    }

    #[test]
    fn deploy_usb_builds_and_assembles_a_synthetic_image() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let build_target = temp.0.join("generated/patient-a");
        fs::create_dir_all(&build_target).expect("build directory protetta");
        fs::write(build_target.join("preserve.txt"), "build protetto")
            .expect("sentinel build protetto");
        let rejected_build_target = execute(&args(&[
            "deploy-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            build_target.to_str().expect("target UTF-8"),
            "--no-progress",
        ]));
        assert_eq!(rejected_build_target.status, 1);
        assert_eq!(
            fs::read_to_string(build_target.join("preserve.txt")).expect("build intatto"),
            "build protetto"
        );
        let target = temp.0.join("deployed-usb");
        let result = execute(&args(&[
            "deploy-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            target.to_str().expect("target UTF-8"),
            "--no-progress",
        ]));
        assert_eq!(result.status, 0, "{}", result.stdout);
        assert!(result.stdout.contains("paziente=patient-a stato=ok"));
        assert!(result.stdout.contains("usb="));
        assert!(result.stdout.contains("deployed-usb"));
        assert!(!result.stdout.contains("sanikey-cli-usb-image-"));
        assert!(validate_usb_image(target).is_ok());

        let mismatch_config = fs::read_to_string(&config_path)
            .expect("config sintetica leggibile")
            .replace("SYNTHETIC-UUID", "MISMATCH-UUID");
        fs::write(
            &config_path,
            format!("{mismatch_config}\n[global.usb]\nusb_uuid = \"MISMATCH-UUID\"\n"),
        )
        .expect("config UUID discordante");
        let failed_target = temp.0.join("failed-deploy");
        let failed = execute(&args(&[
            "deploy-usb",
            "--config",
            config_path.to_str().expect("config UTF-8"),
            failed_target.to_str().expect("target UTF-8"),
            "--no-progress",
        ]));
        assert_eq!(failed.status, 1);
        assert!(failed.stdout.contains("paziente=patient-a stato=ok"));
        assert!(
            failed
                .stdout
                .contains("ERRORE: target USB Linux non valido")
        );
        assert_eq!(
            fs::read_dir(&failed_target)
                .expect("target creato per preflight")
                .count(),
            0
        );
    }

    #[test]
    fn build_patient_uses_baseline_options_and_prints_result_paths() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let result = execute(&args(&[
            "build-patient",
            "patient-a",
            "--config",
            config_path.to_str().expect("path UTF-8"),
            "--mode",
            "full",
            "--no-progress",
        ]));

        assert_eq!(result.status, 0);
        assert!(result.stderr.is_empty());
        assert!(result.stdout.contains("paziente=patient-a stato=ok"));
        assert!(result.stdout.contains("documenti=1 duplicati=0 avvisi=0"));
        assert!(
            result
                .stdout
                .contains("documenti_estratti=1 documenti_cached=0")
        );
        assert!(result.stdout.contains("database="));
        assert!(result.stdout.contains("manifest="));
        assert!(
            temp.0
                .join("generated/patient-a/manifests/manifest.json")
                .is_file()
        );
    }

    #[test]
    fn build_all_uses_positional_config_and_skips_disabled_people() {
        let temp = TestDirectory::new();
        let config_path = write_config(
            &temp.0,
            &[
                ("patient-a", true),
                ("disabled", false),
                ("patient-b", true),
            ],
        );
        let result = execute(&args(&[
            "build-all",
            config_path.to_str().expect("path UTF-8"),
            "-m",
            "full",
            "-q",
        ]));

        assert_eq!(result.status, 0);
        assert!(result.stderr.is_empty());
        let first = result
            .stdout
            .find("paziente=patient-a stato=ok")
            .expect("prima persona");
        let second = result
            .stdout
            .find("paziente=patient-b stato=ok")
            .expect("seconda persona");
        assert!(first < second);
        assert!(!result.stdout.contains("paziente=disabled"));
        assert!(
            temp.0
                .join("generated/patient-a/manifests/manifest.json")
                .is_file()
        );
        assert!(
            temp.0
                .join("generated/patient-b/manifests/manifest.json")
                .is_file()
        );
        assert!(!temp.0.join("generated/disabled").exists());
    }

    #[test]
    fn runtime_failures_return_one_and_usage_failures_return_two() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let missing_person = execute(&args(&[
            "build-patient",
            "missing",
            "--config",
            config_path.to_str().expect("path UTF-8"),
            "-q",
        ]));
        assert_eq!(missing_person.status, 1);
        assert!(
            missing_person
                .stdout
                .contains("ERRORE: paziente non trovato o disabilitato")
        );
        assert!(missing_person.stderr.is_empty());

        let invalid_mode = execute(&args(&["build-all", "--mode", "other"]));
        assert_eq!(invalid_mode.status, 2);
        assert!(invalid_mode.stderr.contains("modalità non valida"));
        assert!(invalid_mode.stdout.is_empty());

        let missing_patient = execute(&args(&["build-patient", "--no-progress"]));
        assert_eq!(missing_patient.status, 2);
        assert!(
            missing_patient
                .stderr
                .contains("argomento obbligatorio mancante: persona")
        );
    }

    #[test]
    fn repo_root_privacy_preflight_rejects_versioned_paths_before_writing() {
        let temp = TestDirectory::new();
        let repo_root = temp.0.join("repository");
        let source = repo_root.join("src/private");
        fs::create_dir_all(&source).expect("sorgente sintetica sotto repository");
        fs::write(source.join("report.txt"), "Dato sintetico").expect("referto sintetico");
        let config_path = temp.0.join("accounts.toml");
        fs::write(
            &config_path,
            format!(
                "[global]\nconfig_version = 1\n\n[[person]]\nid = \"patient-a\"\ndisplay_name = \"Persona A\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"SYNTHETIC-UUID\"\n",
                source.display(),
                temp.0.join("metadata").display(),
                temp.0.join("generated/patient-a").display(),
            ),
        )
        .expect("configurazione sintetica");
        let config_text = config_path.to_str().expect("path UTF-8");
        let root_text = repo_root.to_str().expect("root UTF-8");

        let single = execute(&args(&[
            "build-patient",
            "patient-a",
            "--config",
            config_text,
            "--repo-root",
            root_text,
            "-q",
        ]));
        assert_eq!(single.status, 1);
        assert!(
            single
                .stdout
                .contains("contenuto versionato del repository")
        );
        assert!(!temp.0.join("generated/patient-a").exists());

        let all = execute(&args(&[
            "build-all",
            config_text,
            "--repo-root",
            root_text,
            "-q",
        ]));
        assert_eq!(all.status, 1);
        assert!(all.stdout.contains("contenuto versionato del repository"));
        assert!(!temp.0.join("generated/patient-a").exists());
    }

    #[test]
    fn privacy_error_keeps_safe_context_and_omits_secret_through_cli_trace() {
        use sanikey_core::logging::{Component, Level, Session};
        let temp = TestDirectory::new();
        let root = temp.0.join("repository");
        let source = root.join("src/password=SYNTHETIC-CLI-PRIVACY-SECRET");
        fs::create_dir_all(&source).expect("sorgente sintetica");
        let config = temp.0.join("accounts.toml");
        fs::write(&config, format!(
            "[global]\nconfig_version = 1\n\n[[person]]\nid = \"patient-a\"\ndisplay_name = \"Persona A\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"SYNTHETIC-UUID\"\n",
            source.display(), temp.0.join("metadata").display(), temp.0.join("generated").display()
        )).expect("configurazione sintetica");
        let (session, log_path) = Session::create_in_directory_with_level(
            &temp.0.join("logs"),
            Component::Cli,
            Level::Trace,
        )
        .expect("sessione sintetica");
        let result = session.scoped(|| {
            execute(&args(&[
                "build-patient",
                "patient-a",
                "--config",
                config.to_str().unwrap(),
                "--repo-root",
                root.to_str().unwrap(),
                "-q",
            ]))
        });
        assert_eq!(result.status, 1);
        assert!(result.stdout.contains("SYNTHETIC-CLI-PRIVACY-SECRET"));
        session.finish(Component::Cli).expect("chiusura sessione");
        let log = fs::read_to_string(log_path).expect("log sintetico");
        assert!(!log.contains("SYNTHETIC-CLI-PRIVACY-SECRET"));
        assert!(log.contains("contenuto versionato del repository"));
        assert!(log.contains("secret_omitted"));
    }

    #[test]
    fn progress_limit_notice_is_emitted_before_build_writes_outputs() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let args = args(&[
            "build-patient",
            "patient-a",
            "--config",
            config_path.to_str().expect("path UTF-8"),
        ]);
        let manifest = temp.0.join("generated/patient-a/manifests/manifest.json");
        let mut notice_seen = false;
        let result = super::execute_with_progress_notice(&args, |notice| {
            assert!(notice.contains("avanzamento dettagliato non disponibile"));
            assert!(!manifest.exists());
            notice_seen = true;
        });

        assert!(notice_seen);
        assert_eq!(result.status, 0);
        assert!(manifest.is_file());
        assert!(result.stderr.is_empty());
    }

    #[test]
    fn trace_build_patient_records_missing_disabled_and_progress_notice() {
        let temp = TestDirectory::new();
        let config_path = write_config(
            &temp.0,
            &[("synthetic-enabled", true), ("synthetic-disabled", false)],
        );
        let config_text = config_path.to_str().expect("config UTF-8");
        let manifest = temp
            .0
            .join("generated/synthetic-enabled/manifests/manifest.json");
        let (session, log_path) =
            Session::create_in_directory_with_level(&temp.0, Component::Cli, Level::Trace)
                .expect("sessione Trace sintetica");

        let missing_args = args(&["synthetic-missing", "--config", config_text]);
        let mut missing_notices = Vec::new();
        let missing = session.scoped(|| {
            super::execute_build_patient(&missing_args, &mut |notice| {
                missing_notices.push(notice.to_owned());
            })
        });
        assert_eq!(missing.status, 1);
        assert_eq!(
            missing.stdout,
            "ERRORE: paziente non trovato o disabilitato: synthetic-missing\n"
        );
        assert!(missing.stderr.is_empty());
        assert!(missing_notices.is_empty());

        let disabled_args = args(&["synthetic-disabled", "--config", config_text]);
        let mut disabled_notices = Vec::new();
        let disabled = session.scoped(|| {
            super::execute_build_patient(&disabled_args, &mut |notice| {
                disabled_notices.push(notice.to_owned());
            })
        });
        assert_eq!(disabled.status, 1);
        assert_eq!(
            disabled.stdout,
            "ERRORE: paziente non trovato o disabilitato: synthetic-disabled\n"
        );
        assert!(disabled.stderr.is_empty());
        assert!(disabled_notices.is_empty());

        let enabled_args = args(&["synthetic-enabled", "--config", config_text]);
        let mut notices = Vec::new();
        let successful = session.scoped(|| {
            super::execute_build_patient(&enabled_args, &mut |notice| {
                assert!(
                    !manifest.exists(),
                    "la nota precede la scrittura degli output"
                );
                notices.push(notice.to_owned());
            })
        });
        assert_eq!(successful.status, 0);
        assert!(
            successful
                .stdout
                .contains("paziente=synthetic-enabled stato=ok")
        );
        assert!(successful.stderr.is_empty());
        assert_eq!(
            notices,
            [
                "sanikey: build-patient synthetic-enabled: avanzamento dettagliato non disponibile in questa versione\n"
            ]
        );
        assert!(manifest.is_file(), "la build produce il manifest atteso");

        session
            .finish(Component::Cli)
            .expect("chiusura sessione Trace");
        drop(session);
        let log = fs::read_to_string(log_path).expect("log Trace leggibile");
        let records: Vec<Value> = log
            .lines()
            .map(|record| serde_json::from_str(record).expect("record JSON valido"))
            .collect();
        let assert_span = |function: &str,
                           expected_arguments: Value,
                           expected_result: Value,
                           parent: Option<u64>| {
            let entries: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["arguments"] == expected_arguments
                })
                .collect();
            assert_eq!(entries.len(), 1, "entry univoca {function}");
            let entry = entries[0];
            match parent {
                Some(parent_id) => {
                    assert_eq!(application_parent(&records, entry), Some(parent_id))
                }
                None => assert_eq!(application_parent(&records, entry), None),
            }
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exits: Vec<_> = records
                .iter()
                .filter(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"].as_u64() == Some(call_id)
                })
                .collect();
            assert_eq!(exits.len(), 1, "exit correlata {function}#{call_id}");
            assert_eq!(exits[0]["outcome"], "returned");
            assert!(exits[0]["duration_ms"].as_u64().is_some());
            assert_eq!(exits[0]["result"], expected_result);
            call_id
        };
        let build_arguments = |count| {
            json!([
                {"name":"argument_count", "content":{"kind":"data", "value":count}},
                {"name":"progress_callback", "content":{"kind":"omitted", "reason":"unsupported_type"}},
            ])
        };
        let build_result = |status| json!({"kind":"data", "value":status});
        let build_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::execute_build_patient"
                    && record["arguments"] == build_arguments(3)
            })
            .collect();
        assert_eq!(build_entries.len(), 3, "le tre chiamate build-patient");
        let build_ids: Vec<_> = build_entries
            .iter()
            .zip([1, 1, 0])
            .map(|(entry, status)| {
                assert_eq!(application_parent(&records, entry), None);
                let call_id = entry["call_id"].as_u64().expect("call_id numerico");
                let exits: Vec<_> = records
                    .iter()
                    .filter(|record| {
                        record["type"] == "function_exit"
                            && record["function"] == "cli::execute_build_patient"
                            && record["call_id"].as_u64() == Some(call_id)
                    })
                    .collect();
                assert_eq!(exits.len(), 1, "exit correlata execute_build_patient");
                assert_eq!(exits[0]["outcome"], "returned");
                assert!(exits[0]["duration_ms"].as_u64().is_some());
                assert_eq!(exits[0]["result"], build_result(status));
                call_id
            })
            .collect();

        let config_path_content = json!({
            "encoding":"utf8",
            "value":config_text,
        });
        for (person_id, parent_id) in [
            ("synthetic-missing", build_ids[0]),
            ("synthetic-disabled", build_ids[1]),
            ("synthetic-enabled", build_ids[2]),
        ] {
            assert_span(
                "cli::parse_build_patient_args",
                json!([
                    {"name":"argument_count", "content":{"kind":"data", "value":3}},
                    {"name":"args", "content":{"kind":"data", "value":[person_id, "--config", config_text]}},
                ]),
                json!({
                    "kind":"data",
                    "value":[
                        {"name":"state", "content":{"kind":"data", "value":"success"}},
                        {"name":"person_id", "content":{"kind":"data", "value":person_id}},
                        {"name":"mode", "content":{"kind":"data", "value":"Incremental"}},
                        {"name":"force_pdf_ocr", "content":{"kind":"data", "value":false}},
                        {"name":"no_progress", "content":{"kind":"data", "value":false}},
                        {"name":"config_path", "content":{"kind":"data", "value":config_path_content}},
                    ]
                }),
                Some(parent_id),
            );
        }
        for (person_id, parent_id) in [
            ("synthetic-missing", build_ids[0]),
            ("synthetic-disabled", build_ids[1]),
        ] {
            assert_span(
                "cli::CommandResult::operation_error",
                json!([{
                    "name":"message",
                    "content":{"kind":"data", "value":format!("paziente non trovato o disabilitato: {person_id}")},
                }]),
                build_result(1),
                Some(parent_id),
            );
        }
        let notice = "sanikey: build-patient synthetic-enabled: avanzamento dettagliato non disponibile in questa versione\n";
        assert_span(
            "cli::progress_limit_notice",
            json!([
                {"name":"command", "content":{"kind":"data", "value":"build-patient synthetic-enabled"}},
                {"name":"no_progress", "content":{"kind":"data", "value":false}},
            ]),
            json!({"kind":"data", "value":notice}),
            Some(build_ids[2]),
        );
    }

    #[test]
    fn force_pdf_ocr_disables_extraction_cache_and_progress_limit_is_explicit() {
        let temp = TestDirectory::new();
        let config_path = write_config(&temp.0, &[("patient-a", true)]);
        let config_text = config_path.to_str().expect("path UTF-8");
        let first = execute(&args(&[
            "build-patient",
            "patient-a",
            "-c",
            config_text,
            "-q",
        ]));
        assert_eq!(first.status, 0);
        assert!(
            first
                .stdout
                .contains("documenti_estratti=1 documenti_cached=0")
        );
        let incremental = execute(&args(&[
            "build-patient",
            "patient-a",
            "-c",
            config_text,
            "-q",
        ]));
        assert_eq!(incremental.status, 0);
        assert!(
            incremental
                .stdout
                .contains("documenti_estratti=0 documenti_cached=1")
        );
        let forced = execute(&args(&[
            "build-patient",
            "patient-a",
            "-c",
            config_text,
            "--force-pdf-ocr",
        ]));
        assert_eq!(forced.status, 0);
        assert!(
            forced
                .stdout
                .contains("documenti_estratti=1 documenti_cached=0")
        );
        assert!(
            forced
                .stderr
                .contains("avanzamento dettagliato non disponibile")
        );
        let quiet = execute(&args(&[
            "build-patient",
            "patient-a",
            "-c",
            config_text,
            "-q",
        ]));
        assert_eq!(quiet.status, 0);
        assert!(quiet.stderr.is_empty());
    }

    #[test]
    fn progress_limit_notice_has_no_synthetic_percentage() {
        let result = CommandResult::success(String::new(), String::new());
        assert_eq!(result.status, 0);
        assert!(super::BUILD_PATIENT_HELP.contains("full|incremental|validation"));
        assert!(super::BUILD_PATIENT_HELP.contains("--no-progress"));
        assert!(super::HELP.contains("non riceve eventi di avanzamento dettagliato"));
        assert!(super::HELP.contains("Root per controlli privacy"));
    }

    #[test]
    fn help_flag_works_after_build_options() {
        let patient_help = execute(&args(&["build-patient", "patient-a", "-q", "--help"]));
        let all_help = execute(&args(&[
            "build-all",
            "accounts.toml",
            "--mode",
            "full",
            "-h",
        ]));

        assert_eq!(patient_help.status, 0);
        assert!(patient_help.stdout.contains("Uso: sanikey build-patient"));
        assert_eq!(all_help.status, 0);
        assert!(all_help.stdout.contains("Uso: sanikey build-all"));
    }
}
