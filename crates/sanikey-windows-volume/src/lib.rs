//! Confine sicuro per la lettura Windows dei metadati volume via Win32.

#![deny(unsafe_code)]

#[cfg(any(windows, test))]
use std::io;
use std::marker::PhantomData;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(any(windows, test))]
use std::time::Instant;
use std::{cell::RefCell, thread_local};

#[cfg(windows)]
#[allow(unsafe_code)]
mod ffi;

type ObserverEntry = (Rc<()>, Option<fn(WindowsVolumeObservation)>);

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
pub fn observer_scope(observer: Option<fn(WindowsVolumeObservation)>) -> ObserverScope {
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

fn active_observer() -> Option<fn(WindowsVolumeObservation)> {
    OBSERVERS.with(|observers| {
        observers
            .borrow()
            .last()
            .and_then(|(_, observer)| *observer)
    })
}

/// Identità Volume GUID restituita dal volume manager di Windows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowsVolumeGuidPath(String);

/// Espone il Volume GUID path nella forma nativa di Windows.
impl WindowsVolumeGuidPath {
    /// Restituisce il Volume GUID path nella forma nativa restituita da Windows.
    #[must_use]
    pub fn as_str(&self) -> &str {
        if let Some(observer) = active_observer() {
            let mut observer = observer;
            observe_function(&mut observer, "WindowsVolumeGuidPath::as_str", || &self.0)
        } else {
            &self.0
        }
    }

    /// Variante osservabile di [`Self::as_str`] per il logger applicativo.
    pub fn as_str_with_observer(&self, mut observer: impl FnMut(WindowsVolumeObservation)) -> &str {
        observe_function(
            &mut observer,
            "WindowsVolumeGuidPath::as_str_with_observer",
            || &self.0,
        )
    }
}

/// Metadati in sola lettura del volume Windows contenente il target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowsVolumeInfo {
    /// Percorso di mount del volume, normalmente una lettera con barra finale.
    pub mount_path: PathBuf,
    /// Identità nativa; non è un UUID filesystem né un seriale di formattazione.
    pub identity: WindowsVolumeGuidPath,
    /// Nome filesystem restituito da `GetVolumeInformationW`.
    pub filesystem: String,
    /// Byte disponibili per il chiamante restituiti da `GetDiskFreeSpaceExW`.
    pub available_bytes: u64,
}

/// Osservazione sintetica di una singola chiamata Win32 effettuata da `inspect`.
///
/// I dati rappresentano input e output restituiti dall'API; non includono
/// contenuti del filesystem né handle nativi.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WindowsVolumeObservation {
    /// Ingresso in una funzione dell'adattatore.
    FunctionEnter { function: &'static str },
    /// Uscita da una funzione dell'adattatore.
    FunctionExit { function: &'static str },
    /// Ricerca del mount path che contiene il target.
    VolumePath {
        target: PathBuf,
        /// Microsecondi misurati attorno alla chiamata Win32.
        duration_micros: u64,
        success: bool,
        mount_path: Option<PathBuf>,
        error_code: Option<i32>,
    },
    /// Lettura del Volume GUID associato al mount path.
    VolumeGuid {
        mount_path: PathBuf,
        /// Microsecondi misurati attorno alla chiamata Win32.
        duration_micros: u64,
        success: bool,
        volume_guid_path: Option<String>,
        error_code: Option<i32>,
    },
    /// Lettura del nome filesystem.
    Filesystem {
        mount_path: PathBuf,
        /// Microsecondi misurati attorno alla chiamata Win32.
        duration_micros: u64,
        success: bool,
        filesystem: Option<String>,
        error_code: Option<i32>,
    },
    /// Lettura dello spazio disponibile per il chiamante.
    AvailableSpace {
        target: PathBuf,
        /// Microsecondi misurati attorno alla chiamata Win32.
        duration_micros: u64,
        success: bool,
        available_bytes: Option<u64>,
        error_code: Option<i32>,
    },
}

pub(crate) fn observe_function<T>(
    observer: &mut impl FnMut(WindowsVolumeObservation),
    function: &'static str,
    call: impl FnOnce() -> T,
) -> T {
    observer(WindowsVolumeObservation::FunctionEnter { function });
    let result = call();
    observer(WindowsVolumeObservation::FunctionExit { function });
    result
}

#[cfg(any(windows, test))]
fn measure_call<T>(
    observer: &mut impl FnMut(WindowsVolumeObservation),
    call: impl FnOnce() -> T,
) -> (T, u64) {
    observe_function(observer, "measure_call", || {
        let started = Instant::now();
        let result = call();
        let duration_micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        (result, duration_micros)
    })
}

/// Provides access to the inspected Windows volume properties.
impl WindowsVolumeInfo {
    #[cfg(windows)]
    pub(crate) fn from_api_parts(
        mount_path: PathBuf,
        volume_guid_path: String,
        filesystem: String,
        available_bytes: u64,
        observer: &mut impl FnMut(WindowsVolumeObservation),
    ) -> Self {
        observe_function(observer, "WindowsVolumeInfo::from_api_parts", || Self {
            mount_path,
            identity: WindowsVolumeGuidPath(volume_guid_path),
            filesystem,
            available_bytes,
        })
    }
}

/// Legge metadati di volume senza creare directory o scrivere sul filesystem.
///
/// Il target deve già esistere. Su piattaforme diverse da Windows l'adattatore
/// nativo non è disponibile.
#[cfg(windows)]
pub fn inspect(target: &Path) -> io::Result<WindowsVolumeInfo> {
    if let Some(mut observer) = active_observer() {
        observer(WindowsVolumeObservation::FunctionEnter {
            function: "inspect",
        });
        let result = inspect_with_observer(target, &mut observer);
        observer(WindowsVolumeObservation::FunctionExit {
            function: "inspect",
        });
        result
    } else {
        inspect_with_observer(target, |_| {})
    }
}

/// Variante osservabile di [`inspect`] per il logger dell'applicazione.
///
/// Il callback riceve una voce per ogni chiamata Win32 raggiunta. `inspect`
/// rimane la API ordinaria e usa l'eventuale observer attivo nel thread;
/// in sua assenza usa un callback vuoto.
#[cfg(windows)]
pub fn inspect_with_observer(
    target: &Path,
    observer: impl FnMut(WindowsVolumeObservation),
) -> io::Result<WindowsVolumeInfo> {
    let mut observer = observer;
    observer(WindowsVolumeObservation::FunctionEnter {
        function: "inspect_with_observer",
    });
    let result = if !target.is_dir() {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "il target Windows deve essere una directory esistente",
        ))
    } else {
        target
            .canonicalize()
            .and_then(|absolute_target| ffi::inspect(&absolute_target, &mut observer))
    };
    observer(WindowsVolumeObservation::FunctionExit {
        function: "inspect_with_observer",
    });
    result
}

#[cfg(any(windows, test))]
fn terminated_wide<'a>(
    buffer: &'a [u16],
    observer: &mut impl FnMut(WindowsVolumeObservation),
) -> io::Result<&'a [u16]> {
    observe_function(observer, "terminated_wide", || {
        let end = buffer.iter().position(|unit| *unit == 0).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "risposta Win32 senza terminatore UTF-16",
            )
        })?;
        Ok(&buffer[..end])
    })
}

#[cfg(any(windows, test))]
fn wide_to_string(
    buffer: &[u16],
    observer: &mut impl FnMut(WindowsVolumeObservation),
) -> io::Result<String> {
    observer(WindowsVolumeObservation::FunctionEnter {
        function: "wide_to_string",
    });
    let result = terminated_wide(buffer, observer).and_then(|units| {
        String::from_utf16(units).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("UTF-16 Win32 non valido: {error}"),
            )
        })
    });
    observer(WindowsVolumeObservation::FunctionExit {
        function: "wide_to_string",
    });
    result
}

#[cfg(test)]
mod tests {
    use super::observer_scope;
    use super::{WindowsVolumeGuidPath, WindowsVolumeObservation, measure_call, wide_to_string};
    use std::cell::RefCell;
    use std::io::ErrorKind;

    thread_local! {
        static OBSERVED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn record_outer(observation: WindowsVolumeObservation) {
        record("outer", observation);
    }

    fn record_inner(observation: WindowsVolumeObservation) {
        record("inner", observation);
    }

    fn record(label: &str, observation: WindowsVolumeObservation) {
        let (edge, function) = match observation {
            WindowsVolumeObservation::FunctionEnter { function } => ("enter", function),
            WindowsVolumeObservation::FunctionExit { function } => ("exit", function),
            _ => ("other", "other"),
        };
        if function != "WindowsVolumeGuidPath::as_str" {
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
        let identity = WindowsVolumeGuidPath(r"\\?\Volume{SYNTHETIC}".to_owned());
        assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
        assert!(take_observed().is_empty());

        let outer = observer_scope(Some(record_outer));
        assert!(super::has_active_observer());
        assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
        {
            let _masked = observer_scope(None);
            assert!(!super::has_active_observer());
            assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
        }
        assert!(super::has_active_observer());
        {
            let _inner = observer_scope(Some(record_inner));
            assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
        }
        assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
        drop(outer);
        assert!(!super::has_active_observer());
        assert_eq!(
            take_observed(),
            [
                "outer:enter:WindowsVolumeGuidPath::as_str",
                "outer:exit:WindowsVolumeGuidPath::as_str",
                "inner:enter:WindowsVolumeGuidPath::as_str",
                "inner:exit:WindowsVolumeGuidPath::as_str",
                "outer:enter:WindowsVolumeGuidPath::as_str",
                "outer:exit:WindowsVolumeGuidPath::as_str",
            ]
        );
    }

    #[test]
    fn explicit_getter_observer_does_not_duplicate_to_ambient_observer() {
        let identity = WindowsVolumeGuidPath(r"\\?\Volume{SYNTHETIC}".to_owned());
        let _ambient = observer_scope(Some(record_outer));
        let mut explicit = Vec::new();
        assert_eq!(
            identity.as_str_with_observer(|observation| explicit.push(observation)),
            r"\\?\Volume{SYNTHETIC}"
        );
        assert!(take_observed().is_empty());
        assert_eq!(explicit.len(), 2);
        assert!(matches!(
            explicit.as_slice(),
            [
                WindowsVolumeObservation::FunctionEnter {
                    function: "WindowsVolumeGuidPath::as_str_with_observer"
                },
                WindowsVolumeObservation::FunctionExit {
                    function: "WindowsVolumeGuidPath::as_str_with_observer"
                }
            ]
        ));
    }

    #[test]
    fn decodes_null_terminated_utf16_and_rejects_malformed_output() {
        let mut observer = |_| {};
        assert_eq!(
            wide_to_string(&[b'X' as u16, 0], &mut observer).unwrap(),
            "X"
        );
        assert_eq!(wide_to_string(&[0x03a9, 0], &mut observer).unwrap(), "Ω");
        assert_eq!(
            wide_to_string(&[b'X' as u16], &mut observer)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(
            wide_to_string(&[0xd800, 0], &mut observer)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
    }

    #[test]
    fn measured_call_includes_synthetic_call_duration() {
        let mut observer = |_: WindowsVolumeObservation| {};
        let (value, duration_micros) = measure_call(&mut observer, || {
            std::thread::sleep(std::time::Duration::from_millis(2));
            17
        });

        assert_eq!(value, 17);
        assert!(duration_micros >= 1_000);
    }

    #[test]
    fn observed_volume_guid_getter_returns_value_and_balances_function_span() {
        let identity = WindowsVolumeGuidPath(r"\\?\Volume{SYNTHETIC}".to_owned());
        let mut observations = Vec::new();

        assert_eq!(
            identity.as_str_with_observer(|observation| observations.push(observation)),
            r"\\?\Volume{SYNTHETIC}"
        );
        assert_eq!(
            observations,
            [
                WindowsVolumeObservation::FunctionEnter {
                    function: "WindowsVolumeGuidPath::as_str_with_observer"
                },
                WindowsVolumeObservation::FunctionExit {
                    function: "WindowsVolumeGuidPath::as_str_with_observer"
                },
            ]
        );
        assert_eq!(identity.as_str(), r"\\?\Volume{SYNTHETIC}");
    }
}
