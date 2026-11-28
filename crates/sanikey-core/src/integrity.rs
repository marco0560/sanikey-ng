//! Snapshot dei documenti sorgente compatibili con SaniKey Python.

use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
    (
        output.join(format!("{patient_id}-{label}.sha256")),
        output.join(format!("{patient_id}-{label}-mtime.tsv")),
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
    fs::write(&sha256_path, hashes)?;
    fs::write(&mtime_path, mtimes)?;
    Ok(SourceIntegrityResult {
        patient_id: patient_id.to_owned(),
        sha256_path,
        mtime_path,
        status: "written",
    })
}

/// Confronta esattamente entrambi gli snapshot prima e dopo.
///
/// # Errors
/// Restituisce un errore se un file richiesto manca o non è leggibile.
pub fn check_source_snapshots(
    patient_id: &str,
    output: &Path,
) -> io::Result<SourceIntegrityResult> {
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
}

fn collect_files(root: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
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
}

#[cfg(test)]
mod tests {
    use super::{check_source_snapshots, write_source_snapshot};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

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
}
