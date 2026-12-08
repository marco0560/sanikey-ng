//! Lettura in sola lettura dei metadati di volume su macOS.

#![deny(unsafe_code)]

#[cfg(any(target_os = "macos", test))]
use std::io;
use std::marker::PhantomData;
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;
use std::rc::Rc;
#[cfg(any(target_os = "macos", test))]
use std::time::Instant;
use std::{cell::RefCell, thread_local};

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod ffi;

type ObserverEntry = (Rc<()>, Option<fn(MacVolumeObservation)>);

thread_local! {
    static OBSERVERS: RefCell<Vec<ObserverEntry>> = const { RefCell::new(Vec::new()) };
}

/// Scoped registration of the application trace observer for this thread.
#[doc(hidden)]
pub struct ObserverScope {
    scope_id: Rc<()>,
    _not_send: PhantomData<Rc<()>>,
}

/// Installs or masks the observer used by direct adapter calls on this thread.
///
/// `None` masks an observer from an outer scope. The returned guard restores
/// the preceding observer on normal return and during unwinding.
#[doc(hidden)]
pub fn observer_scope(observer: Option<fn(MacVolumeObservation)>) -> ObserverScope {
    let scope_id = Rc::new(());
    OBSERVERS.with(|observers| {
        observers
            .borrow_mut()
            .push((Rc::clone(&scope_id), observer))
    });
    ObserverScope {
        scope_id,
        _not_send: PhantomData,
    }
}

/// Reports whether direct calls currently have an observer on this thread.
#[doc(hidden)]
#[must_use]
pub fn has_active_observer() -> bool {
    OBSERVERS.with(|observers| {
        observers
            .borrow()
            .last()
            .is_some_and(|(_, item)| item.is_some())
    })
}

/// Restores the preceding observer when this scope exits.
impl Drop for ObserverScope {
    fn drop(&mut self) {
        OBSERVERS.with(|observers| {
            let mut observers = observers.borrow_mut();
            if let Some(position) = observers
                .iter()
                .rposition(|(scope_id, _)| Rc::ptr_eq(scope_id, &self.scope_id))
            {
                observers.remove(position);
            }
        });
    }
}

fn active_observer() -> Option<fn(MacVolumeObservation)> {
    OBSERVERS.with(|observers| {
        observers
            .borrow()
            .last()
            .and_then(|(_, observer)| *observer)
    })
}

/// Identità nativa VolumeUUID di un volume macOS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacVolumeUuid(String);

/// Espone il VolumeUUID nativo senza convertirlo in un identificatore diverso.
impl MacVolumeUuid {
    /// Restituisce l'identità nativa del volume senza convertirla in UUID Linux.
    #[must_use]
    pub fn as_str(&self) -> &str {
        if let Some(observer) = active_observer() {
            observer(MacVolumeObservation::FunctionEnter {
                function: "MacVolumeUuid::as_str",
            });
            let value = &self.0;
            observer(MacVolumeObservation::FunctionExit {
                function: "MacVolumeUuid::as_str",
            });
            value
        } else {
            &self.0
        }
    }

    /// Variante osservabile per il trace dell'applicazione.
    #[must_use]
    pub fn as_str_with_observer(&self, mut observer: impl FnMut(MacVolumeObservation)) -> &str {
        observer(MacVolumeObservation::FunctionEnter {
            function: "MacVolumeUuid::as_str_with_observer",
        });
        let value = &self.0;
        observer(MacVolumeObservation::FunctionExit {
            function: "MacVolumeUuid::as_str_with_observer",
        });
        value
    }
}

/// Metadati in sola lettura del volume macOS che contiene il target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacVolumeInfo {
    /// Punto di mount restituito dal kernel macOS.
    pub mount_point: std::path::PathBuf,
    /// Identità VolumeUUID restituita da `diskutil`.
    pub identity: Option<MacVolumeUuid>,
    /// Tipo filesystem restituito dal kernel macOS.
    pub filesystem: String,
    /// Byte disponibili per il chiamante sul filesystem.
    pub available_bytes: u64,
}

/// Osservazione sintetica di una chiamata nativa o al tool `diskutil`.
///
/// L'output di `diskutil` contiene metadati privati del volume e i byte già
/// catturati dal processo; non viene eseguita una lettura aggiuntiva.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MacVolumeObservation {
    /// Ingresso in una funzione dell'adattatore; argomenti omessi.
    FunctionEnter { function: &'static str },
    /// Uscita da una funzione dell'adattatore; risultato omesso.
    FunctionExit { function: &'static str },
    /// Esito di `statfs` e proiezione dei campi leggibili del kernel.
    Statfs {
        target: PathBuf,
        /// Microsecondi misurati attorno alla chiamata `statfs`.
        duration_micros: u64,
        success: bool,
        mount_point: Option<PathBuf>,
        filesystem: Option<String>,
        available_bytes: Option<u64>,
        error_code: Option<i32>,
    },
    /// Esito di `diskutil info -plist` e byte stdout/stderr del processo.
    Diskutil {
        mount_point: PathBuf,
        /// Microsecondi misurati attorno a spawn, esecuzione e cattura output.
        duration_micros: u64,
        success: bool,
        exit_code: Option<i32>,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        error_code: Option<i32>,
    },
    /// Parsing dei byte restituiti da `diskutil info -plist`.
    PlistParse {
        xml: Vec<u8>,
        duration_micros: u64,
        success: bool,
        volume_uuid: Option<String>,
        error_kind: Option<std::io::ErrorKind>,
        error_message: Option<String>,
    },
}

#[cfg(any(target_os = "macos", test))]
fn measure_call<T>(call: impl FnOnce() -> T) -> (T, u64) {
    if let Some(mut observer) = active_observer() {
        observer(MacVolumeObservation::FunctionEnter {
            function: "measure_call",
        });
        let result = measure_call_with_observer(call, &mut observer);
        observer(MacVolumeObservation::FunctionExit {
            function: "measure_call",
        });
        result
    } else {
        measure_call_with_observer(call, |_| {})
    }
}

#[cfg(any(target_os = "macos", test))]
fn measure_call_with_observer<T>(
    call: impl FnOnce() -> T,
    mut observer: impl FnMut(MacVolumeObservation),
) -> (T, u64) {
    observer(MacVolumeObservation::FunctionEnter {
        function: "measure_call_with_observer",
    });
    let started = Instant::now();
    let result = call();
    let duration_micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    observer(MacVolumeObservation::FunctionExit {
        function: "measure_call_with_observer",
    });
    (result, duration_micros)
}

/// Legge i metadati di un volume già montato senza scriverci.
///
/// Il target deve essere una directory esistente. Un VolumeUUID assente viene
/// riportato come non disponibile; volume smontato ed errori sono espliciti.
#[cfg(target_os = "macos")]
pub fn inspect(target: &Path) -> io::Result<MacVolumeInfo> {
    if let Some(mut observer) = active_observer() {
        observer(MacVolumeObservation::FunctionEnter {
            function: "inspect",
        });
        let result = inspect_with_observer(target, &mut observer);
        observer(MacVolumeObservation::FunctionExit {
            function: "inspect",
        });
        result
    } else {
        inspect_with_observer(target, |_| {})
    }
}

/// Variante osservabile di [`inspect`] per il logger dell'applicazione.
///
/// Il callback riceve l'esito dei confini `statfs` e `diskutil`. La API
/// ordinaria `inspect` usa l'eventuale observer attivo nel thread, altrimenti
/// un callback vuoto.
#[cfg(target_os = "macos")]
pub fn inspect_with_observer(
    target: &Path,
    mut observer: impl FnMut(MacVolumeObservation),
) -> io::Result<MacVolumeInfo> {
    observer(MacVolumeObservation::FunctionEnter {
        function: "inspect_with_observer",
    });
    let result = (|| {
        if !target.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "il target macOS deve essere una directory esistente",
            ));
        }
        let absolute_target = target.canonicalize()?;
        let (mount_point, filesystem, available_bytes) =
            ffi::inspect_statfs(&absolute_target, &mut observer)?;

        let (output_result, duration_micros) = measure_call_with_observer(
            || {
                Command::new("/usr/sbin/diskutil")
                    .args(["info", "-plist"])
                    .arg(&mount_point)
                    .output()
            },
            &mut observer,
        );
        let output = match output_result {
            Ok(output) => {
                observer(MacVolumeObservation::Diskutil {
                    mount_point: mount_point.clone(),
                    duration_micros,
                    success: output.status.success(),
                    exit_code: output.status.code(),
                    stdout: output.stdout.clone(),
                    stderr: output.stderr.clone(),
                    error_code: None,
                });
                output
            }
            Err(error) => {
                observer(MacVolumeObservation::Diskutil {
                    mount_point: mount_point.clone(),
                    duration_micros,
                    success: false,
                    exit_code: None,
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    error_code: error.raw_os_error(),
                });
                return Err(error);
            }
        };
        if !output.status.success() {
            return Err(io::Error::other(
                "diskutil non ha restituito i metadati del volume",
            ));
        }
        let volume_uuid = parse_volume_uuid_plist_with_observer(&output.stdout, &mut observer)?;
        Ok(MacVolumeInfo {
            mount_point,
            identity: volume_uuid.map(MacVolumeUuid),
            filesystem,
            available_bytes,
        })
    })();
    observer(MacVolumeObservation::FunctionExit {
        function: "inspect_with_observer",
    });
    result
}

#[cfg(any(target_os = "macos", test))]
fn parse_volume_uuid_plist(xml: &[u8]) -> io::Result<Option<String>> {
    if let Some(mut observer) = active_observer() {
        observer(MacVolumeObservation::FunctionEnter {
            function: "parse_volume_uuid_plist",
        });
        let result = parse_volume_uuid_plist_with_observer(xml, &mut observer);
        observer(MacVolumeObservation::FunctionExit {
            function: "parse_volume_uuid_plist",
        });
        result
    } else {
        parse_volume_uuid_plist_with_observer(xml, |_| {})
    }
}

#[cfg(any(target_os = "macos", test))]
fn parse_volume_uuid_plist_with_observer(
    xml: &[u8],
    mut observer: impl FnMut(MacVolumeObservation),
) -> io::Result<Option<String>> {
    observer(MacVolumeObservation::FunctionEnter {
        function: "parse_volume_uuid_plist_with_observer",
    });
    let started = Instant::now();
    let result = parse_volume_uuid_plist_xml_with_observer(xml, &mut observer);
    observer(MacVolumeObservation::PlistParse {
        xml: xml.to_vec(),
        duration_micros: u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
        success: result.is_ok(),
        volume_uuid: result.as_ref().ok().and_then(Clone::clone),
        error_kind: result.as_ref().err().map(io::Error::kind),
        error_message: result.as_ref().err().map(ToString::to_string),
    });
    observer(MacVolumeObservation::FunctionExit {
        function: "parse_volume_uuid_plist_with_observer",
    });
    result
}

#[cfg(any(target_os = "macos", test))]
fn parse_volume_uuid_plist_xml_with_observer(
    xml: &[u8],
    mut observer: impl FnMut(MacVolumeObservation),
) -> io::Result<Option<String>> {
    observer(MacVolumeObservation::FunctionEnter {
        function: "parse_volume_uuid_plist_xml_with_observer",
    });
    let result = (|| {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_reader(xml);
        reader.config_mut().trim_text(true);
        let mut buffer = Vec::new();
        let mut reading_key = false;
        let mut reading_uuid = false;
        let mut next_key_is_uuid = false;
        let mut root_seen = false;
        let mut depth = 0_u32;
        let mut volume_uuid = None;
        loop {
            match reader.read_event_into(&mut buffer) {
                Ok(Event::Start(element)) => {
                    let name = element.local_name();
                    root_seen |= name.as_ref() == b"plist";
                    depth = depth.saturating_add(1);
                    if name.as_ref() == b"key" {
                        reading_key = true;
                    } else if name.as_ref() == b"string" {
                        reading_uuid = next_key_is_uuid;
                        next_key_is_uuid = false;
                    }
                }
                Ok(Event::Empty(element)) => {
                    root_seen |= element.local_name().as_ref() == b"plist";
                }
                Ok(Event::Text(text)) if reading_key => {
                    let value = text
                        .xml_content(quick_xml::XmlVersion::Explicit1_0)
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    next_key_is_uuid = value == "VolumeUUID";
                    reading_key = false;
                }
                Ok(Event::Text(text)) if reading_uuid => {
                    let value = text
                        .xml_content(quick_xml::XmlVersion::Explicit1_0)
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    if value.is_empty() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "VolumeUUID macOS vuoto",
                        ));
                    }
                    volume_uuid = Some(value.into_owned());
                    reading_uuid = false;
                }
                Ok(Event::End(element)) => {
                    if element.local_name().as_ref() == b"string" {
                        reading_uuid = false;
                    }
                    depth = depth.checked_sub(1).ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidData, "chiusura plist non valida")
                    })?;
                }
                Ok(Event::Eof) => break,
                Ok(_) => {}
                Err(error) => return Err(io::Error::new(io::ErrorKind::InvalidData, error)),
            }
            buffer.clear();
        }
        if !root_seen || depth != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "property list diskutil incompleta o non valida",
            ));
        }
        Ok(volume_uuid)
    })();
    observer(MacVolumeObservation::FunctionExit {
        function: "parse_volume_uuid_plist_xml_with_observer",
    });
    result
}

#[cfg(test)]
mod tests {
    use super::{
        MacVolumeObservation, MacVolumeUuid, measure_call, measure_call_with_observer,
        observer_scope, parse_volume_uuid_plist, parse_volume_uuid_plist_with_observer,
    };
    use std::cell::RefCell;
    use std::io::ErrorKind;

    thread_local! {
        static OBSERVED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static OBSERVED_FUNCTIONS: RefCell<Vec<(bool, &'static str)>> = const { RefCell::new(Vec::new()) };
    }

    fn record_outer(observation: MacVolumeObservation) {
        record("outer", observation);
    }

    fn record_inner(observation: MacVolumeObservation) {
        record("inner", observation);
    }

    fn record_functions(observation: MacVolumeObservation) {
        let event = match observation {
            MacVolumeObservation::FunctionEnter { function } => Some((true, function)),
            MacVolumeObservation::FunctionExit { function } => Some((false, function)),
            _ => None,
        };
        if let Some(event) = event {
            OBSERVED_FUNCTIONS.with(|observed| observed.borrow_mut().push(event));
        }
    }

    fn take_observed_functions() -> Vec<(bool, &'static str)> {
        OBSERVED_FUNCTIONS.with(|observed| std::mem::take(&mut *observed.borrow_mut()))
    }

    fn record(label: &str, observation: MacVolumeObservation) {
        let (edge, function) = match observation {
            MacVolumeObservation::FunctionEnter { function } => ("enter", function),
            MacVolumeObservation::FunctionExit { function } => ("exit", function),
            _ => ("other", "other"),
        };
        if function != "MacVolumeUuid::as_str" {
            return;
        }
        OBSERVED.with(|observed| {
            observed
                .borrow_mut()
                .push(format!("{label}:{edge}:{function}"))
        });
    }

    fn take_observed() -> Vec<String> {
        OBSERVED.with(|observed| std::mem::take(&mut *observed.borrow_mut()))
    }

    #[test]
    fn direct_getter_uses_scoped_observer_and_restores_nested_mask() {
        let identity = MacVolumeUuid("SYNTHETIC-UUID".to_owned());
        assert_eq!(identity.as_str(), "SYNTHETIC-UUID");
        assert!(take_observed().is_empty());

        let outer = observer_scope(Some(record_outer));
        assert!(super::has_active_observer());
        assert_eq!(identity.as_str(), "SYNTHETIC-UUID");
        {
            let _masked = observer_scope(None);
            assert!(!super::has_active_observer());
            assert_eq!(identity.as_str(), "SYNTHETIC-UUID");
        }
        assert!(super::has_active_observer());
        {
            let _inner = observer_scope(Some(record_inner));
            assert_eq!(identity.as_str(), "SYNTHETIC-UUID");
        }
        assert_eq!(identity.as_str(), "SYNTHETIC-UUID");
        drop(outer);
        assert!(!super::has_active_observer());
        assert_eq!(
            take_observed(),
            [
                "outer:enter:MacVolumeUuid::as_str",
                "outer:exit:MacVolumeUuid::as_str",
                "inner:enter:MacVolumeUuid::as_str",
                "inner:exit:MacVolumeUuid::as_str",
                "outer:enter:MacVolumeUuid::as_str",
                "outer:exit:MacVolumeUuid::as_str",
            ]
        );
    }

    #[test]
    fn explicit_getter_observer_does_not_duplicate_to_ambient_observer() {
        let identity = MacVolumeUuid("SYNTHETIC-UUID".to_owned());
        let _ambient = observer_scope(Some(record_outer));
        let mut explicit = Vec::new();
        assert_eq!(
            identity.as_str_with_observer(|observation| explicit.push(observation)),
            "SYNTHETIC-UUID"
        );
        assert!(take_observed().is_empty());
        assert_eq!(explicit.len(), 2);
    }

    #[test]
    fn direct_private_wrappers_and_observer_helpers_have_distinct_balanced_spans() {
        let _scope = observer_scope(Some(record_functions));
        assert_eq!(measure_call(|| 17).0, 17);
        let plist = b"<plist><dict><key>VolumeUUID</key><string>SYNTHETIC</string></dict></plist>";
        assert_eq!(
            parse_volume_uuid_plist(plist).unwrap().as_deref(),
            Some("SYNTHETIC")
        );

        assert_eq!(
            take_observed_functions(),
            [
                (true, "measure_call"),
                (true, "measure_call_with_observer"),
                (false, "measure_call_with_observer"),
                (false, "measure_call"),
                (true, "parse_volume_uuid_plist"),
                (true, "parse_volume_uuid_plist_with_observer"),
                (true, "parse_volume_uuid_plist_xml_with_observer"),
                (false, "parse_volume_uuid_plist_xml_with_observer"),
                (false, "parse_volume_uuid_plist_with_observer"),
                (false, "parse_volume_uuid_plist"),
            ]
        );

        let mut explicit = Vec::new();
        assert_eq!(
            measure_call_with_observer(|| 23, |observation| explicit.push(observation)).0,
            23
        );
        assert!(matches!(
            explicit.as_slice(),
            [
                MacVolumeObservation::FunctionEnter {
                    function: "measure_call_with_observer"
                },
                MacVolumeObservation::FunctionExit {
                    function: "measure_call_with_observer"
                }
            ]
        ));
    }

    #[test]
    fn extracts_the_volume_uuid_from_diskutil_property_list() {
        let plist = br#"<?xml version="1.0" encoding="UTF-8"?>
            <plist version="1.0"><dict>
            <key>FilesystemName</key><string>ExFAT</string>
            <key>VolumeUUID</key><string>ABCD-1234</string>
            </dict></plist>"#;
        assert_eq!(
            parse_volume_uuid_plist(plist).unwrap().as_deref(),
            Some("ABCD-1234")
        );
    }

    #[test]
    fn represents_missing_volume_uuid_and_rejects_malformed_property_lists() {
        assert_eq!(
            parse_volume_uuid_plist(b"<plist><dict/></plist>").unwrap(),
            None
        );
        assert_eq!(
            parse_volume_uuid_plist(b"<plist><").unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(
            parse_volume_uuid_plist(b"not xml").unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(
            parse_volume_uuid_plist(b"<plist><dict><key>VolumeUUID</key><string>ID</string>")
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
    }

    #[test]
    fn observed_parser_reports_synthetic_input_result_and_duration() {
        let plist =
            br#"<plist><dict><key>VolumeUUID</key><string>SYNTHETIC-UUID</string></dict></plist>"#;
        let mut observations = Vec::new();
        let parsed = parse_volume_uuid_plist_with_observer(plist, |observation| {
            observations.push(observation);
        })
        .expect("plist sintetica valida");

        assert_eq!(parsed.as_deref(), Some("SYNTHETIC-UUID"));
        assert!(matches!(
            observations.get(3),
            Some(MacVolumeObservation::PlistParse {
                xml,
                duration_micros: _,
                success: true,
                volume_uuid: Some(uuid),
                error_kind: None,
                error_message: None,
            }) if xml == plist && uuid == "SYNTHETIC-UUID"
        ));
        assert!(matches!(
            observations.first(),
            Some(MacVolumeObservation::FunctionEnter {
                function: "parse_volume_uuid_plist_with_observer"
            })
        ));
        assert!(matches!(
            observations.last(),
            Some(MacVolumeObservation::FunctionExit {
                function: "parse_volume_uuid_plist_with_observer"
            })
        ));

        let mut failed = Vec::new();
        assert!(
            parse_volume_uuid_plist_with_observer(b"<plist><", |observation| {
                failed.push(observation);
            })
            .is_err()
        );
        assert!(matches!(
            failed.iter().find(|observation| matches!(
                observation,
                MacVolumeObservation::PlistParse { .. }
            )),
            Some(MacVolumeObservation::PlistParse {
                xml,
                success: false,
                volume_uuid: None,
                error_kind: Some(ErrorKind::InvalidData),
                error_message: Some(_),
                ..
            }) if xml == b"<plist><"
        ));
    }

    #[test]
    fn measured_call_includes_synthetic_call_duration() {
        let (value, duration_micros) = measure_call(|| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            23
        });

        assert_eq!(value, 23);
        assert!(duration_micros >= 1_000);
    }
}
