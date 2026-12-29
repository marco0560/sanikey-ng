//! Fixture sintetiche per il generatore del frontend offline.

#[test]
fn frontend_error_projection_keeps_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-FRONTEND-SECRET";
    let result: Result<(), OperationError> =
        Err(OperationError::new_secret(ErrorCode::Configuration, secret));
    let encoded = super::trace_operation_result(&result).to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

use super::{
    APP_JS, CHART_JS, CHART_LICENSE, CHART_NAVIGATION_JS, EXTENDED_CHART_TEMPLATE, INDEX_TEMPLATE,
    MATERIAL_WEB_CSS, MATERIAL_WEB_JS, PARAMETER_CHART_JS, SANIKEY_ICON, SANKEY_LOGO, STYLE_CSS,
    UI_HELPER_JS, build_frontend, copy_file, create_directory, escape_html, filesystem_error,
    frontend_result_trace, person_trace, render_template, trace_frontend_bytes,
    trace_operation_result, write_bytes, write_text,
};
use crate::config::{IngestionConfig, PersonConfig, SearchConfig, UiConfig};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

struct TestDirectory(PathBuf);

/// Gestisce le directory di output temporanee dei test frontend.
impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::var_os("SANIKEY_TEST_TEMP_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let path = root.join(format!(
            "sanikey-ng-frontend-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

/// Elimina le directory temporanee alla fine dei test.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path) -> PersonConfig {
    PersonConfig {
        id: "patient-a".to_owned(),
        display_name: "Paziente sintetico".to_owned(),
        source_documents: root.join("source"),
        metadata_directory: root.join("metadata"),
        local_build: root.join("build"),
        usb_uuid: "fixture-volume".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

fn traced<R>(directory: &TestDirectory, operation: impl FnOnce() -> R) -> (R, String, Vec<Value>) {
    use crate::logging::{Component, Level, Session};

    static NEXT_TRACE_ID: AtomicUsize = AtomicUsize::new(0);
    let log_directory = directory.path().join(format!(
        "logs-{}",
        NEXT_TRACE_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let (session, log_path) =
        Session::create_in_directory_with_level(&log_directory, Component::Core, Level::Trace)
            .expect("sessione Trace sintetica");
    let result = session.scoped(operation);
    session.finish(Component::Core).expect("chiusura Trace");
    let contents = fs::read_to_string(log_path).expect("log Trace sintetico");
    let entries = contents
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
        .collect();
    (result, contents, entries)
}

fn function_span<'a>(entries: &'a [Value], function: &str) -> (&'a Value, &'a Value) {
    let enters: Vec<_> = entries
        .iter()
        .filter(|entry| entry["type"] == "function_enter" && entry["function"] == function)
        .collect();
    assert_eq!(enters.len(), 1, "ingresso univoco di {function}");
    let enter = enters[0];
    let call_id = enter["call_id"]
        .as_u64()
        .expect("call_id numerico nell'ingresso");
    let exits: Vec<_> = entries
        .iter()
        .filter(|entry| {
            entry["type"] == "function_exit"
                && entry["function"] == function
                && entry["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "uscita correlata di {function}");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    (enter, exit)
}

fn assert_path_content(content: &Value, path: &Path) {
    assert_eq!(content["kind"], "data");
    assert_eq!(content["value"]["encoding"], "utf8");
    assert_eq!(
        content["value"]["value"],
        path.to_str().expect("percorso sintetico UTF-8")
    );
}

#[test]
fn frontend_generator_writes_offline_pages_assets_and_vendor_license() {
    let directory = TestDirectory::new();
    let mut person = person(directory.path());
    person.display_name = "<Paziente> & \"sintetico\"".to_owned();
    person.ui.subtitle = "Con <cura> & attenzione".to_owned();
    person.ui.default_tab = "timeline".to_owned();

    let result = build_frontend(&person).expect("frontend sintetico");

    assert!(result.index.is_file());
    assert!(result.extended_chart.is_file());
    assert!(result.script.is_file());
    assert!(result.stylesheet.is_file());
    assert!(result.helper.is_file());
    assert!(result.material_script.is_file());
    assert!(result.material_stylesheet.is_file());
    assert!(result.chart_script.is_file());
    assert!(result.chart_license.is_file());
    assert!(result.web_dir.join("parameter-chart.js").is_file());
    assert!(result.web_dir.join("usb-info.js").is_file());
    assert!(result.web_dir.join("assets/sanikey-icon.png").is_file());
    assert!(result.web_dir.join("assets/chart-navigation.js").is_file());
    assert!(
        result
            .web_dir
            .join("assets/sanikey-logo-horizontal-transparent.svg")
            .is_file()
    );

    let index = fs::read_to_string(&result.index).expect("index HTML");
    assert!(
        index.contains("<title>SaniKey-ng - &lt;Paziente&gt; &amp; &quot;sintetico&quot;</title>")
    );
    assert!(index.contains("<h1>&lt;Paziente&gt; &amp; &quot;sintetico&quot;</h1>"));
    assert!(index.contains("Con &lt;cura&gt; &amp; attenzione"));
    assert!(index.contains("data-default-section=\"timeline\""));
    assert!(index.contains("href=\"https://github.com/marco0560/sanikey-ng\""));
    let extended = fs::read_to_string(&result.extended_chart).expect("pagina grafici");
    for page in [&index, &extended] {
        assert!(page.find("chart.umd.min.js") < page.find("chart-navigation.js"));
        assert!(!page.contains("type=\"module\""));
    }

    let generated = [
        index,
        fs::read_to_string(&result.script).expect("JavaScript app"),
        fs::read_to_string(&result.helper).expect("JavaScript UI"),
        fs::read_to_string(&result.stylesheet).expect("CSS frontend"),
        fs::read_to_string(&result.material_script).expect("JavaScript Material"),
        fs::read_to_string(&result.material_stylesheet).expect("CSS Material"),
    ]
    .join("\n")
    .replace("https://github.com/marco0560/sanikey-ng", "");
    for forbidden in [
        "telemetry",
        "document.cookie",
        "localstorage",
        "sessionstorage",
        "indexeddb",
        "http://",
        "https://",
        "fetch(",
    ] {
        assert!(!generated.to_ascii_lowercase().contains(forbidden));
    }
    assert!(generated.contains("<script src=\"data.js\"></script>"));
    assert!(generated.contains("<script src=\"assets/chart.umd.min.js\"></script>"));
    assert!(
        fs::read_to_string(&result.chart_license)
            .expect("licenza Chart.js")
            .starts_with("The MIT License (MIT)")
    );
}

#[test]
fn frontend_generator_escapes_dynamic_values_without_reprocessing_them() {
    let directory = TestDirectory::new();
    let mut person = person(directory.path());
    person.display_name = "__SANIKEY_SUBTITLE__ <Ada>".to_owned();
    person.ui.subtitle = "__SANIKEY_DEFAULT_TAB__ & co".to_owned();

    let result = build_frontend(&person).expect("frontend sintetico");
    let index = fs::read_to_string(&result.index).expect("index HTML");

    assert!(index.contains("<h1>__SANIKEY_SUBTITLE__ &lt;Ada&gt;</h1>"));
    assert!(index.contains("<p>__SANIKEY_DEFAULT_TAB__ &amp; co</p>"));
    assert!(index.contains("data-default-section=\"documents\""));
    assert!(!index.contains("__SANIKEY_DISPLAY_NAME__"));
}

#[test]
fn frontend_generator_copies_background_and_serializes_usb_info() {
    let directory = TestDirectory::new();
    let background = directory.path().join("sfondo.PNG");
    fs::write(&background, b"fixture immagine sintetica").expect("immagine sintetica");
    let mut person = person(directory.path());
    person.ui.background_image = Some(background);
    person.usb_uuid = "uuid-\"sintetico\"".to_owned();

    let result = build_frontend(&person).expect("frontend sintetico");
    let copied = result.web_dir.join("assets/background.png");
    assert_eq!(
        fs::read(copied).expect("sfondo copiato"),
        b"fixture immagine sintetica"
    );

    let script = fs::read_to_string(result.web_dir.join("usb-info.js")).expect("usb-info");
    let payload: Value = serde_json::from_str(
        script
            .strip_prefix("window.SANIKEY_USB_INFO = ")
            .and_then(|value| value.strip_suffix(";\n"))
            .expect("assegnazione JavaScript"),
    )
    .expect("payload JSON valido");
    assert_eq!(payload["usb_uuid"], "uuid-\"sintetico\"");
    assert_eq!(payload["sanikey_version"], crate::version());
    assert!(payload["exported_at"].is_null());
}

#[test]
fn synthetic_trace_captures_frontend_inputs_outputs_and_native_paths_while_events_omit_them() {
    use crate::logging::{Component, Level, Session};

    let directory = TestDirectory::new();
    let background = directory.path().join("synthetic-background.bin");
    fs::write(&background, [0, 17, 255]).expect("sfondo sintetico");

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let logging = directory.path().join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logging, Component::Core, level)
                .expect("sessione sintetica");
        let mut config = person(directory.path());
        config.local_build = directory.path().join(format!("generated-{suffix}"));
        config.display_name = "Synthetic <private> & name".to_owned();
        config.ui.subtitle =
            "Synthetic private subtitle\npassword = synthetic-frontend-secret; dettaglio conservato"
                .to_owned();
        config.usb_uuid = "00000000-0000-4000-8000-000000000001".to_owned();
        config.search.dictionary = Some(directory.path().join("api_key=synthetic-person-secret"));
        config.ui.background_image = Some(background.clone());

        let result = session
            .scoped(|| {
                let projected_asset = config.local_build.join("synthetic-asset.txt");
                let bytes = b"private asset; api_key = synthetic-asset-secret";
                write_bytes(&projected_asset, bytes).expect("scrittura asset sintetico");
                assert_eq!(fs::read(&projected_asset).expect("asset scritto"), bytes);
                build_frontend(&config)
            })
            .expect("frontend sintetico");
        assert!(
            fs::read_to_string(&result.index)
                .expect("indice sintetico")
                .contains("synthetic-frontend-secret")
        );
        drop(session);

        let contents = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(contents.contains("frontend::build_frontend"));
            assert!(contents.contains("frontend::render_template"));
            assert!(contents.contains("frontend::escape_html"));
            assert!(contents.contains("frontend::write_text"));
            assert!(contents.contains("frontend::write_bytes"));
            assert!(contents.contains("frontend::copy_file"));
            assert!(contents.contains("Synthetic private subtitle"));
            assert!(contents.contains("secret_omitted"));
            assert!(!contents.contains("synthetic-frontend-secret"));
            assert!(contents.contains("00000000-0000-4000-8000-000000000001"));
            assert!(contents.contains("Synthetic <private> & name"));
            assert!(contents.contains("synthetic-background.bin"));
            assert!(contents.contains("destination_contents_after_copy"));
            assert!(!contents.contains("transferred_contents"));
            assert!(contents.contains("bytes_copied"));
            assert!(contents.contains("\"encoding\":\"bytes\""));
            assert!(contents.contains("\"value\":[0,17,255]"));
            assert!(contents.contains("\"bytes_copied\":3"));
            assert!(contents.contains("private asset"));
            assert!(contents.contains("secret_omitted"));
            assert!(!contents.contains("synthetic-asset-secret"));
            assert!(!contents.contains("synthetic-person-secret"));

            let entries: Vec<Value> = contents
                .lines()
                .map(|line| serde_json::from_str(line).expect("record Trace sintetico"))
                .collect();
            let build_entry = entries
                .iter()
                .find(|entry| {
                    entry["type"] == "function_enter"
                        && entry["function"] == "frontend::build_frontend"
                })
                .expect("ingresso build_frontend");
            let person_entry = entries
                .iter()
                .find(|entry| {
                    entry["type"] == "function_enter"
                        && entry["function"] == "frontend::person_trace"
                })
                .expect("ingresso person_trace");
            assert_eq!(
                person_entry["parent_call_id"],
                build_entry["parent_call_id"]
            );
            let result_entry = entries
                .iter()
                .find(|entry| {
                    entry["type"] == "function_enter"
                        && entry["function"] == "frontend::frontend_result_trace"
                })
                .expect("ingresso frontend_result_trace");
            assert_eq!(result_entry["parent_call_id"], build_entry["call_id"]);
            let bytes_entry = entries
                .iter()
                .find(|entry| {
                    entry["type"] == "function_enter"
                        && entry["function"] == "frontend::trace_frontend_bytes"
                })
                .expect("ingresso trace_frontend_bytes");
            let write_bytes_entry = entries
                .iter()
                .find(|entry| {
                    entry["type"] == "function_enter"
                        && entry["function"] == "frontend::write_bytes"
                })
                .expect("ingresso write_bytes");
            assert_eq!(
                bytes_entry["parent_call_id"],
                write_bytes_entry["parent_call_id"]
            );
            let arguments = build_entry["arguments"]
                .as_array()
                .expect("argomenti build");
            assert_eq!(arguments.len(), 1);
            assert_eq!(arguments[0]["name"], "person");
            let traced_person = &arguments[0]["content"]["value"];
            assert_eq!(
                traced_person["usb_uuid"],
                "00000000-0000-4000-8000-000000000001"
            );
            assert_eq!(
                traced_person["search"]["dictionary"]["kind"],
                "secret_omitted"
            );
            assert_eq!(traced_person["local_build"]["value"]["encoding"], "utf8");
            assert_eq!(
                traced_person["local_build"]["value"]["value"],
                config.local_build.to_str().expect("percorso UTF-8")
            );
        } else {
            assert!(!contents.contains("function_enter"));
            assert!(!contents.contains("Synthetic private subtitle"));
            assert!(!contents.contains("00000000-0000-4000-8000-000000000001"));
            assert!(!contents.contains("synthetic-person-secret"));
            assert!(!contents.contains("synthetic-background.bin"));
        }
    }
}

#[test]
fn failed_frontend_build_trace_preserves_error_code_and_redacted_message() {
    use crate::logging::trace_sensitive_text;

    let directory = TestDirectory::new();
    let build_blocker = directory.path().join("api_key=synthetic-build-secret");
    fs::write(&build_blocker, b"synthetic file blocks build directory")
        .expect("file sintetico che blocca la directory");
    let mut config = person(directory.path());
    config.local_build = build_blocker;

    let (result, log, entries) = traced(&directory, || build_frontend(&config));
    let error = result.expect_err("build frontend rifiutata dal file sintetico");
    assert_eq!(error.code().as_str(), "configuration");
    assert!(
        error
            .message()
            .contains("impossibile creare la directory frontend")
    );
    assert!(!log.contains("synthetic-build-secret"));

    let (enter, exit) = function_span(&entries, "frontend::build_frontend");
    assert_eq!(enter["arguments"][0]["name"], "person");
    let output = &exit["result"]["value"]["output"];
    assert_eq!(output["kind"], "data");
    assert_eq!(output["value"]["state"], "failed");
    assert_eq!(output["value"]["code"], "configuration");
    assert_eq!(
        output["value"]["message"],
        trace_sensitive_text(error.message()).to_json()
    );
    assert!(
        output["value"]["message"]
            .to_string()
            .contains("secret_omitted")
    );
    assert_ne!(output, &serde_json::json!({"kind":"data", "value":null}));

    let (_, create_directory_exit) = function_span(&entries, "frontend::create_directory");
    assert_eq!(
        create_directory_exit["result"]["value"]["output"]["value"]["state"],
        "failed"
    );
    let _ = function_span(&entries, "frontend::filesystem_error");
}

#[test]
fn synthetic_trace_records_complete_render_and_escape_calls() {
    use crate::logging::{trace_json_value, trace_sensitive_text};

    let directory = TestDirectory::new();
    let template = "<p>__PERSON__</p><span>__NOTE__</span>";
    let note = "api_key = render-secret";
    let replacements = [
        ("__PERSON__", "Persona sintetica privata"),
        ("__NOTE__", note),
    ];
    let expected_rendered = "<p>Persona sintetica privata</p><span>api_key = render-secret</span>";
    let (rendered, render_log, render_entries) =
        traced(&directory, || render_template(template, &replacements));
    assert_eq!(rendered, expected_rendered);
    assert!(!render_log.contains(note));
    let (enter, exit) = function_span(&render_entries, "frontend::render_template");
    let arguments = enter["arguments"].as_array().expect("argomenti render");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "template");
    assert_eq!(
        arguments[0]["content"],
        serde_json::json!({"kind":"data", "value":template})
    );
    assert_eq!(arguments[1]["name"], "replacements");
    assert_eq!(
        arguments[1]["content"],
        trace_json_value(&serde_json::json!(replacements)).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        trace_sensitive_text(&rendered).to_json()
    );

    let value = "<Paziente> & \"sintetico\" 'privato'; api_key=escape-secret";
    let expected_escaped =
        "&lt;Paziente&gt; &amp; &quot;sintetico&quot; &#x27;privato&#x27;; api_key=escape-secret";
    let (escaped, escape_log, escape_entries) = traced(&directory, || escape_html(value));
    assert_eq!(escaped, expected_escaped);
    assert!(!escape_log.contains("escape-secret"));
    let (enter, exit) = function_span(&escape_entries, "frontend::escape_html");
    let arguments = enter["arguments"].as_array().expect("argomenti escape");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "value");
    assert_eq!(
        arguments[0]["content"],
        trace_sensitive_text(value).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        trace_sensitive_text(&escaped).to_json()
    );
}

#[test]
fn synthetic_trace_records_complete_frontend_file_operation_calls() {
    use crate::logging::trace_sensitive_text;

    let directory = TestDirectory::new();

    let created = directory.path().join("created/private-directory");
    let (create_result, create_log, create_entries) =
        traced(&directory, || create_directory(&created));
    assert!(create_result.is_ok());
    assert!(created.is_dir());
    let (enter, exit) = function_span(&create_entries, "frontend::create_directory");
    let arguments = enter["arguments"].as_array().expect("argomenti directory");
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &created);
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({"kind":"data", "value":{"state":"succeeded"}})
    );
    assert!(create_log.contains("private-directory"));

    let text_path = directory.path().join("text-output/private.txt");
    let text = "Nota privata sintetica\napi_key = write-secret";
    let (write_result, text_log, text_entries) =
        traced(&directory, || write_text(&text_path, text));
    assert!(write_result.is_ok());
    assert_eq!(fs::read_to_string(&text_path).expect("testo scritto"), text);
    assert!(!text_log.contains("write-secret"));
    let (enter, exit) = function_span(&text_entries, "frontend::write_text");
    let arguments = enter["arguments"].as_array().expect("argomenti write_text");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &text_path);
    assert_eq!(arguments[1]["name"], "contents");
    assert_eq!(
        arguments[1]["content"],
        trace_sensitive_text(text).to_json()
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({"kind":"data", "value":{"state":"succeeded"}})
    );

    let bytes_path = directory.path().join("binary-output/asset.bin");
    let bytes = [0, 0xff, 1];
    let (bytes_result, _bytes_log, bytes_entries) =
        traced(&directory, || write_bytes(&bytes_path, &bytes));
    assert!(bytes_result.is_ok());
    assert_eq!(fs::read(&bytes_path).expect("byte scritti"), bytes);
    let (enter, exit) = function_span(&bytes_entries, "frontend::write_bytes");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti write_bytes");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "path");
    assert_path_content(&arguments[0]["content"], &bytes_path);
    assert_eq!(arguments[1]["name"], "contents");
    assert_eq!(
        arguments[1]["content"],
        serde_json::json!({"kind":"data", "value":{"encoding":"bytes", "value":[0, 255, 1]}})
    );
    assert_eq!(
        exit["result"]["value"]["output"],
        serde_json::json!({"kind":"data", "value":{"state":"succeeded"}})
    );

    let source = directory.path().join("copy-source.txt");
    let destination = directory.path().join("copy-output/copied.txt");
    let copied_contents = b"private source fixture; api_key=synthetic-copy-secret; https://user:synthetic-url-secret@example.invalid/path";
    let copied_text = std::str::from_utf8(copied_contents).expect("fixture testuale UTF-8");
    let copied_trace = trace_sensitive_text(copied_text).to_json();
    fs::write(&source, copied_contents).expect("sorgente sintetica");
    fs::create_dir_all(destination.parent().expect("directory destinazione"))
        .expect("directory destinazione sintetica");
    let (copy_result, copy_log, copy_entries) =
        traced(&directory, || copy_file(&source, &destination));
    assert!(copy_result.is_ok());
    assert_eq!(
        fs::read(&destination).expect("copia sintetica"),
        copied_contents
    );
    assert!(!copy_log.contains("synthetic-copy-secret"));
    assert!(!copy_log.contains("synthetic-url-secret"));
    let (enter, exit) = function_span(&copy_entries, "frontend::copy_file");
    let arguments = enter["arguments"].as_array().expect("argomenti copy_file");
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0]["name"], "source");
    assert_path_content(&arguments[0]["content"], &source);
    assert_eq!(arguments[1]["name"], "destination");
    assert_path_content(&arguments[1]["content"], &destination);
    assert_eq!(
        exit["result"]["value"],
        serde_json::json!({
            "copy_result":{"state":"succeeded"},
            "bytes_copied":copied_contents.len(),
            "destination_read_state":"read_after_copy",
            "destination_contents_after_copy":copied_trace,
            "destination_read_error_after_copy":null
        })
    );

    let absent_source = directory.path().join("absent-source.bin");
    let failed_destination = directory.path().join("copy-output/failed.bin");
    let (copy_error, _, failed_entries) = traced(&directory, || {
        copy_file(&absent_source, &failed_destination)
    });
    assert!(copy_error.is_err());
    let (_, failed_exit) = function_span(&failed_entries, "frontend::copy_file");
    assert_eq!(
        failed_exit["result"]["value"]["destination_read_state"],
        "copy_failed"
    );
    assert_eq!(
        failed_exit["result"]["value"]["destination_contents_after_copy"],
        serde_json::json!({"kind":"omitted", "reason":"unsupported_type"})
    );

    let error_path = directory.path().join("api_key=filesystem-error-secret");
    let cause = std::io::Error::new(std::io::ErrorKind::NotFound, "fixture I/O error");
    let cause_message = trace_sensitive_text(&cause.to_string()).to_json();
    let (error, error_log, error_entries) = traced(&directory, || {
        filesystem_error(
            "impossibile creare la directory frontend",
            &error_path,
            cause,
        )
    });
    assert_eq!(error.code().as_str(), "configuration");
    assert_eq!(
        error.localized_message_id().map(|message| message.as_str()),
        Some("frontend.filesystem_error")
    );
    assert_eq!(
        error.localized_message(crate::operation::OperationLocale::ITALIAN),
        Some(error.message().to_owned())
    );
    let french = error
        .localized_message(crate::operation::OperationLocale::FRENCH)
        .expect("diagnostica frontend in francese");
    assert!(french.starts_with("impossible de créer le dossier frontend "));
    assert!(french.contains(&error_path.display().to_string()));
    assert!(french.ends_with(" : fixture I/O error"));
    assert_eq!(
        error.trace_message_projection().to_json(),
        trace_sensitive_text(error.message()).to_json()
    );
    assert!(!error_log.contains("filesystem-error-secret"));
    let (enter, exit) = function_span(&error_entries, "frontend::filesystem_error");
    let arguments = enter["arguments"]
        .as_array()
        .expect("argomenti filesystem_error");
    assert_eq!(arguments.len(), 3);
    assert_eq!(arguments[0]["name"], "context");
    assert_eq!(
        arguments[0]["content"]["value"],
        "impossibile creare la directory frontend"
    );
    assert_eq!(arguments[1]["name"], "path");
    assert_eq!(arguments[1]["content"]["kind"], "secret_omitted");
    assert_eq!(arguments[2]["name"], "io_error");
    assert_eq!(arguments[2]["content"]["value"]["kind"], "NotFound");
    assert!(arguments[2]["content"]["value"]["raw_os_error"].is_null());
    assert_eq!(arguments[2]["content"]["value"]["message"], cause_message);
    assert_eq!(
        exit["result"]["value"]["output"],
        trace_sensitive_text(error.message()).to_json()
    );
}

#[test]
fn synthetic_trace_records_person_projection_arguments_result_and_duration() {
    let directory = TestDirectory::new();
    let mut config = person(directory.path());
    config.id = "person-projection-id".to_owned();
    config.display_name = "Persona privata sintetica".to_owned();
    config.source_documents = directory.path().join("source-documents");
    config.metadata_directory = directory.path().join("metadata-directory");
    config.local_build = directory.path().join("local-build");
    config.usb_uuid = "person-projection-uuid".to_owned();
    config.enabled = false;
    config.ui.accent_color = "#eab308".to_owned();
    config.ui.density = "compact".to_owned();
    config.ui.default_tab = "timeline".to_owned();
    config.ui.timeline_order = "asc".to_owned();
    config.ui.document_link_mode = "absolute".to_owned();
    config.ui.subtitle = "Sottotitolo sintetico di verifica".to_owned();
    let background = directory.path().join("background.svg");
    config.ui.background_image = Some(background.clone());
    config.ui.background_opacity = 0.65;
    config.search.dictionary = Some(directory.path().join("api_key=synthetic-path-secret"));
    config.search.dictionary_data.terms.insert(
        "pressione".to_owned(),
        vec!["PA".to_owned(), "sistolica".to_owned()],
    );
    config
        .search
        .dictionary_data
        .months
        .insert("gennaio".to_owned(), vec!["01".to_owned()]);
    config.search.advanced_index_warning_mb = 73;
    config.ingestion.exclude_patterns = vec!["**/private/**".to_owned()];
    config.ingestion.include_patterns = vec!["**/private/keep.pdf".to_owned()];

    let (projection, log, entries) = traced(&directory, || person_trace(&config));
    let (enter, exit) = function_span(&entries, "frontend::person_trace");
    assert_eq!(enter["arguments"][0]["name"], "person");
    assert_eq!(enter["arguments"][0]["content"], projection.to_json());
    assert_eq!(exit["result"]["value"]["output"], projection.to_json());
    let value = projection.to_json()["value"].clone();
    assert_eq!(value["id"], "person-projection-id");
    assert_eq!(value["display_name"], "Persona privata sintetica");
    assert_eq!(
        value["source_documents"],
        crate::logging::TraceValue::path(&config.source_documents).to_json()
    );
    assert_eq!(
        value["metadata_directory"],
        crate::logging::TraceValue::path(&config.metadata_directory).to_json()
    );
    assert_eq!(
        value["local_build"],
        crate::logging::TraceValue::path(&config.local_build).to_json()
    );
    assert_eq!(value["usb_uuid"], "person-projection-uuid");
    assert_eq!(value["enabled"], false);
    assert_eq!(value["ui"]["accent_color"], "#eab308");
    assert_eq!(value["ui"]["density"], "compact");
    assert_eq!(value["ui"]["default_tab"], "timeline");
    assert_eq!(value["ui"]["timeline_order"], "asc");
    assert_eq!(value["ui"]["document_link_mode"], "absolute");
    assert_eq!(value["ui"]["subtitle"], "Sottotitolo sintetico di verifica");
    assert_eq!(
        value["ui"]["background_image"],
        crate::logging::TraceValue::path(&background).to_json()
    );
    assert_eq!(value["ui"]["background_opacity"], 0.65);
    assert_eq!(
        value["search"]["dictionary"],
        crate::logging::TraceValue::path(config.search.dictionary.as_ref().unwrap()).to_json()
    );
    assert_eq!(
        value["search"]["dictionary_terms"],
        serde_json::json!([["pressione", ["PA", "sistolica"]]])
    );
    assert_eq!(
        value["search"]["dictionary_months"],
        serde_json::json!([["gennaio", ["01"]]])
    );
    assert_eq!(value["search"]["advanced_index_warning_mb"], 73);
    assert_eq!(
        value["ingestion"]["exclude_patterns"],
        serde_json::json!(["**/private/**"])
    );
    assert_eq!(
        value["ingestion"]["include_patterns"],
        serde_json::json!(["**/private/keep.pdf"])
    );
    assert!(!log.contains("synthetic-path-secret"));
}

#[test]
fn synthetic_trace_records_frontend_result_success_and_redacted_error() {
    use crate::operation::{ErrorCode, OperationError};

    let directory = TestDirectory::new();
    let frontend = super::FrontendResult {
        web_dir: directory.path().join("web"),
        index: directory.path().join("web/index.html"),
        extended_chart: directory.path().join("web/parameter-chart.html"),
        script: directory.path().join("web/app.js"),
        stylesheet: directory.path().join("web/style.css"),
        helper: directory.path().join("web/assets/ui-helper.js"),
        material_script: directory.path().join("web/assets/material-web.js"),
        material_stylesheet: directory.path().join("web/assets/material-web.css"),
        chart_script: directory.path().join("web/assets/chart.umd.min.js"),
        chart_license: directory.path().join("web/assets/LICENSE.md"),
    };
    let (projection, _, entries) = traced(&directory, || {
        frontend_result_trace(&Ok::<_, OperationError>(frontend.clone()))
    });
    let (enter, exit) = function_span(&entries, "frontend::frontend_result_trace");
    assert_eq!(enter["arguments"][0]["name"], "result");
    assert_eq!(enter["arguments"][0]["content"], projection.to_json());
    assert_eq!(exit["result"]["value"]["output"], projection.to_json());
    let success_value = projection.to_json()["value"].clone();
    for (field, path) in [
        ("web_dir", &frontend.web_dir),
        ("index", &frontend.index),
        ("extended_chart", &frontend.extended_chart),
        ("script", &frontend.script),
        ("stylesheet", &frontend.stylesheet),
        ("helper", &frontend.helper),
        ("material_script", &frontend.material_script),
        ("material_stylesheet", &frontend.material_stylesheet),
        ("chart_script", &frontend.chart_script),
        ("chart_license", &frontend.chart_license),
    ] {
        assert_eq!(
            success_value[field],
            crate::logging::TraceValue::path(path).to_json(),
            "percorso proiettato per {field}"
        );
    }

    let error_message = "errore sintetico api_key=synthetic-result-secret";
    let error = OperationError::new(ErrorCode::Configuration, error_message);
    let (projection, log, entries) = traced(&directory, || {
        frontend_result_trace(&Err::<super::FrontendResult, _>(error))
    });
    let (enter, exit) = function_span(&entries, "frontend::frontend_result_trace");
    assert_eq!(enter["arguments"][0]["content"], projection.to_json());
    assert_eq!(exit["result"]["value"]["output"], projection.to_json());
    assert_eq!(projection.to_json()["value"]["state"], "failed");
    assert_eq!(projection.to_json()["value"]["code"], "configuration");
    assert!(projection.to_json().to_string().contains("secret_omitted"));
    assert!(!log.contains("synthetic-result-secret"));
    let operation_entry = entries
        .iter()
        .find(|entry| {
            entry["type"] == "function_enter"
                && entry["function"] == "frontend::trace_operation_result"
        })
        .expect("ingresso trace_operation_result per errore frontend");
    assert_eq!(operation_entry["parent_call_id"], enter["call_id"]);
    let operation_exit = entries
        .iter()
        .find(|entry| {
            entry["type"] == "function_exit"
                && entry["function"] == "frontend::trace_operation_result"
                && entry["call_id"] == operation_entry["call_id"]
        })
        .expect("uscita trace_operation_result correlata");
    assert_eq!(
        operation_exit["result"]["value"]["output"]["value"]["projection"]["state"],
        "failed"
    );
    assert_eq!(
        operation_exit["result"]["value"]["output"]["value"]["projection"]["code"],
        "configuration"
    );
    assert_eq!(
        operation_exit["result"]["value"]["output"]["value"]["projection"]["message"],
        crate::logging::trace_sensitive_text(error_message).to_json()
    );
    let nested_generic_result = operation_exit["result"]["value"]["output"]["value"]
        .get("generic_result")
        .expect("chiave generic_result nell'uscita annidata");
    assert!(nested_generic_result.is_null());
}

#[test]
fn synthetic_trace_records_operation_result_and_marks_generic_success_value_omitted() {
    use crate::operation::{ErrorCode, OperationError};

    struct UnrepresentedResult;

    let directory = TestDirectory::new();
    let (projection, log, entries) = traced(&directory, || {
        trace_operation_result(&Ok::<_, OperationError>(UnrepresentedResult))
    });
    let (enter, exit) = function_span(&entries, "frontend::trace_operation_result");
    assert_eq!(enter["arguments"][0]["name"], "result");
    assert_eq!(
        enter["arguments"][0]["content"]["value"]["projection"],
        serde_json::json!({"state":"succeeded"})
    );
    assert_eq!(
        enter["arguments"][0]["content"]["value"]["generic_result"],
        serde_json::json!({"kind":"omitted", "reason":"unsupported_type"})
    );
    assert_eq!(projection, serde_json::json!({"state":"succeeded"}));
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["projection"],
        projection
    );
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["generic_result"],
        serde_json::json!({"kind":"omitted", "reason":"unsupported_type"})
    );
    assert!(!log.contains("UnrepresentedResult"));

    let error = OperationError::new(
        ErrorCode::Configuration,
        "errore sintetico api_key=synthetic-operation-secret",
    );
    let (projection, log, entries) =
        traced(&directory, || trace_operation_result::<()>(&Err(error)));
    let (enter, exit) = function_span(&entries, "frontend::trace_operation_result");
    assert_eq!(projection["state"], "failed");
    assert_eq!(projection["code"], "configuration");
    assert_eq!(
        enter["arguments"][0]["content"]["value"]["projection"],
        projection
    );
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["projection"],
        projection
    );
    let generic_result = exit["result"]["value"]["output"]["value"]
        .get("generic_result")
        .expect("chiave generic_result nell'uscita diretta");
    assert!(generic_result.is_null());
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("synthetic-operation-secret"));
    assert_eq!(exit["outcome"], "returned");
}

#[test]
fn synthetic_trace_records_frontend_text_and_binary_bytes() {
    use crate::logging::trace_sensitive_text;

    let directory = TestDirectory::new();
    let valid = b"contenuto privato; api_key=synthetic-bytes-secret";
    let (projection, log, entries) = traced(&directory, || trace_frontend_bytes(valid));
    let (enter, exit) = function_span(&entries, "frontend::trace_frontend_bytes");
    assert_eq!(enter["arguments"][0]["name"], "contents");
    assert_eq!(
        enter["arguments"][0]["content"],
        trace_sensitive_text(std::str::from_utf8(valid).expect("fixture UTF-8")).to_json()
    );
    assert_eq!(enter["arguments"][0]["content"], projection.to_json());
    assert_eq!(exit["result"]["value"]["output"], projection.to_json());
    assert!(
        projection
            .to_json()
            .to_string()
            .contains("contenuto privato")
    );
    assert!(!log.contains("synthetic-bytes-secret"));

    let invalid = [0, 0xff, 0x61];
    let (projection, _, entries) = traced(&directory, || trace_frontend_bytes(&invalid));
    let (enter, exit) = function_span(&entries, "frontend::trace_frontend_bytes");
    assert_eq!(
        projection.to_json(),
        serde_json::json!({"kind":"data", "value":{"encoding":"bytes", "value":[0, 255, 97]}})
    );
    assert_eq!(enter["arguments"][0]["content"], projection.to_json());
    assert_eq!(exit["result"]["value"]["output"], projection.to_json());

    let binary_with_secret = b"\xffapi_key=synthetic-binary-secret";
    let (projection, log, _) = traced(&directory, || trace_frontend_bytes(binary_with_secret));
    assert_eq!(
        projection.to_json(),
        serde_json::json!({"kind":"secret_omitted"})
    );
    assert!(!log.contains("synthetic-binary-secret"));
}

#[cfg(unix)]
#[test]
fn trace_encodes_non_unicode_frontend_paths_losslessly() {
    use crate::logging::{Component, Level, Session};
    use std::os::unix::ffi::OsStringExt;

    let directory = TestDirectory::new();
    let logs = directory.path().join("logs");
    let (session, log_path) =
        Session::create_in_directory_with_level(&logs, Component::Core, Level::Trace)
            .expect("sessione trace sintetica");
    let mut config = person(directory.path());
    config.local_build = directory
        .path()
        .join(std::ffi::OsString::from_vec(b"build-\xff".to_vec()));
    session
        .scoped(|| build_frontend(&config))
        .expect("frontend con path nativo");
    drop(session);

    let log = fs::read_to_string(log_path).expect("log trace sintetico");
    assert!(log.contains("unix_bytes"));
    assert!(log.contains("255"));
}

#[test]
fn vendored_frontend_assets_match_the_pinned_reference_fixture() {
    let assets = [
        (
            "index.html.template",
            INDEX_TEMPLATE.as_bytes(),
            "112c8f1c8ef65ca1ba6ede54e02da0aef1dbb187443a7df7089eba1dcc070d91",
        ),
        (
            "parameter-chart.html.template",
            EXTENDED_CHART_TEMPLATE.as_bytes(),
            "792901f8fcbfc3ca06c8e6ff28b1626f1fd9dc0559083bcbbbd080494e7f3d77",
        ),
        (
            "app.js",
            APP_JS.as_bytes(),
            "b41177a9e603ef83e1914d2b792b5edc89fbe46d0aa73f1286b45e8b95e32eee",
        ),
        (
            "parameter-chart.js",
            PARAMETER_CHART_JS.as_bytes(),
            "aa2a906291bea1d80b2a0e6c2f080d7d543bcab02cdceda3b2bf4f88a3fe306e",
        ),
        (
            "style.css",
            STYLE_CSS.as_bytes(),
            "8043f0326e83452f35787d757e7f9df30fa30d3b2ba41dacefb437b62a39c2b4",
        ),
        (
            "chart-navigation.js",
            CHART_NAVIGATION_JS.as_bytes(),
            "299d5c6f648784c530e8f3ad25011171e2921f83638b14d0d908c222bfd536bc",
        ),
        (
            "material-web.js",
            MATERIAL_WEB_JS.as_bytes(),
            "777503872982c115a0fe5da8e7009dec549ecf65f3b04e286f6824917f7fc5e1",
        ),
        (
            "material-web.css",
            MATERIAL_WEB_CSS.as_bytes(),
            "c9db5b5cd92d3111c7a1a7fd07a974f32fc3e5687b9e507ec6130e237272ad10",
        ),
        (
            "ui-helper.js",
            UI_HELPER_JS.as_bytes(),
            "bb180a0e113b659e7a759b25837bdd6ae9b353d8702cfbc1f7d30f03103cec70",
        ),
        (
            "chart.umd.min.js",
            CHART_JS,
            "206b6e8bb00fc7bba2c7ee80ca41db3e9e05ba7be0aa35abeba9cfd5357f5d0e",
        ),
        (
            "LICENSE.md",
            CHART_LICENSE,
            "41a84aa2caba645f966a18d9c2056b73e6d3a81d80bc0046bc0011a2634d4cce",
        ),
        (
            "sanikey-logo-horizontal-transparent.svg",
            SANKEY_LOGO,
            "bbb358a3a9e036fbd1d2d89a9440015881111cfa0f108d2b14561555463d86ed",
        ),
        (
            "sanikey-icon.png",
            SANIKEY_ICON,
            "894e0912a0b5d6c3944b8f3e812d14cd261acbe764093a03365cc5427fff32ac",
        ),
    ];
    for (name, bytes, expected) in assets {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected, "{name}");
    }
}

#[test]
#[ignore = "richiede Chromium headless: impostare SANIKEY_CHROMIUM_BIN"]
fn chromium_opens_offline_pages_and_exercises_chart_flows() {
    let browser = std::env::var_os("SANIKEY_CHROMIUM_BIN")
        .expect("impostare SANIKEY_CHROMIUM_BIN al percorso di Chromium");
    let directory = TestDirectory::new();
    let mut person = person(directory.path());
    person.local_build = directory.path().join("build");
    let result = build_frontend(&person).expect("frontend browser sintetico");
    let data = r#"window.SANIKEY_DATA = {
      summary: {}, timeline: [], documents: [], search: [
        {id: "doc-a", type: "document", section: "documents", title: "Referto sintetico", href: "documents/referto.pdf"}
      ], clinical: {
        observation_series: [{id: "pressure", name: "Pressione", value_type: "blood_pressure", unit: "mmHg"}],
        observation_points: [
          {id: "point-2025-evening", series_id: "pressure", date: "2025-01-01", local_time: "18:20", time_of_day: "evening", systolic: 122, diastolic: 82, pulse: null, raw_value: "122/82", numeric_value: null},
          {id: "point-2025-morning", series_id: "pressure", date: "2025-01-01", local_time: null, time_of_day: "morning", systolic: 118, diastolic: 78, pulse: null, raw_value: "118/78", numeric_value: null},
          {id: "point-2020", series_id: "pressure", date: "2020-01-01", note: "data approssimata: inizio periodo nel foglio (2020)", systolic: 120, diastolic: 80, pulse: 65, raw_value: "120/80", numeric_value: null}
        ]
      }
    };
    window.SANIKEY_CONTENT_SEARCH = {documents: []};"#;
    fs::write(result.web_dir.join("data.js"), data).expect("dati browser sintetici");
    fs::create_dir_all(result.web_dir.join("documents")).expect("directory documenti sintetici");
    fs::write(result.web_dir.join("documents/referto.pdf"), b"fixture")
        .expect("documento sintetico collegato");

    let home_probe = r###"<script>
    (() => {
      const check = (condition, message) => { if (!condition) throw new Error(message); };
      try {
        check(location.protocol === "file:", "la pagina deve funzionare da file://");
        check(document.title.startsWith("SaniKey-ng - "), "titolo del generatore NG assente");
        check(document.querySelector("#usb-info-button").textContent.trim() === "SaniKey-ng", "nome NG assente nell'intestazione");
        check(document.querySelector("#usb-info-button .brand-icon").naturalWidth > 0, "icona del programma non caricata");
        const repository = document.querySelector(".footer-repository");
        check(repository.textContent.trim() === "SaniKey-ng" && repository.href === "https://github.com/marco0560/sanikey-ng", "nome o repository NG errati nel piè di pagina");
        const branding = document.querySelector(".header-branding");
        const heading = branding.querySelector("h1");
        const previousHeading = heading.textContent;
        heading.textContent = "PersonaSinteticaConUnNomeMoltoLungoSenzaInterruzioni";
        branding.style.width = "240px";
        check(branding.scrollWidth <= branding.clientWidth, "intestazione con nome lungo esce dall'area disponibile");
        heading.textContent = previousHeading;
        branding.style.width = "";
        check(document.querySelector("#usb-info-details").textContent.includes("Versione SaniKey-ng"), "versione del generatore NG non identificata");
        const canvas = document.querySelector("#parameters canvas");
        const chart = Chart.getChart(canvas);
        check(chart, "grafico standard assente");
        check(chart.data.datasets.map(dataset => dataset.label).join(",") === "Sistolica,Diastolica,Polso", "serie pressione/polso inattese");
        check(chart.data.datasets[2].yAxisID === "y1", "il polso deve usare la scala secondaria");
        check(chart.data.datasets[2].data.length === 1, "il valore polso mancante è stato tracciato");
        check(chart.data.datasets[0].data[0].point.id === "point-2020", "i punti pressione non sono ordinati temporalmente");
        check(chart.data.datasets[0].data.map(item => item.point.id).join(",") === "point-2020,point-2025-morning,point-2025-evening", "punti del grafico non ordinati per ora esplicita e fascia");
        check(chart.data.datasets[0].data[1].x < chart.data.datasets[0].data[2].x, "posizione del grafico non rispetta la fascia e l'ora locale");
        const eveningRow = document.querySelector("#parameters [data-parameter-point='point-2025-evening']");
        const morningRow = document.querySelector("#parameters [data-parameter-point='point-2025-morning']");
        check(eveningRow && morningRow && (eveningRow.compareDocumentPosition(morningRow) & Node.DOCUMENT_POSITION_FOLLOWING), "tabella non ordinata per ora/fascia");
        check(eveningRow.textContent.includes("18:20"), "ora locale esplicita assente dalla tabella");
        check(morningRow.textContent.includes("Mattina (fascia convenzionale)"), "fascia convenzionale non dichiarata");
        check(!document.querySelector("#parameters [data-parameter-point='point-2020']").textContent.match(/00:00|\b\d{2}:\d{2}\b/), "inventata un'ora per una data senza ora");
        check(document.querySelector("#parameters [data-parameter-point='point-2020']").textContent.includes("data approssimata"), "data approssimata non dichiarata in tabella");
        check(chart.options.plugins.tooltip.callbacks.title([{raw: chart.data.datasets[0].data[0]}]).includes("data approssimata"), "data approssimata non dichiarata nel grafico");
        const extendedLink = document.querySelector("#parameter-detail a[href^='parameter-chart.html']");
        check(extendedLink && extendedLink.href.includes("series=pressure"), "link al grafico esteso assente");
        const search = document.querySelector("#search");
        search.value = "referto sintetico";
        search.dispatchEvent(new Event("input", {bubbles: true}));
        check(document.querySelector("#documents a[href='documents/referto.pdf']"), "ricerca/link al documento non riusciti");
        const activeChart = Chart.getChart(canvas);
        document.querySelector("#parameters [data-parameter-filter='from']").value = "2099-01-01";
        document.querySelector("#parameters [data-parameter-filter='from']").dispatchEvent(new Event("input", {bubbles: true}));
        check(!Chart.getChart(canvas), "il grafico sostituito non è stato smontato");
        check(!document.querySelector("#parameters .chart-navigation"), "i controlli del grafico smontato sono rimasti");
        check(activeChart._destroyed, "Chart.js non ha marcato il grafico come smontato");
        document.body.insertAdjacentHTML("beforeend", "<p id='browser-test-result'>BROWSER_TEST_PASS</p>");
      } catch (error) {
        document.body.insertAdjacentHTML("beforeend", `<pre id='browser-test-result'>BROWSER_TEST_FAIL: ${error.message}</pre>`);
      }
    })();
    </script>"###;
    append_before_body_end(&result.index, home_probe);
    let home = run_chromium(&browser, &result.index);
    assert!(
        home.contains("BROWSER_TEST_PASS"),
        "browser home probe fallito:\n{home}"
    );

    let extended_probe = r###"<script>
    (() => {
      const check = (condition, message) => { if (!condition) throw new Error(message); };
      try {
        check(location.protocol === "file:", "il grafico esteso deve funzionare da file://");
        check(document.querySelector("a[href='index.html']"), "link di ritorno all'archivio assente");
        const chart = Chart.getChart(document.querySelector("canvas"));
        check(chart, "grafico esteso assente");
        check(chart.data.datasets.some(dataset => dataset.label === "Polso" && dataset.yAxisID === "y1"), "serie polso o asse secondario assenti");
        check(!chart.data.datasets.some(dataset => dataset.label === "Polso" && dataset.data.some(point => point.y == null)), "valore mancante presente nel grafico");
        const previous = document.querySelector(".chart-navigation [data-pan='previous']");
        previous.click();
        check(!document.querySelector(".chart-navigation-empty").textContent.includes("Nessuna misurazione"), "il periodo precedente non ha raggiunto il periodo popolato");
        const approximate = chart.data.datasets[0].data.find(item => item.point.id === "point-2020");
        check(approximate && chart.options.plugins.tooltip.callbacks.title([{raw: approximate}]).includes("data approssimata"), "data approssimata non dichiarata nel grafico esteso");
        check(chart.options.scales.y.min < 120 && chart.options.scales.y.max > 122, "la scala Y non copre il periodo intero");
        const fixedMin = chart.options.scales.y.min, fixedMax = chart.options.scales.y.max;
        document.querySelector(".chart-navigation [data-pan='last']").click();
        check(chart.options.scales.y.min === fixedMin && chart.options.scales.y.max === fixedMax, "la scala Y cambia navigando nel tempo");
        const filter = document.querySelector("[data-extended-filter='from']");
        filter.value = "2099-01-01";
        filter.dispatchEvent(new Event("input", {bubbles: true}));
        check(document.querySelector("[data-extended-charts]").textContent.includes("Nessun punto grafico"), "filtro senza dati non segnalato");
        check(!document.querySelector("[data-extended-charts] canvas"), "canvas del grafico rimosso non pulito");
        document.body.insertAdjacentHTML("beforeend", "<p id='browser-test-result'>BROWSER_TEST_PASS</p>");
      } catch (error) {
        document.body.insertAdjacentHTML("beforeend", `<pre id='browser-test-result'>BROWSER_TEST_FAIL: ${error.message}</pre>`);
      }
    })();
    </script>"###;
    append_before_body_end(&result.extended_chart, extended_probe);
    let extended = run_chromium(&browser, &result.extended_chart);
    assert!(
        extended.contains("BROWSER_TEST_PASS"),
        "browser extended chart probe fallito:\n{extended}"
    );
}

fn append_before_body_end(path: &Path, script: &str) {
    let html = fs::read_to_string(path).expect("pagina HTML browser sintetica");
    let (prefix, suffix) = html.rsplit_once("</body>").expect("chiusura body HTML");
    fs::write(path, format!("{prefix}{script}\n</body>{suffix}"))
        .expect("probe browser inserita nella pagina sintetica");
}

fn run_chromium(browser: &std::ffi::OsStr, page: &Path) -> String {
    let output = std::process::Command::new("timeout")
        .arg("20s")
        .arg(browser)
        .args([
            "--headless",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--no-first-run",
            "--no-default-browser-check",
            "--dump-dom",
            "--timeout=10000",
        ])
        .arg(format!("file://{}", page.display()))
        .output()
        .expect("avvio di Chromium");
    assert!(
        output.status.success(),
        "Chromium ha terminato con {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn frontend_filesystem_diagnostics_translate_each_context_and_keep_opaque_arguments() {
    use crate::operation::OperationLocale;
    for context in [
        "impossibile creare la directory frontend",
        "impossibile scrivere l'artefatto frontend",
        "impossibile copiare l'asset frontend",
        "impossibile copiare l'immagine di sfondo frontend",
    ] {
        let error = filesystem_error(
            context,
            Path::new("synthetic/{path}"),
            std::io::Error::other("synthetic {cause}"),
        );
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some(error.message())
        );
        assert_eq!(
            error.localized_message_id().map(|id| id.as_str()),
            Some("frontend.filesystem_error")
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
                .expect("translated frontend diagnostic");
            assert!(rendered.contains("synthetic/{path}"), "{rendered}");
            assert!(rendered.ends_with("synthetic {cause}"), "{rendered}");
            assert!(!rendered.contains(context), "{rendered}");
        }
    }
}
