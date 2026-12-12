//! Parsing and bootstrap logging for desktop process arguments.

use std::fmt;
use std::path::PathBuf;

use sanikey_core::logging::{
    Component, Level, Session, TraceField, TraceValue, default_log_directory, trace_current,
};

const HELP: &str = "Uso: sanikey-desktop [opzioni-log]\n\nOpzioni:\n  -h, --help                   Mostra questo aiuto\n\nOpzioni log per il solo processo, disattivate per default:\n  --log-level <livello>        events, diagnostic o trace\n  --log-dir <directory>        Directory log (default: directory locale SaniKey)\n  --confirm-sensitive-logging  Consenso esplicito richiesto per diagnostic e trace\n\nDiagnostic e trace possono contenere dati sanitari o privati. La traccia delle\nchiamate e dei dati è parziale; gli elementi non strumentati non vengono registrati.\n";

macro_rules! trace_launch_call {
    ($name:literal, $fields:expr, $body:expr, $project:expr) => {{
        let trace = trace_current(Component::Desktop, $name, || $fields);
        let result = run_launch_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish($project(&result));
        }
        result
    }};
}

fn run_launch_body<R>(body: impl FnOnce() -> R) -> R {
    let trace = trace_current(
        Component::Desktop,
        "desktop::launch::run_launch_body",
        || vec![TraceField::new("body", TraceValue::Secret)],
    );
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Secret);
    }
    result
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LaunchRequest {
    Help,
    Run(LaunchOptions),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LaunchOptions {
    log_level: Option<Level>,
    log_directory: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LaunchError(&'static str);

/// Espone il testo breve dell'errore d'avvio ai chiamanti CLI e desktop.
impl fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        trace_launch_call!(
            "desktop::launch::LaunchError::fmt",
            vec![TraceField::new("message", TraceValue::Secret)],
            formatter.write_str(self.0),
            |result: &fmt::Result| {
                TraceValue::data(if result.is_ok() { "formatted" } else { "error" })
            }
        )
    }
}

/// Espone le operazioni richieste dalla riga di comando desktop.
impl LaunchRequest {
    /// Returns the desktop command help text.
    #[must_use]
    pub(crate) const fn help_text() -> &'static str {
        HELP
    }
}

/// Interpreta le opzioni e applica i requisiti di consenso per i log sensibili.
impl LaunchOptions {
    /// Parses desktop log options. Diagnostic levels require explicit consent.
    pub(crate) fn parse(arguments: &[String]) -> Result<LaunchRequest, LaunchError> {
        trace_launch_call!(
            "desktop::launch::LaunchOptions::parse",
            vec![TraceField::new(
                "argument_count",
                TraceValue::data(arguments.len() as u64),
            )],
            {
                let mut level = None;
                let mut directory = None;
                let mut confirmed_sensitive = false;
                let mut index = 0;

                while let Some(argument) = arguments.get(index) {
                    if argument == "--help" || argument == "-h" {
                        return Ok(LaunchRequest::Help);
                    }
                    if argument == "--log-level" {
                        index += 1;
                        let value = arguments.get(index).ok_or(LaunchError(
                            "--log-level: atteso events, diagnostic o trace",
                        ))?;
                        level = Some(parse_level(value)?);
                    } else if let Some(value) = argument.strip_prefix("--log-level=") {
                        level = Some(parse_level(value)?);
                    } else if argument == "--log-dir" {
                        index += 1;
                        let value = arguments
                            .get(index)
                            .filter(|value| !value.starts_with('-'))
                            .ok_or(LaunchError("--log-dir: atteso un percorso"))?;
                        directory = Some(PathBuf::from(value));
                    } else if let Some(value) = argument.strip_prefix("--log-dir=") {
                        if value.is_empty() {
                            return Err(LaunchError("--log-dir: atteso un percorso"));
                        }
                        directory = Some(PathBuf::from(value));
                    } else if argument == "--confirm-sensitive-logging" {
                        confirmed_sensitive = true;
                    } else {
                        return Err(LaunchError("Opzione desktop non supportata; usare --help."));
                    }
                    index += 1;
                }

                if directory.is_some() && level.is_none() {
                    return Err(LaunchError("--log-dir richiede --log-level"));
                }
                if confirmed_sensitive && level.is_none() {
                    return Err(LaunchError(
                        "--confirm-sensitive-logging richiede --log-level",
                    ));
                }
                if matches!(level, Some(Level::Diagnostic | Level::Trace)) && !confirmed_sensitive {
                    return Err(LaunchError(
                        "Diagnostic e trace possono contenere dati sanitari o privati; aggiungere --confirm-sensitive-logging per acconsentire",
                    ));
                }

                Ok(LaunchRequest::Run(Self {
                    log_level: level,
                    log_directory: directory,
                }))
            },
            |result: &Result<LaunchRequest, LaunchError>| {
                TraceValue::data(if result.is_ok() { "parsed" } else { "rejected" })
            }
        )
    }

    /// Starts the requested desktop session, leaving logging disabled by default.
    pub(crate) fn start_log_session(&self) -> Result<Option<StartupLogSession>, LaunchError> {
        trace_launch_call!(
            "desktop::launch::LaunchOptions::start_log_session",
            vec![
                TraceField::new("level", trace_level(self.log_level)),
                TraceField::new("directory", TraceValue::Secret),
            ],
            {
                let Some(level) = self.log_level else {
                    return Ok(None);
                };
                let directory = match &self.log_directory {
                    Some(directory) => directory.clone(),
                    None => default_log_directory().map_err(|_| {
                        LaunchError("Cartella predefinita dei log non disponibile.")
                    })?,
                };
                let (session, path) =
                    Session::create_in_directory_with_level(&directory, Component::Desktop, level)
                        .map_err(|_| {
                            LaunchError("Impossibile avviare la sessione di log desktop.")
                        })?;
                Ok(Some(StartupLogSession {
                    session,
                    path,
                    directory,
                    level,
                }))
            },
            |result: &Result<Option<StartupLogSession>, LaunchError>| {
                TraceValue::data(match result {
                    Ok(Some(_)) => "started",
                    Ok(None) => "disabled",
                    Err(_) => "error",
                })
            }
        )
    }
}

pub(crate) struct StartupLogSession {
    pub(crate) session: Session,
    pub(crate) path: PathBuf,
    pub(crate) directory: PathBuf,
    pub(crate) level: Level,
}

fn parse_level(value: &str) -> Result<Level, LaunchError> {
    trace_launch_call!(
        "desktop::launch::parse_level",
        vec![TraceField::new("level", TraceValue::Secret)],
        {
            match value {
                "events" => Ok(Level::Events),
                "diagnostic" => Ok(Level::Diagnostic),
                "trace" => Ok(Level::Trace),
                _ => Err(LaunchError(
                    "livello log non valido: scegliere events, diagnostic o trace",
                )),
            }
        },
        |result: &Result<Level, LaunchError>| {
            TraceValue::data(if result.is_ok() { "parsed" } else { "rejected" })
        }
    )
}

fn trace_level(level: Option<Level>) -> TraceValue {
    let name = match level {
        None => "disabled",
        Some(Level::Events) => "events",
        Some(Level::Diagnostic) => "diagnostic",
        Some(Level::Trace) => "trace",
    };
    trace_launch_call!(
        "desktop::launch::trace_level",
        vec![TraceField::new("level", TraceValue::data(name))],
        TraceValue::data(name),
        |_: &TraceValue| TraceValue::data("classified")
    )
}

#[cfg(test)]
mod tests {
    use super::{LaunchOptions, LaunchRequest};
    use sanikey_core::logging::{Component, Level};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn logging_is_disabled_by_default_and_help_is_available() {
        let LaunchRequest::Run(options) = LaunchOptions::parse(&[]).unwrap() else {
            panic!("opzioni predefinite devono avviare la GUI");
        };
        assert_eq!(options.log_level, None);
        assert_eq!(options.log_directory, None);

        assert_eq!(
            LaunchOptions::parse(&arguments(&["--help"])).unwrap(),
            LaunchRequest::Help
        );
        assert!(LaunchRequest::help_text().contains("--confirm-sensitive-logging"));
    }

    #[test]
    fn parses_cli_style_options_and_requires_sensitive_consent() {
        let LaunchRequest::Run(options) = LaunchOptions::parse(&arguments(&[
            "--log-level=events",
            "--log-dir",
            "/synthetic/logs",
        ]))
        .unwrap() else {
            panic!("attese opzioni di esecuzione");
        };
        assert_eq!(options.log_level, Some(Level::Events));
        assert_eq!(
            options.log_directory.as_deref(),
            Some(std::path::Path::new("/synthetic/logs"))
        );

        assert!(LaunchOptions::parse(&arguments(&["--log-level", "diagnostic"])).is_err());
        assert!(LaunchOptions::parse(&arguments(&["--log-level=trace"])).is_err());
        assert!(LaunchOptions::parse(&arguments(&["--log-dir", "/synthetic/logs"])).is_err());
        assert!(LaunchOptions::parse(&arguments(&["--confirm-sensitive-logging"])).is_err());

        for level in ["diagnostic", "trace"] {
            assert!(
                LaunchOptions::parse(&arguments(&[
                    "--log-level",
                    level,
                    "--confirm-sensitive-logging",
                ]))
                .is_ok()
            );
        }
    }

    #[test]
    fn rejects_unknown_and_invalid_arguments_without_echoing_values() {
        let error =
            LaunchOptions::parse(&arguments(&["--log-level", "private-value"])).unwrap_err();
        assert!(!error.to_string().contains("private-value"));
        assert!(LaunchOptions::parse(&arguments(&["--unknown"])).is_err());
        assert!(LaunchOptions::parse(&arguments(&["--log-dir="])).is_err());
    }

    #[test]
    fn starts_only_the_requested_log_session() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-desktop-launch-test-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).unwrap();

        let LaunchRequest::Run(disabled) = LaunchOptions::parse(&[]).unwrap() else {
            panic!("opzioni predefinite devono avviare la GUI");
        };
        assert!(disabled.start_log_session().unwrap().is_none());

        let LaunchRequest::Run(enabled) = LaunchOptions::parse(&arguments(&[
            "--log-level",
            "events",
            "--log-dir",
            directory.to_str().unwrap(),
        ]))
        .unwrap() else {
            panic!("attese opzioni di esecuzione");
        };
        let started = enabled.start_log_session().unwrap().unwrap();
        assert!(started.path.exists());
        assert_eq!(started.level, Level::Events);
        assert_eq!(started.directory, directory);
        started.session.finish(Component::Desktop).unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }
}
