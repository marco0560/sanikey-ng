//! Fixture sintetiche per assemblaggio e validazione dell'immagine USB.

use super::{
    assemble_usb_image, collect_files, escape_html, frontend_hrefs, normalize_relative, overlaps,
    percent_decode, quoted_attribute_values, safe_relative_path, validate_usb_image,
};
use crate::build::{BuildOptions, build_patient};
use crate::config::AccountsProfile;
use crate::logging::{Component, Level, Session};
use crate::operation::{CancellationToken, OperationLocale, OperationMessageId, OperationOutcome};
use crate::usb_copy::mirror_validated_usb_image;
#[cfg(target_os = "linux")]
use crate::usb_copy::mirror_validated_usb_image_on_linux_volume;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

#[test]
fn usb_image_filesystem_error_localizes_context_and_keeps_raw_detail() {
    let path = Path::new("/synthetic/image");
    let error = super::filesystem_error(
        "manifest USB non leggibile",
        path,
        std::io::Error::other("synthetic I/O failure"),
    );

    assert_eq!(
        error.message(),
        "manifest USB non leggibile /synthetic/image: synthetic I/O failure"
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some("manifest USB illisible /synthetic/image : synthetic I/O failure")
    );
    assert_eq!(
        error.localized_message_id().map(OperationMessageId::as_str),
        Some("usb.image.fs.manifest_unreadable")
    );
}

#[test]
fn usb_image_error_arguments_are_opaque_even_when_they_match_message_ids() {
    let path_value = "usb.image.path_unsafe";
    let error = super::configuration_error_localized(
        format!("percorso USB non relativo: {path_value}"),
        "usb.image.path_not_relative",
        "percorso USB non relativo: {value}",
        "chemin USB non relatif : {value}",
        &[("value", path_value.to_owned())],
    );

    assert_eq!(
        error.message(),
        "percorso USB non relativo: usb.image.path_unsafe"
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some("chemin USB non relatif : usb.image.path_unsafe")
    );
}

#[test]
fn all_usb_image_filesystem_contexts_have_localized_descriptors() {
    let contexts = [
        "impossibile creare la directory padre",
        "impossibile creare lo staging USB",
        "impossibile finalizzare l'immagine USB",
        "impossibile creare l'archivio USB della persona",
        "impossibile scrivere il manifest USB",
        "directory immagine USB non leggibile",
        "manifest USB non leggibile",
        "metadati file USB non leggibili",
        "manifest viewer DICOM non leggibile",
        "directory frontend non creabile",
        "impossibile scrivere usb-info.js",
        "directory asset USB non creabile",
        "impossibile scrivere il logo USB",
        "impossibile scrivere l'indice USB",
        "frontend USB non leggibile",
        "dati frontend non leggibili",
        "directory persona USB non risolvibile",
        "indice USB non leggibile",
        "directory export non creabile",
        "directory build non leggibile",
        "elemento build non leggibile",
        "tipo elemento build non leggibile",
        "copia artefatto USB fallita",
        "directory export non leggibile",
        "elemento export non leggibile",
        "tipo file export non leggibile",
        "file USB non leggibile",
        "lettura file USB fallita",
    ];

    for context in contexts {
        let error = super::filesystem_error(
            context,
            Path::new("/synthetic/path"),
            std::io::Error::other("synthetic failure"),
        );
        assert!(
            error.localized_message_id().is_some(),
            "filesystem context lacks descriptor: {context}"
        );
        assert!(error.localized_message(OperationLocale::FRENCH).is_some());
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some(error.message())
        );
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated USB image filesystem error");
            assert!(
                rendered.contains("/synthetic/path"),
                "{context} {locale:?}: {rendered}"
            );
            assert!(rendered.ends_with("synthetic failure"), "{rendered}");
            assert!(!rendered.contains("{path}"), "{rendered}");
            assert!(!rendered.contains(context), "{rendered}");
        }
    }
}

struct TestDirectory(PathBuf);

/// Gestisce la root temporanea usata dalle fixture USB.
impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sanikey-ng-usb-image-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Rimuove file e directory temporanei creati dal test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn profile(directory: &TestDirectory) -> AccountsProfile {
    let mut people = String::new();
    for (id, name) in [("patient-a", "Persona A & B"), ("patient-b", "Persona B")] {
        let source = directory.path().join("patients").join(id).join("documents");
        let metadata = directory.path().join("patients").join(id).join("metadata");
        let local_build = directory.path().join("generated").join(id);
        fs::create_dir_all(&source).expect("documenti sintetici");
        fs::create_dir_all(&metadata).expect("metadati sintetici");
        fs::write(
            source.join("report.txt"),
            format!("Contenuto sintetico {id}"),
        )
        .expect("documento sintetico");
        people.push_str(&format!(
            "[[person]]\nid = \"{id}\"\ndisplay_name = \"{name}\"\nsource_documents = \"{}\"\nmetadata_directory = \"{}\"\nlocal_build = \"{}\"\nusb_uuid = \"1A2B-3C4D\"\nenabled = true\n",
            source.display(), metadata.display(), local_build.display()
        ));
    }
    let config_directory = directory.path().join("config");
    fs::create_dir_all(&config_directory).expect("directory config sintetica");
    let profile_path = config_directory.join("accounts.toml");
    fs::write(
        profile_path,
        format!("[global]\nconfig_version = 1\n{people}"),
    )
    .expect("profilo TOML sintetico");
    AccountsProfile::import(config_directory.join("accounts.toml"))
        .expect("profilo sintetico valido")
}

fn build_people(profile: &AccountsProfile) -> Vec<crate::build::PatientBuildResult> {
    profile
        .accounts()
        .enabled_people()
        .map(|person| build_patient(person, BuildOptions::default()).expect("build sintetica"))
        .collect()
}

#[test]
fn usb_image_trace_redacts_secrets_in_config_and_build_identifiers() {
    use crate::build::{BuildCounts, PatientBuildResult};
    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let mut config = profile.accounts().clone();
    config.people[0].id = "api_key=SYNTHETIC-CONFIG-ID-SECRET".to_owned();
    let build = PatientBuildResult {
        patient_id: "password=SYNTHETIC-BUILD-ID-SECRET".to_owned(),
        build_root: directory.path().join("build"),
        counts: BuildCounts::default(),
        duplicates: 0,
        warnings: 0,
        warning_messages: vec![],
        database: directory.path().join("db"),
        manifest: directory.path().join("manifest"),
        checksums: directory.path().join("checksums"),
        report: directory.path().join("report"),
    };
    let (session, path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione sintetica");
    let result =
        session.scoped(|| assemble_usb_image(&config, &[build], directory.path().join("out")));
    assert!(result.is_err());
    session.finish(Component::Core).expect("fine sessione");
    let log = fs::read_to_string(path).expect("log sintetico");
    assert!(!log.contains("SYNTHETIC-CONFIG-ID-SECRET"));
    assert!(!log.contains("SYNTHETIC-BUILD-ID-SECRET"));
    assert!(log.contains("secret_omitted"));
    assert!(log.contains("patient-b"));
    let document = crate::metadata::DocumentRecord {
        document_id: "password=SYNTHETIC-DOCUMENT-ID-SECRET".into(),
        patient_id: "patient-b".into(),
        path: directory.path().join("document"),
        title: "Titolo ordinario".into(),
        category: "laboratorio".into(),
        kind: "text".into(),
        sha256: "hash sintetico".into(),
        date: None,
        series: None,
        tags: vec![],
        origin: "source".into(),
        container_id: None,
        internal_path: None,
    };
    let encoded = super::trace_documents_paths(&[document])
        .to_json()
        .to_string();
    assert!(!encoded.contains("SYNTHETIC-DOCUMENT-ID-SECRET"));
    assert!(encoded.contains("secret_omitted"));
}

fn traced_path(path: &Path) -> Value {
    if let Some(text) = path.to_str() {
        return json!({
            "kind": "data",
            "value": {"encoding": "utf8", "value": text},
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        json!({
            "kind": "data",
            "value": {
                "encoding": "unix_bytes",
                "value": path.as_os_str().as_bytes(),
            },
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        json!({
            "kind": "data",
            "value": {
                "encoding": "windows_utf16",
                "value": path.as_os_str().encode_wide().collect::<Vec<_>>(),
            },
        })
    }
}

fn traced_debug<T: std::fmt::Debug + ?Sized>(value: &T) -> Value {
    json!({
        "kind": "data",
        "value": {
            "format": "rust_debug",
            "value": crate::logging::redact_secret_assignments(&format!("{value:#?}")),
        },
    })
}

fn traced_argument(name: &str, content: Value) -> Value {
    json!({"name": name, "content": content})
}

fn traced_exit(debug_value: &str, native_paths: Value) -> Value {
    json!({
        "kind": "data",
        "value": {
            "format": "rust_debug",
            "value": crate::logging::redact_secret_assignments(debug_value),
            "native_paths": native_paths,
        },
    })
}

fn traced_classified_exit(debug_value: &str, native_paths: Value) -> Value {
    json!({
        "kind": "data",
        "value": {
            "value": {
                "format": "rust_debug",
                "value": crate::logging::redact_secret_assignments(debug_value),
            },
            "native_paths": native_paths,
        },
    })
}

fn assert_usb_image_trace(records: &[Value], function: &str, arguments: Value, result: Value) {
    assert_usb_image_traces(records, function, vec![(arguments, result)]);
}

fn assert_usb_image_traces(records: &[Value], function: &str, mut expected: Vec<(Value, Value)>) {
    let entries: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(entries.len(), expected.len(), "entrate di {function}");
    let mut unmatched = entries;
    for (arguments, result) in expected.drain(..) {
        let entry_index = unmatched
            .iter()
            .position(|entry| entry["arguments"] == arguments)
            .unwrap_or_else(|| panic!("argomenti attesi assenti per {function}: {arguments}"));
        let entry = unmatched.remove(entry_index);
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .collect();
        assert_eq!(exits.len(), 1, "una sola uscita per {function}#{call_id}");
        assert_eq!(exits[0]["outcome"], "returned");
        assert_eq!(exits[0]["result"], result, "risultato di {function}");
        assert!(
            exits[0]["duration_ms"].as_u64().is_some(),
            "durata mancante per {function}#{call_id}"
        );
    }
    assert!(unmatched.is_empty());
}

#[test]
fn synthetic_usb_image_helpers_trace_all_arguments_results_and_durations() {
    let directory = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");

    let percent_input = "patients/patient-a/report%20one.pdf";
    let percent_result = "patients/patient-a/report one.pdf".to_owned();
    let relative_input = "patients/patient-a/report.txt";
    let relative_path = PathBuf::from(relative_input);
    let normalized_input = PathBuf::from("patients/patient-a/./report.txt");
    let normalized_result = "patients/patient-a/report.txt".to_owned();
    let overlap_left = directory.path().join("patients/patient-a");
    let overlap_right = directory.path().join("patients");
    let secret_html = "api_key = synthetic-usb-image-secret";
    let html_output = secret_html.to_owned();
    let attribute_html = "<a href=\"index.html\"><img href=\"viewer.html\">";
    let attribute_prefix = "href=\"";
    let frontend_input = json!({
        "href": "index.html",
        "nested": [{"viewer_href": "viewer.html"}],
    });
    let direct_href = frontend_input["href"].clone();
    let nested_value = frontend_input["nested"].clone();
    let nested_object = nested_value[0].clone();
    let nested_href = nested_object["viewer_href"].clone();
    let files_root = directory.path().join("manifest-files");
    fs::create_dir_all(files_root.join("nested")).expect("directory sintetica");
    fs::write(files_root.join("top.txt"), "contenuto A").expect("file sintetico A");
    fs::write(files_root.join("nested/leaf.txt"), "contenuto B").expect("file sintetico B");
    let expected_files = vec![
        files_root.join("nested/leaf.txt"),
        files_root.join("top.txt"),
    ];

    let results = session.scoped(|| {
        (
            percent_decode(percent_input).expect("percent decode valido"),
            safe_relative_path(relative_input).expect("percorso relativo valido"),
            normalize_relative(&normalized_input),
            overlaps(&overlap_left, &overlap_right),
            escape_html(secret_html),
            quoted_attribute_values(attribute_html, attribute_prefix),
            frontend_hrefs(&frontend_input),
            collect_files(&files_root).expect("raccolta file sintetici"),
        )
    });
    assert_eq!(results.0, percent_result);
    assert_eq!(results.1, relative_path);
    assert_eq!(results.2, normalized_result);
    assert!(results.3);
    assert_eq!(results.4, html_output);
    assert_eq!(results.5, ["index.html", "viewer.html"]);
    assert_eq!(results.6, ["index.html", "viewer.html"]);
    assert_eq!(results.7, expected_files);
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log sintetico leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let no_paths = json!({"kind": "data", "value": []});
    assert_usb_image_trace(
        &records,
        "usb_image::percent_decode",
        json!([traced_argument("value", traced_debug(&percent_input))]),
        traced_classified_exit(&format!("{:#?}", percent_result.clone()), no_paths.clone()),
    );

    assert_usb_image_trace(
        &records,
        "usb_image::safe_relative_path",
        json!([
            traced_argument("value", traced_debug(&relative_input)),
            traced_argument("input_native_path", traced_path(Path::new(relative_input)),),
        ]),
        traced_classified_exit(
            &format!("{relative_path:#?}"),
            json!({
                "kind": "data",
                "value": {
                    "state": "complete",
                    "path": traced_path(&relative_path),
                },
            }),
        ),
    );
    assert_usb_image_trace(
        &records,
        "usb_image::normalize_relative",
        json!([traced_argument("path", traced_path(&normalized_input),)]),
        traced_exit(&format!("{normalized_result:#?}"), no_paths.clone()),
    );
    assert_usb_image_trace(
        &records,
        "usb_image::overlaps",
        json!([
            traced_argument("left", traced_path(&overlap_left)),
            traced_argument("right", traced_path(&overlap_right)),
        ]),
        traced_exit(&format!("{:#?}", true), no_paths.clone()),
    );

    assert_usb_image_trace(
        &records,
        "usb_image::escape_html",
        json!([traced_argument("value", traced_debug(&secret_html))]),
        traced_exit("\"api_key = [secret_omitted]\"", no_paths.clone()),
    );
    assert_usb_image_trace(
        &records,
        "usb_image::quoted_attribute_values",
        json!([
            traced_argument("html", traced_debug(&attribute_html)),
            traced_argument("prefix", traced_debug(&attribute_prefix)),
        ]),
        traced_debug(&results.5),
    );
    assert_usb_image_traces(
        &records,
        "usb_image::frontend_hrefs",
        vec![
            (
                json!([traced_argument("value", traced_debug(&frontend_input))]),
                traced_debug(&results.6),
            ),
            (
                json!([traced_argument("value", traced_debug(&direct_href))]),
                traced_debug(&Vec::<&str>::new()),
            ),
            (
                json!([traced_argument("value", traced_debug(&nested_value))]),
                traced_debug(&vec!["viewer.html"]),
            ),
            (
                json!([traced_argument("value", traced_debug(&nested_object))]),
                traced_debug(&vec!["viewer.html"]),
            ),
            (
                json!([traced_argument("value", traced_debug(&nested_href))]),
                traced_debug(&Vec::<&str>::new()),
            ),
        ],
    );

    let file_paths = json!({
        "kind": "data",
        "value": {
            "state": "complete",
            "paths": {
                "kind": "data",
                "value": expected_files
                    .iter()
                    .enumerate()
                    .map(|(index, path)| json!({"index": index, "path": traced_path(path)}))
                    .collect::<Vec<_>>(),
            },
        },
    });
    assert_usb_image_trace(
        &records,
        "usb_image::collect_files",
        json!([traced_argument("root", traced_path(&files_root))]),
        traced_classified_exit(&format!("{expected_files:#?}"), file_paths),
    );

    let serialized = serde_json::to_string(&records).expect("serializzazione log");
    assert!(serialized.contains("secret_omitted"));
    assert!(!serialized.contains("synthetic-usb-image-secret"));
}

#[test]
fn assembles_and_validates_a_multi_person_usb_image() {
    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let builds = build_people(&profile);
    let target = directory.path().join("exports/usb-image");

    let result = assemble_usb_image(profile.accounts(), &builds, &target)
        .expect("immagine multi-persona assemblata");

    assert_eq!(result.patients, 2);
    assert!(result.files > 5);
    assert!(result.bytes > 0);
    assert!(result.manifest.is_file());
    assert!(
        target
            .join("patients/patient-a/medical_archive.db")
            .is_file()
    );
    assert!(
        target
            .join("patients/patient-b/medical_archive.db")
            .is_file()
    );
    assert!(
        target
            .join("patients/patient-a/documents/report.txt")
            .is_file()
    );
    let index = fs::read_to_string(target.join("index.html")).expect("indice USB");
    assert!(index.contains("Persona A &amp; B"));
    assert!(index.contains("href=\"https://github.com/marco0560/sanikey-ng\""));
    assert!(index.contains("<title>SaniKey-ng</title>"));
    validate_usb_image(&target).expect("immagine USB valida");

    let unlisted = target.join("patients/patient-a/unlisted.txt");
    fs::write(&unlisted, "contenuto aggiunto senza checksum").expect("file extra sintetico");
    assert!(validate_usb_image(&target).is_err());
    fs::remove_file(unlisted).expect("rimozione file extra sintetico");

    let physical_volume = directory.path().join("synthetic-usb");
    fs::create_dir(&physical_volume).expect("target sintetico esistente");
    let copy = mirror_validated_usb_image(&target, &physical_volume, &CancellationToken::default());
    assert!(matches!(copy.outcome, OperationOutcome::Succeeded(_)));
    validate_usb_image(&physical_volume).expect("copia USB multi-persona valida");

    #[cfg(target_os = "linux")]
    {
        let linux_volume = directory.path().join("synthetic-linux-volume");
        fs::create_dir(&linux_volume).expect("volume Linux sintetico");
        let copy = mirror_validated_usb_image_on_linux_volume(
            profile.accounts(),
            &target,
            &linux_volume,
            &CancellationToken::default(),
        );
        assert!(matches!(copy.outcome, OperationOutcome::Succeeded(_)));
        validate_usb_image(linux_volume.join("SaniKey"))
            .expect("immagine validata nella directory SaniKey del volume");
    }

    fs::write(
        target.join("patients/patient-b/documents/report.txt"),
        "modifica sintetica",
    )
    .expect("alterazione sintetica");
    assert!(validate_usb_image(&target).is_err());
}

#[test]
fn live_progress_reaches_completion_only_after_image_validation_and_publish() {
    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let builds = build_people(&profile);
    let target = directory.path().join("exports/progress-image");
    let progress = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = progress.clone();
    super::assemble_usb_image_with_progress(profile.accounts(), &builds, &target, move |item| {
        captured.lock().unwrap().push(item)
    })
    .expect("immagine assemblata");
    assert!(target.is_dir());
    let progress = progress.lock().unwrap();
    assert!(
        progress
            .iter()
            .any(|item| item.completed > 0 && item.completed < item.total.unwrap())
    );
    assert_eq!(
        progress.last().unwrap().completed,
        progress.last().unwrap().total.unwrap()
    );
    assert_eq!(
        progress.last().unwrap().phase,
        crate::operation::OperationPhase::Finalizing
    );
}

#[test]
fn live_copy_progress_reaches_completion_only_after_target_validation() {
    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let builds = build_people(&profile);
    let source = directory.path().join("exports/progress-source");
    assemble_usb_image(profile.accounts(), &builds, &source).expect("immagine sorgente sintetica");
    let target = directory.path().join("exports/progress-target");
    let progress = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = progress.clone();
    let run = super::super::usb_copy::mirror_validated_usb_image_with_progress(
        &source,
        &target,
        &crate::operation::CancellationToken::default(),
        move |item| captured.lock().unwrap().push(item),
    );
    assert!(matches!(
        run.outcome,
        crate::operation::OperationOutcome::Succeeded(_)
    ));
    assert!(validate_usb_image(&target).is_ok());
    let progress = progress.lock().unwrap();
    assert_eq!(
        progress.last().unwrap().completed,
        progress.last().unwrap().total.unwrap()
    );
    assert_eq!(
        progress.last().unwrap().phase,
        crate::operation::OperationPhase::Finalizing
    );
}

#[test]
fn rejects_existing_targets_and_builds_missing_an_enabled_person() {
    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let builds = build_people(&profile);
    let existing = directory.path().join("existing-image");
    fs::create_dir(&existing).expect("target esistente");
    assert!(assemble_usb_image(profile.accounts(), &builds, &existing).is_err());
    assert!(
        assemble_usb_image(
            profile.accounts(),
            &builds[..1],
            directory.path().join("missing-build")
        )
        .is_err()
    );
    assert!(
        assemble_usb_image(
            profile.accounts(),
            &[builds[0].clone(), builds[0].clone()],
            directory.path().join("duplicate-builds")
        )
        .is_err()
    );
}

#[test]
fn usb_image_trace_records_full_native_paths_only_at_trace_level() {
    use crate::logging::{Component, Level, Session};

    for level in [Level::Events, Level::Trace] {
        let directory = TestDirectory::new();
        let profile = profile(&directory);
        let builds = build_people(&profile);
        let target = directory.path().join("exports/traced-image");
        let (session, log_path) = Session::create_in_directory_with_level(
            &directory.path().join("logs"),
            Component::Core,
            level,
        )
        .expect("sessione sintetica");

        let result = session.scoped(|| {
            let image = assemble_usb_image(profile.accounts(), &builds, &target)?;
            validate_usb_image(&target)?;
            fs::write(&image.manifest, b"{").expect("manifest sintetico alterato");
            assert!(validate_usb_image(&target).is_err());
            Ok::<_, crate::operation::OperationError>(image)
        });
        assert!(result.is_ok());
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
        if level == Level::Trace {
            assert!(log.contains("usb_image::assemble_usb_image"));
            assert!(log.contains("usb_image::assemble_staging"));
            assert!(log.contains("usb_image::copy_source_documents_inventory"));
            assert!(log.contains("usb_image::validate_usb_image"));
            assert!(log.contains("native_paths"));
            assert!(log.contains("patients/patient-a"));
            assert!(log.contains("\"state\":\"error\""));
            assert!(log.contains("\"code\":\"configuration\""));
        } else {
            assert!(!log.contains("usb_image::"));
            assert!(!log.contains("patient-a"));
        }
    }
}

#[cfg(unix)]
#[test]
fn usb_image_path_projections_preserve_non_unicode_nested_paths() {
    use std::os::unix::ffi::OsStringExt;

    use super::{UsbImageResult, trace_config_paths, trace_usb_result_paths};

    let directory = TestDirectory::new();
    let profile = profile(&directory);
    let mut config = profile.accounts().clone();
    config.path = PathBuf::from(std::ffi::OsString::from_vec(b"accounts-\xff.toml".to_vec()));
    config.people[0].ui.background_image = Some(PathBuf::from(std::ffi::OsString::from_vec(
        b"image-\xfe.png".to_vec(),
    )));
    let config_paths = trace_config_paths(&config).to_json();
    assert_eq!(
        config_paths["value"]["config_path"]["value"]["encoding"],
        "unix_bytes"
    );
    assert!(
        config_paths["value"]["config_path"]["value"]["value"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(0xff))
    );
    let nested = config_paths["value"]["people"][0]["paths"]["value"]
        .as_array()
        .unwrap();
    assert_eq!(nested[3]["path"]["value"]["encoding"], "unix_bytes");

    let image = Ok(UsbImageResult {
        root: PathBuf::from(std::ffi::OsString::from_vec(b"image-\xfd".to_vec())),
        manifest: PathBuf::from(std::ffi::OsString::from_vec(b"manifest-\xfc.json".to_vec())),
        patients: 1,
        files: 2,
        bytes: 3,
    });
    let image_paths = trace_usb_result_paths(&image).to_json();
    assert_eq!(
        image_paths["value"][0]["path"]["value"]["encoding"],
        "unix_bytes"
    );
}

#[test]
fn usb_image_error_trace_redacts_secret_like_debug_text_without_changing_error() {
    let directory = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let message = "api_key = synthetic-usb-secret";
    let error = session.scoped(|| super::configuration_error(message));
    assert_eq!(error.message(), message);
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("synthetic-usb-secret"));
}

#[test]
fn usb_image_trace_uses_classified_operation_error_projection() {
    use super::trace_usb_result;
    use crate::logging::{Component, Level, Session, TraceValue, trace_current};
    use crate::operation::{ErrorCode, OperationError};
    use serde_json::json;

    let secret = "synthetic-usb-credential";
    let directory = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let error = OperationError::new_secret(ErrorCode::Usb, secret);
    assert_eq!(error.message(), secret);
    let result: Result<(), OperationError> = Err(error);
    let mixed_error = OperationError::new_with_trace_projection(
        ErrorCode::Usb,
        secret,
        TraceValue::Data(json!({
            "safe_detail": "dettaglio ordinario sintetico",
            "credential": TraceValue::Secret.to_json(),
        })),
    );
    let mixed_result: Result<(), OperationError> = Err(mixed_error);
    session.scoped(|| {
        let trace = trace_current(Component::Core, "usb_image::synthetic_error", Vec::new)
            .expect("span trace sintetica");
        trace
            .finish(TraceValue::Data(
                json!({"value": trace_usb_result(&result).to_json()}),
            ))
            .expect("chiusura span sintetica");
        let trace = trace_current(
            Component::Core,
            "usb_image::synthetic_mixed_error",
            Vec::new,
        )
        .expect("span trace sintetica con proiezione mista");
        trace
            .finish(TraceValue::Data(json!({
                "value": trace_usb_result(&mixed_result).to_json(),
            })))
            .expect("chiusura span sintetica con proiezione mista");
    });
    drop(session);

    let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
    assert!(log.contains("secret_omitted"));
    assert!(log.contains("\"code\":\"usb\""));
    assert!(log.contains("dettaglio ordinario sintetico"));
    assert!(!log.contains(secret));
}

#[test]
fn usb_image_projection_helpers_trace_correlated_classified_values() {
    use super::trace_config_paths;
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let mut config = profile(&directory).accounts().clone();
    config.people[0].id = "api_key = synthetic-helper-secret".to_owned();
    let (session, log_path) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione helper sintetica");
    let projected = session.scoped(|| trace_config_paths(&config));
    assert!(projected.to_json().to_string().contains("patient-b"));
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log helper leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let config_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "usb_image::trace_config_paths"
        })
        .expect("ingresso proiezione configurazione");
    let parent_id = config_entry["call_id"]
        .as_u64()
        .expect("call id configurazione");
    let nested_people: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "usb_image::trace_person_paths"
                && record["parent_call_id"].as_u64() == Some(parent_id)
        })
        .collect();
    assert_eq!(nested_people.len(), config.people.len());
    for entry in nested_people {
        let call_id = entry["call_id"].as_u64().expect("call id persona");
        assert!(records.iter().any(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_image::trace_person_paths"
                && record["call_id"].as_u64() == Some(call_id)
                && record["result"]["kind"] == "data"
        }));
    }
    let serialized = serde_json::to_string(&records).expect("serializzazione trace");
    assert!(serialized.contains("secret_omitted"));
    assert!(!serialized.contains("synthetic-helper-secret"));
}

#[test]
fn usb_image_generic_debug_projection_runs_once_without_trace() {
    use super::trace_debug;
    use crate::logging::{Component, Level, Session};
    use std::fmt;

    struct CountedDebug<'a>(&'a AtomicUsize);

    /// Conta le valutazioni della rappresentazione usata dalla fixture.
    impl fmt::Debug for CountedDebug<'_> {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.0.fetch_add(1, Ordering::Relaxed);
            formatter.write_str("synthetic")
        }
    }

    let directory = TestDirectory::new();
    let (session, _) = Session::create_in_directory_with_level(
        &directory.path().join("logs"),
        Component::Core,
        Level::Events,
    )
    .expect("sessione non-trace sintetica");
    let calls = AtomicUsize::new(0);
    let value = CountedDebug(&calls);
    let projected = session.scoped(|| trace_debug(&value));
    assert_eq!(projected.to_json()["value"]["value"], "synthetic");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn usb_image_validation_translations_preserve_ids_and_opaque_arguments() {
    let cases = [
        (
            "usb.image.destination_must_be_absolute",
            "la destinazione USB deve essere assoluta",
            "la destination USB doit être absolue",
        ),
        (
            "usb.image.destination_already_exists",
            "la destinazione dell'immagine esiste già: {path}",
            "la destination de l’image existe déjà : {path}",
        ),
        (
            "usb.image.no_enabled_people",
            "nessuna persona abilitata per l'export USB",
            "aucune personne activée pour l’export USB",
        ),
        (
            "usb.image.duplicate_person_build",
            "build duplicata per la persona {person}",
            "build en double pour la personne {person}",
        ),
        (
            "usb.image.person_build_missing",
            "build mancante per la persona {id}",
            "build manquant pour la personne {id}",
        ),
        (
            "usb.image.destination_overlaps_input",
            "destinazione USB sovrapposta agli input: {path}",
            "la destination USB chevauche les entrées : {path}",
        ),
        (
            "usb.image.destination_parent_missing",
            "destinazione senza directory padre: {path}",
            "la destination n’a pas de répertoire parent : {path}",
        ),
        (
            "usb.image.destination_name_missing",
            "nome destinazione USB mancante",
            "nom de destination USB manquant",
        ),
        (
            "usb.image.staging_already_exists",
            "directory di staging già esistente: {path}",
            "le répertoire de préparation existe déjà : {path}",
        ),
        (
            "usb.image.root_must_be_real_directory",
            "la radice dell'immagine USB deve essere una directory reale",
            "la racine de l’image USB doit être un vrai répertoire",
        ),
        (
            "usb.image.manifest_json_invalid",
            "manifest USB JSON invalido: {detail}",
            "JSON du manifest USB invalide : {detail}",
        ),
        (
            "usb.image.manifest_or_index_invalid",
            "manifest USB o indice principale non valido",
            "manifest USB ou index principal invalide",
        ),
        (
            "usb.image.manifest_people_missing",
            "elenco persone mancante nel manifest USB",
            "liste des personnes absente du manifest USB",
        ),
        (
            "usb.image.manifest_person_id_missing",
            "id persona mancante nel manifest USB",
            "identifiant de personne absent du manifest USB",
        ),
        (
            "usb.image.manifest_person_id_invalid",
            "id persona duplicato o non sicuro nel manifest USB",
            "identifiant de personne dupliqué ou non sûr dans le manifest USB",
        ),
        (
            "usb.image.manifest_checksums_missing",
            "tabella checksum mancante nel manifest USB",
            "table des sommes de contrôle absente du manifest USB",
        ),
        (
            "usb.image.file_outside_root",
            "file USB fuori radice: {detail}",
            "fichier USB hors de la racine : {detail}",
        ),
        (
            "usb.image.manifest_file_list_mismatch",
            "elenco file USB non corrispondente agli checksum del manifest",
            "la liste des fichiers USB ne correspond pas aux sommes de contrôle du manifest",
        ),
        (
            "usb.image.checksum_missing_or_different",
            "checksum USB mancante o diverso: {path_text}",
            "somme de contrôle USB absente ou différente : {path_text}",
        ),
        (
            "usb.image.file_outside_root",
            "file USB fuori dalla radice: {detail}",
            "fichier USB hors de la racine : {detail}",
        ),
        (
            "usb.image.manifest_serialization_failed",
            "serializzazione manifest USB: {detail}",
            "échec de la sérialisation du manifest USB : {detail}",
        ),
        (
            "usb.image.document_outside_configured_source",
            "documento fuori dalla sorgente configurata: {detail}",
            "document hors de la source configurée : {detail}",
        ),
        (
            "usb.image.document_path_unsafe",
            "percorso documento non sicuro nell'export USB",
            "chemin de document non sûr dans l’export USB",
        ),
        (
            "usb.image.dicom_viewer_manifest_invalid",
            "manifest viewer DICOM invalido: {detail}",
            "manifest du visualiseur DICOM invalide : {detail}",
        ),
        (
            "usb.image.usb_info_serialization_failed",
            "serializzazione info USB: {detail}",
            "échec de la sérialisation des informations USB : {detail}",
        ),
        (
            "usb.image.usb_info_directory_missing",
            "directory usb-info mancante",
            "répertoire usb-info manquant",
        ),
        (
            "usb.image.required_artifact_missing",
            "artefatto USB mancante: {path}",
            "artefact USB manquant : {path}",
        ),
        (
            "usb.image.frontend_index_invalid",
            "indice frontend invalido: {path}",
            "index du frontend invalide : {path}",
        ),
        (
            "usb.image.frontend_data_format_invalid",
            "formato data.js frontend non valido",
            "format du fichier data.js du frontend invalide",
        ),
        (
            "usb.image.frontend_json_invalid",
            "JSON frontend USB invalido: {detail}",
            "JSON du frontend USB invalide : {detail}",
        ),
        (
            "usb.image.frontend_therapies_invalid",
            "elenco terapie frontend USB non valido",
            "liste des traitements du frontend USB invalide",
        ),
        (
            "usb.image.frontend_local_link_missing",
            "link locale {key} mancante",
            "lien local {key} manquant",
        ),
        (
            "usb.image.link_absolute_or_external",
            "link USB assoluto o esterno: {href}",
            "lien USB absolu ou externe : {href}",
        ),
        (
            "usb.image.link_not_relative",
            "link USB non relativo: {href}",
            "lien USB non relatif : {href}",
        ),
        (
            "usb.image.link_missing_or_outside_root",
            "link USB mancante o fuori radice: {href}",
            "lien USB manquant ou hors de la racine : {href}",
        ),
        (
            "usb.image.percent_encoding_incomplete",
            "encoding percent incompleto nel link USB",
            "séquence d’encodage pour cent incomplète dans le lien USB",
        ),
        (
            "usb.image.percent_encoding_invalid",
            "encoding percent invalido nel link USB",
            "encodage pour cent invalide dans le lien USB",
        ),
        (
            "usb.image.export_symlink_rejected",
            "link simbolico non ammesso nell'export USB: {path}",
            "lien symbolique interdit dans l’export USB : {path}",
        ),
        (
            "usb.image.export_file_parent_missing",
            "file export senza directory padre",
            "fichier d’export sans répertoire parent",
        ),
        (
            "usb.image.image_symlink_rejected",
            "link simbolico non ammesso nell'immagine USB: {path_text}",
            "lien symbolique interdit dans l’image USB : {path_text}",
        ),
        (
            "usb.image.path_not_relative",
            "percorso USB non relativo: {value}",
            "chemin USB non relatif : {value}",
        ),
        (
            "usb.image.path_unsafe",
            "percorso USB non sicuro: {value}",
            "chemin USB non sûr : {value}",
        ),
        (
            "usb.image.link_path_invalid_utf8",
            "percorso UTF-8 invalido nel link USB",
            "chemin du lien USB en UTF-8 invalide",
        ),
    ];
    for (id, italian, french) in cases {
        let arguments: Vec<_> = italian
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .map(|name| (name, format!("synthetic-{name}-{{literal}}")))
            .collect();
        let error = super::configuration_error_localized(
            "raw synthetic USB image diagnostic",
            id,
            italian,
            french,
            &arguments,
        );
        assert_eq!(error.message(), "raw synthetic USB image diagnostic");
        assert_eq!(error.localized_message_id().map(|id| id.as_str()), Some(id));
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated USB image diagnostic");
            for (name, value) in &arguments {
                assert!(rendered.contains(value), "{id} {locale:?}: {rendered}");
                assert!(
                    !rendered.contains(&format!("{{{name}}}")),
                    "{id} {locale:?}: {rendered}"
                );
            }
        }
    }
}
