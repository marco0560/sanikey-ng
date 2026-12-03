//! Presentation text and its classification for diagnostic capture.

use sanikey_core::logging::{
    Component, DisplayControl, Session, TraceField, TraceOmission, TraceValue, trace_current,
    trace_sensitive_text,
};
use serde_json::Value;
use std::cell::OnceCell;

/// Classification supplied by the producer of displayed text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Classification {
    /// Static application text.
    Public,
    /// Patient data, paths, or other private information.
    Private,
    /// Free text whose contents cannot be classified more precisely.
    Unclassified,
    /// A value known to be a credential or other secret.
    #[allow(dead_code)] // Reserved for explicitly identified secret controls.
    Secret,
    /// A message paired with an explicit safe Trace projection.
    Projection,
}

/// Text shown to the operator with its capture classification.
pub(crate) struct PresentedText<'a> {
    text: &'a str,
    classification: Classification,
    trace_projection: Option<Value>,
    classified_text: OnceCell<Value>,
}

/// Separates the displayed text from its classified log representation.
impl<'a> PresentedText<'a> {
    pub(crate) fn new(text: &'a str, classification: Classification) -> Self {
        let value = Self {
            text,
            classification,
            trace_projection: None,
            classified_text: OnceCell::new(),
        };
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::new",
            || {
                vec![
                    TraceField::new("classification", TraceValue::data(classification.name())),
                    TraceField::new("text", value.trace_text()),
                ]
            },
        );
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new(
                    "classification",
                    TraceValue::data(value.classification.name()),
                ),
                TraceField::new("text", value.trace_text()),
            ]));
        }
        value
    }

    /// Keeps display text intact while using a previously classified Trace projection.
    pub(crate) fn with_trace_projection(text: &'a str, projection: &TraceValue) -> Self {
        let value = Self {
            text,
            classification: Classification::Projection,
            trace_projection: Some(projection.to_json()),
            classified_text: OnceCell::new(),
        };
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::with_trace_projection",
            || {
                vec![
                    TraceField::new("classification", TraceValue::data("projection")),
                    TraceField::new("text", value.trace_text()),
                ]
            },
        );
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new("classification", TraceValue::data("projection")),
                TraceField::new("text", value.trace_text()),
            ]));
        }
        value
    }

    /// Returns the unchanged text for display.
    pub(crate) fn displayed(&self) -> &'a str {
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::displayed",
            || {
                vec![
                    TraceField::new(
                        "classification",
                        TraceValue::data(self.classification.name()),
                    ),
                    TraceField::new("text", self.trace_text()),
                ]
            },
        );
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new(
                    "classification",
                    TraceValue::data(self.classification.name()),
                ),
                TraceField::new("text", self.trace_text()),
            ]));
        }
        self.text
    }

    /// Returns text eligible for the private diagnostic stream.
    /// Known secrets have no representation in that stream.
    pub(crate) fn diagnostic(&self) -> Option<String> {
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::diagnostic",
            || {
                vec![
                    TraceField::new(
                        "classification",
                        TraceValue::data(self.classification.name()),
                    ),
                    TraceField::new("text", self.trace_text()),
                ]
            },
        );
        let value = if let Some(projection) = &self.trace_projection {
            diagnostic_projection_text(projection)
        } else {
            match self.classification {
                Classification::Public | Classification::Private | Classification::Unclassified => {
                    diagnostic_projection_text(self.classified_text())
                }
                Classification::Secret => None,
                Classification::Projection => None,
            }
        };
        if let Some(trace) = trace {
            let result = value
                .as_deref()
                .map(|_| self.trace_text())
                .unwrap_or_else(|| {
                    if self.trace_projection.is_some() {
                        TraceValue::Omitted(TraceOmission::UnsupportedType)
                    } else {
                        TraceValue::Secret
                    }
                });
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new("text", result),
                TraceField::new(
                    "secret_omitted",
                    TraceValue::data(value.is_none() && self.trace_projection.is_none()),
                ),
            ]));
        }
        value
    }

    /// Captures this value when a session is active, and returns it for display.
    pub(crate) fn capture(
        &self,
        session: Option<&Session>,
        failed: &mut bool,
        control: DisplayControl,
    ) -> &'a str {
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::capture",
            || {
                vec![
                    TraceField::new(
                        "classification",
                        TraceValue::data(self.classification.name()),
                    ),
                    TraceField::new("text", self.trace_text()),
                    TraceField::new("control", trace_sensitive_text(&format!("{control:?}"))),
                    TraceField::new("session_available", TraceValue::data(session.is_some())),
                    TraceField::new("capture_failed_before_call", TraceValue::data(*failed)),
                ]
            },
        );
        let diagnostic = if session.is_some() || trace.is_some() {
            self.diagnostic()
        } else {
            None
        };
        if let Some(session) = session {
            let result = if self.trace_projection.is_some() && diagnostic.is_none() {
                session.record_displayed_text_unsupported(control)
            } else {
                session.record_displayed_text(control, diagnostic.as_deref())
            };
            if result.is_err() {
                *failed = true;
            }
        }
        let displayed = self.displayed();
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new("displayed_text", self.trace_text()),
                TraceField::new(
                    "diagnostic_text",
                    diagnostic.as_deref().map_or_else(
                        || {
                            if self.trace_projection.is_some() {
                                TraceValue::Omitted(TraceOmission::UnsupportedType)
                            } else {
                                TraceValue::Secret
                            }
                        },
                        |_| self.trace_text(),
                    ),
                ),
                TraceField::new("capture_failed", TraceValue::data(*failed)),
            ]));
        }
        displayed
    }

    fn trace_text(&self) -> TraceValue {
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::trace_text",
            || {
                vec![
                    TraceField::new(
                        "classification",
                        TraceValue::data(self.classification.name()),
                    ),
                    TraceField::new(
                        "text",
                        self.trace_projection.as_ref().map_or_else(
                            || trace_classified_text(self.text, self.classification),
                            classified_projection,
                        ),
                    ),
                ]
            },
        );
        let result = self.trace_projection.as_ref().map_or_else(
            || classified_projection(self.classified_text()),
            classified_projection,
        );
        if let Some(trace) = trace {
            let _ = trace.finish(result.clone());
        }
        result
    }

    fn classified_text(&self) -> &Value {
        let trace = trace_current(
            Component::Desktop,
            "desktop::presentation::PresentedText::classified_text",
            || {
                vec![
                    TraceField::new(
                        "classification",
                        TraceValue::data(self.classification.name()),
                    ),
                    TraceField::new(
                        "text",
                        trace_classified_text(self.text, self.classification),
                    ),
                ]
            },
        );
        let result = self
            .classified_text
            .get_or_init(|| trace_classified_text(self.text, self.classification).to_json());
        if let Some(trace) = trace {
            let _ = trace.finish(classified_projection(result));
        }
        result
    }
}

/// Restores supported classifications without treating an unknown value as secret.
pub(crate) fn classified_projection(value: &Value) -> TraceValue {
    let project = || match value["kind"].as_str() {
        Some("data") => TraceValue::Data(value["value"].clone()),
        Some("secret_omitted") => TraceValue::Secret,
        Some("omitted") => TraceValue::Omitted(match value["reason"].as_str() {
            Some("generated_code") => TraceOmission::GeneratedCode,
            Some("external_component") => TraceOmission::ExternalComponent,
            _ => TraceOmission::UnsupportedType,
        }),
        _ => TraceValue::Omitted(TraceOmission::UnsupportedType),
    };
    let trace = trace_current(
        Component::Desktop,
        "desktop::presentation::classified_projection",
        || vec![TraceField::new("value", project())],
    );
    let result = project();
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

/// Reconstructs only known text projections, retaining classified omissions.
fn diagnostic_projection_text(projection: &Value) -> Option<String> {
    let trace = trace_current(
        Component::Desktop,
        "desktop::presentation::diagnostic_projection_text",
        || {
            vec![TraceField::new(
                "projection",
                classified_projection(projection),
            )]
        },
    );
    let result = (|| match projection["kind"].as_str()? {
        "secret_omitted" => Some("[secret_omitted]".to_owned()),
        "data" => {
            let value = &projection["value"];
            if let Some(parts) = value["parts"].as_array() {
                let mut text = String::new();
                for part in parts {
                    text.push_str(&diagnostic_projection_text(part)?);
                }
                Some(text)
            } else if value["format"] == "text_redacted_known_secret_assignments" {
                Some(value["value"].as_str()?.to_owned())
            } else {
                Some(value.as_str()?.to_owned())
            }
        }
        _ => None,
    })();
    if let Some(trace) = trace {
        let projected = result.as_deref().map_or(
            TraceValue::Omitted(TraceOmission::UnsupportedType),
            trace_sensitive_text,
        );
        let _ = trace.finish(projected);
    }
    result
}

fn trace_classified_text(text: &str, classification: Classification) -> TraceValue {
    let project = || match classification {
        Classification::Secret => TraceValue::Secret,
        Classification::Projection => TraceValue::Secret,
        Classification::Public | Classification::Private | Classification::Unclassified => {
            trace_sensitive_text(text)
        }
    };
    let trace = trace_current(
        Component::Desktop,
        "desktop::presentation::trace_classified_text",
        || {
            vec![
                TraceField::new("classification", TraceValue::data(classification.name())),
                TraceField::new("text", project()),
            ]
        },
    );
    let result = project();
    if let Some(trace) = trace {
        let _ = trace.finish(result.clone());
    }
    result
}

/// Maps presentation classifications to stable identifiers.
impl Classification {
    const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
            Self::Unclassified => "unclassified",
            Self::Secret => "secret",
            Self::Projection => "projection",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Classification, PresentedText, TraceValue, trace_sensitive_text};

    #[test]
    fn private_and_unclassified_text_are_available_only_to_the_diagnostic_path() {
        for class in [Classification::Private, Classification::Unclassified] {
            let text = PresentedText::new("valore sintetico", class);
            assert_eq!(text.displayed(), "valore sintetico");
            assert_eq!(text.diagnostic().as_deref(), Some("valore sintetico"));
        }
    }

    #[test]
    fn explicitly_classified_secret_is_never_returned_for_capture() {
        let text = PresentedText::new("segreto sintetico", Classification::Secret);
        assert_eq!(text.displayed(), "segreto sintetico");
        assert_eq!(text.diagnostic(), None);
    }

    #[test]
    fn static_text_is_available_for_diagnostic_capture() {
        let text = PresentedText::new("Stato", Classification::Public);
        assert_eq!(text.diagnostic().as_deref(), Some("Stato"));
    }

    #[test]
    fn classified_projection_captures_displayed_text_with_secrets_omitted() {
        let ordinary = "Errore operativo: documento sintetico non trovato";
        let ordinary_projection = trace_sensitive_text(ordinary);
        assert_eq!(
            PresentedText::with_trace_projection(ordinary, &ordinary_projection).diagnostic(),
            Some(ordinary.to_owned())
        );

        let secret = "SECRET-CLASSIFIED-GUI-MARKER";
        let displayed = format!("Valore {secret} non valido");
        let projection = TraceValue::data(serde_json::json!({"parts": [
            trace_sensitive_text("Valore ").to_json(),
            TraceValue::Secret.to_json(),
            trace_sensitive_text(" non valido").to_json()
        ]}));
        let text = PresentedText::with_trace_projection(&displayed, &projection);
        assert_eq!(text.displayed(), displayed);
        assert_eq!(
            text.diagnostic().as_deref(),
            Some("Valore [secret_omitted] non valido")
        );
    }

    #[test]
    fn unsupported_projection_is_reported_as_omission_not_secret() {
        use sanikey_core::logging::{Component, DisplayControl, Level, Session, TraceOmission};
        use std::fs;
        let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../../.Temp")
            .join(format!(
                "sanikey-unrepresentable-gui-{}",
                std::process::id()
            ));
        for level in [Level::Events, Level::Diagnostic, Level::Trace] {
            let (session, path) =
                Session::create_in_directory_with_level(&directory, Component::Desktop, level)
                    .expect("sessione sintetica");
            session.scoped(|| {
                let projection = TraceValue::Omitted(TraceOmission::UnsupportedType);
                let text = PresentedText::with_trace_projection("testo GUI sintetico", &projection);
                let mut failed = false;
                let control = DisplayControl::new("status");
                text.capture(Some(&session), &mut failed, control);
                text.capture(Some(&session), &mut failed, control);
                PresentedText::new("segreto sintetico", Classification::Secret).capture(
                    Some(&session),
                    &mut failed,
                    control,
                );
                PresentedText::new("stato successivo", Classification::Unclassified).capture(
                    Some(&session),
                    &mut failed,
                    control,
                );
                assert!(!failed);
            });
            session.finish(Component::Desktop).expect("fine sessione");
            let log = fs::read_to_string(path).expect("log sintetico");
            let records: Vec<serde_json::Value> = log
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .filter(|record: &serde_json::Value| record["type"] == "displayed_text")
                .collect();
            assert!(!log.contains("testo GUI sintetico"));
            assert!(!log.contains("segreto sintetico"));
            if level == Level::Events {
                assert!(records.is_empty());
                assert!(!log.contains("stato successivo"));
            } else {
                assert_eq!(records.len(), 3);
                assert_eq!(records[0]["omission_reason"], "unsupported_type");
                assert_eq!(records[0]["secret_omitted"], false);
                assert_eq!(records[1]["secret_omitted"], true);
                assert_eq!(records[2]["text"], "stato successivo");
            }
        }
        fs::remove_dir_all(directory).expect("rimozione log sintetico");
    }

    #[test]
    fn displayed_text_is_unchanged_while_diagnostic_text_redacts_secret_assignments() {
        let source = "Titolo sintetico\napi_key = \"SECRET-SYNTHETIC-DO-NOT-LOG\"";
        let text = PresentedText::new(source, Classification::Unclassified);

        assert_eq!(text.displayed(), source);
        let diagnostic = text.diagnostic().expect("testo sintetico diagnostico");
        assert!(diagnostic.contains("Titolo sintetico"));
        assert!(diagnostic.contains("secret_omitted"));
        assert!(!diagnostic.contains("SECRET-SYNTHETIC-DO-NOT-LOG"));
    }

    #[test]
    fn classified_text_projection_is_cached_and_retains_its_redaction_tag() {
        let source = "Titolo sintetico\napi_key = \"SECRET-CACHED-SYNTHETIC\"";
        let text = PresentedText::new(source, Classification::Unclassified);

        assert!(text.classified_text.get().is_none());
        let first = text.classified_text();
        let second = text.classified_text();
        assert!(std::ptr::eq(first, second));
        assert_eq!(
            first["value"]["format"],
            "text_redacted_known_secret_assignments"
        );
        assert_eq!(text.displayed(), source);
        assert_eq!(
            text.diagnostic().as_deref(),
            Some("Titolo sintetico\napi_key = [secret_omitted]")
        );
    }

    #[test]
    fn capture_keeps_changed_non_secret_text_and_redacts_secret_from_log() {
        use sanikey_core::logging::{Component, DisplayControl, Level, Session};
        use std::fs;
        use std::sync::atomic::{AtomicU64, Ordering};

        static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);
        let temporary_root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../../.Temp");
        fs::create_dir_all(&temporary_root).expect("directory temporanea di progetto");
        let directory = temporary_root.join(format!(
            "sanikey-presentation-trace-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).expect("directory log sintetica");
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Desktop, Level::Trace)
                .expect("sessione diagnostica sintetica");
        let control = DisplayControl::new("synthetic_unclassified_text");
        let mut failed = false;
        let first = "Titolo uno\napi_key = \"SECRET-FIRST-SYNTHETIC\"";
        let second = "Titolo due\napi_key = \"SECRET-SECOND-SYNTHETIC\"";
        let explicit_secret = "SECRET-CLASSIFIED-SYNTHETIC";

        assert_eq!(
            session.scoped(|| {
                PresentedText::new(first, Classification::Unclassified).capture(
                    Some(&session),
                    &mut failed,
                    control,
                )
            }),
            first
        );
        assert_eq!(
            session.scoped(|| {
                PresentedText::new(second, Classification::Unclassified).capture(
                    Some(&session),
                    &mut failed,
                    control,
                )
            }),
            second
        );
        assert_eq!(
            session.scoped(|| {
                PresentedText::new(explicit_secret, Classification::Secret).capture(
                    Some(&session),
                    &mut failed,
                    DisplayControl::new("synthetic_secret_text"),
                )
            }),
            explicit_secret
        );
        assert!(!failed);
        session.finish(Component::Desktop).expect("chiusura log");

        let contents = fs::read_to_string(path).expect("log diagnostico sintetico");
        assert!(contents.contains("Titolo uno"));
        assert!(contents.contains("Titolo due"));
        assert!(contents.contains("desktop::presentation::PresentedText::capture"));
        assert!(contents.contains("desktop::presentation::PresentedText::diagnostic"));
        assert!(!contents.contains("SECRET-FIRST-SYNTHETIC"));
        assert!(!contents.contains("SECRET-SECOND-SYNTHETIC"));
        assert!(!contents.contains(explicit_secret));
        assert!(contents.contains("desktop::presentation::PresentedText::new"));
        assert!(contents.contains("desktop::presentation::PresentedText::displayed"));
        assert!(contents.contains("secret_omitted"));
        let records: Vec<serde_json::Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON sintetico"))
            .collect();
        for function in [
            "desktop::presentation::PresentedText::trace_text",
            "desktop::presentation::PresentedText::classified_text",
            "desktop::presentation::classified_projection",
            "desktop::presentation::diagnostic_projection_text",
            "desktop::presentation::trace_classified_text",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .unwrap_or_else(|| panic!("ingresso {function}"));
            assert!(
                records
                    .iter()
                    .any(|record| record["type"] == "function_exit"
                        && record["call_id"] == entry["call_id"]),
                "uscita correlata {function}"
            );
        }
        for method in ["new", "displayed", "diagnostic", "capture"] {
            let function = format!("desktop::presentation::PresentedText::{method}");
            for classification in ["unclassified", "secret"] {
                let entry = records
                    .iter()
                    .find(|record| {
                        record["type"] == "function_enter"
                            && record["function"] == function
                            && record["arguments"].as_array().is_some_and(|arguments| {
                                arguments.iter().any(|field| {
                                    field["name"] == "classification"
                                        && field["content"]["value"] == classification
                                })
                            })
                    })
                    .unwrap_or_else(|| panic!("ingresso {function} {classification} mancante"));
                let exit = records
                    .iter()
                    .find(|record| {
                        record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
                    })
                    .unwrap_or_else(|| panic!("uscita {function} {classification} mancante"));
                assert!(exit["duration_ms"].is_number());
                assert_eq!(exit["outcome"], "returned");
                if method == "capture" {
                    let args = entry["arguments"].to_string();
                    assert!(args.contains("session_available"));
                    assert!(args.contains("capture_failed_before_call"));
                    assert!(args.contains("synthetic_"));
                    assert!(exit["result"].to_string().contains("capture_failed"));
                }
                if classification == "secret" {
                    assert!(entry["arguments"].to_string().contains("secret_omitted"));
                    assert!(exit["result"].to_string().contains("secret_omitted"));
                } else {
                    assert!(entry["arguments"].to_string().contains("Titolo"));
                    assert!(exit["result"].to_string().contains("Titolo"));
                }
            }
        }
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn capture_redacts_escaped_json_secrets_and_keeps_private_text_at_diagnostic_and_trace_levels()
    {
        use sanikey_core::logging::{Component, DisplayControl, Level, Session};
        use std::fs;
        use std::sync::atomic::{AtomicU64, Ordering};

        static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);
        let temporary_root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../../.Temp");
        fs::create_dir_all(&temporary_root).expect("directory temporanea di progetto");
        let source = r#"Ricerca privata: {"api\u005fkey":"SECRET-JSON-ESCAPED-SYNTHETIC","ordinary":"PRIVATE-JSON-VALUE-SYNTHETIC"}"#;

        for level in [Level::Diagnostic, Level::Trace] {
            let directory = temporary_root.join(format!(
                "sanikey-presentation-json-redaction-{}-{}-{level:?}",
                std::process::id(),
                NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&directory).expect("directory log sintetica");
            let (session, path) =
                Session::create_in_directory_with_level(&directory, Component::Desktop, level)
                    .expect("sessione diagnostica sintetica");
            let mut failed = false;
            let displayed = session.scoped(|| {
                PresentedText::new(source, Classification::Unclassified).capture(
                    Some(&session),
                    &mut failed,
                    DisplayControl::new("synthetic_json_query"),
                )
            });
            assert_eq!(displayed, source, "il testo GUI deve restare invariato");
            assert!(!failed);
            session
                .finish(Component::Desktop)
                .expect("chiusura log sintetico");

            let contents = fs::read_to_string(path).expect("log diagnostico sintetico");
            assert!(contents.contains("PRIVATE-JSON-VALUE-SYNTHETIC"));
            assert!(!contents.contains("SECRET-JSON-ESCAPED-SYNTHETIC"));
            assert!(contents.contains("secret_omitted"));
            fs::remove_dir_all(directory).expect("rimozione directory log sintetica");
        }
    }
}
