//! Dynamically scoped session propagation for synchronous instrumented code.

use std::cell::RefCell;
use std::sync::Arc;

use super::{Operation, Session};

struct ActiveContext {
    session: Session,
    operation_id: Option<u64>,
}

thread_local! {
    static CURRENT: RefCell<Vec<ActiveContext>> = const { RefCell::new(Vec::new()) };
}

struct ScopeGuard;

/// Restores the previous thread-local session when a scope exits.
impl Drop for ScopeGuard {
    fn drop(&mut self) {
        CURRENT.with(|sessions| {
            sessions.borrow_mut().pop();
        });
    }
}

/// Installs and retrieves the session associated with the current thread.
impl Session {
    /// Runs synchronous code with this session available to instrumentation.
    ///
    /// Nested scopes restore the previous session, including during unwinding.
    /// A newly spawned thread does not inherit the scope: pass a cloned session
    /// to the worker and enter its scope explicitly.
    pub fn scoped<R>(&self, action: impl FnOnce() -> R) -> R {
        self.scoped_with_operation(None, action)
    }

    pub(super) fn scoped_with_operation<R>(
        &self,
        operation_id: Option<u64>,
        action: impl FnOnce() -> R,
    ) -> R {
        CURRENT.with(|sessions| {
            sessions.borrow_mut().push(ActiveContext {
                session: self.clone(),
                operation_id,
            })
        });
        let _guard = ScopeGuard;
        let _macos_span_scope = crate::macos_volume::observer_span_scope();
        let _windows_span_scope = crate::windows_volume::observer_span_scope();
        let macos_observer = self.trace_enabled().then_some(
            crate::macos_volume::trace_macos_observation
                as fn(sanikey_macos_volume::MacVolumeObservation),
        );
        let _macos_observer_scope = sanikey_macos_volume::observer_scope(macos_observer);
        let windows_observer = self.trace_enabled().then_some(
            crate::windows_volume::trace_windows_observation
                as fn(sanikey_windows_volume::WindowsVolumeObservation),
        );
        let _windows_observer_scope = sanikey_windows_volume::observer_scope(windows_observer);
        action()
    }

    /// Returns the current thread's innermost scoped session, if any.
    #[must_use]
    pub fn current() -> Option<Self> {
        CURRENT.with(|sessions| {
            sessions
                .borrow()
                .last()
                .map(|active| active.session.clone())
        })
    }
}

/// Runs an operation with its session available in the current thread.
impl Operation {
    /// Runs code with this operation's session and identifier as context.
    pub fn scoped<R>(&self, action: impl FnOnce() -> R) -> R {
        self.session.scoped_with_operation(Some(self.id), action)
    }
}

pub(super) fn current_operation_id(session: &Session) -> Option<u64> {
    CURRENT.with(|sessions| {
        sessions
            .borrow()
            .iter()
            .rev()
            .find(|active| Arc::ptr_eq(&active.session.state, &session.state))
            .and_then(|active| active.operation_id)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::Session;
    use crate::logging::{
        Activity, Component, Level, Outcome, TraceField, TraceValue, trace_current,
    };

    #[test]
    fn scopes_restore_after_nesting_and_unwinding_and_are_not_inherited() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-context-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (outer, outer_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Events)
                .unwrap();
        let (inner, inner_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        assert!(Session::current().is_none());
        assert!(!sanikey_macos_volume::has_active_observer());
        assert!(!sanikey_windows_volume::has_active_observer());
        outer.scoped(|| {
            assert!(!Session::current().unwrap().trace_enabled());
            assert!(!sanikey_macos_volume::has_active_observer());
            assert!(!sanikey_windows_volume::has_active_observer());
            let result = std::panic::catch_unwind(|| {
                inner.scoped(|| {
                    assert!(Session::current().unwrap().trace_enabled());
                    assert!(sanikey_macos_volume::has_active_observer());
                    assert!(sanikey_windows_volume::has_active_observer());
                    outer.scoped(|| {
                        assert!(!Session::current().unwrap().trace_enabled());
                        assert!(!sanikey_macos_volume::has_active_observer());
                        assert!(!sanikey_windows_volume::has_active_observer());
                    });
                    assert!(sanikey_macos_volume::has_active_observer());
                    assert!(sanikey_windows_volume::has_active_observer());
                    assert!(
                        std::thread::spawn({
                            let child_session = inner.clone();
                            move || {
                                assert!(Session::current().is_none());
                                assert!(!sanikey_macos_volume::has_active_observer());
                                assert!(!sanikey_windows_volume::has_active_observer());
                                child_session.scoped(|| {
                                    assert!(sanikey_macos_volume::has_active_observer());
                                    assert!(sanikey_windows_volume::has_active_observer());
                                });
                                assert!(!sanikey_macos_volume::has_active_observer());
                                assert!(!sanikey_windows_volume::has_active_observer());
                                Session::current().is_none()
                            }
                        })
                        .join()
                        .unwrap()
                    );
                    panic!("synthetic failure");
                })
            });
            assert!(result.is_err());
            assert!(!Session::current().unwrap().trace_enabled());
            assert!(!sanikey_macos_volume::has_active_observer());
            assert!(!sanikey_windows_volume::has_active_observer());
        });
        assert!(Session::current().is_none());
        assert!(!sanikey_macos_volume::has_active_observer());
        assert!(!sanikey_windows_volume::has_active_observer());
        drop((outer, inner));
        fs::remove_file(outer_path).unwrap();
        fs::remove_file(inner_path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn trace_scope_restores_context_and_allows_finish_inside_scope() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-trace-context-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("create synthetic trace session");
        session.scoped(|| {
            assert!(Session::current().is_some());
            let operation = session
                .start_operation(Component::Core, Activity::Build)
                .expect("start synthetic operation");
            operation.scoped(|| {
                assert!(Session::current().is_some());
                let span = trace_current(Component::Core, "logging::test_scope_action", || {
                    vec![TraceField::new("state", TraceValue::data("inside_scope"))]
                })
                .expect("span nel contesto operazione");
                span.finish(TraceValue::data("returned"))
                    .expect("chiusura span sintetico");
                session.scoped(|| {
                    crate::macos_volume::trace_macos_observation(
                        sanikey_macos_volume::MacVolumeObservation::FunctionEnter {
                            function: "macos_volume::nested_session_adapter_call",
                        },
                    );
                    crate::macos_volume::trace_macos_observation(
                        sanikey_macos_volume::MacVolumeObservation::FunctionExit {
                            function: "macos_volume::nested_session_adapter_call",
                        },
                    );
                    crate::windows_volume::trace_windows_observation(
                        sanikey_windows_volume::WindowsVolumeObservation::FunctionEnter {
                            function: "windows_volume::nested_session_adapter_call",
                        },
                    );
                    crate::windows_volume::trace_windows_observation(
                        sanikey_windows_volume::WindowsVolumeObservation::FunctionExit {
                            function: "windows_volume::nested_session_adapter_call",
                        },
                    );
                });
                crate::macos_volume::trace_macos_observation(
                    sanikey_macos_volume::MacVolumeObservation::FunctionEnter {
                        function: "macos_volume::operation_adapter_call",
                    },
                );
                crate::macos_volume::trace_macos_observation(
                    sanikey_macos_volume::MacVolumeObservation::FunctionExit {
                        function: "macos_volume::operation_adapter_call",
                    },
                );
            });
            operation
                .finish(Outcome::Succeeded)
                .expect("finish synthetic operation");
            session
                .finish(Component::Core)
                .expect("finish trace session inside scope");
            assert!(!session.has_failed());
        });
        assert!(Session::current().is_none());

        let records: Vec<serde_json::Value> = fs::read_to_string(&path)
            .expect("read synthetic trace")
            .lines()
            .map(|line| serde_json::from_str(line).expect("parse trace record"))
            .collect();
        assert!(records.iter().any(|record| {
            record["type"] == "function_enter"
                && record["function"] == "logging::test_scope_action"
                && record["operation_id"] == 1
        }));
        assert!(records.iter().any(|record| record["event"] == "finished"));
        for function in [
            "macos_volume::nested_session_adapter_call",
            "windows_volume::nested_session_adapter_call",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .expect("span adapter nella scope Session annidata");
            assert!(entry["operation_id"].is_null());
            assert!(records.iter().any(|record| {
                record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
            }));
        }
        let operation_adapter_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "macos_volume::operation_adapter_call"
            })
            .expect("span adapter nel contesto operazione");
        assert_eq!(operation_adapter_entry["operation_id"], 1);
        assert!(!records.iter().any(|record| {
            record["type"] == "function_enter"
                && record["function"].as_str().is_some_and(|function| {
                    function.starts_with("logging::Session::scoped")
                        || function == "logging::Operation::scoped"
                        || function == "logging::ScopeGuard::drop"
                })
        }));
        drop(session);
        fs::remove_file(path).expect("remove synthetic trace");
        fs::remove_dir(directory).expect("remove synthetic trace directory");
    }
}
