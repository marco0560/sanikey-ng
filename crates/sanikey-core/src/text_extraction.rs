//! Estrazione testuale diretta per formati documentali non PDF.

use crate::metadata::DocumentRecord;
use crate::office::{CONVERSION_TIMEOUT, ProcessFailure, wait_for_process};
use crate::pdf::ExtractedText;
use calamine::{Data, Reader, open_workbook_auto};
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

enum CapturedCommandFailure {
    Launch(io::Error),
    Process(ProcessFailure),
    Read(io::Error),
}

fn run_captured(
    command: &mut Command,
    timeout: Duration,
) -> Result<Output, CapturedCommandFailure> {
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
    let stdout_reader = thread::spawn(move || read_pipe(&mut stdout));
    let stderr_reader = thread::spawn(move || read_pipe(&mut stderr));
    let status = wait_for_process(&mut child, timeout, true);
    let stdout = stdout_reader
        .join()
        .map_err(|_| CapturedCommandFailure::Read(io::Error::other("thread stdout interrotto")))?
        .map_err(CapturedCommandFailure::Read)?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| CapturedCommandFailure::Read(io::Error::other("thread stderr interrotto")))?
        .map_err(CapturedCommandFailure::Read)?;
    Ok(Output {
        status: status.map_err(CapturedCommandFailure::Process)?,
        stdout,
        stderr,
    })
}

fn command_failure_message(error: CapturedCommandFailure) -> String {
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
}

fn read_pipe(pipe: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    pipe.read_to_end(&mut contents)?;
    Ok(contents)
}

struct PrivateOfficeWorkspace {
    path: std::path::PathBuf,
}

/// Gestisce la directory privata usata per convertire documenti Office.
impl PrivateOfficeWorkspace {
    fn create() -> std::io::Result<Self> {
        for _ in 0..100 {
            let id = NEXT_OFFICE_TEMP.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("sanikey-text-{}-{id}", std::process::id()));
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
}

/// Rimuove in chiusura i file temporanei creati per la conversione Office.
impl Drop for PrivateOfficeWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Estrae testo HTML, Office, fogli di calcolo e inventari di archivi.
pub(crate) fn extract(document: &DocumentRecord) -> Option<ExtractedText> {
    let suffix = known_suffix(&document.path);
    match suffix.as_str() {
        ".html" | ".htm" | ".docx" | ".odt" | ".rtf" => {
            Some(extract_with_pandoc(document, &suffix))
        }
        ".doc" => Some(extract_legacy_word(document)),
        ".xlsx" | ".xlsm" | ".xlsb" | ".xls" | ".ods" => Some(extract_spreadsheet(document)),
        ".zip" | ".7z" | ".rar" | ".tar.xz" => Some(extract_archive(document, &suffix)),
        _ => None,
    }
}

fn result(document: &DocumentRecord, text: String, warnings: Vec<String>) -> ExtractedText {
    ExtractedText {
        document_id: document.document_id.clone(),
        text,
        warnings,
        page_spans: Vec::new(),
    }
}

fn extract_with_pandoc(document: &DocumentRecord, suffix: &str) -> ExtractedText {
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

fn extract_legacy_word(document: &DocumentRecord) -> ExtractedText {
    let Some(program) = find_program("libreoffice").or_else(|| find_program("soffice")) else {
        return result(
            document,
            String::new(),
            vec!["LibreOffice non installato; estrazione Office legacy saltata".into()],
        );
    };
    extract_legacy_word_with_program(document, &program)
}

fn extract_legacy_word_with_program(document: &DocumentRecord, program: &Path) -> ExtractedText {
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
        Ok(output) if output.status.success() => std::fs::read_to_string(text_path)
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

fn extract_spreadsheet(document: &DocumentRecord) -> ExtractedText {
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

fn cell_text(cell: &Data) -> Option<String> {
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
}

fn extract_archive(document: &DocumentRecord, suffix: &str) -> ExtractedText {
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

fn zip_names(path: &Path) -> Result<Vec<String>, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let member = archive.by_index(index).map_err(|error| error.to_string())?;
        names.push(member.name().to_owned());
    }
    Ok(names)
}

fn tar_xz_names(path: &Path) -> Result<Vec<String>, String> {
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
}

fn seven_zip_names(path: &Path) -> Result<Vec<String>, String> {
    let archive = sevenz_rust2::Archive::open(path).map_err(|error| error.to_string())?;
    Ok(archive
        .files
        .iter()
        .map(|entry| entry.name.clone())
        .collect())
}

fn rar_names(path: &Path) -> Result<Vec<String>, String> {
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
    let output = run_captured(&mut command, CONVERSION_TIMEOUT).map_err(command_failure_message)?;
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

fn find_program(name: &str) -> Option<std::path::PathBuf> {
    for directory in std::env::split_paths(&std::env::var_os("PATH")?) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn known_suffix(path: &Path) -> String {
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

#[cfg(test)]
mod tests;
