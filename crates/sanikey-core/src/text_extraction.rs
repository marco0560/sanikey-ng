//! Estrazione testuale diretta per formati documentali non PDF.

use crate::logging::{
    Component, Session, TraceField, TraceOmission, TraceSpan, TraceValue,
    redact_secret_assignments, trace_current, trace_json_value, trace_sensitive_text,
};
use crate::metadata::DocumentRecord;
use crate::office::{CONVERSION_TIMEOUT, ProcessFailure, wait_for_process};
use crate::pdf::ExtractedText;
use calamine::{Data, Reader, open_workbook_auto};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

static NEXT_OFFICE_TEMP: AtomicUsize = AtomicUsize::new(0);

macro_rules! trace_text_call {
    ($function:literal, $fields:block, $project:expr, $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || $fields);
        finish_text_trace(trace, $project, || $body)
    }};
    ($function:literal, [$($field:expr),* $(,)?], $project:expr, $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || vec![$($field),*]);
        finish_text_trace(trace, $project, || $body)
    }};
}

fn finish_text_trace<T>(
    trace: Option<TraceSpan>,
    project: impl FnOnce(&T) -> TraceValue,
    body: impl FnOnce() -> T,
) -> T {
    let helper = trace_current(
        Component::Core,
        "text_extraction::finish_text_trace",
        || {
            vec![
                TraceField::new("parent_span_active", TraceValue::data(trace.is_some())),
                TraceField::new(
                    "parent_span",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "projector",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new("body", TraceValue::Omitted(TraceOmission::UnsupportedType)),
            ]
        },
    );
    let result = body();
    if let Some(trace) = trace {
        let projected = project(&result);
        if let Some(helper) = helper {
            let _ = helper.finish(projected.clone());
        }
        let _ = trace.finish(projected);
    } else if let Some(helper) = helper {
        let _ = helper.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

fn trace_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_debug",
        [TraceField::new(
            "value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )],
        TraceValue::clone,
        trace_sensitive_text(&format!("{value:#?}"))
    )
}

fn trace_omission(reason: &'static str) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_omission",
        [TraceField::new("reason", TraceValue::data(reason))],
        TraceValue::clone,
        TraceValue::record(&[
            TraceField::new("state", TraceValue::data("omitted")),
            TraceField::new("reason", TraceValue::data(reason)),
        ])
    )
}

fn trace_bytes(bytes: &[u8]) -> TraceValue {
    let project = |bytes: &[u8]| {
        let lossy = String::from_utf8_lossy(bytes);
        let redacted = redact_secret_assignments(&lossy);
        if redacted == lossy {
            TraceValue::Data(json!(bytes))
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            trace_sensitive_text(text)
        } else {
            TraceValue::record(&[
                TraceField::new("text_redacted", trace_sensitive_text(&redacted)),
                TraceField::new("byte_length", TraceValue::data(bytes.len() as u64)),
                TraceField::new(
                    "raw_bytes",
                    trace_omission("non_utf8_bytes_redacted_via_lossy_text"),
                ),
            ])
        }
    };
    let trace = trace_current(Component::Core, "text_extraction::trace_bytes", || {
        vec![TraceField::new("bytes", project(bytes))]
    });
    finish_text_trace(trace, TraceValue::clone, || project(bytes))
}

fn trace_archive_names_result(result: &Result<Vec<String>, String>) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_archive_names_result",
        [TraceField::new(
            "archive_names_result",
            match result {
                Ok(names) => trace_json_value(&json!(names)),
                Err(error) => trace_sensitive_text(error),
            },
        )],
        TraceValue::clone,
        {
            let (state, names, error) = match result {
                Ok(names) => (
                    "ok",
                    trace_json_value(&json!(names)),
                    TraceValue::data(Value::Null),
                ),
                Err(error) => (
                    "error",
                    TraceValue::data(Value::Null),
                    trace_sensitive_text(error),
                ),
            };
            TraceValue::record(&[
                TraceField::new("state", TraceValue::data(state)),
                TraceField::new("member_names", names),
                TraceField::new("error", error),
                TraceField::new(
                    "archive_bytes",
                    trace_omission("binary_archive_bytes_not_captured"),
                ),
                TraceField::new(
                    "parser_internals",
                    trace_omission("archive_parser_internals_not_observed"),
                ),
            ])
        }
    )
}

fn trace_extract_result(suffix: &str, result: &Option<ExtractedText>) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_extract_result",
        {
            let extracted = result
                .as_ref()
                .map_or_else(|| TraceValue::data(Value::Null), extracted_trace_inputs);
            vec![
                TraceField::new("suffix", trace_sensitive_text(suffix)),
                TraceField::new("extracted_result", extracted),
            ]
        },
        TraceValue::clone,
        {
            let helper_details = if result.is_some() {
                TraceValue::data(format!("route {suffix} has nested spans"))
            } else {
                TraceValue::data("not_applicable")
            };
            TraceValue::record(&[
                TraceField::new("extracted_result", trace_debug(result)),
                TraceField::new("helper_details", helper_details),
            ])
        }
    )
}

fn trace_external_text_result(result: &ExtractedText) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_external_text_result",
        [TraceField::new(
            "extracted_result",
            extracted_trace_inputs(result)
        )],
        TraceValue::clone,
        TraceValue::record(&[
            TraceField::new("extracted_result", trace_debug(result)),
            TraceField::new(
                "external_process_internals",
                trace_omission("external_process_internal_execution_not_observed"),
            ),
            TraceField::new(
                "source_file_bytes",
                trace_omission("binary_source_bytes_consumed_by_external_process"),
            ),
        ])
    )
}

fn trace_spreadsheet_result(result: &ExtractedText) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_spreadsheet_result",
        [TraceField::new(
            "extracted_result",
            extracted_trace_inputs(result)
        )],
        TraceValue::clone,
        TraceValue::record(&[
            TraceField::new("extracted_result", trace_debug(result)),
            TraceField::new(
                "workbook_internals",
                trace_omission("workbook_parser_internals_not_observed"),
            ),
        ])
    )
}

fn trace_captured_command_result(result: &Result<Output, CapturedCommandFailure>) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_captured_command_result",
        {
            match result {
                Ok(output) => vec![
                    TraceField::new("state", TraceValue::data("ok")),
                    TraceField::new("success", TraceValue::data(output.status.success())),
                    TraceField::new("exit_code", TraceValue::data(output.status.code())),
                    TraceField::new("stdout_bytes", trace_bytes(&output.stdout)),
                    TraceField::new("stderr_bytes", trace_bytes(&output.stderr)),
                ],
                Err(
                    CapturedCommandFailure::Launch(error) | CapturedCommandFailure::Read(error),
                ) => vec![TraceField::new("error", trace_io_error(error))],
                Err(error @ CapturedCommandFailure::Process(_)) => {
                    vec![TraceField::new("error", trace_debug(error))]
                }
            }
        },
        TraceValue::clone,
        match result {
            Ok(output) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("success", TraceValue::data(output.status.success())),
                TraceField::new("exit_code", TraceValue::data(output.status.code())),
                TraceField::new("stdout_bytes", trace_bytes(&output.stdout)),
                TraceField::new("stderr_bytes", trace_bytes(&output.stderr)),
            ]),
            Err(CapturedCommandFailure::Launch(error) | CapturedCommandFailure::Read(error)) => {
                TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("error", trace_io_error(error)),
                ])
            }
            Err(error @ CapturedCommandFailure::Process(_)) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error", trace_debug(error)),
            ]),
        }
    )
}

fn trace_io_result<T: std::fmt::Debug>(result: &io::Result<T>) -> TraceValue {
    trace_text_call!(
        "text_extraction::trace_io_result",
        {
            match result {
                Ok(_) => vec![
                    TraceField::new("state", TraceValue::data("ok")),
                    TraceField::new("value", TraceValue::Omitted(TraceOmission::UnsupportedType)),
                ],
                Err(error) => vec![TraceField::new("error", trace_io_error(error))],
            }
        },
        TraceValue::clone,
        match result {
            Ok(value) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("value", trace_debug(value)),
            ]),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("error", trace_io_error(error)),
            ]),
        }
    )
}

fn trace_io_error(error: &io::Error) -> TraceValue {
    let message = || {
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<crate::operation::OperationError>())
            .map_or_else(
                || trace_sensitive_text(&error.to_string()),
                crate::operation::OperationError::trace_message_projection,
            )
    };
    trace_text_call!(
        "text_extraction::trace_io_error",
        [
            TraceField::new("kind", TraceValue::data(format!("{:?}", error.kind()))),
            TraceField::new("message", message()),
        ],
        TraceValue::clone,
        TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("kind", TraceValue::data(format!("{:?}", error.kind()))),
            TraceField::new("message", message()),
        ])
    )
}

fn extracted_trace_inputs(extracted: &ExtractedText) -> TraceValue {
    trace_text_call!(
        "text_extraction::extracted_trace_inputs",
        [
            TraceField::new("document_id", trace_sensitive_text(&extracted.document_id)),
            TraceField::new("text", trace_sensitive_text(&extracted.text)),
            TraceField::new(
                "warnings",
                trace_sensitive_text(&format!("{:#?}", extracted.warnings)),
            ),
            TraceField::new(
                "page_spans",
                trace_json_value(&json!(
                    extracted
                        .page_spans
                        .iter()
                        .map(|span| json!({
                            "page_number": span.page_number,
                            "character_start": span.character_start,
                            "character_end": span.character_end,
                        }))
                        .collect::<Vec<_>>()
                )),
            ),
        ],
        TraceValue::clone,
        TraceValue::record(&[
            TraceField::new("document_id", trace_sensitive_text(&extracted.document_id)),
            TraceField::new("text", trace_sensitive_text(&extracted.text)),
            TraceField::new(
                "warnings",
                trace_sensitive_text(&format!("{:#?}", extracted.warnings)),
            ),
            TraceField::new(
                "page_spans",
                trace_json_value(&json!(
                    extracted
                        .page_spans
                        .iter()
                        .map(|span| json!({
                            "page_number": span.page_number,
                            "character_start": span.character_start,
                            "character_end": span.character_end,
                        }))
                        .collect::<Vec<_>>()
                )),
            ),
        ])
    )
}

#[derive(Debug)]
enum CapturedCommandFailure {
    Launch(io::Error),
    Process(ProcessFailure),
    Read(io::Error),
}

fn run_captured(
    command: &mut Command,
    timeout: Duration,
) -> Result<Output, CapturedCommandFailure> {
    trace_text_call!(
        "text_extraction::run_captured",
        [
            TraceField::new("program", trace_debug(command.get_program())),
            TraceField::new(
                "arguments",
                trace_json_value(&json!(
                    command
                        .get_args()
                        .map(|argument| argument.to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                )),
            ),
            TraceField::new(
                "timeout_ms",
                TraceValue::data(timeout.as_millis().min(u128::from(u64::MAX)) as u64),
            ),
        ],
        trace_captured_command_result,
        (|| {
            #[cfg(unix)]
            command.process_group(0);
            let mut child = command
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(CapturedCommandFailure::Launch)?;
            let mut stdout = child
                .stdout
                .take()
                .expect("stdout piped sul processo estrattore");
            let mut stderr = child
                .stderr
                .take()
                .expect("stderr piped sul processo estrattore");
            let trace_session = Session::current().filter(Session::trace_enabled);
            let stdout_link = trace_session.as_ref().map(Session::trace_link);
            let stderr_link = trace_session.as_ref().map(Session::trace_link);
            let stdout_reader = thread::spawn(move || match stdout_link {
                Some(link) => link.scoped(|| read_pipe(&mut stdout)),
                None => read_pipe(&mut stdout),
            });
            let stderr_reader = thread::spawn(move || match stderr_link {
                Some(link) => link.scoped(|| read_pipe(&mut stderr)),
                None => read_pipe(&mut stderr),
            });
            let status = wait_for_process(&mut child, timeout, true);
            let stdout = stdout_reader
                .join()
                .map_err(|_| {
                    CapturedCommandFailure::Read(io::Error::other("thread stdout interrotto"))
                })?
                .map_err(CapturedCommandFailure::Read)?;
            let stderr = stderr_reader
                .join()
                .map_err(|_| {
                    CapturedCommandFailure::Read(io::Error::other("thread stderr interrotto"))
                })?
                .map_err(CapturedCommandFailure::Read)?;
            Ok(Output {
                status: status.map_err(CapturedCommandFailure::Process)?,
                stdout,
                stderr,
            })
        })()
    )
}

fn command_failure_message(error: CapturedCommandFailure) -> String {
    trace_text_call!(
        "text_extraction::command_failure_message",
        [TraceField::new("error", trace_debug(&error))],
        trace_debug,
        match error {
            CapturedCommandFailure::Launch(error) | CapturedCommandFailure::Read(error) => {
                error.to_string()
            }
            CapturedCommandFailure::Process(ProcessFailure::Timeout) => {
                "operazione scaduta per timeout".to_owned()
            }
            CapturedCommandFailure::Process(ProcessFailure::Launch) => {
                "avvio del processo non riuscito".to_owned()
            }
            CapturedCommandFailure::Process(ProcessFailure::Wait) => {
                "attesa del processo non riuscita".to_owned()
            }
        }
    )
}

fn read_pipe(pipe: &mut impl Read) -> io::Result<Vec<u8>> {
    trace_text_call!(
        "text_extraction::read_pipe",
        [TraceField::new(
            "stream",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )],
        |result: &io::Result<Vec<u8>>| match result {
            Ok(bytes) => trace_bytes(bytes),
            Err(error) => trace_io_error(error),
        },
        (|| {
            let mut contents = Vec::new();
            pipe.read_to_end(&mut contents)?;
            Ok(contents)
        })()
    )
}

#[derive(Debug)]
struct PrivateOfficeWorkspace {
    path: std::path::PathBuf,
}

/// Gestisce la directory privata usata per convertire documenti Office.
impl PrivateOfficeWorkspace {
    fn create() -> std::io::Result<Self> {
        trace_text_call!(
            "text_extraction::PrivateOfficeWorkspace::create",
            [TraceField::new(
                "temp_root",
                trace_debug(&std::env::temp_dir())
            )],
            trace_io_result,
            {
                for _ in 0..100 {
                    let id = NEXT_OFFICE_TEMP.fetch_add(1, Ordering::Relaxed);
                    let path = std::env::temp_dir()
                        .join(format!("sanikey-text-{}-{id}", std::process::id()));
                    let mut builder = std::fs::DirBuilder::new();
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::DirBuilderExt;
                        builder.mode(0o700);
                    }
                    match builder.create(&path) {
                        Ok(()) => return Ok(Self { path }),
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                        Err(error) => return Err(error),
                    }
                }
                Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "impossibile riservare una directory Office privata",
                ))
            }
        )
    }
}

/// Rimuove in chiusura i file temporanei creati per la conversione Office.
impl Drop for PrivateOfficeWorkspace {
    fn drop(&mut self) {
        let _ = trace_text_call!(
            "text_extraction::PrivateOfficeWorkspace::drop",
            [TraceField::new("path", trace_debug(&self.path))],
            trace_io_result,
            std::fs::remove_dir_all(&self.path)
        );
    }
}

/// Estrae testo HTML, Office, fogli di calcolo e inventari di archivi.
pub(crate) fn extract(document: &DocumentRecord) -> Option<ExtractedText> {
    let suffix = known_suffix(&document.path);
    trace_text_call!(
        "text_extraction::extract",
        [
            TraceField::new("document", trace_debug(document)),
            TraceField::new("suffix", trace_sensitive_text(&suffix)),
        ],
        |result: &Option<ExtractedText>| trace_extract_result(&suffix, result),
        match suffix.as_str() {
            ".html" | ".htm" | ".docx" | ".odt" | ".rtf" => {
                Some(extract_with_pandoc(document, &suffix))
            }
            ".doc" => Some(extract_legacy_word(document)),
            ".xlsx" | ".xlsm" | ".xlsb" | ".xls" | ".ods" => {
                Some(extract_spreadsheet(document))
            }
            ".zip" | ".7z" | ".rar" | ".tar.xz" => {
                Some(extract_archive(document, &suffix))
            }
            _ => None,
        }
    )
}

fn result(document: &DocumentRecord, text: String, warnings: Vec<String>) -> ExtractedText {
    trace_text_call!(
        "text_extraction::result",
        [
            TraceField::new("document", trace_debug(document)),
            TraceField::new("text", trace_sensitive_text(&text)),
            TraceField::new("warnings", trace_sensitive_text(&format!("{warnings:#?}"))),
        ],
        trace_debug,
        ExtractedText {
            document_id: document.document_id.clone(),
            text,
            warnings,
            page_spans: Vec::new(),
        }
    )
}

fn read_text_file(path: &Path) -> io::Result<String> {
    trace_text_call!(
        "text_extraction::read_text_file",
        [TraceField::new("path", trace_debug(path))],
        trace_io_result,
        std::fs::read_to_string(path)
    )
}

fn extract_with_pandoc(document: &DocumentRecord, suffix: &str) -> ExtractedText {
    trace_text_call!(
        "text_extraction::extract_with_pandoc",
        [
            TraceField::new("document", trace_debug(document)),
            TraceField::new("suffix", trace_sensitive_text(suffix)),
        ],
        trace_external_text_result,
        {
            let Some(program) = find_program("pandoc") else {
                return result(
                    document,
                    String::new(),
                    vec!["Pandoc non installato; estrazione testo del documento saltata".into()],
                );
            };
            let mut command = Command::new(program);
            command
                .args(["--from", &suffix[1..], "--to", "plain", "--wrap=none"])
                .arg(&document.path);
            match run_captured(&mut command, CONVERSION_TIMEOUT) {
                Ok(output) if output.status.success() => result(
                    document,
                    String::from_utf8_lossy(&output.stdout).into_owned(),
                    Vec::new(),
                ),
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                    result(
                        document,
                        String::new(),
                        vec![if detail.is_empty() {
                            "estrazione Pandoc non riuscita".into()
                        } else {
                            format!("estrazione Pandoc non riuscita: {detail}")
                        }],
                    )
                }
                Err(CapturedCommandFailure::Process(ProcessFailure::Timeout)) => result(
                    document,
                    String::new(),
                    vec!["estrazione Pandoc scaduta per timeout".into()],
                ),
                Err(error) => result(
                    document,
                    String::new(),
                    vec![format!(
                        "estrazione Pandoc non riuscita: {}",
                        command_failure_message(error)
                    )],
                ),
            }
        }
    )
}

fn extract_legacy_word(document: &DocumentRecord) -> ExtractedText {
    trace_text_call!(
        "text_extraction::extract_legacy_word",
        [TraceField::new("document", trace_debug(document))],
        trace_external_text_result,
        {
            let Some(program) = find_program("libreoffice").or_else(|| find_program("soffice"))
            else {
                return result(
                    document,
                    String::new(),
                    vec!["LibreOffice non installato; estrazione Office legacy saltata".into()],
                );
            };
            extract_legacy_word_with_program(document, &program)
        }
    )
}

fn extract_legacy_word_with_program(document: &DocumentRecord, program: &Path) -> ExtractedText {
    trace_text_call!(
        "text_extraction::extract_legacy_word_with_program",
        [
            TraceField::new("document", trace_debug(document)),
            TraceField::new("program", trace_debug(program)),
        ],
        trace_external_text_result,
        {
            let workspace = match PrivateOfficeWorkspace::create() {
                Ok(workspace) => workspace,
                Err(error) => {
                    return result(
                        document,
                        String::new(),
                        vec![format!(
                            "directory temporanea Office non disponibile: {error}"
                        )],
                    );
                }
            };
            let directory = &workspace.path;
            let mut command = Command::new(program);
            command
                .args(["--headless", "--convert-to", "txt:Text", "--outdir"])
                .arg(directory)
                .arg(&document.path);
            let output = run_captured(&mut command, CONVERSION_TIMEOUT);
            let output_name = format!(
                "{}.txt",
                document
                    .path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
            );
            let text_path = directory.join(output_name);
            match output {
                Ok(output) if output.status.success() => read_text_file(&text_path)
                    .map(|text| result(document, text, Vec::new()))
                    .unwrap_or_else(|error| {
                        result(
                            document,
                            String::new(),
                            vec![format!("lettura testo Office non riuscita: {error}")],
                        )
                    }),
                Ok(output) => result(
                    document,
                    String::new(),
                    vec![format!(
                        "estrazione LibreOffice non riuscita: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    )],
                ),
                Err(CapturedCommandFailure::Process(ProcessFailure::Timeout)) => result(
                    document,
                    String::new(),
                    vec!["estrazione LibreOffice scaduta per timeout".into()],
                ),
                Err(error) => result(
                    document,
                    String::new(),
                    vec![format!(
                        "estrazione LibreOffice non riuscita: {}",
                        command_failure_message(error)
                    )],
                ),
            }
        }
    )
}

fn extract_spreadsheet(document: &DocumentRecord) -> ExtractedText {
    trace_text_call!(
        "text_extraction::extract_spreadsheet",
        [TraceField::new("document", trace_debug(document))],
        trace_spreadsheet_result,
        {
            let loaded = open_workbook_auto(&document.path);
            let mut workbook = match loaded {
                Ok(workbook) => workbook,
                Err(error) => {
                    return result(
                        document,
                        String::new(),
                        vec![format!(
                            "estrazione testo foglio di calcolo non riuscita: {error}"
                        )],
                    );
                }
            };
            let mut parts = Vec::new();
            for name in workbook.sheet_names().to_owned() {
                let range = match workbook.worksheet_range(&name) {
                    Ok(range) => range,
                    Err(error) => {
                        return result(
                            document,
                            String::new(),
                            vec![format!(
                                "estrazione testo foglio di calcolo non riuscita: {error}"
                            )],
                        );
                    }
                };
                parts.push(format!("[{name}]"));
                for row in range.rows() {
                    let values = row.iter().filter_map(cell_text).collect::<Vec<_>>();
                    if !values.is_empty() {
                        parts.push(values.join("\t"));
                    }
                }
            }
            result(document, parts.join("\n"), Vec::new())
        }
    )
}

fn cell_text(cell: &Data) -> Option<String> {
    trace_text_call!(
        "text_extraction::cell_text",
        [TraceField::new("cell", trace_debug(cell))],
        |result: &Option<String>| trace_debug(result),
        match cell {
            Data::Empty => None,
            Data::String(value) if value.is_empty() => None,
            Data::Int(value) => Some(format!("{value}.0")),
            Data::Float(value) if value.fract() == 0.0 => Some(format!("{value:.1}")),
            Data::Bool(value) => Some(if *value { "True" } else { "False" }.to_owned()),
            Data::DateTime(value) => {
                let (year, month, day, hour, minute, second, _) = value.to_ymd_hms_milli();
                Some(if hour == 0 && minute == 0 && second == 0 {
                    format!("{year:04}-{month:02}-{day:02}")
                } else {
                    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
                })
            }
            Data::DateTimeIso(value) => Some(value.clone()),
            value => Some(value.to_string()),
        }
    )
}

fn extract_archive(document: &DocumentRecord, suffix: &str) -> ExtractedText {
    trace_text_call!(
        "text_extraction::extract_archive",
        [
            TraceField::new("document", trace_debug(document)),
            TraceField::new("suffix", trace_sensitive_text(suffix)),
        ],
        |result: &ExtractedText| trace_debug(result),
        {
            let names = match suffix {
                ".zip" => zip_names(&document.path),
                ".tar.xz" => tar_xz_names(&document.path),
                ".7z" => seven_zip_names(&document.path),
                ".rar" => rar_names(&document.path),
                _ => unreachable!(),
            };
            match names {
                Ok(mut names) => {
                    names.sort();
                    let text = if names.is_empty() {
                        format!("archivio {} vuoto", &suffix[1..])
                    } else {
                        format!("contenuto archivio {}:\n{}", &suffix[1..], names.join("\n"))
                    };
                    result(document, text, Vec::new())
                }
                Err(error) => result(
                    document,
                    String::new(),
                    vec![format!(
                        "estrazione inventario {} non riuscita: {error}",
                        suffix.trim_start_matches('.').to_ascii_uppercase()
                    )],
                ),
            }
        }
    )
}

fn zip_names(path: &Path) -> Result<Vec<String>, String> {
    trace_text_call!(
        "text_extraction::zip_names",
        [TraceField::new("path", trace_debug(path))],
        trace_archive_names_result,
        (|| {
            let file = File::open(path).map_err(|error| error.to_string())?;
            let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
            let mut names = Vec::new();
            for index in 0..archive.len() {
                let member = archive.by_index(index).map_err(|error| error.to_string())?;
                names.push(member.name().to_owned());
            }
            Ok(names)
        })()
    )
}

fn tar_xz_names(path: &Path) -> Result<Vec<String>, String> {
    trace_text_call!(
        "text_extraction::tar_xz_names",
        [TraceField::new("path", trace_debug(path))],
        trace_archive_names_result,
        (|| {
            let file = File::open(path).map_err(|error| error.to_string())?;
            let decoder = xz2::read::XzDecoder::new(file);
            let mut archive = tar::Archive::new(decoder);
            let entries = archive.entries().map_err(|error| error.to_string())?;
            let mut names = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|error| error.to_string())?;
                if entry.header().entry_type().is_file() {
                    names.push(
                        entry
                            .path()
                            .map_err(|error| error.to_string())?
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
            Ok(names)
        })()
    )
}

fn seven_zip_names(path: &Path) -> Result<Vec<String>, String> {
    trace_text_call!(
        "text_extraction::seven_zip_names",
        [TraceField::new("path", trace_debug(path))],
        trace_archive_names_result,
        (|| {
            let archive = sevenz_rust2::Archive::open(path).map_err(|error| error.to_string())?;
            Ok(archive
                .files
                .iter()
                .map(|entry| entry.name.clone())
                .collect())
        })()
    )
}

fn rar_names(path: &Path) -> Result<Vec<String>, String> {
    trace_text_call!(
        "text_extraction::rar_names",
        [TraceField::new("path", trace_debug(path))],
        trace_archive_names_result,
        {
            let program = find_program("7zz")
                .or_else(|| find_program("7z"))
                .or_else(|| find_program("unrar"))
                .ok_or_else(|| "7-Zip o unrar non installato".to_owned())?;
            let mut command = Command::new(&program);
            if program.file_name().is_some_and(|name| name == "unrar") {
                command.arg("lb");
            } else {
                command.args(["l", "-slt"]);
            }
            command.arg(path);
            let output =
                run_captured(&mut command, CONVERSION_TIMEOUT).map_err(command_failure_message)?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
            }
            if program.file_name().is_some_and(|name| name == "unrar") {
                return Ok(String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect());
            }
            Ok(String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| line.strip_prefix("Path = "))
                .skip(1)
                .map(str::to_owned)
                .collect())
        }
    )
}

fn find_program(name: &str) -> Option<std::path::PathBuf> {
    let search_path = std::env::var_os("PATH");
    trace_text_call!(
        "text_extraction::find_program",
        [
            TraceField::new("name", trace_sensitive_text(name)),
            TraceField::new("path_environment", trace_debug(&search_path)),
        ],
        trace_debug,
        {
            for directory in std::env::split_paths(search_path.as_ref()?) {
                let candidate = directory.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            None
        }
    )
}

fn known_suffix(path: &Path) -> String {
    trace_text_call!(
        "text_extraction::known_suffix",
        [TraceField::new("path", trace_debug(path))],
        |result: &String| trace_sensitive_text(result),
        {
            let suffixes = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if suffixes.ends_with(".tar.xz") {
                ".tar.xz".into()
            } else {
                path.extension().map_or_else(String::new, |extension| {
                    format!(".{}", extension.to_string_lossy().to_ascii_lowercase())
                })
            }
        }
    )
}

#[cfg(test)]
mod tests;
