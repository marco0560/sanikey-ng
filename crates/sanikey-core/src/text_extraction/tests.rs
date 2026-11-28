//! Prove sintetiche dell'estrazione diretta di documenti non PDF.

use super::*;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);

/// Crea e rimuove una directory isolata per i test dell'estrazione.
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sanikey-text-extraction-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

/// Elimina i file temporanei delle prove anche quando il test termina.
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn document(path: PathBuf, kind: &str) -> DocumentRecord {
    DocumentRecord {
        document_id: "synthetic-id".into(),
        patient_id: "synthetic-patient".into(),
        path,
        title: "Synthetic document".into(),
        category: "uncategorized".into(),
        kind: kind.into(),
        sha256: "synthetic-sha".into(),
        date: None,
        series: None,
        tags: Vec::new(),
        origin: "source".into(),
        container_id: None,
        internal_path: None,
    }
}

#[test]
fn zip_extraction_matches_python_baseline_sorted_member_inventory() {
    let temp = Temp::new();
    let path = temp.0.join("archive.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    for name in ["z/report.txt", "a/result.csv"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"synthetic").unwrap();
    }
    zip.finish().unwrap();

    let extracted = extract(&document(path, "archive")).unwrap();

    assert_eq!(
        extracted.text,
        "contenuto archivio zip:\na/result.csv\nz/report.txt"
    );
    assert!(extracted.warnings.is_empty());
}

#[test]
fn tar_xz_extraction_matches_python_baseline_sorted_file_inventory() {
    let temp = Temp::new();
    let path = temp.0.join("archive.tar.xz");
    let encoder = xz2::write::XzEncoder::new(Vec::new(), 6);
    let mut archive = tar::Builder::new(encoder);
    for name in ["z.txt", "a.txt"] {
        let bytes = name.as_bytes();
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive.append_data(&mut header, name, bytes).unwrap();
    }
    let encoder = archive.into_inner().unwrap();
    std::fs::write(path, encoder.finish().unwrap()).unwrap();

    let extracted = extract(&document(temp.0.join("archive.tar.xz"), "archive")).unwrap();

    assert_eq!(extracted.text, "contenuto archivio tar.xz:\na.txt\nz.txt");
    assert!(extracted.warnings.is_empty());
}

#[test]
fn seven_zip_inventory_uses_the_rust_library_without_a_system_executable() {
    let temp = Temp::new();
    let source = temp.0.join("source");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("report.txt"), b"synthetic").unwrap();
    let path = temp.0.join("archive.7z");
    sevenz_rust2::compress_to_path(&source, &path).unwrap();

    let extracted = extract(&document(path, "archive")).unwrap();

    assert!(extracted.text.contains("contenuto archivio 7z:"));
    assert!(extracted.text.contains("report.txt"));
    assert!(extracted.warnings.is_empty());
}

#[test]
fn xlsx_extraction_matches_python_baseline_sheet_and_tab_separated_cells() {
    let temp = Temp::new();
    let path = temp.0.join("workbook.xlsx");
    let entries = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
        ),
        (
            "xl/workbook.xml",
            "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Vitals\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
        ),
        (
            "xl/_rels/workbook.xml.rels",
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        ),
        (
            "xl/worksheets/sheet1.xml",
            "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>Tipo</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>Valore</t></is></c></row><row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>Intero</t></is></c><c r=\"B2\"><v>70</v></c></row><row r=\"3\"><c r=\"A3\" t=\"inlineStr\"><is><t>Float</t></is></c><c r=\"B3\"><v>70.5</v></c></row><row r=\"4\"><c r=\"A4\" t=\"inlineStr\"><is><t>Data</t></is></c><c r=\"B4\" s=\"1\"><v>46022</v></c></row><row r=\"5\"><c r=\"A5\" t=\"inlineStr\"><is><t>Boolean</t></is></c><c r=\"B5\" t=\"b\"><v>1</v></c></row></sheetData></worksheet>",
        ),
        (
            "xl/styles.xml",
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><numFmts count=\"0\"/><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"14\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>",
        ),
    ];
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    for (name, contents) in entries {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let extracted = extract(&document(path, "office")).unwrap();

    assert_eq!(
        extracted.text,
        "[Vitals]\nTipo\tValore\nIntero\t70.0\nFloat\t70.5\nData\t2025-12-31\nBoolean\tTrue"
    );
    assert!(extracted.warnings.is_empty());
}

#[test]
fn html_extraction_returns_plain_text_or_the_baseline_dependency_warning() {
    let temp = Temp::new();
    let source = temp.0.join("report.html");
    std::fs::write(&source, "<h1>Titolo</h1><p>Testo sintetico</p>").unwrap();
    let has_pandoc = find_program("pandoc").is_some();

    let extracted = extract(&document(source, "office")).unwrap();

    if has_pandoc {
        assert_eq!(extracted.text, "Titolo\n\nTesto sintetico\n");
        assert!(extracted.warnings.is_empty());
    } else {
        assert!(extracted.text.is_empty());
        assert_eq!(
            extracted.warnings,
            ["Pandoc non installato; estrazione testo del documento saltata"]
        );
    }
}

#[test]
fn docx_and_odt_extraction_match_python_baseline_pandoc_output() {
    if find_program("pandoc").is_none() {
        return;
    }
    let pandoc = find_program("pandoc").unwrap();
    let temp = Temp::new();
    let source = temp.0.join("source.md");
    std::fs::write(&source, "Synthetic Office comparison text").unwrap();

    for extension in ["docx", "odt"] {
        let path = temp.0.join(format!("sample.{extension}"));
        let output = Command::new(&pandoc)
            .args(["--from", "markdown", "--to", extension, "--output"])
            .arg(&path)
            .arg(&source)
            .output()
            .unwrap();
        assert!(output.status.success());

        let extracted = extract(&document(path, "office")).unwrap();

        assert_eq!(extracted.text, "Synthetic Office comparison text\n");
        assert!(extracted.warnings.is_empty());
    }
}

#[test]
fn rtf_extraction_matches_python_baseline_pandoc_output() {
    if find_program("pandoc").is_none() {
        return;
    }
    let temp = Temp::new();
    let path = temp.0.join("sample.rtf");
    std::fs::write(&path, r"{\rtf1\ansi Testo RTF sintetico}").unwrap();

    let extracted = extract(&document(path, "office")).unwrap();

    assert_eq!(extracted.text, "Testo RTF sintetico\n");
    assert!(extracted.warnings.is_empty());
}

#[test]
fn rar_inventory_matches_python_baseline_sorted_member_names() {
    let Some(rar) = find_program("rar") else {
        return;
    };
    let temp = Temp::new();
    std::fs::write(temp.0.join("a.txt"), b"a").unwrap();
    std::fs::write(temp.0.join("z.txt"), b"z").unwrap();
    let path = temp.0.join("archive.rar");
    let output = Command::new(rar)
        .current_dir(&temp.0)
        .args(["a", "-idq", "archive.rar", "a.txt", "z.txt"])
        .output()
        .unwrap();
    assert!(output.status.success());

    let extracted = extract(&document(path, "archive")).unwrap();

    assert_eq!(extracted.text, "contenuto archivio rar:\na.txt\nz.txt");
    assert!(extracted.warnings.is_empty());
}

#[cfg(unix)]
#[test]
fn legacy_word_extraction_uses_private_temp_and_always_cleans_it() {
    use std::os::unix::fs::PermissionsExt;

    let temp = Temp::new();
    let source = temp.0.join("legacy.final.doc");
    let marker = temp.0.join("workspace-path");
    let mode = temp.0.join("workspace-mode");
    let program = temp.0.join("fake-libreoffice");
    std::fs::write(&source, b"synthetic legacy office").unwrap();
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = \"--outdir\" ]; then shift; output=\"$1\"; fi; shift; done\nprintf '%s' \"$output\" > '{}'\nstat -c '%a' \"$output\" > '{}'\nprintf 'legacy office text' > \"$output/legacy.final.txt\"\n",
            marker.display(),
            mode.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let extracted = extract_legacy_word_with_program(&document(source, "office"), &program);

    assert_eq!(extracted.text, "legacy office text");
    assert!(extracted.warnings.is_empty());
    assert_eq!(std::fs::read_to_string(mode).unwrap(), "700\n");
    assert!(!PathBuf::from(std::fs::read_to_string(marker).unwrap()).exists());
}

#[test]
fn captured_external_commands_are_killed_at_the_timeout() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 5 & wait"]);
    let started = std::time::Instant::now();

    let output = run_captured(&mut command, std::time::Duration::from_millis(50));

    assert!(matches!(
        output,
        Err(CapturedCommandFailure::Process(ProcessFailure::Timeout))
    ));
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
}
