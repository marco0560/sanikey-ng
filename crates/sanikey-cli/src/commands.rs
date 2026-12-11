//! Implementazione dei comandi CLI e delle relative operazioni.

use super::*;
use sanikey_core::containers::ContainerStagingResult;
use sanikey_core::dicom::DicomStudy;
use sanikey_core::operation::CancellationToken;
use sanikey_core::usb_copy::{UsbCopyStrategy, mirror_validated_usb_image_with_strategy};
use sanikey_core::usb_image::UsbImageResult;
use std::time::{SystemTime, UNIX_EPOCH};

/// Traces command boundaries and their redacted textual results.
fn trace_command_call(
    function: &'static str,
    args: &[String],
    action: impl FnOnce() -> CommandResult,
) -> CommandResult {
    trace_cli_call(
        "cli::commands::trace_command_call",
        || {
            vec![
                TraceField::new("function", TraceValue::data(function)),
                TraceField::new("args", TraceValue::data(super::redact_cli_arguments(args))),
                TraceField::new(
                    "action",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || trace_command_call_extra(function, args, Vec::new, action),
        |result| super::command_result_trace(result, args),
    )
}

/// Traces command boundaries with additional classified arguments.
fn trace_command_call_extra(
    function: &'static str,
    args: &[String],
    extra: impl FnOnce() -> Vec<TraceField>,
    action: impl FnOnce() -> CommandResult,
) -> CommandResult {
    trace_cli_call(
        "cli::commands::trace_command_call_extra",
        || {
            vec![
                TraceField::new("function", TraceValue::data(function)),
                TraceField::new("args", TraceValue::data(super::redact_cli_arguments(args))),
                TraceField::new("extra", TraceValue::Omitted(TraceOmission::UnsupportedType)),
                TraceField::new(
                    "action",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
        || {
            trace_cli_call(
                function,
                || {
                    let mut fields = vec![TraceField::new(
                        "args",
                        TraceValue::data(super::redact_cli_arguments(args)),
                    )];
                    fields.extend(extra());
                    fields
                },
                action,
                |result| super::command_result_trace(result, args),
            )
        },
        |result| super::command_result_trace(result, args),
    )
}

pub(super) fn refresh_aifa_reference_after_query(
    references: &mut Vec<MedicationLeaflet>,
    medication_id: &str,
    query_requested: bool,
    search_available: bool,
) -> bool {
    let trace = trace_current(
        Component::Cli,
        "cli::commands::refresh_aifa_reference_after_query",
        || {
            vec![
                TraceField::new(
                    "medication_id",
                    TraceValue::data(redact_secret_assignments(medication_id)),
                ),
                TraceField::new("query_requested", TraceValue::data(query_requested)),
                TraceField::new("search_available", TraceValue::data(search_available)),
                TraceField::new(
                    "references",
                    TraceValue::data(redact_secret_assignments(&format!("{references:#?}"))),
                ),
            ]
        },
    );
    let result = query_requested && search_available;
    if result {
        references.retain(|reference| reference.medication_id != medication_id);
    }
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new("result", TraceValue::data(result)),
            TraceField::new(
                "references",
                TraceValue::data(redact_secret_assignments(&format!("{references:#?}"))),
            ),
        ]));
    }
    result
}

pub(super) fn automatic_aifa_candidate_choice(
    exact_candidates: usize,
    requested: Option<usize>,
) -> Option<usize> {
    trace_cli_call(
        "cli::commands::automatic_aifa_candidate_choice",
        || {
            vec![
                TraceField::new("exact_candidates", TraceValue::data(exact_candidates)),
                TraceField::new("requested", TraceValue::data(requested)),
            ]
        },
        || requested.or_else(|| (exact_candidates == 1).then_some(1)),
        |result| TraceValue::data(*result),
    )
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum AifaReviewDecision {
    Select(usize),
    ManualSearch(String),
    MarkNonAifa,
    Reject,
    Exit,
}

pub(super) fn parse_aifa_review_input(
    input: &str,
    candidate_count: usize,
) -> Option<AifaReviewDecision> {
    trace_cli_call(
        "cli::commands::parse_aifa_review_input",
        || {
            vec![
                TraceField::new("input", TraceValue::data(redact_secret_assignments(input))),
                TraceField::new("candidate_count", TraceValue::data(candidate_count)),
            ]
        },
        || {
            let input = input.trim();
            match input.to_ascii_lowercase().as_str() {
                "s" => Some(AifaReviewDecision::ManualSearch(String::new())),
                "n" => Some(AifaReviewDecision::MarkNonAifa),
                "r" => Some(AifaReviewDecision::Reject),
                "q" | "x" | "esc" => Some(AifaReviewDecision::Exit),
                _ => input
                    .parse::<usize>()
                    .ok()
                    .filter(|index| (1..=candidate_count).contains(index))
                    .map(AifaReviewDecision::Select),
            }
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:?}"))),
    )
}

pub(super) fn has_interactive_terminal() -> bool {
    use std::io::IsTerminal;

    trace_cli_call(
        "cli::commands::has_interactive_terminal",
        || {
            vec![TraceField::new(
                "terminal",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            )]
        },
        || std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
        |result| TraceValue::data(*result),
    )
}

fn interactive_aifa_review(
    medication: &sanikey_core::metadata::Medication,
    therapies: &[sanikey_core::metadata::TherapyEpisode],
    candidates: &[sanikey_core::aifa::AifaCandidate],
) -> Result<Option<AifaReviewDecision>, String> {
    if !has_interactive_terminal() {
        return Ok(None);
    }
    use std::io::{self, Write};

    let trace = trace_current(
        Component::Cli,
        "cli::commands::interactive_aifa_review",
        || {
            vec![
                TraceField::new(
                    "medication",
                    TraceValue::data(redact_secret_assignments(&format!("{medication:#?}"))),
                ),
                TraceField::new(
                    "therapies",
                    TraceValue::data(redact_secret_assignments(&format!("{therapies:#?}"))),
                ),
                TraceField::new(
                    "candidates",
                    TraceValue::data(redact_secret_assignments(&format!("{candidates:#?}"))),
                ),
                TraceField::new(
                    "terminal_input_transport",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
                TraceField::new(
                    "terminal_echo",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
                TraceField::new(
                    "terminal_rendering_details",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let mut displayed = Vec::new();
    macro_rules! display_line {
        ($($argument:tt)*) => {{
            if trace.is_some() {
                let line = format!($($argument)*);
                println!("{line}");
                displayed.push(line);
            } else {
                println!($($argument)*);
            }
        }};
    }
    macro_rules! display_prompt {
        ($($argument:tt)*) => {{
            if trace.is_some() {
                let prompt = format!($($argument)*);
                print!("{prompt}");
                displayed.push(prompt);
            } else {
                print!($($argument)*);
            }
        }};
    }

    display_line!("\nRevisione AIFA: {} ({})", medication.name, medication.id);
    display_line!("Farmaco curato:");
    for (label, value) in [
        ("Principio attivo", medication.active_ingredient.as_deref()),
        ("Forma", medication.form.as_deref()),
        ("Dosaggio", medication.strength_per_unit.as_deref()),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            display_line!("  {label}: {value}");
        }
    }
    for therapy in therapies {
        display_line!("Terapia {}:", therapy.id);
        if let Some(value) = therapy.dosage.as_deref().filter(|value| !value.is_empty()) {
            display_line!("  Dose: {value}");
        }
        if !therapy.schedule.is_empty() {
            display_line!("  Schema: {}", therapy.schedule.join(", "));
        }
        if let Some(value) = therapy
            .instructions
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            display_line!("  Istruzioni: {value}");
        }
        if let Some((start, end)) = therapy.start_date.as_ref().zip(therapy.end_date.as_ref()) {
            display_line!("  Periodo: {start} - {end}");
        } else if let Some(value) = therapy
            .start_date
            .as_deref()
            .or(therapy.end_date.as_deref())
        {
            display_line!("  Periodo: {value}");
        }
        if let Some(value) = therapy.role.as_deref().filter(|value| !value.is_empty()) {
            display_line!("  Ruolo: {value}");
        }
    }
    if candidates.is_empty() {
        display_line!("Nessun candidato automatico rilevato.");
    } else {
        display_line!("Candidati AIFA:");
        for (index, candidate) in candidates.iter().enumerate() {
            let form_strength = [candidate.form.as_deref(), candidate.strength.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" - ");
            display_line!(
                "  {}. {}{}{}",
                index + 1,
                candidate.title,
                if form_strength.is_empty() {
                    String::new()
                } else {
                    format!(" — {form_strength}")
                },
                if candidate.mismatches.is_empty() {
                    String::new()
                } else {
                    format!(" — da verificare: {}", candidate.mismatches.join(", "))
                },
            );
            display_line!(
                "     Principi attivi: {} | ATC: {} | Via: {} | AIFA={}/{}",
                candidate.active_ingredients.join(", "),
                candidate.atc.join(", "),
                candidate.routes.join(", "),
                candidate.codice_sis,
                candidate.aic6
            );
            if let Some(company) = &candidate.company {
                display_line!("     Titolare: {company}");
            }
            if !candidate.packages.is_empty() {
                display_line!(
                    "     Confezioni: {}",
                    candidate
                        .packages
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; ")
                );
            }
        }
    }
    let result = (|| {
        loop {
            display_prompt!("Scelta [numero=approva, s=cerca, n=non AIFA, r=rifiuta, q=esci]: ");
            io::stdout().flush().map_err(|error| error.to_string())?;
            let mut input = String::new();
            if io::stdin()
                .read_line(&mut input)
                .map_err(|error| error.to_string())?
                == 0
            {
                return Ok(None);
            }
            match parse_aifa_review_input(&input, candidates.len()) {
                Some(AifaReviewDecision::ManualSearch(_)) => {
                    display_prompt!("Ricerca manuale AIFA: ");
                    io::stdout().flush().map_err(|error| error.to_string())?;
                    if let Some(query) =
                        read_aifa_manual_search_query().map_err(|error| error.to_string())?
                    {
                        if !query.is_empty() {
                            return Ok(Some(AifaReviewDecision::ManualSearch(query)));
                        }
                    } else {
                        return Ok(None);
                    }
                }
                Some(decision) => return Ok(Some(decision)),
                None => display_line!(
                    "Scelta non valida; selezionare un candidato mostrato o un'azione."
                ),
            }
        }
    })();
    if let Some(trace) = trace {
        let result_text = redact_secret_assignments(&format!("{result:?}"));
        let displayed_text = redact_secret_assignments(&displayed.join("\n"));
        let _ = trace.finish(TraceValue::record(&[
            TraceField::new("displayed_text", TraceValue::data(displayed_text)),
            TraceField::new("decision", TraceValue::data(result_text)),
        ]));
    }
    result
}

fn read_aifa_manual_search_query() -> std::io::Result<Option<String>> {
    use std::io;

    trace_cli_call(
        "cli::commands::read_aifa_manual_search_query",
        || {
            vec![
                TraceField::new("prompt", TraceValue::data("Ricerca manuale AIFA: ")),
                TraceField::new(
                    "terminal_input_transport",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
                TraceField::new(
                    "terminal_echo",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
        || -> io::Result<Option<String>> {
            let mut query = String::new();
            if io::stdin().read_line(&mut query)? == 0 {
                Ok(None)
            } else {
                Ok(Some(query.trim().to_owned()))
            }
        },
        |result| {
            TraceValue::data(match result {
                Ok(Some(query)) => redact_secret_assignments(query),
                Ok(None) => "eof".to_owned(),
                Err(error) => redact_secret_assignments(&error.to_string()),
            })
        },
    )
}

#[derive(Default)]
struct SimpleConfigArguments {
    config_option: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    patient: Option<String>,
    include_disabled: bool,
    no_progress: bool,
    positionals: Vec<String>,
}

fn parse_simple_config_arguments(
    args: &[String],
    allow_config_option: bool,
    allow_patient: bool,
    allow_include_disabled: bool,
    allow_no_progress: bool,
) -> Result<SimpleConfigArguments, String> {
    trace_cli_call(
        "cli::commands::parse_simple_config_arguments",
        || {
            vec![
                TraceField::new("args", TraceValue::data(redact_cli_arguments(args))),
                TraceField::new("allow_config_option", TraceValue::data(allow_config_option)),
                TraceField::new("allow_patient", TraceValue::data(allow_patient)),
                TraceField::new(
                    "allow_include_disabled",
                    TraceValue::data(allow_include_disabled),
                ),
                TraceField::new("allow_no_progress", TraceValue::data(allow_no_progress)),
            ]
        },
        || {
            let mut parsed = SimpleConfigArguments::default();
            let mut index = 0;
            let mut positional_only = false;
            while index < args.len() {
                let argument = &args[index];
                if positional_only {
                    parsed.positionals.push(argument.clone());
                } else if argument == "--" {
                    positional_only = true;
                } else if allow_config_option && (argument == "-c" || argument == "--config") {
                    let value = next_value(args, &mut index, argument)?;
                    if parsed.config_option.replace(PathBuf::from(value)).is_some() {
                        return Err("è consentito un solo percorso di configurazione".to_owned());
                    }
                } else if allow_config_option
                    && let Some(value) = argument.strip_prefix("--config=")
                {
                    ensure_value(value, "--config")?;
                    if parsed.config_option.replace(PathBuf::from(value)).is_some() {
                        return Err("è consentito un solo percorso di configurazione".to_owned());
                    }
                } else if argument == "-r" || argument == "--repo-root" {
                    parsed.repo_root = Some(PathBuf::from(next_value(args, &mut index, argument)?));
                } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                    ensure_value(value, "--repo-root")?;
                    parsed.repo_root = Some(PathBuf::from(value));
                } else if allow_patient && (argument == "-p" || argument == "--patient") {
                    parsed.patient = Some(next_value(args, &mut index, argument)?.to_owned());
                } else if allow_patient && let Some(value) = argument.strip_prefix("--patient=") {
                    ensure_value(value, "--patient")?;
                    parsed.patient = Some(value.to_owned());
                } else if allow_include_disabled && (argument == "-a" || argument == "--all") {
                    parsed.include_disabled = true;
                } else if allow_no_progress && (argument == "-q" || argument == "--no-progress") {
                    parsed.no_progress = true;
                } else if argument.starts_with('-') {
                    return Err(format!("opzione non riconosciuta: {argument}"));
                } else {
                    parsed.positionals.push(argument.clone());
                }
                index += 1;
            }
            Ok(parsed)
        },
        |result| match result {
            Ok(parsed) => TraceValue::record(&[
                TraceField::new(
                    "config_option",
                    parsed
                        .config_option
                        .as_deref()
                        .map_or(TraceValue::data(None::<String>), TraceValue::path),
                ),
                TraceField::new(
                    "repo_root",
                    parsed
                        .repo_root
                        .as_deref()
                        .map_or(TraceValue::data(None::<String>), TraceValue::path),
                ),
                TraceField::new(
                    "patient",
                    TraceValue::data(
                        parsed
                            .patient
                            .as_deref()
                            .map(|value| redact_cli_text(value, args)),
                    ),
                ),
                TraceField::new(
                    "include_disabled",
                    TraceValue::data(parsed.include_disabled),
                ),
                TraceField::new("no_progress", TraceValue::data(parsed.no_progress)),
                TraceField::new(
                    "positionals",
                    TraceValue::data(redact_cli_arguments(&parsed.positionals)),
                ),
            ]),
            Err(error) => TraceValue::data(redact_cli_text(error, args)),
        },
    )
}

fn config_path_from_arguments(
    config_option: Option<PathBuf>,
    positional_config: Option<&str>,
) -> Result<PathBuf, String> {
    let trace = trace_current(
        Component::Cli,
        "cli::commands::config_path_from_arguments",
        || {
            vec![
                TraceField::new(
                    "config_option",
                    config_option
                        .as_deref()
                        .map_or(TraceValue::data(None::<String>), TraceValue::path),
                ),
                TraceField::new(
                    "positional_config",
                    positional_config.map_or(TraceValue::data(None::<String>), |path| {
                        TraceValue::path(Path::new(path))
                    }),
                ),
            ]
        },
    );
    let result = match (config_option, positional_config) {
        (Some(_), Some(_)) => Err("specificare la configurazione una sola volta".to_owned()),
        (Some(path), None) => Ok(path),
        (None, Some(path)) => Ok(PathBuf::from(path)),
        (None, None) => default_accounts_path(None).map_err(|error| error.message().to_owned()),
    };
    if let Some(trace) = trace {
        let output = match &result {
            Ok(path) => TraceValue::path(path),
            Err(error) => TraceValue::data(redact_secret_assignments(error)),
        };
        let _ = trace.finish(output);
    }
    result
}

fn display_path_from_root(path: &Path, root: Option<&Path>) -> String {
    trace_cli_call(
        "cli::commands::display_path_from_root",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new(
                    "root",
                    root.map_or(TraceValue::data(None::<String>), TraceValue::path),
                ),
            ]
        },
        || {
            let Ok(current_directory) = std::env::current_dir() else {
                return path.display().to_string();
            };
            let root = root.unwrap_or(&current_directory);
            let absolute = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
            absolute
                .strip_prefix(&root)
                .map(|relative| relative.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.display().to_string())
        },
        |result| TraceValue::data(redact_secret_assignments(result)),
    )
}

pub(super) fn execute_extract_text(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_extract_text", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey extract-text [config.toml] [-p|--patient <id>] [-v|--verbose]\n"
                    .to_owned(),
                String::new(),
            );
        }
        let mut verbose = false;
        let mut filtered = Vec::with_capacity(args.len());
        for argument in args {
            if argument == "-v" || argument == "--verbose" {
                verbose = true;
            } else {
                filtered.push(argument.clone());
            }
        }
        let parsed = match parse_simple_config_arguments(&filtered, false, true, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per extract-text"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let repo_root = parsed.repo_root.clone();
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, parsed.patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            let documents = match scan_documents(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            for document in documents {
                let extracted = match sanikey_core::build::extract_document_text_for_cli(
                    person, &document, false,
                ) {
                    Ok(extracted) => extracted,
                    Err(error) => return CommandResult::operation_error(error),
                };
                let pages = if document.kind == "text" {
                    "1".to_owned()
                } else {
                    sanikey_core::pdf::pdf_page_count(&document)
                        .map_or_else(|| "?".to_owned(), |count| count.to_string())
                };
                let fingerprint = if verbose {
                    format!(
                        "sha256={} ",
                        &document.sha256[..document.sha256.len().min(12)]
                    )
                } else {
                    String::new()
                };
                output.push_str(&format!(
                    "{:<12} {}pagine={:>5} avvisi={:>3} {}\n",
                    person.id,
                    fingerprint,
                    pages,
                    extracted.warnings.len(),
                    display_path_from_root(&document.path, repo_root.as_deref())
                ));
                for warning in extracted.warnings {
                    output.push_str(&format!(
                        "AVVISO: {}: {warning}\n",
                        display_path_from_root(&document.path, repo_root.as_deref())
                    ));
                }
            }
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_discover_parameters(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_discover_parameters", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey discover-parameters [-c|--config <file>] [patient]\n".to_owned(),
                String::new(),
            );
        }
        execute_parameter_command(args, ParameterCommand::Discover)
    })
}

pub(super) fn execute_build_parameter_slices(args: &[String]) -> CommandResult {
    trace_command_call(
        "cli::commands::execute_build_parameter_slices",
        args,
        || {
            if args
                .iter()
                .any(|argument| argument == "--help" || argument == "-h")
            {
                return CommandResult::success(
                    "Uso: sanikey build-parameter-slices [-c|--config <file>] [patient]\n"
                        .to_owned(),
                    String::new(),
                );
            }
            execute_parameter_command(args, ParameterCommand::Slices)
        },
    )
}

#[derive(Clone, Copy)]
enum ParameterCommand {
    Discover,
    Slices,
}

fn execute_parameter_command(args: &[String], command: ParameterCommand) -> CommandResult {
    trace_command_call_extra(
        "cli::commands::execute_parameter_command",
        args,
        || {
            vec![TraceField::new(
                "command",
                TraceValue::data(match command {
                    ParameterCommand::Discover => "discover",
                    ParameterCommand::Slices => "slices",
                }),
            )]
        },
        || {
            let parsed = match parse_simple_config_arguments(args, true, false, false, false) {
                Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
                Ok(_) => {
                    return CommandResult::usage_error("troppi argomenti per il comando parametri");
                }
                Err(error) => return CommandResult::usage_error(error),
            };
            let patient_id = parsed.positionals.first().map(String::as_str);
            let config_path = match config_path_from_arguments(parsed.config_option, None) {
                Ok(path) => path,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config = match load_accounts(config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let people = match selected_people(&config, patient_id) {
                Ok(people) => people,
                Err(error) => return CommandResult::operation_error(error),
            };
            let mut output = String::new();
            for person in people {
                let documents: Vec<_> = match scan_document_inventory(person) {
                    Ok(documents) => documents
                        .into_iter()
                        .filter(|document| !document.kind.starts_with("dicom_"))
                        .collect(),
                    Err(error) => return CommandResult::operation_error(error),
                };
                let extracted =
                    match sanikey_core::build::load_cached_extracted_text(person, &documents) {
                        Ok(extracted) => extracted,
                        Err(error) => return CommandResult::operation_error(error),
                    };
                let patient_rules = person.metadata_directory.join("parameters.toml");
                if matches!(command, ParameterCommand::Slices) && !patient_rules.exists() {
                    return CommandResult::operation_error(format!(
                        "regole parametri assenti: {}",
                        patient_rules.display()
                    ));
                }
                let common_rules = person
                    .search
                    .dictionary
                    .as_ref()
                    .and_then(|path| path.parent())
                    .map(|directory| directory.join("parameters.toml"))
                    .unwrap_or_else(|| person.metadata_directory.join("parameters.common.toml"));
                let rules = match sanikey_core::parameter_rules::load_patient_parameter_rules(
                    &common_rules,
                    &patient_rules,
                    &person.search.dictionary_data,
                ) {
                    Ok(rules) => rules,
                    Err(error) => return CommandResult::operation_error(error),
                };
                match command {
                    ParameterCommand::Discover => {
                        let discovery = match sanikey_core::parameter_slices::discover_candidates(
                            &documents,
                            &extracted,
                            None,
                            &rules.discovery,
                            None,
                        ) {
                            Ok(discovery) => discovery,
                            Err(error) => return CommandResult::operation_error(error),
                        };
                        if let Err(error) = sanikey_core::parameter_reports::write_parameter_reports(
                            &person.local_build,
                            &discovery,
                            None,
                        ) {
                            return CommandResult::operation_error(error);
                        }
                        output.push_str(&format!(
                            "paziente={} righe_analizzate={} candidati={} gruppi_proposti={}\n",
                            person.id,
                            discovery.analyzed_lines,
                            discovery.candidates.len(),
                            discovery.proposed_groups.len()
                        ));
                    }
                    ParameterCommand::Slices => {
                        let accepted_labels: Vec<_> = rules
                            .rules
                            .iter()
                            .filter(|rule| rule.enabled)
                            .flat_map(|rule| rule.synonyms.iter().cloned())
                            .collect();
                        let discovery =
                            match sanikey_core::parameter_slices::discover_configured_candidates(
                                &documents,
                                &extracted,
                                &accepted_labels,
                                None,
                                &rules.discovery,
                            ) {
                                Ok(discovery) => discovery,
                                Err(error) => return CommandResult::operation_error(error),
                            };
                        let result = sanikey_core::parameter_rules::build_parameter_slices(
                            &discovery.candidates,
                            &rules,
                        );
                        if let Err(error) =
                            sanikey_core::parameter_reports::write_parameter_extraction_reports(
                                &person.local_build,
                                &result,
                            )
                        {
                            return CommandResult::operation_error(error);
                        }
                        if let Err(error) =
                            sanikey_core::parameter_reports::write_parameter_rejections(
                                &person.local_build,
                                &discovery,
                                &result,
                                &[],
                            )
                        {
                            return CommandResult::operation_error(error);
                        }
                        let rejected = result
                            .decisions
                            .iter()
                            .filter(|decision| !decision.accepted)
                            .count();
                        output.push_str(&format!(
                    "paziente={} righe_analizzate={} candidati={} regole_applicate={} punti_accettati={} punti_rifiutati={}\n",
                    person.id,
                    discovery.analyzed_lines,
                    discovery.candidates.len(),
                    rules.rules.len(),
                    result.points.len(),
                    rejected
                ));
                    }
                }
            }
            CommandResult::success(output, String::new())
        },
    )
}

pub(super) fn execute_build_database(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_build_database", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey build-database [config.toml] [-p|--patient <id>]\n".to_owned(),
                String::new(),
            );
        }
        let parsed = match parse_simple_config_arguments(args, false, true, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per build-database"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let repo_root = parsed.repo_root.clone();
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, parsed.patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            let documents = match scan_document_inventory(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            let metadata = match load_curated_metadata(&person.metadata_directory) {
                Ok(metadata) => metadata,
                Err(error) => return CommandResult::operation_error(error),
            };
            let studies = sanikey_core::dicom::catalog_dicom_studies(person, &documents);
            let result = match sanikey_core::database::build_database(
                person,
                &documents,
                &metadata,
                &studies,
                &[],
            ) {
                Ok(result) => result,
                Err(error) => return CommandResult::operation_error(error),
            };
            output.push_str(&format!(
                "paziente={} database={} documenti={} studi_dicom={}\n",
                person.id,
                display_path_from_root(&result.path, repo_root.as_deref()),
                result.documents,
                result.dicom_studies
            ));
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_generate_exports(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_generate_exports", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey generate-exports [config.toml] [-p|--patient <id>]\n".to_owned(),
                String::new(),
            );
        }
        let parsed = match parse_simple_config_arguments(args, false, true, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per generate-exports"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let repo_root = parsed.repo_root.clone();
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, parsed.patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            let documents = match scan_document_inventory(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            let metadata = match load_curated_metadata(&person.metadata_directory) {
                Ok(metadata) => metadata,
                Err(error) => return CommandResult::operation_error(error),
            };
            let result = match sanikey_core::exports::generate_exports(
                person,
                &documents,
                &metadata,
                &[],
                &[],
            ) {
                Ok(result) => result,
                Err(error) => return CommandResult::operation_error(error),
            };
            output.push_str(&format!(
                "paziente={} dati={}\n",
                person.id,
                display_path_from_root(&result.data_dir, repo_root.as_deref())
            ));
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_validate_config(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_validate_config", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey validate-config [config.toml] [-r|--repo-root <directory>]\n"
                    .to_owned(),
                String::new(),
            );
        }
        let parsed = match parse_simple_config_arguments(args, false, false, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per validate-config"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let repo_root = parsed
            .repo_root
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        if let Err(error) = prepare_people_metadata(&config, repo_root) {
            return CommandResult::operation_error(error);
        }
        let enabled = config.enabled_people().count();
        let total = config.people.len();
        let output = format!(
            "configurazione={}\npazienti={total}\nabilitati={enabled}\nstato=ok\n",
            display_path(&config.path)
        );
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_list_patients(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_list_patients", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey list-patients [config.toml] [-a|--all] [-r|--repo-root <directory>]\n"
                .to_owned(),
            String::new(),
        );
        }
        let parsed = match parse_simple_config_arguments(args, false, false, true, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per list-patients"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut people: Vec<_> = if parsed.include_disabled {
            config.people.iter().collect()
        } else {
            config.enabled_people().collect()
        };
        people.sort_by(|left, right| {
            (!left.enabled, left.id.to_lowercase()).cmp(&(!right.enabled, right.id.to_lowercase()))
        });
        let id_width = people
            .iter()
            .map(|person| person.id.len())
            .max()
            .unwrap_or(0);
        let state_width = if parsed.include_disabled {
            "disabilitato".len()
        } else {
            "abilitato".len()
        };
        let mut output = String::new();
        for person in people {
            let state = if person.enabled {
                "abilitato"
            } else {
                "disabilitato"
            };
            output.push_str(&format!(
                "{:<id_width$}   {state:<state_width$}   {}\n",
                person.id, person.display_name
            ));
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_scan_documents(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_scan_documents", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey scan-documents [config.toml] [-p|--patient <id>] [-v|--verbose] [-o|--output <file>] [-f|--format text|csv] [-P|--preflight] [-S|--no-stage-containers] [-q|--no-progress] [-r|--repo-root <directory>]\n".to_owned(),
            String::new(),
        );
        }
        let mut config = None;
        let mut patient = None;
        let mut output_path = None;
        let mut output_format = None;
        let mut verbose = false;
        let mut preflight = false;
        let mut no_stage = false;
        let mut index = 0;
        let mut positional_only = false;
        let mut positionals = Vec::new();
        while index < args.len() {
            let argument = &args[index];
            if positional_only {
                positionals.push(argument.clone());
            } else if argument == "--" {
                positional_only = true;
            } else if argument == "-p" || argument == "--patient" {
                patient = match next_value(args, &mut index, argument) {
                    Ok(value) => Some(value.to_owned()),
                    Err(error) => return CommandResult::usage_error(error),
                };
            } else if let Some(value) = argument.strip_prefix("--patient=") {
                if let Err(error) = ensure_value(value, "--patient") {
                    return CommandResult::usage_error(error);
                }
                patient = Some(value.to_owned());
            } else if argument == "-o" || argument == "--output" {
                output_path = match next_value(args, &mut index, argument) {
                    Ok(value) => Some(PathBuf::from(value)),
                    Err(error) => return CommandResult::usage_error(error),
                };
            } else if let Some(value) = argument.strip_prefix("--output=") {
                if let Err(error) = ensure_value(value, "--output") {
                    return CommandResult::usage_error(error);
                }
                output_path = Some(PathBuf::from(value));
            } else if argument == "-f" || argument == "--format" {
                output_format = match next_value(args, &mut index, argument) {
                    Ok(value) => Some(value.to_owned()),
                    Err(error) => return CommandResult::usage_error(error),
                };
            } else if let Some(value) = argument.strip_prefix("--format=") {
                output_format = Some(value.to_owned());
            } else if argument == "-v" || argument == "--verbose" {
                verbose = true;
            } else if argument == "-P" || argument == "--preflight" {
                preflight = true;
            } else if argument == "-S" || argument == "--no-stage-containers" {
                no_stage = true;
            } else if argument == "-q" || argument == "--no-progress" {
                // The inventory API does not emit progress events.
            } else if argument == "-r" || argument == "--repo-root" {
                if let Err(error) = next_value(args, &mut index, argument) {
                    return CommandResult::usage_error(error);
                }
            } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                if let Err(error) = ensure_value(value, "--repo-root") {
                    return CommandResult::usage_error(error);
                }
            } else if argument.starts_with('-') {
                return CommandResult::usage_error(format!("opzione non riconosciuta: {argument}"));
            } else {
                positionals.push(argument.clone());
            }
            index += 1;
        }
        if positionals.len() > 1 {
            return CommandResult::usage_error("troppi argomenti per scan-documents");
        }
        if output_format
            .as_deref()
            .is_some_and(|format| format != "text" && format != "csv")
        {
            return CommandResult::usage_error("--format: scegliere text o csv");
        }
        if output_path.is_none() && output_format.is_some() {
            return CommandResult::operation_error("--format è valido solo con --output");
        }
        let config_path = match config_path_from_arguments(
            config.take(),
            positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        let mut rows = Vec::new();
        for person in people {
            if let Err(error) = load_curated_metadata(&person.metadata_directory) {
                return CommandResult::operation_error(error);
            }
            let inventory = match scan_document_inventory(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            let duplicates = find_duplicate_documents(&inventory);
            let excluded = match excluded_source_files(person) {
                Ok(paths) => paths,
                Err(error) => return CommandResult::operation_error(error),
            };
            let source_documents = match scan_documents(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            let mut catalog_documents = source_documents.clone();
            let mut staging_warnings = Vec::new();
            let mut staging_counts = None;
            let mut preflight_warnings = Vec::new();
            let mut dicom_warnings = Vec::new();
            let mut warning_messages = Vec::new();
            for (digest, copies) in &duplicates {
                if let Some(retained) = copies.first() {
                    for skipped in copies.iter().skip(1) {
                        warning_messages.push(format!(
                        "contenuto documento duplicato saltato. I file seguenti sono identici (sha256={digest}): \n{}\n{}",
                        retained.path.display(),
                        skipped.path.display()
                    ));
                    }
                }
            }
            if preflight {
                for document in &source_documents {
                    let suffix = document
                        .path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    if suffix == "pdf"
                        || suffix == "doc"
                        || document.kind.starts_with("dicom_")
                        || !matches!(document.kind.as_str(), "archive" | "office")
                    {
                        continue;
                    }
                    let warnings =
                        match sanikey_core::build::preflight_document_for_cli(person, document) {
                            Ok(warnings) => warnings,
                            Err(error) => return CommandResult::operation_error(error),
                        };
                    preflight_warnings.extend(
                        warnings
                            .into_iter()
                            .map(|warning| format!("{}: {warning}", document.path.display())),
                    );
                }
            }
            if !no_stage {
                match stage_container_documents(person, &source_documents) {
                    Ok(staging) => {
                        let archives = staging
                            .members
                            .iter()
                            .map(|member| &member.container_id)
                            .collect::<std::collections::HashSet<_>>()
                            .len();
                        staging_counts =
                            Some((archives, staging.members.len(), staging.documents.len()));
                        catalog_documents.extend(staging.documents);
                        staging_warnings = staging.warning_messages;
                    }
                    Err(error) => return CommandResult::operation_error(error),
                }
            }
            let studies = catalog_dicom_studies(person, &catalog_documents);
            dicom_warnings.extend(studies.iter().flat_map(|study| {
                study
                    .warnings
                    .iter()
                    .map(|warning| format!("{}: {warning}", study.support_path.display()))
            }));
            let mut static_warnings = Vec::new();
            for document in &source_documents {
                if document.kind == "binary" {
                    let suffix = document
                        .path
                        .extension()
                        .map(|extension| format!(".{}", extension.to_string_lossy().to_lowercase()))
                        .unwrap_or_else(|| "file senza estensione".to_owned());
                    static_warnings.push(format!(
                        "{}: estrazione testo non supportata per {suffix}",
                        document.path.display()
                    ));
                }
            }
            warning_messages.extend(dicom_warnings);
            warning_messages.extend(static_warnings);
            warning_messages.extend(staging_warnings.iter().cloned());
            warning_messages.extend(preflight_warnings);
            output.push_str(&format!(
                "paziente={} files={} documenti={} duplicati={} avvisi={} esclusi={}",
                person.id,
                inventory.len(),
                source_documents.len(),
                duplicates.len(),
                warning_messages.len(),
                excluded.len()
            ));
            if let Some((archives, members, documents)) = staging_counts {
                output.push_str(&format!(
                " archivi_preparati={archives} membri_in_archivi={members} documenti_derivati={documents}"
            ));
            }
            output.push('\n');
            for warning in &warning_messages {
                output.push_str(&format!("AVVISO: {warning}\n"));
            }
            if verbose {
                output.push_str(&format_scan_verbose(person, &source_documents));
            }
            rows.extend(
                source_documents
                    .into_iter()
                    .map(|document| (person, document)),
            );
        }
        if let Some(path) = output_path {
            let format = output_format.as_deref().unwrap_or("text");
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                && let Err(error) = std::fs::create_dir_all(parent)
            {
                return CommandResult::operation_error(format!(
                    "impossibile creare la directory output {}: {error}",
                    display_path(parent)
                ));
            }
            let contents = format_scan_file(&rows, format);
            if let Err(error) = std::fs::write(&path, contents) {
                return CommandResult::operation_error(format!(
                    "impossibile scrivere l'output della scansione {}: {error}",
                    display_path(&path)
                ));
            }
        }
        CommandResult::success(output, String::new())
    })
}

fn scan_legacy_row(document: &DocumentRecord) -> [String; 7] {
    trace_cli_call(
        "cli::commands::scan_legacy_row",
        || {
            vec![TraceField::new(
                "document",
                TraceValue::data(redact_secret_assignments(&format!("{document:#?}"))),
            )]
        },
        || {
            [
                document.patient_id.clone(),
                document.kind.clone(),
                document.category.clone(),
                document.date.clone().unwrap_or_default(),
                document.title.clone(),
                document.sha256.clone(),
                document.path.display().to_string(),
            ]
        },
        |row| {
            TraceValue::data(
                row.iter()
                    .map(|value| redact_secret_assignments(value))
                    .collect::<Vec<_>>(),
            )
        },
    )
}

fn format_scan_file(rows: &[(&PersonConfig, DocumentRecord)], format: &str) -> String {
    trace_cli_call(
        "cli::commands::format_scan_file",
        || {
            vec![
                TraceField::new(
                    "rows",
                    TraceValue::data(redact_secret_assignments(&format!("{rows:#?}"))),
                ),
                TraceField::new("format", TraceValue::data(format)),
            ]
        },
        || {
            let mut output = String::new();
            if format == "csv" {
                output.push_str("paziente,tipo,categoria,data,titolo,sha256,path\n");
                for (_, document) in rows {
                    let row = scan_legacy_row(document);
                    output.push_str(
                        &row.iter()
                            .map(|field| format!("\"{}\"", field.replace('"', "\"\"")))
                            .collect::<Vec<_>>()
                            .join(","),
                    );
                    output.push('\n');
                }
            } else {
                for (_, document) in rows {
                    output.push_str(&scan_legacy_row(document).join("\t"));
                    output.push('\n');
                }
            }
            output
        },
        |output| TraceValue::data(redact_secret_assignments(output)),
    )
}

fn format_scan_verbose(person: &PersonConfig, documents: &[DocumentRecord]) -> String {
    trace_cli_call(
        "cli::commands::format_scan_verbose",
        || {
            vec![
                TraceField::new(
                    "person",
                    TraceValue::data(redact_secret_assignments(&format!("{person:#?}"))),
                ),
                TraceField::new(
                    "documents",
                    TraceValue::data(redact_secret_assignments(&format!("{documents:#?}"))),
                ),
            ]
        },
        || {
            if documents.is_empty() {
                return format!("paziente={} documenti_acquisiti=0\n", person.id);
            }
            let mut rows = vec![[
                "paziente".to_owned(),
                "tipo".to_owned(),
                "data".to_owned(),
                "categoria".to_owned(),
                "sha256".to_owned(),
                "file".to_owned(),
            ]];
            rows.extend(documents.iter().map(|document| {
                [
                    document.patient_id.clone(),
                    document.kind.clone(),
                    format_scan_date(document.date.as_deref()),
                    document.category.clone(),
                    document.sha256.chars().take(12).collect(),
                    document
                        .path
                        .strip_prefix(&person.source_documents)
                        .map(|path| path.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|_| document.path.display().to_string()),
                ]
            }));
            let widths = (0..6)
                .map(|index| rows.iter().map(|row| row[index].len()).max().unwrap_or(0))
                .collect::<Vec<_>>();
            let mut output = format!(
                "paziente={} documenti_acquisiti={}\n",
                person.id,
                documents.len()
            );
            for (row_index, row) in rows.iter().enumerate() {
                for index in 0..row.len() {
                    if index > 0 {
                        output.push_str("  ");
                    }
                    if index + 1 == row.len() {
                        output.push_str(&row[index]);
                    } else {
                        output.push_str(&format!("{:<width$}", row[index], width = widths[index]));
                    }
                }
                output.push('\n');
                if row_index == 0 {
                    output.push_str(
                        &widths
                            .iter()
                            .enumerate()
                            .map(|(index, width)| {
                                if index + 1 == widths.len() {
                                    "----".to_owned()
                                } else {
                                    "-".repeat((*width).min(20))
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("  "),
                    );
                    output.push('\n');
                }
            }
            output
        },
        |output| TraceValue::data(redact_secret_assignments(output)),
    )
}

fn format_scan_date(value: Option<&str>) -> String {
    trace_cli_call(
        "cli::commands::format_scan_date",
        || {
            vec![TraceField::new(
                "value",
                TraceValue::data(value.map(redact_secret_assignments)),
            )]
        },
        || {
            let Some(value) = value else {
                return String::new();
            };
            let mut parts = value.split('-');
            match (parts.next(), parts.next(), parts.next(), parts.next()) {
                (Some(year), Some(month), Some(day), None)
                    if !year.is_empty()
                        && !month.is_empty()
                        && !day.is_empty()
                        && year.chars().all(|character| character.is_ascii_digit())
                        && month.chars().all(|character| character.is_ascii_digit())
                        && day.chars().all(|character| character.is_ascii_digit()) =>
                {
                    format!("{day}/{month}/{year}")
                }
                _ => value.to_owned(),
            }
        },
        |result| TraceValue::data(redact_secret_assignments(result)),
    )
}

pub(super) fn execute_document_integrity(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_document_integrity", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey document-integrity [-c|--config <file>] <before|after|check> [-p|--patient <id>] [-o|--output-dir <directory>] [-r|--repo-root <directory>]\n".to_owned(),
            String::new(),
        );
        }
        let mut filtered = Vec::with_capacity(args.len());
        let mut output_dir = PathBuf::from("local-data");
        let mut output_dir_seen = false;
        let mut index = 0;
        while index < args.len() {
            let argument = &args[index];
            if argument == "-o" || argument == "--output-dir" {
                let value = match next_value(args, &mut index, argument) {
                    Ok(value) => value,
                    Err(error) => return CommandResult::usage_error(error),
                };
                output_dir = PathBuf::from(value);
                output_dir_seen = true;
            } else if let Some(value) = argument.strip_prefix("--output-dir=") {
                if let Err(error) = ensure_value(value, "--output-dir") {
                    return CommandResult::usage_error(error);
                }
                output_dir = PathBuf::from(value);
                output_dir_seen = true;
            } else {
                filtered.push(argument.clone());
            }
            index += 1;
        }
        let parsed = match parse_simple_config_arguments(&filtered, true, true, false, false) {
            Ok(parsed) if parsed.positionals.len() == 1 => parsed,
            Ok(_) => return CommandResult::usage_error("specificare before, after o check"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let action = parsed.positionals[0].as_str();
        if !matches!(action, "before" | "after" | "check") {
            return CommandResult::usage_error(
                "azione non valida: scegliere before, after o check",
            );
        }
        if output_dir_seen && output_dir.as_os_str().is_empty() {
            return CommandResult::usage_error("--output-dir: atteso un percorso");
        }
        let config_path = match config_path_from_arguments(parsed.config_option, None) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, parsed.patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        let mut status = 0;
        for person in people {
            let result = if action == "check" {
                check_source_snapshots(&person.id, &output_dir)
            } else {
                write_source_snapshot(&person.id, &person.source_documents, action, &output_dir)
            };
            match result {
                Ok(result) => {
                    output.push_str(&format!(
                        "paziente={} azione={} stato={} sha256={} mtime={}\n",
                        result.patient_id,
                        action,
                        result.status,
                        display_path(&result.sha256_path),
                        display_path(&result.mtime_path)
                    ));
                    if action == "check" && result.status != "ok" {
                        status = 1;
                    }
                }
                Err(error) => {
                    output.push_str(&format!("ERRORE: paziente={} {}\n", person.id, error));
                    status = 1;
                }
            }
        }
        CommandResult {
            stdout: output,
            stderr: String::new(),
            status,
            trace_error_projection: None,
            trace_stdout_projection: None,
        }
    })
}

pub(super) fn execute_import_observations(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_import_observations", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey import-observations [-c|--config <file>] [paziente] [-r|--repo-root <directory>]\n".to_owned(),
            String::new(),
        );
        }
        let parsed = match parse_simple_config_arguments(args, true, false, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("specificare al massimo un paziente"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let patient_id = parsed.positionals.first().map(String::as_str);
        let config_path = match config_path_from_arguments(parsed.config_option, None) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, patient_id) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            match import_observations(&person.metadata_directory, &person.source_documents) {
                Ok(result) => {
                    output.push_str(&format!(
                        "paziente={} serie={} punti={}\n",
                        person.id,
                        result.series.len(),
                        result.points.len()
                    ));
                    for warning in result.warnings {
                        output.push_str(&format!("AVVISO: {warning}\n"));
                    }
                }
                Err(error) => return CommandResult::operation_error(error),
            }
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_process_dicom(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_process_dicom", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey process-dicom [config.toml] [-p|--patient <id>] [-S|--no-stage-containers] [-v|--verbose] [-q|--no-progress] [-r|--repo-root <directory>]\n".to_owned(),
            String::new(),
        );
        }
        let mut patient = None;
        let mut no_stage = false;
        let mut verbose = false;
        let mut positionals = Vec::new();
        let mut index = 0;
        while index < args.len() {
            let argument = &args[index];
            if argument == "-p" || argument == "--patient" {
                patient = match next_value(args, &mut index, argument) {
                    Ok(value) => Some(value.to_owned()),
                    Err(error) => return CommandResult::usage_error(error),
                };
            } else if let Some(value) = argument.strip_prefix("--patient=") {
                if let Err(error) = ensure_value(value, "--patient") {
                    return CommandResult::usage_error(error);
                }
                patient = Some(value.to_owned());
            } else if argument == "-S" || argument == "--no-stage-containers" {
                no_stage = true;
            } else if argument == "-v" || argument == "--verbose" {
                verbose = true;
            } else if argument == "-q" || argument == "--no-progress" {
                // The catalog API does not emit progress events.
            } else if argument == "-r" || argument == "--repo-root" {
                if let Err(error) = next_value(args, &mut index, argument) {
                    return CommandResult::usage_error(error);
                }
            } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                if let Err(error) = ensure_value(value, "--repo-root") {
                    return CommandResult::usage_error(error);
                }
            } else if argument.starts_with('-') {
                return CommandResult::usage_error(format!("opzione non riconosciuta: {argument}"));
            } else {
                positionals.push(argument.clone());
            }
            index += 1;
        }
        if positionals.len() > 1 {
            return CommandResult::usage_error("troppi argomenti per process-dicom");
        }
        let config_path =
            match config_path_from_arguments(None, positionals.first().map(String::as_str)) {
                Ok(path) => path,
                Err(error) => return CommandResult::usage_error(error),
            };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            let source_documents = match scan_document_inventory(person) {
                Ok(documents) => documents,
                Err(error) => return CommandResult::operation_error(error),
            };
            let (documents, staging, staging_summary) = if no_stage {
                (source_documents.clone(), None, None)
            } else {
                match stage_container_documents(person, &source_documents) {
                    Ok(staging) => {
                        let summary = format!(
                            " archivi_preparati={} membri_in_archivi={} documenti_derivati={}",
                            staging
                                .members
                                .iter()
                                .map(|member| member.container_id.as_str())
                                .collect::<std::collections::HashSet<_>>()
                                .len(),
                            staging.members.len(),
                            staging.documents.len()
                        );
                        let mut documents = source_documents.clone();
                        documents.extend(staging.documents.iter().cloned());
                        if verbose {
                            for warning in &staging.warning_messages {
                                output.push_str(&format!("AVVISO: {warning}\n"));
                            }
                        }
                        (documents, Some(staging), Some(summary))
                    }
                    Err(error) => return CommandResult::operation_error(error),
                }
            };
            let studies = catalog_dicom_studies(person, &documents);
            if verbose {
                output.push_str(&format!(
                    "paziente={} studi_dicom={}{}\n",
                    person.id,
                    studies.len(),
                    staging_summary.unwrap_or_default()
                ));
                for study in studies {
                    let extracted = study
                        .extracted_path
                        .as_deref()
                        .map(display_path)
                        .unwrap_or_default();
                    output.push_str(&format!(
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                        study.patient_id,
                        study.support_kind,
                        study.instance_count,
                        study.viewer_paths.len(),
                        study.warnings.len(),
                        study.study_date.as_deref().unwrap_or_default(),
                        study.study_instance_uid.as_deref().unwrap_or_default(),
                        study.study_description.as_deref().unwrap_or_default(),
                        display_path(&study.support_path),
                        extracted
                    ));
                    for warning in study.warnings {
                        output.push_str(&format!("AVVISO: {warning}\n"));
                    }
                }
            } else {
                output.push_str(&format_process_dicom_human(
                    &person.id,
                    &source_documents,
                    &studies,
                    staging.as_ref(),
                ));
            }
        }
        CommandResult::success(output, String::new())
    })
}

fn format_process_dicom_human(
    patient_id: &str,
    source_documents: &[sanikey_core::metadata::DocumentRecord],
    studies: &[DicomStudy],
    staging: Option<&ContainerStagingResult>,
) -> String {
    trace_cli_call(
        "cli::commands::format_process_dicom_human",
        || {
            vec![
                TraceField::new(
                    "patient_id",
                    TraceValue::data(redact_secret_assignments(patient_id)),
                ),
                TraceField::new(
                    "source_documents",
                    TraceValue::data(redact_secret_assignments(&format!("{source_documents:#?}"))),
                ),
                TraceField::new(
                    "studies",
                    TraceValue::data(redact_secret_assignments(&format!("{studies:#?}"))),
                ),
                TraceField::new(
                    "staging",
                    TraceValue::data(redact_secret_assignments(&format!("{staging:#?}"))),
                ),
            ]
        },
        || {
            const CONTAINER_SUFFIXES: [&str; 6] =
                [".7z", ".img", ".iso", ".rar", ".tar.xz", ".zip"];
            const STUDY_KINDS: [&str; 3] = ["dicom_study", "dicomdir_study", "dicom_file"];

            let containers = source_documents
                .iter()
                .filter(|document| {
                    let name = document
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    CONTAINER_SUFFIXES
                        .iter()
                        .any(|suffix| name.ends_with(suffix))
                })
                .collect::<Vec<_>>();
            let mut output = String::new();
            let mut matched_warnings = std::collections::HashSet::new();
            let mut descendants = std::collections::HashMap::new();
            if let Some(staging) = staging {
                let mut children = std::collections::HashMap::<&str, Vec<&str>>::new();
                for member in &staging.members {
                    if ["archive", "dicom_img", "dicom_iso"].contains(&member.kind.as_str()) {
                        children
                            .entry(member.container_id.as_str())
                            .or_default()
                            .push(member.document_id.as_str());
                    }
                }
                for container in &containers {
                    let mut pending = vec![container.document_id.as_str()];
                    let mut seen = std::collections::HashSet::new();
                    while let Some(current) = pending.pop() {
                        if !seen.insert(current) {
                            continue;
                        }
                        pending.extend(children.get(current).into_iter().flatten().copied());
                    }
                    descendants.insert(container.document_id.as_str(), seen);
                }
            }

            for container in containers {
                let support = studies
                    .iter()
                    .find(|study| study.support_path == container.path);
                let matching_warning_indexes = staging
                    .map(|staging| {
                        staging
                            .warning_messages
                            .iter()
                            .enumerate()
                            .filter(|(_, warning)| {
                                warning.contains(&container.path.to_string_lossy().to_string())
                            })
                            .map(|(index, _)| index)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                matched_warnings.extend(matching_warning_indexes.iter().copied());
                let mut warnings = support
                    .map(|study| study.warnings.clone())
                    .unwrap_or_default();
                if let Some(staging) = staging {
                    warnings.extend(
                        matching_warning_indexes
                            .iter()
                            .filter_map(|index| staging.warning_messages.get(*index).cloned()),
                    );
                }
                let mut count = 0usize;
                for study in studies
                    .iter()
                    .filter(|study| STUDY_KINDS.contains(&study.support_kind.as_str()))
                {
                    let attributable = if let Some(staging) = staging {
                        let paths = if study.support_paths.is_empty() {
                            std::slice::from_ref(&study.support_path)
                        } else {
                            &study.support_paths
                        };
                        let owners = paths.iter().filter_map(|path| {
                            let path_text = path.to_string_lossy();
                            staging
                                .members
                                .iter()
                                .find(|member| member.path == path_text)
                                .map(|member| member.container_id.as_str())
                                .or_else(|| {
                                    staging.documents.iter().find_map(|document| {
                                        let belongs = path.starts_with(document.path.parent()?);
                                        if belongs {
                                            document.container_id.as_deref()
                                        } else {
                                            None
                                        }
                                    })
                                })
                        });
                        let container_descendants = descendants
                            .get(container.document_id.as_str())
                            .expect("discendenti del contenitore calcolati");
                        owners
                            .into_iter()
                            .any(|owner| container_descendants.contains(owner))
                    } else {
                        study.support_path == container.path
                    };
                    if attributable {
                        count += 1;
                    }
                }
                let result = if !warnings.is_empty() {
                    format!(
                        "problema: {}",
                        warnings
                            .iter()
                            .map(|warning| single_line_text(&relative_text(warning)))
                            .collect::<Vec<_>>()
                            .join("; ")
                    )
                } else if count == 0 {
                    "nessuno studio DICOM".to_owned()
                } else if count == 1 {
                    "ok".to_owned()
                } else {
                    format!("piu studi DICOM: {count}")
                };
                let support_kind = if support.is_some() || count > 0 {
                    let name = container
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if name.ends_with(".tar.xz") {
                        "dicom_tar_xz"
                    } else if name.ends_with(".7z") {
                        "dicom_7z"
                    } else if name.ends_with(".img") {
                        "dicom_img"
                    } else if name.ends_with(".iso") {
                        "dicom_iso"
                    } else if name.ends_with(".rar") {
                        "dicom_rar"
                    } else {
                        "dicom_zip"
                    }
                } else {
                    container.kind.as_str()
                };
                output.push_str(&format!(
                    "{patient_id}\t{}\t{result}\t{}\n",
                    support_kind,
                    display_path(&container.path)
                ));
            }
            if let Some(staging) = staging {
                for (index, warning) in staging.warning_messages.iter().enumerate() {
                    if !matched_warnings.contains(&index) {
                        output.push_str(&format!(
                            "{patient_id}\tstaging\tproblema: {}\n",
                            single_line_text(&relative_text(warning))
                        ));
                    }
                }
            }
            output
        },
        |output| TraceValue::data(redact_secret_assignments(output)),
    )
}

fn single_line_text(value: &str) -> String {
    trace_cli_call(
        "cli::commands::single_line_text",
        || {
            vec![TraceField::new(
                "value",
                TraceValue::data(redact_secret_assignments(value)),
            )]
        },
        || value.split_whitespace().collect::<Vec<_>>().join(" "),
        |result| TraceValue::data(redact_secret_assignments(result)),
    )
}

pub(super) fn execute_resolve_medication_leaflets(args: &[String]) -> CommandResult {
    trace_command_call(
        "cli::commands::execute_resolve_medication_leaflets",
        args,
        || {
            execute_resolve_medication_leaflets_with_aifa(
                args,
                lookup_aifa_candidate_search,
                probe_leaflet_documents,
            )
        },
    )
}

pub(super) fn execute_resolve_medication_leaflets_with_aifa(
    args: &[String],
    lookup: fn(
        &sanikey_core::metadata::Medication,
        Option<&str>,
    ) -> Option<sanikey_core::aifa::AifaCandidateSearch>,
    probe: fn(&MedicationLeaflet) -> Vec<sanikey_core::aifa::LeafletDownloadFailure>,
) -> CommandResult {
    trace_command_call_extra(
        "cli::commands::execute_resolve_medication_leaflets_with_aifa",
        args,
        || {
            vec![
                TraceField::new(
                    "lookup",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new("probe", TraceValue::Omitted(TraceOmission::UnsupportedType)),
            ]
        },
        || {
            if args
                .iter()
                .any(|argument| argument == "--help" || argument == "-h")
            {
                return CommandResult::success(
            "Uso: sanikey resolve-medication-leaflets [-c|--config <file>] <paziente> [-s|--select FARMACO=NUMERO] [-q|--query FARMACO=TESTO] [-n|--mark-non-aifa FARMACO]\n".to_owned(),
            String::new(),
        );
            }
            let mut select = std::collections::BTreeMap::<String, usize>::new();
            let mut query = std::collections::BTreeMap::<String, String>::new();
            let mut mark_non_aifa = std::collections::BTreeSet::<String>::new();
            let mut filtered = Vec::with_capacity(args.len());
            let mut index = 0;
            while index < args.len() {
                let argument = &args[index];
                let (kind, value) = if argument == "-s" || argument == "--select" {
                    let value = match next_value(args, &mut index, argument) {
                        Ok(value) => value,
                        Err(error) => return CommandResult::usage_error(error),
                    };
                    ("select", value.to_owned())
                } else if let Some(value) = argument.strip_prefix("--select=") {
                    ("select", value.to_owned())
                } else if argument == "-q" || argument == "--query" {
                    let value = match next_value(args, &mut index, argument) {
                        Ok(value) => value,
                        Err(error) => return CommandResult::usage_error(error),
                    };
                    ("query", value.to_owned())
                } else if let Some(value) = argument.strip_prefix("--query=") {
                    ("query", value.to_owned())
                } else if argument == "-n" || argument == "--mark-non-aifa" {
                    let value = match next_value(args, &mut index, argument) {
                        Ok(value) => value,
                        Err(error) => return CommandResult::usage_error(error),
                    };
                    ("mark", value.to_owned())
                } else if let Some(value) = argument.strip_prefix("--mark-non-aifa=") {
                    ("mark", value.to_owned())
                } else {
                    filtered.push(argument.clone());
                    index += 1;
                    continue;
                };
                if kind != "mark" {
                    let Some((medication_id, value_part)) = value.split_once('=') else {
                        return CommandResult::usage_error(format!(
                            "opzione AIFA non valida: {value}"
                        ));
                    };
                    if medication_id.is_empty() || value_part.trim().is_empty() {
                        return CommandResult::usage_error(format!(
                            "opzione AIFA non valida: {value}"
                        ));
                    }
                    if kind == "select" {
                        let Ok(number) = value_part.trim().parse::<usize>() else {
                            return CommandResult::usage_error(format!(
                                "selezione AIFA non valida: {value}"
                            ));
                        };
                        if select.insert(medication_id.to_owned(), number).is_some() {
                            return CommandResult::usage_error(format!(
                                "selezione ripetuta per il farmaco: {medication_id}"
                            ));
                        }
                    } else if query
                        .insert(medication_id.to_owned(), value_part.trim().to_owned())
                        .is_some()
                    {
                        return CommandResult::usage_error(format!(
                            "ricerca ripetuta per il farmaco: {medication_id}"
                        ));
                    }
                } else {
                    if value.is_empty() {
                        return CommandResult::usage_error("--mark-non-aifa: atteso un id farmaco");
                    }
                    mark_non_aifa.insert(value);
                }
                index += 1;
            }
            let parsed = match parse_simple_config_arguments(&filtered, true, false, false, false) {
                Ok(parsed) if parsed.positionals.len() == 1 => parsed,
                Ok(_) => {
                    return CommandResult::usage_error(
                        "specificare un solo id paziente per resolve-medication-leaflets",
                    );
                }
                Err(error) => return CommandResult::usage_error(error),
            };
            let patient_id = parsed.positionals[0].as_str();
            let config_path = match config_path_from_arguments(parsed.config_option, None) {
                Ok(path) => path,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config = match load_accounts(config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let people = match selected_people(&config, Some(patient_id)) {
                Ok(people) => people,
                Err(error) => return CommandResult::operation_error(error),
            };
            let person = people[0];
            let metadata = match load_curated_metadata(&person.metadata_directory) {
                Ok(metadata) => metadata,
                Err(error) => return CommandResult::operation_error(error),
            };
            let known = metadata
                .medications
                .iter()
                .map(|medication| medication.id.as_str())
                .collect::<std::collections::HashSet<_>>();
            for medication_id in select
                .keys()
                .chain(query.keys())
                .chain(mark_non_aifa.iter())
            {
                if !known.contains(medication_id.as_str()) {
                    return CommandResult::operation_error(format!(
                        "farmaco non presente nei metadati curati: {medication_id}"
                    ));
                }
            }
            if let Some(conflict) = mark_non_aifa
                .iter()
                .find(|id| select.contains_key(*id) || query.contains_key(*id))
            {
                return CommandResult::operation_error(format!(
                    "azioni AIFA incompatibili per il farmaco: {conflict}"
                ));
            }

            let mut references = metadata.medication_leaflets.clone();
            let mut exclusions = metadata.medication_leaflet_exclusions.clone();
            let mut changed = false;
            let mut unresolved = 0;
            let mut output = String::new();
            for medication in &metadata.medications {
                if mark_non_aifa.contains(&medication.id) {
                    references.retain(|reference| reference.medication_id != medication.id);
                    if !exclusions
                        .iter()
                        .any(|exclusion| exclusion.medication_id == medication.id)
                    {
                        exclusions.push(MedicationLeafletExclusion {
                            medication_id: medication.id.clone(),
                            reason: "non_aifa".to_owned(),
                        });
                    }
                    output.push_str(&format!(
                        "farmaco={} stato=non_aifa confermato\n",
                        medication.id
                    ));
                    changed = true;
                    continue;
                }
                if exclusions
                    .iter()
                    .any(|exclusion| exclusion.medication_id == medication.id)
                {
                    output.push_str(&format!(
                        "farmaco={} stato=non_aifa conservato\n",
                        medication.id
                    ));
                    continue;
                }
                let current = references
                    .iter()
                    .find(|reference| reference.medication_id == medication.id)
                    .cloned();
                let search = lookup(medication, query.get(&medication.id).map(String::as_str));
                changed |= refresh_aifa_reference_after_query(
                    &mut references,
                    &medication.id,
                    query.contains_key(&medication.id),
                    search.is_some(),
                );
                let Some(search) = search else {
                    if current.is_some() {
                        output.push_str(&format!(
                    "farmaco={} riferimento AIFA conservato (verifica AIFA non disponibile)\n",
                    medication.id
                ));
                    } else {
                        output.push_str(&format!(
                            "farmaco={} ricerca AIFA non disponibile; nessun riferimento creato\n",
                            medication.id
                        ));
                        unresolved += 1;
                    }
                    continue;
                };
                let mut candidates = if search.exact.is_empty() {
                    search.review.clone()
                } else {
                    search.exact.clone()
                };
                if let Some(current) = current
                    .as_ref()
                    .filter(|_| !query.contains_key(&medication.id))
                    && search.all_candidates.iter().any(|candidate| {
                        candidate.codice_sis == current.codice_sis && candidate.aic6 == current.aic6
                    })
                {
                    let failures = probe(current);
                    if failures.is_empty() {
                        let mut updated = current.clone();
                        updated.source_fingerprint = Some(medication_fingerprint(medication));
                        references.retain(|reference| reference.medication_id != medication.id);
                        references.push(updated);
                        output.push_str(&format!(
                            "farmaco={} riferimento AIFA verificato\n",
                            medication.id
                        ));
                        changed = true;
                        continue;
                    }
                }
                let requested = select.get(&medication.id).copied();
                let mut choice = automatic_aifa_candidate_choice(search.exact.len(), requested);
                let mut rejected = false;
                while choice.is_none() {
                    let therapies = metadata
                        .therapies
                        .iter()
                        .filter(|therapy| therapy.medication_id == medication.id)
                        .cloned()
                        .collect::<Vec<_>>();
                    let decision =
                        match interactive_aifa_review(medication, &therapies, &candidates) {
                            Ok(Some(decision)) => decision,
                            Ok(None) => break,
                            Err(error) => return CommandResult::operation_error(error),
                        };
                    match decision {
                        AifaReviewDecision::Select(index) => choice = Some(index),
                        AifaReviewDecision::ManualSearch(query_text) => {
                            let Some(manual_search) = lookup(medication, Some(&query_text)) else {
                                output.push_str(&format!(
                            "farmaco={} ricerca AIFA non disponibile; nessun riferimento creato\n",
                            medication.id
                        ));
                                unresolved += 1;
                                rejected = true;
                                break;
                            };
                            candidates = manual_search.all_candidates;
                        }
                        AifaReviewDecision::MarkNonAifa => {
                            references.retain(|reference| reference.medication_id != medication.id);
                            if !exclusions
                                .iter()
                                .any(|exclusion| exclusion.medication_id == medication.id)
                            {
                                exclusions.push(MedicationLeafletExclusion {
                                    medication_id: medication.id.clone(),
                                    reason: "non_aifa".to_owned(),
                                });
                            }
                            output.push_str(&format!(
                                "farmaco={} stato=non_aifa confermato\n",
                                medication.id
                            ));
                            changed = true;
                            rejected = true;
                            break;
                        }
                        AifaReviewDecision::Reject => {
                            break;
                        }
                        AifaReviewDecision::Exit => {
                            return CommandResult::success(
                                "operazione interrotta dall'operatore; nessuna modifica salvata\n"
                                    .to_owned(),
                                String::new(),
                            );
                        }
                    }
                }
                if rejected {
                    continue;
                }
                let Some(choice) = choice else {
                    output.push_str(&format!(
                        "farmaco={} nome={} candidati={}\n",
                        medication.id,
                        medication.name,
                        candidates.len()
                    ));
                    for (candidate_index, candidate) in candidates.iter().enumerate() {
                        let mismatches = if candidate.mismatches.is_empty() {
                            String::new()
                        } else {
                            format!(" da verificare: {}", candidate.mismatches.join(", "))
                        };
                        output.push_str(&format!(
                            "  {}. {} AIFA={}/{}{}\n",
                            candidate_index + 1,
                            candidate.title,
                            candidate.codice_sis,
                            candidate.aic6,
                            mismatches
                        ));
                    }
                    if !candidates.is_empty() {
                        output.push_str("  usare --select FARMACO=NUMERO per confermare\n");
                    }
                    output.push_str("  usare --query FARMACO=TESTO per una ricerca manuale\n");
                    output.push_str(
                "  usare --mark-non-aifa FARMACO se il farmaco non ha un FI AIFA applicabile\n",
            );
                    unresolved += 1;
                    continue;
                };
                if choice == 0 || choice > candidates.len() {
                    return CommandResult::operation_error(format!(
                        "selezione non valida per {}: {choice}",
                        medication.id
                    ));
                }
                let reference = confirm_aifa_candidate(medication, &candidates[choice - 1]);
                let failures = probe(&reference);
                if !failures.is_empty() {
                    output.push_str(&format!(
                        "farmaco={} candidato AIFA senza FI/RCP: {}\n",
                        medication.id,
                        failures
                            .iter()
                            .map(|failure| format!("{} {}", failure.kind, failure.reason))
                            .collect::<Vec<_>>()
                            .join("; ")
                    ));
                    unresolved += 1;
                    continue;
                }
                references.retain(|existing| existing.medication_id != medication.id);
                references.push(reference);
                changed = true;
                if requested.is_none() {
                    output.push_str(&format!(
                        "farmaco={} riferimento AIFA confermato automaticamente\n",
                        medication.id
                    ));
                }
            }
            if changed && (!references.is_empty() || !exclusions.is_empty()) {
                let target = match write_confirmed_references(
                    &person.metadata_directory,
                    &references,
                    &exclusions,
                ) {
                    Ok(path) => path,
                    Err(error) => return CommandResult::operation_error(error),
                };
                output.push_str(&format!(
                    "paziente={} riferimenti_confermati={} non_aifa={} da_confermare={} {}\n",
                    person.id,
                    references.len(),
                    exclusions.len(),
                    unresolved,
                    display_path(&target)
                ));
            }
            CommandResult::success(output, String::new())
        },
    )
}

fn selected_people<'a>(
    config: &'a AccountsConfig,
    patient_id: Option<&str>,
) -> Result<Vec<&'a PersonConfig>, String> {
    trace_cli_call(
        "cli::commands::selected_people",
        || {
            vec![
                TraceField::new(
                    "config",
                    TraceValue::data(redact_secret_assignments(&format!("{config:#?}"))),
                ),
                TraceField::new(
                    "patient_id",
                    TraceValue::data(patient_id.map(redact_secret_assignments)),
                ),
            ]
        },
        || match patient_id {
            Some(patient_id) => config
                .enabled_people()
                .find(|person| person.id == patient_id)
                .map(|person| vec![person])
                .ok_or_else(|| format!("paziente non trovato o disabilitato: {patient_id}")),
            None => Ok(config.enabled_people().collect()),
        },
        |result: &Result<Vec<&PersonConfig>, String>| {
            TraceValue::data(redact_secret_assignments(&format!("{result:#?}")))
        },
    )
}

pub(super) fn execute_build_web(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_build_web", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey build-web [config.toml] [-p|--patient <id>] [-r|--repo-root <directory>]\n".to_owned(),
            String::new(),
        );
        }
        let parsed = match parse_simple_config_arguments(args, false, true, false, false) {
            Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
            Ok(_) => return CommandResult::usage_error("troppi argomenti per build-web"),
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(
            parsed.config_option,
            parsed.positionals.first().map(String::as_str),
        ) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let people = match selected_people(&config, parsed.patient.as_deref()) {
            Ok(people) => people,
            Err(error) => return CommandResult::operation_error(error),
        };
        let mut output = String::new();
        for person in people {
            match build_frontend(person) {
                Ok(result) => output.push_str(&format!(
                    "paziente={} web={}\n",
                    person.id,
                    display_path(&result.web_dir)
                )),
                Err(error) => return CommandResult::operation_error(error),
            }
        }
        CommandResult::success(output, String::new())
    })
}

pub(super) fn execute_update_archive(
    args: &[String],
    report_progress_notice: &mut impl FnMut(&str),
) -> CommandResult {
    trace_command_call_extra(
        "cli::commands::execute_update_archive",
        args,
        || {
            vec![TraceField::new(
                "report_progress_notice",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            )]
        },
        || {
            let parsed = match parse_simple_config_arguments(args, false, true, false, true) {
                Ok(parsed) if parsed.positionals.len() <= 1 => parsed,
                Ok(_) => return CommandResult::usage_error("troppi argomenti per update-archive"),
                Err(error) => return CommandResult::usage_error(error),
            };
            let config_path = match config_path_from_arguments(
                parsed.config_option,
                parsed.positionals.first().map(String::as_str),
            ) {
                Ok(path) => path,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config = match load_accounts(config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let people = match selected_people(&config, parsed.patient.as_deref()) {
                Ok(people) => people,
                Err(error) => return CommandResult::operation_error(error),
            };
            if !parsed.no_progress && !people.is_empty() {
                report_progress_notice(
                    &progress_limit_notice("update-archive", false).unwrap_or_default(),
                );
            }
            let options = BuildOptions::default();
            let mut output = String::new();
            for person in people {
                match build_patient(person, options) {
                    Ok(result) => output.push_str(&format_build_result(&result)),
                    Err(error) => return CommandResult::operation_error(error),
                }
            }
            CommandResult::success(output, String::new())
        },
    )
}

fn parse_usb_target_arguments(
    args: &[String],
    allow_progress: bool,
) -> Result<(Option<PathBuf>, PathBuf, bool, Option<PathBuf>), String> {
    trace_cli_call(
        "cli::commands::parse_usb_target_arguments",
        || {
            vec![
                TraceField::new("args", TraceValue::data(super::redact_cli_arguments(args))),
                TraceField::new("allow_progress", TraceValue::data(allow_progress)),
            ]
        },
        || {
            let mut config = None;
            let mut target = None;
            let mut no_progress = false;
            let mut repo_root = None;
            let mut index = 0;
            while index < args.len() {
                let argument = &args[index];
                if argument == "-c" || argument == "--config" {
                    let value = next_value(args, &mut index, argument)?;
                    if config.replace(PathBuf::from(value)).is_some() {
                        return Err("è consentito un solo percorso di configurazione".to_owned());
                    }
                } else if let Some(value) = argument.strip_prefix("--config=") {
                    ensure_value(value, "--config")?;
                    if config.replace(PathBuf::from(value)).is_some() {
                        return Err("è consentito un solo percorso di configurazione".to_owned());
                    }
                } else if argument == "-r" || argument == "--repo-root" {
                    repo_root = Some(PathBuf::from(next_value(args, &mut index, argument)?));
                } else if let Some(value) = argument.strip_prefix("--repo-root=") {
                    ensure_value(value, "--repo-root")?;
                    repo_root = Some(PathBuf::from(value));
                } else if allow_progress && (argument == "-q" || argument == "--no-progress") {
                    no_progress = true;
                } else if argument.starts_with('-') {
                    return Err(format!("opzione non riconosciuta: {argument}"));
                } else if target.replace(PathBuf::from(argument)).is_some() {
                    return Err("è consentita una sola destinazione USB".to_owned());
                }
                index += 1;
            }
            let target =
                target.ok_or_else(|| "argomento obbligatorio mancante: target".to_owned())?;
            Ok((config, target, no_progress, repo_root))
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:#?}"))),
    )
}

fn absolute_target(path: PathBuf) -> Result<PathBuf, String> {
    trace_cli_call(
        "cli::commands::absolute_target",
        || vec![TraceField::new("path", TraceValue::path(&path))],
        || {
            if path.is_absolute() {
                Ok(path.clone())
            } else {
                std::env::current_dir()
                    .map(|directory| directory.join(&path))
                    .map_err(|error| format!("directory corrente non disponibile: {error}"))
            }
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:#?}"))),
    )
}

fn build_results_from_existing(config: &AccountsConfig) -> Result<Vec<PatientBuildResult>, String> {
    trace_cli_call(
        "cli::commands::build_results_from_existing",
        || {
            vec![TraceField::new(
                "config",
                TraceValue::data(redact_secret_assignments(&format!("{config:#?}"))),
            )]
        },
        || {
            config
                .enabled_people()
                .map(|person| {
                    let database = sanikey_core::database::database_path(person);
                    if !database.is_file() {
                        return Err(format!(
                            "database non trovato per {}: {}",
                            person.id,
                            database.display()
                        ));
                    }
                    Ok(PatientBuildResult {
                        patient_id: person.id.clone(),
                        build_root: person.local_build.clone(),
                        counts: Default::default(),
                        duplicates: 0,
                        warnings: 0,
                        warning_messages: Vec::new(),
                        database,
                        manifest: person.local_build.join("manifest.json"),
                        checksums: person.local_build.join("checksums.sha256"),
                        report: person.local_build.join("report.txt"),
                    })
                })
                .collect()
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:#?}"))),
    )
}

fn canonical_usb_image_root(config: &AccountsConfig) -> Result<PathBuf, String> {
    trace_cli_call(
        "cli::commands::canonical_usb_image_root",
        || {
            vec![TraceField::new(
                "config_path",
                TraceValue::path(&config.path),
            )]
        },
        || {
            let config_directory = config
                .path
                .parent()
                .ok_or_else(|| "directory config non disponibile".to_owned())?;
            let repository_root = if config_directory
                .file_name()
                .is_some_and(|name| name == "config")
            {
                config_directory.parent().unwrap_or(config_directory)
            } else {
                config_directory
            };
            Ok(repository_root.join("exports").join("usb-image"))
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:#?}"))),
    )
}

fn validate_usb_output_paths(config: &AccountsConfig, target: &Path) -> Result<PathBuf, String> {
    trace_cli_call(
        "cli::commands::validate_usb_output_paths",
        || {
            vec![
                TraceField::new(
                    "config",
                    TraceValue::data(redact_secret_assignments(&format!("{config:#?}"))),
                ),
                TraceField::new("target", TraceValue::path(target)),
            ]
        },
        || {
            let image_root = canonical_usb_image_root(config)?;
            let mut protected = vec![config.path.clone()];
            if let Some(directory) = config.path.parent() {
                protected.push(directory.to_path_buf());
            }
            for person in &config.people {
                protected.push(person.source_documents.clone());
                protected.push(person.metadata_directory.clone());
                protected.push(person.local_build.clone());
            }
            for path in protected {
                if paths_overlap(&image_root, &path) || paths_overlap(target, &path) {
                    return Err(format!(
                        "destinazione USB sovrapposta a un percorso protetto: {}",
                        path.display()
                    ));
                }
            }
            Ok(image_root)
        },
        |result| TraceValue::data(redact_secret_assignments(&format!("{result:#?}"))),
    )
}

fn temporary_usb_image_path() -> Result<PathBuf, String> {
    trace_cli_call(
        "cli::commands::temporary_usb_image_path",
        || {
            vec![TraceField::new(
                "system_clock",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            )]
        },
        || {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| format!("orologio di sistema non valido: {error}"))?
                .as_nanos();
            Ok(std::env::temp_dir().join(format!(
                "sanikey-cli-usb-image-{}-{timestamp}",
                std::process::id()
            )))
        },
        |result: &Result<PathBuf, String>| match result {
            Ok(path) => TraceValue::path(path),
            Err(error) => TraceValue::data(redact_secret_assignments(error)),
        },
    )
}

fn same_existing_path(left: &Path, right: &Path) -> bool {
    trace_cli_call(
        "cli::commands::same_existing_path",
        || {
            vec![
                TraceField::new("left", TraceValue::path(left)),
                TraceField::new("right", TraceValue::path(right)),
            ]
        },
        || normalized_absolute_path(left) == normalized_absolute_path(right),
        |result| TraceValue::data(*result),
    )
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    trace_cli_call(
        "cli::commands::paths_overlap",
        || {
            vec![
                TraceField::new("left", TraceValue::path(left)),
                TraceField::new("right", TraceValue::path(right)),
            ]
        },
        || {
            let left = normalized_absolute_path(left);
            let right = normalized_absolute_path(right);
            left.starts_with(&right) || right.starts_with(&left)
        },
        |result| TraceValue::data(*result),
    )
}

fn normalized_absolute_path(path: &Path) -> PathBuf {
    trace_cli_call(
        "cli::commands::normalized_absolute_path",
        || {
            vec![
                TraceField::new("path", TraceValue::path(path)),
                TraceField::new(
                    "filesystem_canonicalization",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
        || {
            let absolute = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|directory| directory.join(path))
                    .unwrap_or_else(|_| path.to_path_buf())
            };
            let mut existing = absolute.as_path();
            let mut suffix = Vec::new();
            while std::fs::canonicalize(existing).is_err() {
                let Some(name) = existing.file_name() else {
                    break;
                };
                suffix.push(name.to_os_string());
                let Some(parent) = existing.parent() else {
                    break;
                };
                existing = parent;
            }
            let mut absolute =
                std::fs::canonicalize(existing).unwrap_or_else(|_| existing.to_path_buf());
            for component in suffix.into_iter().rev() {
                absolute.push(component);
            }
            let mut normalized = PathBuf::new();
            for component in absolute.components() {
                match component {
                    std::path::Component::CurDir => {}
                    std::path::Component::ParentDir => {
                        normalized.pop();
                    }
                    _ => normalized.push(component.as_os_str()),
                }
            }
            normalized
        },
        |result| TraceValue::path(result),
    )
}

fn mirror_usb_image(source: &Path, target: &Path, strategy: UsbCopyStrategy) -> Result<(), String> {
    trace_cli_call(
        "cli::commands::mirror_usb_image",
        || {
            vec![
                TraceField::new("source", TraceValue::path(source)),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new(
                    "strategy",
                    TraceValue::data(match strategy {
                        UsbCopyStrategy::Portable => "portable",
                        UsbCopyStrategy::RsyncPreferred => "rsync-preferred",
                    }),
                ),
            ]
        },
        || {
            let run = mirror_validated_usb_image_with_strategy(
                source,
                target,
                &CancellationToken::default(),
                strategy,
            );
            match run.outcome {
                OperationOutcome::Succeeded(_) => Ok(()),
                OperationOutcome::Failed(error) => Err(error.message().to_owned()),
                OperationOutcome::Cancelled => Err("esportazione USB annullata".to_owned()),
            }
        },
        |result| match result {
            Ok(()) => TraceValue::data("ok"),
            Err(error) => TraceValue::data(redact_secret_assignments(error)),
        },
    )
}

fn mirror_physical_usb_image(
    config: &AccountsConfig,
    source: &Path,
    target: &Path,
    image_bytes: u64,
    strategy: UsbCopyStrategy,
) -> Result<(), String> {
    trace_cli_call(
        "cli::commands::mirror_physical_usb_image",
        || {
            vec![
                TraceField::new(
                    "config",
                    TraceValue::data(redact_secret_assignments(&format!("{config:#?}"))),
                ),
                TraceField::new("source", TraceValue::path(source)),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("image_bytes", TraceValue::data(image_bytes)),
                TraceField::new("strategy", TraceValue::data(format!("{strategy:?}"))),
            ]
        },
        || {
            std::fs::create_dir_all(target).map_err(|error| {
                format!(
                    "impossibile creare la destinazione USB {}: {error}",
                    target.display()
                )
            })?;
            #[cfg(target_os = "linux")]
            let before =
                sanikey_core::linux_volume::validate_linux_volume(config, target, image_bytes)
                    .map_err(|error| format!("target USB Linux non valido: {}", error.message()))?;

            mirror_usb_image(source, target, strategy)?;
            sanikey_core::usb_image::validate_usb_image(target)
                .map_err(|error| format!("copia USB non valida: {}", error.message()))?;

            #[cfg(target_os = "linux")]
            {
                let after = sanikey_core::linux_volume::validate_linux_volume(config, target, 0)
                    .map_err(|error| {
                        format!("verifica finale volume Linux fallita: {}", error.message())
                    })?;
                if before.mount_target != after.mount_target
                    || before.filesystem != after.filesystem
                    || before.uuid != after.uuid
                {
                    return Err("il volume USB Linux è cambiato durante la copia".to_owned());
                }
            }
            Ok(())
        },
        |result: &Result<(), String>| {
            TraceValue::data(redact_secret_assignments(&format!("{result:?}")))
        },
    )
}

fn assemble_and_export_usb_image(
    config: &AccountsConfig,
    builds: &[PatientBuildResult],
    target: &Path,
) -> Result<UsbImageResult, String> {
    trace_cli_call(
        "cli::commands::assemble_and_export_usb_image",
        || {
            vec![
                TraceField::new(
                    "config",
                    TraceValue::data(redact_secret_assignments(&format!("{config:#?}"))),
                ),
                TraceField::new(
                    "builds",
                    TraceValue::data(redact_secret_assignments(&format!("{builds:#?}"))),
                ),
                TraceField::new("target", TraceValue::path(target)),
            ]
        },
        || {
            let image_root = validate_usb_output_paths(config, target)?;
            let strategy = UsbCopyStrategy::from_config_value(&config.usb.copy_strategy)
                .ok_or_else(|| {
                    format!(
                        "strategia di copia USB non valida: {}",
                        config.usb.copy_strategy
                    )
                })?;
            if !same_existing_path(&image_root, target) && paths_overlap(&image_root, target) {
                return Err(format!(
                    "destinazione USB sovrapposta all'immagine canonica: {}",
                    target.display()
                ));
            }
            let staging = temporary_usb_image_path()?;
            let result = (|| {
                let image = assemble_usb_image(config, builds, &staging)
                    .map_err(|error| error.message().to_owned())?;
                mirror_usb_image(&image.root, &image_root, strategy)?;
                if !same_existing_path(&image_root, target) {
                    mirror_physical_usb_image(config, &image.root, target, image.bytes, strategy)?;
                }
                Ok(image)
            })();
            let _ = std::fs::remove_dir_all(&staging);
            result
        },
        |result: &Result<UsbImageResult, String>| {
            TraceValue::data(redact_secret_assignments(&format!("{result:#?}")))
        },
    )
}

pub(super) fn execute_export_usb(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_export_usb", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
            "Uso: sanikey export-usb [-c|--config <file>] <target> [-r|--repo-root <directory>] [-q|--no-progress]\n".to_owned(),
            String::new(),
        );
        }
        let (config_option, target, _, repo_root) = match parse_usb_target_arguments(args, true) {
            Ok(parsed) => parsed,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config_path = match config_path_from_arguments(config_option, None) {
            Ok(path) => path,
            Err(error) => return CommandResult::usage_error(error),
        };
        let config = match load_accounts(config_path) {
            Ok(config) => config,
            Err(error) => return CommandResult::operation_error(error),
        };
        let target = match absolute_target(target) {
            Ok(target) => target,
            Err(error) => return CommandResult::operation_error(error),
        };
        if let Err(error) = validate_usb_output_paths(&config, &target) {
            return CommandResult::operation_error(error);
        }
        let builds = match build_results_from_existing(&config) {
            Ok(builds) => builds,
            Err(error) => return CommandResult::operation_error(error),
        };
        match assemble_and_export_usb_image(&config, &builds, &target) {
            Ok(result) => CommandResult::success(
                format!(
                    "usb={} pazienti={} file={}\n",
                    display_path_from_root(&target, repo_root.as_deref()),
                    result.patients,
                    result.files
                ),
                String::new(),
            ),
            Err(error) => CommandResult::operation_error(error),
        }
    })
}

pub(super) fn execute_deploy_usb(
    args: &[String],
    report_progress_notice: &mut impl FnMut(&str),
) -> CommandResult {
    trace_command_call_extra(
        "cli::commands::execute_deploy_usb",
        args,
        || {
            vec![TraceField::new(
                "report_progress_notice",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            )]
        },
        || {
            if args
                .iter()
                .any(|argument| argument == "--help" || argument == "-h")
            {
                return CommandResult::success(
            "Uso: sanikey deploy-usb [-c|--config <file>] <target> [-r|--repo-root <directory>] [-q|--no-progress]\n".to_owned(),
            String::new(),
        );
            }
            let (config_option, target, no_progress, repo_root) =
                match parse_usb_target_arguments(args, true) {
                    Ok(parsed) => parsed,
                    Err(error) => return CommandResult::usage_error(error),
                };
            let config_path = match config_path_from_arguments(config_option, None) {
                Ok(path) => path,
                Err(error) => return CommandResult::usage_error(error),
            };
            let config = match load_accounts(config_path) {
                Ok(config) => config,
                Err(error) => return CommandResult::operation_error(error),
            };
            let target = match absolute_target(target) {
                Ok(target) => target,
                Err(error) => return CommandResult::operation_error(error),
            };
            if let Err(error) = validate_usb_output_paths(&config, &target) {
                return CommandResult::operation_error(error);
            }
            if !no_progress && config.enabled_people().next().is_some() {
                report_progress_notice(
                    &progress_limit_notice("deploy-usb", false).unwrap_or_default(),
                );
            }
            let builds = match build_all(&config, BuildOptions::default()) {
                Ok(builds) => builds,
                Err(error) => return CommandResult::operation_error(error),
            };
            let mut output = builds.iter().map(format_build_result).collect::<String>();
            match assemble_and_export_usb_image(&config, &builds, &target) {
                Ok(result) => output.push_str(&format!(
                    "usb={} pazienti={} file={}\n",
                    display_path_from_root(&target, repo_root.as_deref()),
                    result.patients,
                    result.files
                )),
                Err(error) => {
                    output.push_str(&format!("ERRORE: {error}\n"));
                    return CommandResult {
                        stdout: output,
                        stderr: String::new(),
                        status: 1,
                        trace_error_projection: None,
                        trace_stdout_projection: None,
                    };
                }
            }
            CommandResult::success(output, String::new())
        },
    )
}

pub(super) fn execute_validate_usb(args: &[String]) -> CommandResult {
    trace_command_call("cli::commands::execute_validate_usb", args, || {
        if args
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return CommandResult::success(
                "Uso: sanikey validate-usb <target>\n".to_owned(),
                String::new(),
            );
        }
        if args.len() != 1 {
            return CommandResult::usage_error("specificare una sola destinazione USB");
        }
        match validate_usb_image(&args[0]) {
            Ok(()) => CommandResult::success("stato=ok\n".to_owned(), String::new()),
            Err(error) => CommandResult {
                stdout: "stato=invalido\n".to_owned(),
                stderr: String::new(),
                status: 1,
                trace_error_projection: Some(TraceValue::record(&[
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ])),
                trace_stdout_projection: Some(TraceValue::data("stato=invalido\n")),
            },
        }
    })
}

#[cfg(test)]
mod validate_usb_trace_tests {
    use super::{
        assemble_and_export_usb_image, automatic_aifa_candidate_choice, config_path_from_arguments,
        display_path_from_root, execute_validate_usb, format_process_dicom_human, format_scan_date,
        format_scan_file, format_scan_verbose, has_interactive_terminal, mirror_physical_usb_image,
        mirror_usb_image, parse_simple_config_arguments, refresh_aifa_reference_after_query,
        scan_legacy_row, selected_people, single_line_text, temporary_usb_image_path,
    };
    use sanikey_core::logging::{Component, Level, Session};
    use sanikey_core::usb_copy::UsbCopyStrategy;
    use serde_json::Value;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestDirectory(PathBuf);

    /// Creates a temporary directory for synthetic CLI trace tests.
    impl TestDirectory {
        fn new() -> Self {
            static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "sanikey-cli-validate-usb-trace-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("directory sintetica");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    /// Removes the temporary directory after each test.
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn records(path: &Path) -> Vec<Value> {
        fs::read_to_string(path)
            .expect("log sintetico leggibile")
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect()
    }

    fn result_field<'a>(records: &'a [Value], target: &str, field_name: &str) -> &'a Value {
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "cli::commands::execute_validate_usb"
                    && record["arguments"].to_string().contains(target)
            })
            .expect("entrata del comando USB");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
            })
            .expect("uscita correlata del comando USB");
        exit["result"]["value"]
            .as_array()
            .expect("risultato proiettato")
            .iter()
            .find(|field| field["name"] == field_name)
            .map(|field| &field["content"])
            .expect("campo risultato")
    }

    #[test]
    fn cli_helpers_trace_success_errors_and_redact_secret_options() {
        let temp = TestDirectory::new();
        let (session, path) = Session::create_in_directory_with_level(
            &temp.path().join("helper-logs"),
            Component::Cli,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        session.scoped(|| {
            let args = vec!["--patient".to_owned(), "persona-sintetica".to_owned()];
            let parsed = parse_simple_config_arguments(&args, false, true, false, false)
                .expect("argomenti validi");
            assert_eq!(parsed.patient.as_deref(), Some("persona-sintetica"));
            let invalid = vec!["--password".to_owned(), "segreto-sintetico".to_owned()];
            assert!(parse_simple_config_arguments(&invalid, false, false, false, false).is_err());
            assert_eq!(
                config_path_from_arguments(Some(PathBuf::from("config-sintetica.toml")), None)
                    .unwrap(),
                PathBuf::from("config-sintetica.toml")
            );
            assert!(config_path_from_arguments(Some(PathBuf::from("a")), Some("b")).is_err());
            assert_eq!(automatic_aifa_candidate_choice(1, None), Some(1));
            assert!(refresh_aifa_reference_after_query(
                &mut Vec::new(),
                "med-sintetico",
                true,
                true
            ));
            let _terminal_available = has_interactive_terminal();
            assert_eq!(format_scan_date(Some("2026-01-02")), "02/01/2026");
            assert_eq!(single_line_text("dato\nsintetico"), "dato sintetico");
            let document = super::DocumentRecord {
                document_id: "documento-sintetico".into(),
                patient_id: "persona-sintetica".into(),
                path: temp.path().join("documento.pdf"),
                title: "Titolo sintetico".into(),
                category: "documenti".into(),
                kind: "pdf".into(),
                sha256: "digest-sintetico".into(),
                date: Some("2026-01-02".into()),
                series: None,
                tags: vec![],
                origin: "source".into(),
                container_id: None,
                internal_path: None,
            };
            assert_eq!(scan_legacy_row(&document)[4], "Titolo sintetico");
            let mut secret_document = document.clone();
            secret_document.title = "api_key=segreto-sintetico".into();
            assert_eq!(
                scan_legacy_row(&secret_document)[4],
                "api_key=segreto-sintetico"
            );
            assert!(format_scan_file(&[], "csv").starts_with("paziente,tipo"));
            let mut person = super::PersonConfig {
                id: "persona-sintetica".into(),
                display_name: "Persona".into(),
                source_documents: temp.path().into(),
                metadata_directory: temp.path().into(),
                local_build: temp.path().into(),
                usb_uuid: String::new(),
                enabled: true,
                ui: Default::default(),
                search: Default::default(),
                ingestion: Default::default(),
            };
            person
                .search
                .dictionary_data
                .terms
                .insert("api_key".into(), vec!["segreto-sintetico".into()]);
            assert!(
                format_scan_verbose(&person, std::slice::from_ref(&document))
                    .contains("documento.pdf")
            );
            let _formatted_dicom =
                format_process_dicom_human("persona-sintetica", &[document], &[], None);
            let mut config = super::AccountsConfig {
                config_version: 1,
                people: vec![person],
                path: temp.path().join("accounts.toml"),
                ui: Default::default(),
                search: Default::default(),
                ingestion: Default::default(),
                usb: Default::default(),
            };
            config.ui.subtitle = "api_key=segreto-sintetico".into();
            assert_eq!(
                selected_people(&config, Some("persona-sintetica"))
                    .unwrap()
                    .len(),
                1
            );
            assert!(assemble_and_export_usb_image(&config, &[], temp.path()).is_err());
            let blocked = temp.path().join("bloccato");
            fs::write(&blocked, "fixture").unwrap();
            assert!(
                mirror_physical_usb_image(
                    &config,
                    temp.path(),
                    &blocked,
                    1,
                    UsbCopyStrategy::Portable
                )
                .is_err()
            );
            assert!(temporary_usb_image_path().is_ok());
            assert!(
                mirror_usb_image(
                    &temp.path().join("missing"),
                    &temp.path().join("target"),
                    UsbCopyStrategy::Portable
                )
                .is_err()
            );
            assert!(!display_path_from_root(temp.path(), None).is_empty());
        });
        session.finish(Component::Cli).expect("chiusura Trace");
        let entries = records(&path);
        assert!(
            !fs::read_to_string(path)
                .unwrap()
                .contains("segreto-sintetico")
        );
        for name in [
            "parse_simple_config_arguments",
            "config_path_from_arguments",
            "automatic_aifa_candidate_choice",
            "display_path_from_root",
            "format_scan_date",
            "single_line_text",
            "refresh_aifa_reference_after_query",
            "has_interactive_terminal",
            "temporary_usb_image_path",
            "mirror_usb_image",
            "scan_legacy_row",
            "format_scan_file",
            "format_scan_verbose",
            "format_process_dicom_human",
            "selected_people",
            "assemble_and_export_usb_image",
            "mirror_physical_usb_image",
        ] {
            let function = format!("cli::commands::{name}");
            let starts: Vec<_> = entries
                .iter()
                .filter(|r| r["type"] == "function_enter" && r["function"] == function)
                .collect();
            assert!(!starts.is_empty(), "manca {function}");
            for start in starts {
                assert!(entries.iter().any(|r| r["type"] == "function_exit"
                    && r["call_id"] == start["call_id"]
                    && r["duration_ms"].is_number()
                    && !r["result"].is_null()));
            }
        }
        for (name, expected_argument, expected_result) in [
            (
                "parse_simple_config_arguments",
                "persona-sintetica",
                "persona-sintetica",
            ),
            (
                "config_path_from_arguments",
                "config-sintetica.toml",
                "config-sintetica.toml",
            ),
            ("automatic_aifa_candidate_choice", "exact_candidates", "1"),
            ("format_scan_date", "2026-01-02", "02/01/2026"),
            ("single_line_text", "dato", "dato sintetico"),
            ("scan_legacy_row", "Titolo sintetico", "Titolo sintetico"),
            ("format_scan_file", "csv", "paziente,tipo"),
            ("format_scan_verbose", "persona-sintetica", "documento.pdf"),
        ] {
            let function = format!("cli::commands::{name}");
            let start = entries
                .iter()
                .find(|r| {
                    r["type"] == "function_enter"
                        && r["function"] == function
                        && r["arguments"].to_string().contains(expected_argument)
                })
                .expect("ingresso sintetico atteso");
            let end = entries
                .iter()
                .find(|r| r["type"] == "function_exit" && r["call_id"] == start["call_id"])
                .expect("uscita correlata");
            assert!(
                end["result"].to_string().contains(expected_result),
                "risultato inatteso per {function}"
            );
        }
    }

    #[test]
    fn validation_errors_keep_cli_result_and_are_classified_only_in_trace() {
        let temp = TestDirectory::new();
        let malformed = temp.path().join("malformed-image");
        fs::create_dir_all(&malformed).expect("directory immagine sintetica");
        fs::write(malformed.join("index.html"), "<html></html>").expect("indice sintetico");
        fs::write(malformed.join("SANIKEY-MANIFEST.json"), "{").expect("manifest sintetico");
        let invalid_schema = temp.path().join("invalid-schema-image");
        fs::create_dir_all(&invalid_schema).expect("directory immagine sintetica");
        fs::write(invalid_schema.join("index.html"), "<html></html>").expect("indice sintetico");
        fs::write(
            invalid_schema.join("SANIKEY-MANIFEST.json"),
            r#"{"schema_version":2}"#,
        )
        .expect("manifest sintetico");
        let missing_patients = temp.path().join("missing-patients-image");
        fs::create_dir_all(&missing_patients).expect("directory immagine sintetica");
        fs::write(missing_patients.join("index.html"), "<html></html>").expect("indice sintetico");
        fs::write(
            missing_patients.join("SANIKEY-MANIFEST.json"),
            r#"{"schema_version":1,"patients":[]}"#,
        )
        .expect("manifest sintetico");

        let targets = [malformed, invalid_schema, missing_patients];
        let (trace_session, trace_path) = Session::create_in_directory_with_level(
            &temp.path().join("trace-logs"),
            Component::Cli,
            Level::Trace,
        )
        .expect("sessione Trace sintetica");
        for target in &targets {
            let target = target.to_string_lossy().into_owned();
            let result =
                trace_session.scoped(|| execute_validate_usb(std::slice::from_ref(&target)));
            assert_eq!(result.stdout, "stato=invalido\n");
            assert!(result.stderr.is_empty());
            assert_eq!(result.status, 1);
        }
        trace_session
            .finish(Component::Cli)
            .expect("chiusura Trace");

        let trace_records = records(&trace_path);
        let mut messages = Vec::new();
        for target in &targets {
            let target = target.to_string_lossy();
            let stdout = result_field(&trace_records, &target, "stdout");
            assert_eq!(
                stdout,
                &serde_json::json!({"kind":"data","value":"stato=invalido\n"})
            );
            let projection = result_field(&trace_records, &target, "operation_error");
            assert_eq!(projection["kind"], "data");
            let fields = projection["value"].as_array().expect("campi errore");
            assert!(
                fields
                    .iter()
                    .any(|field| { field["name"] == "code" && field["content"]["kind"] == "data" })
            );
            let message = fields
                .iter()
                .find(|field| field["name"] == "message")
                .expect("messaggio classificato");
            assert_eq!(message["content"]["kind"], "data");
            messages.push(message["content"].to_string());
        }
        assert_ne!(messages[0], messages[1]);
        assert_ne!(messages[1], messages[2]);

        let (events_session, events_path) = Session::create_in_directory_with_level(
            &temp.path().join("events-logs"),
            Component::Cli,
            Level::Events,
        )
        .expect("sessione Events sintetica");
        for target in &targets {
            let target = target.to_string_lossy().into_owned();
            let result =
                events_session.scoped(|| execute_validate_usb(std::slice::from_ref(&target)));
            assert_eq!(result.stdout, "stato=invalido\n");
            assert!(result.stderr.is_empty());
            assert_eq!(result.status, 1);
        }
        events_session
            .finish(Component::Cli)
            .expect("chiusura Events");
        let events_log = fs::read_to_string(events_path).expect("log Events leggibile");
        assert!(!events_log.contains("malformed-image"));
        assert!(!events_log.contains("invalid-schema-image"));
        assert!(!events_log.contains("missing-patients-image"));
        assert!(!events_log.contains("manifest USB JSON invalido"));
    }
}

#[cfg(test)]
mod process_dicom_human_tests {
    use super::{format_process_dicom_human, format_scan_date};
    use sanikey_core::containers::{ContainerStagingResult, StagedContainerMember};
    use sanikey_core::dicom::DicomStudy;
    use sanikey_core::metadata::DocumentRecord;
    use std::path::PathBuf;

    #[test]
    fn scan_dates_match_expected_display_format() {
        assert_eq!(format_scan_date(Some("2026-01-02")), "02/01/2026");
        assert_eq!(format_scan_date(Some("dato non ISO")), "dato non ISO");
        assert_eq!(format_scan_date(Some("--")), "--");
        assert_eq!(format_scan_date(None), "");
    }

    fn document(id: &str, path: &str, kind: &str, container_id: Option<&str>) -> DocumentRecord {
        DocumentRecord {
            document_id: id.to_owned(),
            patient_id: "patient-a".to_owned(),
            path: PathBuf::from(path),
            title: path.to_owned(),
            category: "documenti_personali".to_owned(),
            kind: kind.to_owned(),
            sha256: id.to_owned(),
            date: None,
            series: None,
            tags: Vec::new(),
            origin: if container_id.is_some() {
                "container"
            } else {
                "source"
            }
            .to_owned(),
            container_id: container_id.map(str::to_owned),
            internal_path: None,
        }
    }

    #[test]
    fn nested_studies_are_attributed_to_the_source_container() {
        let root = document("root-id", "/repo/docs/outer.zip", "archive", None);
        let nested = document(
            "nested-id",
            "/repo/staging/nested.zip",
            "archive",
            Some("root-id"),
        );
        let staged_instance = "/repo/staging/nested/scan.dcm";
        let staging = ContainerStagingResult {
            documents: vec![nested],
            members: vec![
                StagedContainerMember {
                    container_id: "root-id".to_owned(),
                    document_id: "nested-id".to_owned(),
                    internal_path: "nested.zip".to_owned(),
                    path: "/repo/staging/nested.zip".to_owned(),
                    kind: "archive".to_owned(),
                    sha256: "nested-hash".to_owned(),
                    size: 1,
                    mtime_ns: 0,
                },
                StagedContainerMember {
                    container_id: "nested-id".to_owned(),
                    document_id: "instance-id".to_owned(),
                    internal_path: "scan.dcm".to_owned(),
                    path: staged_instance.to_owned(),
                    kind: "dicom_file".to_owned(),
                    sha256: "instance-hash".to_owned(),
                    size: 1,
                    mtime_ns: 0,
                },
            ],
            warning_messages: Vec::new(),
            manifest: PathBuf::from("/repo/staging/manifest.json"),
            nested_containers: Vec::new(),
        };
        let study = DicomStudy {
            study_id: "study-id".to_owned(),
            patient_id: "patient-a".to_owned(),
            support_path: PathBuf::from("/repo/docs/outer.zip"),
            support_kind: "dicom_study".to_owned(),
            extracted_path: None,
            viewer_paths: Vec::new(),
            html_viewer_path: None,
            warnings: Vec::new(),
            study_instance_uid: Some("1.2.3".to_owned()),
            study_date: None,
            study_description: None,
            instance_count: 1,
            support_paths: vec![PathBuf::from(staged_instance)],
        };

        let output = format_process_dicom_human("patient-a", &[root], &[study], Some(&staging));

        assert!(output.contains("patient-a\tdicom_zip\tok\t/repo/docs/outer.zip"));
        assert!(!output.contains("dicom_study"));
    }
}
