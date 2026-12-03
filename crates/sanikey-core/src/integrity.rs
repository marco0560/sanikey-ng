//! Snapshot dei documenti sorgente compatibili con SaniKey Python.

use crate::logging::{
    Component, Session, TraceField, TraceValue, trace_current, trace_sensitive_text,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

macro_rules! trace_integrity_call {
    ($function:literal, [$($field:expr),* $(,)?], $project:expr, $body:expr) => {{
        let trace = trace_current(Component::Core, $function, || vec![$($field),*]);
        let result = $body;
        if let Some(trace) = trace {
            let _ = trace.finish(($project)(&result));
        }
        result
    }};
}

fn trace_io_error(error: &io::Error) -> TraceValue {
    let message = || {
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<crate::operation::OperationError>())
            .map_or_else(
                || trace_sensitive_text(&error.to_string()),
                |inner| inner.trace_message_projection(),
            )
    };
    trace_integrity_call!(
        "integrity::trace_io_error",
        [TraceField::new("error", message())],
        |value: &TraceValue| value.clone(),
        TraceValue::record(&[
            TraceField::new("state", TraceValue::data("error")),
            TraceField::new("kind", TraceValue::data(format!("{:?}", error.kind()))),
            TraceField::new("message", message()),
        ])
    )
}

fn trace_paths(paths: &[PathBuf]) -> TraceValue {
    trace_integrity_call!(
        "integrity::trace_paths",
        [TraceField::new(
            "paths",
            TraceValue::Data(Value::Array(
                paths
                    .iter()
                    .map(|path| TraceValue::path(path).to_json())
                    .collect()
            ))
        )],
        |value: &TraceValue| value.clone(),
        TraceValue::Data(Value::Array(
            paths
                .iter()
                .map(|path| TraceValue::path(path).to_json())
                .collect(),
        ))
    )
}

fn trace_snapshot_result(result: &io::Result<SourceIntegrityResult>) -> TraceValue {
    trace_integrity_call!(
        "integrity::trace_snapshot_result",
        [TraceField::new(
            "result",
            match result {
                Ok(snapshot) => TraceValue::record(&[
                    TraceField::new("patient_id", trace_sensitive_text(&snapshot.patient_id)),
                    TraceField::new("sha256_path", TraceValue::path(&snapshot.sha256_path)),
                    TraceField::new("mtime_path", TraceValue::path(&snapshot.mtime_path)),
                    TraceField::new("status", TraceValue::data(snapshot.status)),
                ]),
                Err(error) => trace_io_error(error),
            }
        )],
        |value: &TraceValue| value.clone(),
        match result {
            Ok(snapshot) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("patient_id", trace_sensitive_text(&snapshot.patient_id)),
                TraceField::new("sha256_path", TraceValue::path(&snapshot.sha256_path)),
                TraceField::new("mtime_path", TraceValue::path(&snapshot.mtime_path)),
                TraceField::new("status", TraceValue::data(snapshot.status)),
            ]),
            Err(error) => trace_io_error(error),
        }
    )
}

fn trace_snapshot_write_result(
    result: &io::Result<SourceIntegrityResult>,
    generated_contents: Option<&(String, String)>,
) -> TraceValue {
    trace_integrity_call!(
        "integrity::trace_snapshot_write_result",
        [
            TraceField::new("result", trace_snapshot_result(result)),
            TraceField::new(
                "generated_contents",
                match generated_contents {
                    Some((hashes, mtimes)) => TraceValue::record(&[
                        TraceField::new("hashes", trace_sensitive_text(hashes)),
                        TraceField::new("mtimes", trace_sensitive_text(mtimes)),
                    ]),
                    None => TraceValue::data("not_generated"),
                }
            ),
        ],
        |value: &TraceValue| value.clone(),
        {
            let (hashes, mtimes) = match generated_contents {
                Some((hashes, mtimes)) => {
                    (trace_sensitive_text(hashes), trace_sensitive_text(mtimes))
                }
                None => (
                    trace_omission("not_generated_before_io_failure"),
                    trace_omission("not_generated_before_io_failure"),
                ),
            };
            TraceValue::record(&[
                TraceField::new("operation_result", trace_snapshot_result(result)),
                TraceField::new(
                    "source_bytes",
                    trace_omission("source_file_bytes_not_captured"),
                ),
                TraceField::new("sha256_snapshot_contents", hashes),
                TraceField::new("mtime_snapshot_contents", mtimes),
            ])
        }
    )
}

fn trace_snapshot_check_result(result: &io::Result<SourceIntegrityResult>) -> TraceValue {
    trace_integrity_call!(
        "integrity::trace_snapshot_check_result",
        [TraceField::new("result", trace_snapshot_result(result))],
        |value: &TraceValue| value.clone(),
        TraceValue::record(&[
            TraceField::new("operation_result", trace_snapshot_result(result)),
            TraceField::new(
                "snapshot_file_bytes",
                trace_omission("compared_bytes_not_captured"),
            ),
        ])
    )
}

fn trace_omission(reason: &'static str) -> TraceValue {
    trace_integrity_call!(
        "integrity::trace_omission",
        [TraceField::new("reason", TraceValue::data(reason))],
        |value: &TraceValue| value.clone(),
        TraceValue::record(&[
            TraceField::new("state", TraceValue::data("omitted")),
            TraceField::new("reason", TraceValue::data(reason)),
        ])
    )
}

/// Percorsi e stato di uno snapshot delle sorgenti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIntegrityResult {
    /// Identificativo della persona.
    pub patient_id: String,
    /// File dei digest SHA-256.
    pub sha256_path: PathBuf,
    /// File dei tempi di modifica.
    pub mtime_path: PathBuf,
    /// `written`, `ok` o `changed`.
    pub status: &'static str,
}

/// Percorsi dei due file di snapshot per persona ed etichetta.
#[must_use]
pub fn source_snapshot_paths(patient_id: &str, label: &str, output: &Path) -> (PathBuf, PathBuf) {
    trace_integrity_call!(
        "integrity::source_snapshot_paths",
        [
            TraceField::new("patient_id", trace_sensitive_text(patient_id)),
            TraceField::new("label", trace_sensitive_text(label)),
            TraceField::new("output", TraceValue::path(output)),
        ],
        |paths: &(PathBuf, PathBuf)| {
            TraceValue::record(&[
                TraceField::new("sha256_path", TraceValue::path(&paths.0)),
                TraceField::new("mtime_path", TraceValue::path(&paths.1)),
            ])
        },
        (
            output.join(format!("{patient_id}-{label}.sha256")),
            output.join(format!("{patient_id}-{label}-mtime.tsv")),
        )
    )
}

/// Scrive digest e tempi di modifica di tutti i file sorgente, in ordine.
///
/// # Errors
/// Restituisce l'errore di lettura o scrittura senza modificarne la causa.
pub fn write_source_snapshot(
    patient_id: &str,
    source: &Path,
    label: &str,
    output: &Path,
) -> io::Result<SourceIntegrityResult> {
    let mut generated_contents = None;
    trace_integrity_call!(
        "integrity::write_source_snapshot",
        [
            TraceField::new("patient_id", trace_sensitive_text(patient_id)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("label", trace_sensitive_text(label)),
            TraceField::new("output", TraceValue::path(output)),
        ],
        |result| trace_snapshot_write_result(result, generated_contents.as_ref()),
        (|| {
            fs::create_dir_all(output)?;
            let (sha256_path, mtime_path) = source_snapshot_paths(patient_id, label, output);
            let mut files = Vec::new();
            collect_files(source, &mut files)?;
            files.sort();
            let mut hashes = String::new();
            let mut mtimes = String::new();
            for path in files {
                let mut file = File::open(&path)?;
                let mut digest = Sha256::new();
                let mut buffer = [0_u8; 65536];
                loop {
                    let count = file.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    digest.update(&buffer[..count]);
                }
                let modified = fs::metadata(&path)?.modified()?;
                let seconds = match modified.duration_since(UNIX_EPOCH) {
                    Ok(duration) => duration.as_secs_f64(),
                    Err(error) => -error.duration().as_secs_f64(),
                };
                let path_text = path.to_string_lossy();
                hashes.push_str(&format!("{:x}  {path_text}\n", digest.finalize()));
                mtimes.push_str(&format!("{path_text}\t{seconds:?}\n"));
            }
            if Session::current().is_some_and(|session| session.trace_enabled()) {
                generated_contents = Some((hashes.clone(), mtimes.clone()));
            }
            fs::write(&sha256_path, hashes)?;
            fs::write(&mtime_path, mtimes)?;
            Ok(SourceIntegrityResult {
                patient_id: patient_id.to_owned(),
                sha256_path,
                mtime_path,
                status: "written",
            })
        })()
    )
}

/// Confronta esattamente entrambi gli snapshot prima e dopo.
///
/// # Errors
/// Restituisce un errore se un file richiesto manca o non è leggibile.
pub fn check_source_snapshots(
    patient_id: &str,
    output: &Path,
) -> io::Result<SourceIntegrityResult> {
    trace_integrity_call!(
        "integrity::check_source_snapshots",
        [
            TraceField::new("patient_id", trace_sensitive_text(patient_id)),
            TraceField::new("output", TraceValue::path(output)),
        ],
        trace_snapshot_check_result,
        (|| {
            let (before_hash, before_mtime) = source_snapshot_paths(patient_id, "before", output);
            let (after_hash, after_mtime) = source_snapshot_paths(patient_id, "after", output);
            // La baseline controlla l'esistenza di tutti i file in quest'ordine,
            // anche se un confronto precedente risulterebbe già diverso.
            for path in [&before_hash, &before_mtime, &after_hash, &after_mtime] {
                if !path.is_file() {
                    return Err(io::Error::new(
                        io::ErrorKind::NotFound,
                        path.display().to_string(),
                    ));
                }
            }
            let hashes_equal = fs::read(before_hash)? == fs::read(&after_hash)?;
            let mtimes_equal = fs::read(before_mtime)? == fs::read(&after_mtime)?;
            Ok(SourceIntegrityResult {
                patient_id: patient_id.to_owned(),
                sha256_path: after_hash,
                mtime_path: after_mtime,
                status: if hashes_equal && mtimes_equal {
                    "ok"
                } else {
                    "changed"
                },
            })
        })()
    )
}

fn collect_files(root: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let initial_len = files.len();
    trace_integrity_call!(
        "integrity::collect_files",
        [
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("initial_count", TraceValue::data(initial_len as u64)),
        ],
        |result: &io::Result<()>| match result {
            Ok(()) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("ok")),
                TraceField::new("added_files", trace_paths(&files[initial_len..])),
            ]),
            Err(error) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("kind", TraceValue::data(format!("{:?}", error.kind()))),
                TraceField::new("message", trace_sensitive_text(&error.to_string())),
                TraceField::new("added_files", trace_paths(&files[initial_len..])),
            ]),
        },
        (|| {
            if !root.is_dir() {
                return Ok(());
            }
            for entry in fs::read_dir(root)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                let path = entry.path();
                if kind.is_dir() {
                    collect_files(&path, files)?;
                } else if path.is_file() {
                    files.push(path);
                }
            }
            Ok(())
        })()
    )
}

#[cfg(test)]
mod tests {
    use super::{check_source_snapshots, source_snapshot_paths, write_source_snapshot};
    use crate::logging::{Component, Level, Session};
    use serde_json::Value;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn trace_field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
        match value {
            Value::Array(values) => values.iter().find_map(|value| trace_field(value, name)),
            Value::Object(values) => {
                if values.get("name").and_then(Value::as_str) == Some(name) {
                    values
                        .get("content")
                        .and_then(|content| content.get("value"))
                } else {
                    values.values().find_map(|value| trace_field(value, name))
                }
            }
            _ => None,
        }
    }

    #[test]
    fn snapshots_detect_content_changes_and_missing_files() {
        let root = std::env::temp_dir().join(format!(
            "sanikey-integrity-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("source");
        let output = root.join("snapshots");
        fs::create_dir_all(source.join("nested")).unwrap();
        let file = source.join("nested/a.txt");
        fs::write(&file, b"abc").unwrap();

        let before = write_source_snapshot("paziente", &source, "before", &output).unwrap();
        assert_eq!(before.status, "written");
        assert_eq!(
            fs::read_to_string(&before.sha256_path).unwrap(),
            format!(
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  {}\n",
                file.display()
            )
        );
        let missing = check_source_snapshots("paziente", &output).unwrap_err();
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        assert!(missing.to_string().ends_with("paziente-after.sha256"));
        let before_mtime = fs::read(&before.mtime_path).unwrap();
        fs::remove_file(&before.mtime_path).unwrap();
        let missing = check_source_snapshots("paziente", &output).unwrap_err();
        assert!(missing.to_string().ends_with("paziente-before-mtime.tsv"));
        fs::write(&before.mtime_path, before_mtime).unwrap();
        write_source_snapshot("paziente", &source, "after", &output).unwrap();
        assert_eq!(
            check_source_snapshots("paziente", &output).unwrap().status,
            "ok"
        );

        fs::write(&file, b"abcd").unwrap();
        write_source_snapshot("paziente", &source, "after", &output).unwrap();
        assert_eq!(
            check_source_snapshots("paziente", &output).unwrap().status,
            "changed"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn trace_records_integrity_snapshot_flow_and_errors() {
        let root = std::env::temp_dir().join(format!(
            "sanikey-integrity-trace-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("sorgente-sintetica");
        let output = root.join("snapshot-sintetico");
        fs::create_dir_all(source.join("sotto-cartella")).unwrap();
        let blocked_output = root.join("output-che-è-un-file");
        fs::write(&blocked_output, b"file sintetico").unwrap();
        let file = source.join("sotto-cartella/referto-sintetico.txt");
        fs::write(&file, b"contenuto sintetico").unwrap();
        let (session, log_path) = Session::create_in_directory_with_level(
            &root.join("logs"),
            Component::Core,
            Level::Trace,
        )
        .unwrap();

        session.scoped(|| {
            let secret_error = Err(std::io::Error::other("password=synthetic-integrity-secret"));
            let classified_error = Err(std::io::Error::other(
                crate::operation::OperationError::new_secret(
                    crate::operation::ErrorCode::Configuration,
                    "synthetic-integrity-classified-secret",
                ),
            ));
            let _ = super::trace_snapshot_result(&classified_error);
            let secret_contents = (
                "token=synthetic-integrity-secret".to_owned(),
                "time".to_owned(),
            );
            let _ = super::trace_snapshot_write_result(&secret_error, Some(&secret_contents));
            let paths = source_snapshot_paths("patient-synthetic", "before", &output);
            assert!(paths.0.ends_with("patient-synthetic-before.sha256"));
            let before =
                write_source_snapshot("patient-synthetic", &source, "before", &output).unwrap();
            assert_eq!(before.status, "written");
            assert!(
                write_source_snapshot("patient-synthetic", &source, "blocked", &blocked_output,)
                    .is_err()
            );

            let missing_after = check_source_snapshots("patient-synthetic", &output)
                .expect_err("lo snapshot successivo non esiste ancora");
            assert_eq!(missing_after.kind(), std::io::ErrorKind::NotFound);

            write_source_snapshot("patient-synthetic", &source, "after", &output).unwrap();
            assert_eq!(
                check_source_snapshots("patient-synthetic", &output)
                    .unwrap()
                    .status,
                "ok"
            );

            fs::write(&file, b"contenuto sintetico modificato").unwrap();
            write_source_snapshot("patient-synthetic", &source, "after", &output).unwrap();
            assert_eq!(
                check_source_snapshots("patient-synthetic", &output)
                    .unwrap()
                    .status,
                "changed"
            );
        });
        drop(session);

        let records = fs::read_to_string(log_path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        let log = records
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!log.contains("synthetic-integrity-secret"));
        assert!(!log.contains("synthetic-integrity-classified-secret"));
        for function in [
            "integrity::source_snapshot_paths",
            "integrity::write_source_snapshot",
            "integrity::check_source_snapshots",
            "integrity::collect_files",
            "integrity::trace_io_error",
            "integrity::trace_paths",
            "integrity::trace_snapshot_result",
            "integrity::trace_snapshot_write_result",
            "integrity::trace_snapshot_check_result",
            "integrity::trace_omission",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .unwrap_or_else(|| panic!("manca la span di ingresso per {function}"));
            assert!(
                records.iter().any(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == entry["call_id"]
                }),
                "manca la span di uscita per {function}"
            );
        }
        let write = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "integrity::write_source_snapshot"
            })
            .unwrap();
        assert_eq!(
            trace_field(&write["arguments"], "patient_id").unwrap()["value"],
            "patient-synthetic"
        );
        assert_eq!(
            trace_field(&write["arguments"], "label").unwrap()["value"],
            "before"
        );
        let collection = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "integrity::collect_files"
                    && trace_field(&record["arguments"], "root")
                        .and_then(|path| path["value"].as_str())
                        .is_some_and(|path| path.ends_with("sotto-cartella"))
            })
            .unwrap();
        let parent_call_id = collection["parent_call_id"].as_u64().unwrap();
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "integrity::collect_files"
                && record["call_id"] == parent_call_id
        }));
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "integrity::check_source_snapshots"
                && trace_field(&record["result"], "state").is_some_and(|value| value == "error")
                && trace_field(&record["result"], "kind").is_some_and(|value| value == "NotFound")
        }));
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "integrity::check_source_snapshots"
                && trace_field(&record["result"], "status").is_some_and(|value| value == "ok")
        }));
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "integrity::check_source_snapshots"
                && trace_field(&record["result"], "status").is_some_and(|value| value == "changed")
        }));
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "integrity::write_source_snapshot"
                && trace_field(&record["result"], "state").is_some_and(|value| value == "error")
        }));
        assert!(records.iter().any(|record| {
            record["function"] == "integrity::write_source_snapshot"
                && record.to_string().contains("sorgente-sintetica")
        }));
        assert!(log.contains("source_file_bytes_not_captured"));
        assert!(log.contains("compared_bytes_not_captured"));
        assert!(!log.contains("contenuto sintetico"));
        assert!(log.contains("patient-synthetic-before.sha256"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn integrity_trace_is_absent_at_events_level() {
        let root = std::env::temp_dir().join(format!(
            "sanikey-integrity-events-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("source-private-synthetic");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("fixture.txt"), b"fixture sintetica").unwrap();
        let (session, log_path) = Session::create_in_directory_with_level(
            &root.join("logs"),
            Component::Core,
            Level::Events,
        )
        .unwrap();

        session.scoped(|| {
            write_source_snapshot("patient-private-synthetic", &source, "before", &root).unwrap();
        });
        drop(session);

        let log = fs::read_to_string(log_path).unwrap();
        assert!(!log.contains("integrity::"));
        assert!(!log.contains("source-private-synthetic"));
        assert!(!log.contains("patient-private-synthetic"));
        fs::remove_dir_all(root).unwrap();
    }
}
