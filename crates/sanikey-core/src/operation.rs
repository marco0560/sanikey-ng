//! Typed operation outcomes, progress events, and cooperative cancellation.

use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use crate::logging::{
    Activity, Component, FailureCategory, Operation, Outcome, ProgressPhase, Session, TraceField,
    TraceOmission, TraceValue, trace_current, trace_sensitive_text,
};

thread_local! {
    static SECRET_ERROR_TRACE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(crate) struct SecretOperationTraceGuard {
    was_active: bool,
    _not_send: PhantomData<Rc<()>>,
}

/// Marks errors created in this scope as secret in their Trace projection.
impl SecretOperationTraceGuard {
    pub(crate) fn enter() -> Self {
        let was_active = SECRET_ERROR_TRACE_ACTIVE.with(|active| active.replace(true));
        Self {
            was_active,
            _not_send: PhantomData,
        }
    }
}

/// Restores the previous secret-classification state on scope exit.
impl Drop for SecretOperationTraceGuard {
    fn drop(&mut self) {
        SECRET_ERROR_TRACE_ACTIVE.with(|active| active.set(self.was_active));
    }
}

fn operation_error_trace_projection(message: &str) -> TraceValue {
    if SECRET_ERROR_TRACE_ACTIVE.with(Cell::get) {
        TraceValue::Secret
    } else {
        trace_sensitive_text(message)
    }
}

/// Stable machine-readable categories for application failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorCode {
    /// Invalid or unavailable configuration.
    Configuration,
    /// A repository privacy rule was violated.
    Privacy,
    /// A removable-volume operation failed validation.
    Usb,
}

/// Language tag used to render an optional operator-facing error message.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OperationLocale(&'static str);

/// Provides supported locale tags and exact-tag access for message rendering.
impl OperationLocale {
    /// Italian language tag.
    pub const ITALIAN: Self = Self("it");
    /// French language tag.
    pub const FRENCH: Self = Self("fr");
    /// Arabic language tag.
    pub const ARABIC: Self = Self("ar");
    /// English language tag.
    pub const ENGLISH: Self = Self("en");
    /// German language tag.
    pub const GERMAN: Self = Self("de");
    /// Spanish language tag.
    pub const SPANISH: Self = Self("es");
    /// Simplified Chinese language tag.
    pub const CHINESE: Self = Self("zh-Hans");

    /// Creates a locale from an exact, normalized language tag such as `fr` or `fr-CA`.
    #[must_use]
    pub const fn new(language_tag: &'static str) -> Self {
        Self(language_tag)
    }

    /// Returns the exact language tag used for template lookup.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// A localized message identified independently from its rendered text.
///
/// Add one template per supported locale. Argument values are opaque and are
/// not copied into Trace; the original error message and its caller-provided
/// Trace projection remain the only diagnostic payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalizedMessage {
    id: OperationMessageId,
    templates: Vec<(OperationLocale, &'static str)>,
    arguments: Vec<(&'static str, String)>,
}

/// Stable identifier for a message shared by localized templates.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OperationMessageId(&'static str);

/// Creates and exposes a stable machine identifier for localized text.
impl OperationMessageId {
    /// Creates a stable message identifier, conventionally a dotted machine key.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// Returns the stable machine identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Builds localized templates and renders their named arguments.
impl LocalizedMessage {
    /// Creates a message with a stable identifier and no locale templates.
    #[must_use]
    pub fn new(id: OperationMessageId) -> Self {
        Self {
            id,
            templates: Vec::new(),
            arguments: Vec::new(),
        }
    }

    /// Adds or replaces the template for one exact locale tag.
    #[must_use]
    pub fn with_template(mut self, locale: OperationLocale, template: &'static str) -> Self {
        if let Some((_, current)) = self
            .templates
            .iter_mut()
            .find(|(current_locale, _)| *current_locale == locale)
        {
            *current = template;
        } else {
            self.templates.push((locale, template));
        }
        self
    }

    /// Adds an opaque value for a named `{placeholder}` in both templates.
    #[must_use]
    pub fn with_argument(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.arguments.push((name, value.into()));
        self
    }

    fn render(
        &self,
        locale: OperationLocale,
        nested_errors: &[(&'static str, Box<OperationError>)],
    ) -> Option<String> {
        let template = self
            .templates
            .iter()
            .find_map(|(candidate, template)| (*candidate == locale).then_some(*template))?;
        let mut output = String::with_capacity(template.len());
        let mut remaining = template;
        while let Some(open) = remaining.find('{') {
            output.push_str(&remaining[..open]);
            let placeholder = &remaining[open..];
            let Some(close_offset) = placeholder.find('}') else {
                output.push_str(placeholder);
                return Some(output);
            };
            let token = &placeholder[..=close_offset];
            let name = &placeholder[1..close_offset];
            if let Some((_, value)) = self.arguments.iter().find(|(key, _)| *key == name) {
                output.push_str(value);
            } else if let Some((_, error)) = nested_errors.iter().find(|(key, _)| *key == name) {
                output.push_str(
                    &error
                        .localized_message(locale)
                        .unwrap_or_else(|| error.message().to_owned()),
                );
            } else {
                output.push_str(token);
            }
            remaining = &placeholder[close_offset + 1..];
        }
        output.push_str(remaining);
        Some(output)
    }

    /// Renders this message without nested error placeholders.
    #[must_use]
    pub fn render_for(&self, locale: OperationLocale) -> Option<String> {
        self.render(locale, &[])
    }

    /// Returns the stable message identifier.
    #[must_use]
    pub const fn id(&self) -> OperationMessageId {
        self.id
    }
}

/// Exposes stable machine identifiers for operation error categories.
impl ErrorCode {
    /// Returns the stable identifier used by machine-facing output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::Privacy => "privacy",
            Self::Usb => "usb",
        }
    }
}

/// An application failure with a machine code and an Italian user message.
#[derive(Clone)]
pub struct OperationError {
    code: ErrorCode,
    message: String,
    trace_message: TraceValue,
    localized_message: Option<Box<LocalizedMessage>>,
    nested_errors: Vec<(&'static str, Box<OperationError>)>,
}

/// Espone le operazioni per costruire e interrogare errori applicativi.
impl OperationError {
    /// Creates an error without coupling its machine category to its wording.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        let message = message.into();
        let trace_message = operation_error_trace_projection(&message);
        let trace = trace_current(Component::Core, "operation::OperationError::new", || {
            vec![
                TraceField::new("code", TraceValue::data(code.as_str())),
                TraceField::new("message", trace_message.clone()),
            ]
        });
        let error = Self::new_with_trace_projection(code, message, trace_message);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "code": error.code.as_str(), "message": error.trace_message.to_json(),
            })));
        }
        error
    }

    /// Creates an error with an explicitly classified Trace-only message.
    ///
    /// The projection must not contain values classified as secret. It never
    /// changes the message returned to callers or displayed to people.
    #[must_use]
    pub fn new_with_trace_projection(
        code: ErrorCode,
        message: impl Into<String>,
        trace_message: TraceValue,
    ) -> Self {
        let message = message.into();
        let trace_message = if SECRET_ERROR_TRACE_ACTIVE.with(Cell::get) {
            TraceValue::Secret
        } else {
            trace_message
        };
        let trace = trace_current(
            Component::Core,
            "operation::OperationError::new_with_trace_projection",
            || {
                vec![
                    TraceField::new("code", TraceValue::Data(json!(code.as_str()))),
                    TraceField::new("message", trace_message.clone()),
                ]
            },
        );
        let error = Self {
            code,
            message,
            trace_message,
            localized_message: None,
            nested_errors: Vec::new(),
        };
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(
                json!({"code": error.code.as_str(), "message": error.trace_message.to_json()}),
            ));
        }
        error
    }

    /// Adds an optional bilingual presentation while preserving the original
    /// Italian message and its automatic Trace classification.
    #[must_use]
    pub fn new_with_localized_message(
        code: ErrorCode,
        message: impl Into<String>,
        localized_message: LocalizedMessage,
    ) -> Self {
        let message = message.into();
        Self::new(code, message).with_localized_message(localized_message)
    }

    /// Creates an error with an explicit Trace projection and optional
    /// localized templates.
    #[must_use]
    pub fn new_with_localized_trace_projection(
        code: ErrorCode,
        message: impl Into<String>,
        trace_message: TraceValue,
        localized_message: LocalizedMessage,
    ) -> Self {
        Self::new_with_trace_projection(code, message, trace_message)
            .with_localized_message(localized_message)
    }

    /// Attaches localized presentation templates without changing the existing
    /// message, equality semantics, or Trace projection.
    #[must_use]
    pub fn with_localized_message(mut self, localized_message: LocalizedMessage) -> Self {
        self.localized_message = Some(Box::new(localized_message));
        self
    }

    /// Adds a structured nested error used for a localized template placeholder.
    ///
    /// The nested error is rendered with the same locale as its parent. It does
    /// not change [`Self::message`], `Display`, or the Trace projection.
    #[must_use]
    pub fn with_nested_error(mut self, placeholder: &'static str, error: OperationError) -> Self {
        self.nested_errors.retain(|(name, _)| *name != placeholder);
        self.nested_errors.push((placeholder, Box::new(error)));
        self
    }

    /// Creates an error whose complete message is a known secret in Trace.
    #[must_use]
    pub fn new_secret(code: ErrorCode, message: impl Into<String>) -> Self {
        let trace = trace_current(
            Component::Core,
            "operation::OperationError::new_secret",
            || {
                vec![
                    TraceField::new("code", TraceValue::data(code.as_str())),
                    TraceField::new("message", TraceValue::Secret),
                ]
            },
        );
        let error = Self::new_with_trace_projection(code, message, TraceValue::Secret);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "code": error.code.as_str(), "message": error.trace_message.to_json(),
            })));
        }
        error
    }

    /// Returns the machine-readable category.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Returns the Italian message intended for people.
    #[must_use]
    pub fn message(&self) -> &str {
        let trace = trace_current(
            Component::Core,
            "operation::OperationError::message",
            || {
                vec![TraceField::new(
                    "self",
                    TraceValue::Data(
                        json!({"code": self.code.as_str(), "message": self.trace_message.to_json()}),
                    ),
                )]
            },
        );
        if let Some(trace) = trace {
            let _ = trace.finish(self.trace_message.clone());
        }
        &self.message
    }

    /// Renders the optional operator-facing message for the requested locale.
    ///
    /// Returns `None` when the error has no localized presentation. In that
    /// case callers can retain the original detail from [`Self::message`].
    #[must_use]
    pub fn localized_message(&self, locale: OperationLocale) -> Option<String> {
        self.localized_message
            .as_ref()
            .and_then(|message| message.render(locale, &self.nested_errors))
    }

    /// Returns the stable identifier for an optional localized presentation.
    #[must_use]
    pub fn localized_message_id(&self) -> Option<OperationMessageId> {
        self.localized_message.as_deref().map(LocalizedMessage::id)
    }

    /// Returns a structured nested error attached to a localized placeholder.
    #[must_use]
    pub fn nested_error(&self, placeholder: &str) -> Option<&OperationError> {
        self.nested_errors
            .iter()
            .find_map(|(name, error)| (*name == placeholder).then_some(error.as_ref()))
    }

    /// Returns the already classified Trace-only projection of the message.
    #[must_use]
    pub fn trace_message_projection(&self) -> TraceValue {
        let trace = trace_current(
            Component::Core,
            "operation::OperationError::trace_message_projection",
            || {
                vec![
                    TraceField::new("code", TraceValue::data(self.code.as_str())),
                    TraceField::new("message", self.trace_message.clone()),
                ]
            },
        );
        let result = self.trace_message.clone();
        if let Some(trace) = trace {
            let _ = trace.finish(result.clone());
        }
        result
    }
}

/// Keeps Trace-only classification out of public error identity and Debug.
impl PartialEq for OperationError {
    fn eq(&self, other: &Self) -> bool {
        let trace = trace_current(Component::Core, "operation::OperationError::eq", || {
            vec![
                TraceField::new("left_code", TraceValue::data(self.code.as_str())),
                TraceField::new("left_message", self.trace_message.clone()),
                TraceField::new("right_code", TraceValue::data(other.code.as_str())),
                TraceField::new("right_message", other.trace_message.clone()),
            ]
        });
        let result = self.code == other.code && self.message == other.message;
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::data(result));
        }
        result
    }
}

/// Completes equality for the operator-facing error fields.
impl Eq for OperationError {}

/// Formats the operator-facing error fields without the Trace-only projection.
impl fmt::Debug for OperationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let trace = trace_current(
            Component::Core,
            "operation::OperationError::debug_fmt",
            || {
                vec![
                    TraceField::new("code", TraceValue::data(self.code.as_str())),
                    TraceField::new("message", self.trace_message.clone()),
                    TraceField::new(
                        "formatter",
                        TraceValue::Omitted(TraceOmission::UnsupportedType),
                    ),
                ]
            },
        );
        let result = formatter
            .debug_struct("OperationError")
            .field("code", &self.code)
            .field("message", &self.message)
            .finish();
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::data(result.is_ok()));
        }
        result
    }
}

/// Formatta l'errore con il messaggio destinato alle persone.
impl fmt::Display for OperationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let trace = trace_current(Component::Core, "operation::OperationError::fmt", || {
            vec![
                TraceField::new(
                    "self",
                    TraceValue::Data(
                        json!({"code": self.code.as_str(), "message": self.trace_message.to_json()}),
                    ),
                ),
                TraceField::new(
                    "formatter",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        });
        let result = formatter.write_str(self.message());
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({"ok": result.is_ok()})));
        }
        result
    }
}

/// Integra l'errore applicativo con il protocollo standard di Rust.
impl std::error::Error for OperationError {}

/// A coarse phase reported by a running operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationPhase {
    /// Checking preconditions before work begins.
    Preparing,
    /// Processing the operation's inputs.
    Processing,
    /// Writing or verifying final outputs.
    Finalizing,
}

/// A typed event emitted during an operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OperationEvent {
    /// The operation has started; the identifier is stable and machine-facing.
    Started { operation: &'static str },
    /// The operation reports completed work within its current phase.
    Progress {
        phase: OperationPhase,
        completed: u64,
        total: Option<u64>,
    },
    /// The operation returned successfully.
    Succeeded,
    /// The operation failed with a categorized error.
    Failed(OperationError),
    /// The operation stopped at a cooperative cancellation point.
    Cancelled,
}

fn trace_operation_events(events: &[OperationEvent]) -> Value {
    let project = || {
        Value::Array(
            events
                .iter()
                .map(|event| match event {
                    OperationEvent::Started { operation } => {
                        json!({"kind": "started", "operation": operation})
                    }
                    OperationEvent::Progress {
                        phase,
                        completed,
                        total,
                    } => json!({
                        "kind": "progress",
                        "phase": match phase {
                            OperationPhase::Preparing => "preparing",
                            OperationPhase::Processing => "processing",
                            OperationPhase::Finalizing => "finalizing",
                        },
                        "completed": completed,
                        "total": total,
                    }),
                    OperationEvent::Succeeded => json!({"kind": "succeeded"}),
                    OperationEvent::Failed(error) => json!({
                        "kind": "failed",
                        "code": error.code().as_str(),
                        "message": error.trace_message_projection().to_json(),
                    }),
                    OperationEvent::Cancelled => json!({"kind": "cancelled"}),
                })
                .collect(),
        )
    };
    let trace = trace_current(Component::Core, "operation::trace_operation_events", || {
        vec![TraceField::new("events", TraceValue::Data(project()))]
    });
    let result = project();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(result.clone()));
    }
    result
}

/// The terminal result of an operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OperationOutcome<T> {
    /// The operation completed and returned its result.
    Succeeded(T),
    /// The operation failed.
    Failed(OperationError),
    /// The operation stopped after cancellation was requested.
    Cancelled,
}

/// A cancellation flag that can be shared with an operation controller.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

/// Richiede l'annullamento e ne espone lo stato condiviso.
impl CancellationToken {
    /// Requests cancellation; the operation observes it at its next safe point.
    pub fn cancel(&self) {
        let trace = trace_current(
            Component::Core,
            "operation::CancellationToken::cancel",
            || {
                vec![TraceField::new(
                    "previously_cancelled",
                    TraceValue::Data(json!(self.0.load(Ordering::Relaxed))),
                )]
            },
        );
        self.0.store(true, Ordering::Relaxed);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!(null)));
        }
    }

    /// Returns whether cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let trace = trace_current(
            Component::Core,
            "operation::CancellationToken::is_cancelled",
            || {
                vec![TraceField::new(
                    "self_cancelled_at_entry",
                    TraceValue::Data(json!(self.0.load(Ordering::Relaxed))),
                )]
            },
        );
        let cancelled = self.0.load(Ordering::Relaxed);
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!(cancelled)));
        }
        cancelled
    }
}

/// The result and ordered event history of one operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationRun<T> {
    /// Terminal result.
    pub outcome: OperationOutcome<T>,
    /// Events emitted from start through the single terminal event.
    pub events: Vec<OperationEvent>,
}

/// Progresso live di un'operazione, inoltrato ai consumer prima del completamento.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationProgress {
    /// Fase corrente.
    pub phase: OperationPhase,
    /// Unità completate nella fase.
    pub completed: u64,
    /// Unità totali, se note.
    pub total: Option<u64>,
}

/// Context available to an operation while it reports progress.
pub struct OperationContext<'a> {
    cancellation: &'a CancellationToken,
    phase: OperationPhase,
    events: Vec<OperationEvent>,
    logging_operation: Option<&'a Operation>,
    progress_callback: Option<Arc<dyn Fn(OperationProgress) + Send + Sync>>,
}

/// Gestisce fase, progresso e controlli di annullamento dell'operazione.
impl OperationContext<'_> {
    /// Changes the phase used by subsequent progress events.
    pub fn set_phase(&mut self, phase: OperationPhase) {
        let trace = trace_current(
            Component::Core,
            "operation::OperationContext::set_phase",
            || {
                vec![
                    TraceField::new(
                        "previous_phase",
                        TraceValue::Data(json!(format!("{:?}", self.phase))),
                    ),
                    TraceField::new(
                        "previous_event_count",
                        TraceValue::Data(json!(self.events.len())),
                    ),
                    TraceField::new(
                        "cancellation_requested",
                        TraceValue::Data(json!(self.cancellation.0.load(Ordering::Relaxed))),
                    ),
                    TraceField::new("phase", TraceValue::Data(json!(format!("{phase:?}")))),
                ]
            },
        );
        self.phase = phase;
        if let Some(operation) = self.logging_operation {
            let _ = operation.phase(logging_phase(phase));
        }
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!(null)));
        }
    }

    /// Reports completed work without exposing presentation-specific text.
    pub fn report_progress(&mut self, completed: u64, total: Option<u64>) {
        let trace = trace_current(
            Component::Core,
            "operation::OperationContext::report_progress",
            || {
                vec![
                    TraceField::new(
                        "phase",
                        TraceValue::Data(json!(format!("{:?}", self.phase))),
                    ),
                    TraceField::new(
                        "previous_event_count",
                        TraceValue::Data(json!(self.events.len())),
                    ),
                    TraceField::new(
                        "cancellation_requested",
                        TraceValue::Data(json!(self.cancellation.0.load(Ordering::Relaxed))),
                    ),
                    TraceField::new("completed", TraceValue::Data(json!(completed))),
                    TraceField::new("total", TraceValue::Data(json!(total))),
                ]
            },
        );
        self.events.push(OperationEvent::Progress {
            phase: self.phase,
            completed,
            total,
        });
        if let Some(callback) = &self.progress_callback {
            callback(OperationProgress {
                phase: self.phase,
                completed,
                total,
            });
        }
        if let Some(operation) = self.logging_operation {
            let _ = operation.progress(logging_phase(self.phase), completed, total);
        }
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!(null)));
        }
    }

    /// Checks cancellation at an operation-defined safe point.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let trace = trace_current(
            Component::Core,
            "operation::OperationContext::is_cancelled",
            || {
                vec![
                    TraceField::new(
                        "phase",
                        TraceValue::Data(json!(format!("{:?}", self.phase))),
                    ),
                    TraceField::new("event_count", TraceValue::Data(json!(self.events.len()))),
                    TraceField::new(
                        "cancellation_requested",
                        TraceValue::Data(json!(self.cancellation.0.load(Ordering::Relaxed))),
                    ),
                ]
            },
        );
        let cancelled = self.cancellation.is_cancelled();
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!(cancelled)));
        }
        cancelled
    }
}

fn logging_phase(phase: OperationPhase) -> ProgressPhase {
    let trace = trace_current(Component::Core, "operation::logging_phase", || {
        vec![TraceField::new(
            "phase",
            TraceValue::Data(json!(format!("{phase:?}"))),
        )]
    });
    let result = match phase {
        OperationPhase::Preparing => ProgressPhase::Preparing,
        OperationPhase::Processing => ProgressPhase::Processing,
        OperationPhase::Finalizing => ProgressPhase::Finalizing,
    };
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!(format!("{result:?}"))));
    }
    result
}

/// Runs an operation and records one terminal event after its progress events.
///
/// At the trace level, successful results are marked as omitted. Production
/// callers with a safely representable result should use
/// [`run_operation_with_trace_result`] and provide an explicit projection.
/// Keeping this function preserves the existing API for callers without a
/// safe projection; their successful trace value remains explicitly omitted.
pub fn run_operation<T>(
    operation: &'static str,
    cancellation: &CancellationToken,
    action: impl FnOnce(&mut OperationContext<'_>) -> Result<T, OperationError>,
) -> OperationRun<T> {
    let trace = trace_current(Component::Core, "operation::run_operation", || {
        vec![
            TraceField::new("operation", TraceValue::data(operation)),
            TraceField::new(
                "cancellation_requested",
                TraceValue::data(cancellation.is_cancelled()),
            ),
            TraceField::new(
                "action",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ]
    });
    let result = run_operation_with_trace_result(operation, cancellation, action, |_| {
        TraceValue::Omitted(TraceOmission::UnsupportedType)
    });
    if let Some(trace) = trace {
        let events = trace_operation_events(&result.events);
        let value = match &result.outcome {
            OperationOutcome::Succeeded(_) => {
                json!({"outcome":"succeeded", "value":TraceValue::Omitted(TraceOmission::UnsupportedType).to_json(), "events":events})
            }
            OperationOutcome::Failed(error) => {
                json!({"outcome":"failed", "code":error.code().as_str(), "message":error.trace_message_projection().to_json(), "events":events})
            }
            OperationOutcome::Cancelled => json!({"outcome":"cancelled", "events":events}),
        };
        let _ = trace.finish(TraceValue::Data(value));
    }
    result
}

/// Runs an operation and projects successful results into the full trace.
///
/// The existing [`run_operation`] API remains available for callers that do
/// not have a safe, lossless projection. Production call sites with a safely
/// representable result should use this function and classify sensitive values
/// in their projector. The projector runs only for an active trace session and
/// a successful operation.
pub fn run_operation_with_trace_result<T>(
    operation: &'static str,
    cancellation: &CancellationToken,
    action: impl FnOnce(&mut OperationContext<'_>) -> Result<T, OperationError>,
    project_result: impl FnOnce(&T) -> TraceValue,
) -> OperationRun<T> {
    run_operation_with_live_progress(operation, cancellation, action, project_result, None)
}

/// Variante di [`run_operation_with_trace_result`] che inoltra ogni progresso live.
pub fn run_operation_with_live_progress<T>(
    operation: &'static str,
    cancellation: &CancellationToken,
    action: impl FnOnce(&mut OperationContext<'_>) -> Result<T, OperationError>,
    project_result: impl FnOnce(&T) -> TraceValue,
    progress_callback: Option<Arc<dyn Fn(OperationProgress) + Send + Sync>>,
) -> OperationRun<T> {
    let trace = trace_current(
        Component::Core,
        "operation::run_operation_with_trace_result",
        || {
            vec![
                TraceField::new("operation", TraceValue::Data(json!(operation))),
                TraceField::new(
                    "cancellation_requested",
                    TraceValue::Data(json!(cancellation.is_cancelled())),
                ),
                TraceField::new(
                    "action",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
    );
    let activity = match operation {
        "cli.info" => Activity::CliInfo,
        "build.generate" => Activity::Build,
        operation if operation.starts_with("usb.") => Activity::Usb,
        _ => Activity::OtherOperation,
    };
    let logging_operation = Session::current()
        .and_then(|session| session.start_operation(Component::Core, activity).ok());
    let mut context = OperationContext {
        cancellation,
        phase: OperationPhase::Preparing,
        events: vec![OperationEvent::Started { operation }],
        logging_operation: logging_operation.as_ref(),
        progress_callback,
    };
    let action_result = match &logging_operation {
        Some(operation) => operation.scoped(|| action(&mut context)),
        None => action(&mut context),
    };
    let (outcome, terminal_event) = match action_result {
        Err(error) => (
            OperationOutcome::Failed(error.clone()),
            OperationEvent::Failed(error),
        ),
        Ok(_) if context.is_cancelled() => (OperationOutcome::Cancelled, OperationEvent::Cancelled),
        Ok(result) => (
            OperationOutcome::Succeeded(result),
            OperationEvent::Succeeded,
        ),
    };
    context.events.push(terminal_event);
    let result = OperationRun {
        outcome,
        events: context.events,
    };
    if let Some(operation) = logging_operation {
        let outcome = match &result.outcome {
            OperationOutcome::Succeeded(_) => Outcome::Succeeded,
            OperationOutcome::Cancelled => Outcome::Cancelled,
            OperationOutcome::Failed(error) => Outcome::FailedWith(match error.code() {
                ErrorCode::Configuration => FailureCategory::Configuration,
                ErrorCode::Privacy => FailureCategory::Privacy,
                ErrorCode::Usb => FailureCategory::Usb,
            }),
        };
        let _ = operation.finish(outcome);
    }
    if let Some(trace) = trace {
        let events = trace_operation_events(&result.events);
        let result_value = match &result.outcome {
            OperationOutcome::Succeeded(value) => json!({
                "outcome": "succeeded",
                "value": project_result(value).to_json(),
                "events": events,
            }),
            OperationOutcome::Failed(error) => json!({
                "outcome": "failed",
                "code": error.code().as_str(),
                "message": error.trace_message_projection().to_json(),
                "events": events,
            }),
            OperationOutcome::Cancelled => json!({"outcome": "cancelled", "events": events}),
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        CancellationToken, ErrorCode, LocalizedMessage, OperationError, OperationEvent,
        OperationLocale, OperationMessageId, OperationOutcome, OperationPhase,
        SecretOperationTraceGuard, TraceField, TraceValue, run_operation,
        run_operation_with_trace_result,
    };
    use serde_json::{Value, json};
    use std::fs;

    fn trace_data(name: &str, value: Value) -> Value {
        json!({"name": name, "content": {"kind": "data", "value": value}})
    }

    fn trace_omission(name: &str, reason: &str) -> Value {
        json!({"name": name, "content": {"kind": "omitted", "reason": reason}})
    }

    fn expected_arguments(fields: Vec<Value>) -> Value {
        Value::Array(fields)
    }

    #[test]
    fn trace_projection_does_not_change_error_identity_or_display() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<OperationError>();

        let message = "errore sintetico con valore privato";
        let ordinary = OperationError::new(ErrorCode::Configuration, message);
        let secret = OperationError::new_secret(ErrorCode::Configuration, message);
        assert_eq!(ordinary, secret);
        assert_eq!(ordinary.message(), message);
        assert_eq!(secret.message(), message);
        assert_eq!(ordinary.to_string(), message);
        assert_eq!(secret.to_string(), message);
        assert_eq!(
            format!("{secret:?}"),
            "OperationError { code: Configuration, message: \"errore sintetico con valore privato\" }"
        );
        assert_eq!(secret.clone(), secret);
        assert_eq!(
            secret.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
    }

    #[test]
    fn localized_operation_message_preserves_raw_message_and_requires_exact_locale() {
        let raw_message = "diagnostica italiana con dettaglio privato";
        let localized = LocalizedMessage::new(OperationMessageId::new("test.private_detail"))
            .with_template(OperationLocale::ITALIAN, "Errore: {detail}")
            .with_template(OperationLocale::FRENCH, "Erreur : {detail}")
            .with_template(OperationLocale::new("fr-CA"), "Erreur (Canada) : {detail}")
            .with_argument("detail", "détail conservé");
        let error = OperationError::new_with_localized_trace_projection(
            ErrorCode::Configuration,
            raw_message,
            TraceValue::Secret,
            localized.clone(),
        );
        let legacy = OperationError::new(ErrorCode::Configuration, raw_message);

        assert_eq!(error, legacy);
        assert_eq!(error.message(), raw_message);
        assert_eq!(error.to_string(), raw_message);
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("Erreur : détail conservé")
        );
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some("Errore: détail conservé")
        );
        assert_eq!(
            error.localized_message(OperationLocale::new("fr-CA")),
            Some("Erreur (Canada) : détail conservé".to_owned())
        );
        assert_eq!(error.localized_message(OperationLocale::new("de")), None);
        assert_eq!(
            localized.render_for(OperationLocale::FRENCH).as_deref(),
            Some("Erreur : détail conservé")
        );
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some("test.private_detail")
        );
        assert_eq!(
            error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
        assert!(format!("{error:?}").contains(raw_message));
        assert!(!format!("{error:?}").contains("détail conservé"));
    }

    #[test]
    fn secret_error_trace_guard_classifies_before_construction_and_keeps_descriptor_private() {
        use crate::logging::{Component, Level, Session};

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-secret-error-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let private_value = "SYNTHETIC-OPERATION-SECRET-GUARD";
        let localized = LocalizedMessage::new(OperationMessageId::new("test.private_detail"))
            .with_template(OperationLocale::ITALIAN, "Errore: {detail}")
            .with_template(OperationLocale::FRENCH, "Erreur : {detail}")
            .with_argument("detail", private_value);
        let error = session.scoped(|| {
            let _guard = SecretOperationTraceGuard::enter();
            OperationError::new_with_localized_message(
                ErrorCode::Configuration,
                private_value,
                localized,
            )
        });
        session.finish(Component::Core).expect("chiusura Trace");

        assert_eq!(error.message(), private_value);
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH),
            Some(format!("Erreur : {private_value}"))
        );
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some("test.private_detail")
        );
        assert_eq!(
            error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );
        let log = std::fs::read_to_string(path).expect("log Trace sintetico");
        assert!(!log.contains(private_value));
    }

    #[test]
    fn nested_localized_error_renders_with_parent_locale_without_changing_parent_diagnostics() {
        let child = OperationError::new_with_localized_message(
            ErrorCode::Usb,
            "validazione USB non riuscita: dettaglio",
            LocalizedMessage::new(OperationMessageId::new("usb.validation.failed"))
                .with_template(
                    OperationLocale::ITALIAN,
                    "validazione USB non riuscita: dettaglio",
                )
                .with_template(OperationLocale::FRENCH, "échec de validation USB : détail"),
        );
        let raw_parent = "copia USB non valida: validazione USB non riuscita: dettaglio";
        let expected_trace = OperationError::new(ErrorCode::Usb, raw_parent)
            .trace_message_projection()
            .to_json();
        let parent = OperationError::new_with_localized_message(
            ErrorCode::Usb,
            raw_parent,
            LocalizedMessage::new(OperationMessageId::new("usb.copy.validation_failed"))
                .with_template(OperationLocale::ITALIAN, "copia USB non valida: {cause}")
                .with_template(OperationLocale::FRENCH, "copie USB invalide : {cause}"),
        )
        .with_nested_error("cause", child);

        assert_eq!(parent.message(), raw_parent);
        assert_eq!(parent.to_string(), raw_parent);
        assert_eq!(parent, OperationError::new(ErrorCode::Usb, raw_parent));
        assert_eq!(
            parent.nested_error("cause").map(OperationError::message),
            Some("validazione USB non riuscita: dettaglio")
        );
        assert_eq!(
            parent.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("copie USB invalide : échec de validation USB : détail")
        );
        assert_eq!(
            parent
                .localized_message(OperationLocale::ITALIAN)
                .as_deref(),
            Some(raw_parent)
        );
        assert_eq!(parent.trace_message_projection().to_json(), expected_trace);
        assert_eq!(
            parent
                .localized_message_id()
                .map(OperationMessageId::as_str),
            Some("usb.copy.validation_failed")
        );
    }

    fn trace_records(path: &std::path::Path) -> Vec<Value> {
        std::fs::read_to_string(path)
            .expect("log traccia sintetico")
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON valido"))
            .collect()
    }

    fn assert_trace_spans(records: &[Value], function: &str, expected: &[(Value, Value)]) {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        assert_eq!(entries.len(), expected.len(), "numero span di {function}");
        for (entry, (arguments, result)) in entries.into_iter().zip(expected) {
            assert_eq!(entry["arguments"], *arguments, "argomenti di {function}");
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
            assert_eq!(exits[0]["result"], *result, "risultato di {function}");
            assert!(
                exits[0]["duration_ms"].as_u64().is_some(),
                "durata mancante per {function}#{call_id}"
            );
        }
    }

    #[test]
    fn operation_error_spans_record_arguments_results_and_formatter_omission() {
        use crate::logging::{Component, Level, Session};

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-error-spans-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione trace sintetica");
        const MESSAGE: &str = "errore sintetico";
        const SECRET: &str = "synthetic-classified-error-secret";
        let error = session.scoped(|| {
            let error = OperationError::new(ErrorCode::Configuration, MESSAGE);
            let secret_error = OperationError::new_secret(ErrorCode::Usb, SECRET);
            assert_ne!(error, secret_error);
            assert!(format!("{secret_error:?}").contains(SECRET));
            assert_eq!(
                secret_error.trace_message_projection().to_json()["kind"],
                "secret_omitted"
            );
            assert_eq!(secret_error.code(), ErrorCode::Usb);
            assert_eq!(error.message(), MESSAGE);
            assert_eq!(error.to_string(), MESSAGE);
            error
        });
        assert_eq!(error.code(), ErrorCode::Configuration);
        drop(session);

        let records = trace_records(&path);
        assert!(
            !records
                .iter()
                .any(|record| record.to_string().contains(SECRET))
        );
        for function in [
            "operation::OperationError::debug_fmt",
            "operation::OperationError::trace_message_projection",
        ] {
            let entry = records
                .iter()
                .find(|record| record["type"] == "function_enter" && record["function"] == function)
                .expect("ingresso funzione errore");
            assert!(
                records
                    .iter()
                    .any(|record| record["type"] == "function_exit"
                        && record["call_id"] == entry["call_id"])
            );
        }
        assert_trace_spans(
            &records,
            "operation::OperationError::eq",
            &[(
                expected_arguments(vec![
                    trace_data("left_code", json!("configuration")),
                    trace_data(
                        "left_message",
                        json!({"format":"text_redacted_known_secret_assignments","value":MESSAGE}),
                    ),
                    trace_data("right_code", json!("usb")),
                    json!({"name":"right_message","content":{"kind":"secret_omitted"}}),
                ]),
                json!({"kind":"data","value":false}),
            )],
        );
        assert_trace_spans(
            &records,
            "operation::OperationError::new_secret",
            &[(
                expected_arguments(vec![
                    trace_data("code", json!("usb")),
                    json!({"name":"message","content":{"kind":"secret_omitted"}}),
                ]),
                json!({"kind":"data","value":{"code":"usb","message":{"kind":"secret_omitted"}}}),
            )],
        );
        let projected_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "operation::OperationError::new_with_trace_projection"
            })
            .collect();
        assert_eq!(projected_entries.len(), 2);
        for entry in projected_entries {
            assert!(records.iter().any(|exit| exit["type"] == "function_exit"
                && exit["call_id"] == entry["call_id"]
                && exit["duration_ms"].is_number()));
        }
        let message = json!({
            "format": "text_redacted_known_secret_assignments",
            "value": MESSAGE,
        });
        let self_value = json!({
            "code": "configuration",
            "message": {"kind": "data", "value": message},
        });
        assert_trace_spans(
            &records,
            "operation::OperationError::new",
            &[(
                expected_arguments(vec![
                    trace_data("code", json!("configuration")),
                    trace_data(
                        "message",
                        json!({"format": "text_redacted_known_secret_assignments", "value": MESSAGE}),
                    ),
                ]),
                json!({
                    "kind": "data",
                    "value": {
                        "code": "configuration",
                        "message": {"kind": "data", "value": message},
                    },
                }),
            )],
        );
        assert_trace_spans(
            &records,
            "operation::OperationError::message",
            &[
                (
                    expected_arguments(vec![trace_data("self", self_value.clone())]),
                    json!({"kind": "data", "value": message}),
                ),
                (
                    expected_arguments(vec![trace_data("self", self_value.clone())]),
                    json!({"kind": "data", "value": message}),
                ),
            ],
        );
        assert_trace_spans(
            &records,
            "operation::OperationError::fmt",
            &[(
                expected_arguments(vec![
                    trace_data("self", self_value),
                    trace_omission("formatter", "unsupported_type"),
                ]),
                json!({"kind": "data", "value": {"ok": true}}),
            )],
        );
        fs::remove_file(path).expect("rimozione log sintetico");
        fs::remove_dir(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn cancellation_token_spans_record_transitions_and_results() {
        use crate::logging::{Component, Level, Session};

        let directory = std::env::temp_dir().join(format!(
            "sanikey-cancellation-spans-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione trace sintetica");
        let token = CancellationToken::default();
        session.scoped(|| {
            assert!(!token.is_cancelled());
            token.cancel();
            assert!(token.is_cancelled());
        });
        drop(session);

        let records = trace_records(&path);
        assert_trace_spans(
            &records,
            "operation::CancellationToken::is_cancelled",
            &[
                (
                    expected_arguments(vec![trace_data("self_cancelled_at_entry", json!(false))]),
                    json!({"kind": "data", "value": false}),
                ),
                (
                    expected_arguments(vec![trace_data("self_cancelled_at_entry", json!(true))]),
                    json!({"kind": "data", "value": true}),
                ),
            ],
        );
        assert_trace_spans(
            &records,
            "operation::CancellationToken::cancel",
            &[(
                expected_arguments(vec![trace_data("previously_cancelled", json!(false))]),
                json!({"kind": "data", "value": null}),
            )],
        );
        fs::remove_file(path).expect("rimozione log sintetico");
        fs::remove_dir(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn operation_context_and_run_spans_record_arguments_results_and_omissions() {
        use crate::logging::{Component, Level, Session};

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-context-spans-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione trace sintetica");
        let run = session.scoped(|| {
            run_operation(
                "synthetic.operation",
                &CancellationToken::default(),
                |context| {
                    context.set_phase(OperationPhase::Processing);
                    context.report_progress(2, Some(5));
                    assert!(!context.is_cancelled());
                    Ok(42)
                },
            )
        });
        assert_eq!(run.outcome, OperationOutcome::Succeeded(42));
        drop(session);

        let records = trace_records(&path);
        let null_result = json!({"kind": "data", "value": null});
        assert_trace_spans(
            &records,
            "operation::OperationContext::set_phase",
            &[(
                expected_arguments(vec![
                    trace_data("previous_phase", json!("Preparing")),
                    trace_data("previous_event_count", json!(1)),
                    trace_data("cancellation_requested", json!(false)),
                    trace_data("phase", json!("Processing")),
                ]),
                null_result.clone(),
            )],
        );
        assert_trace_spans(
            &records,
            "operation::OperationContext::report_progress",
            &[(
                expected_arguments(vec![
                    trace_data("phase", json!("Processing")),
                    trace_data("previous_event_count", json!(1)),
                    trace_data("cancellation_requested", json!(false)),
                    trace_data("completed", json!(2)),
                    trace_data("total", json!(5)),
                ]),
                null_result,
            )],
        );
        let cancelled_result = json!({"kind": "data", "value": false});
        assert_trace_spans(
            &records,
            "operation::OperationContext::is_cancelled",
            &[
                (
                    expected_arguments(vec![
                        trace_data("phase", json!("Processing")),
                        trace_data("event_count", json!(2)),
                        trace_data("cancellation_requested", json!(false)),
                    ]),
                    cancelled_result.clone(),
                ),
                (
                    expected_arguments(vec![
                        trace_data("phase", json!("Processing")),
                        trace_data("event_count", json!(2)),
                        trace_data("cancellation_requested", json!(false)),
                    ]),
                    cancelled_result,
                ),
            ],
        );
        assert_trace_spans(
            &records,
            "operation::run_operation",
            &[(
                expected_arguments(vec![
                    trace_data("operation", json!("synthetic.operation")),
                    trace_data("cancellation_requested", json!(false)),
                    trace_omission("action", "unsupported_type"),
                ]),
                json!({
                    "kind": "data",
                    "value": {
                        "outcome": "succeeded",
                        "value": {"kind": "omitted", "reason": "unsupported_type"},
                        "events": [
                            {"kind": "started", "operation": "synthetic.operation"},
                            {"kind": "progress", "phase": "processing", "completed": 2, "total": 5},
                            {"kind": "succeeded"},
                        ],
                    },
                }),
            )],
        );
        fs::remove_file(path).expect("rimozione log sintetico");
        fs::remove_dir(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn scoped_trace_records_operation_arguments_and_explicit_omissions() {
        use crate::logging::{Component, Level, Session};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        let run = session.scoped(|| {
            run_operation("synthetic.operation", &CancellationToken::default(), |_| {
                Ok(42)
            })
        });
        assert_eq!(run.outcome, OperationOutcome::Succeeded(42));
        drop(session);
        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("operation::run_operation"));
        assert!(contents.contains("synthetic.operation"));
        assert!(contents.contains("unsupported_type"));
        assert!(contents.contains("\"outcome\":\"succeeded\""));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn trace_records_projected_success_result_and_redacts_known_secret() {
        use crate::logging::{Component, Level, Session, trace_sensitive_text};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-projected-result-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        let result = session.scoped(|| {
            run_operation_with_trace_result(
                "synthetic.operation",
                &CancellationToken::default(),
                |context| {
                    context.set_phase(OperationPhase::Processing);
                    context.report_progress(2, Some(3));
                    Ok("token = \"synthetic-result-secret\"".to_owned())
                },
                |value| {
                    TraceValue::record(&[
                        TraceField::new("kind", TraceValue::data("synthetic_result")),
                        TraceField::new("value", trace_sensitive_text(value)),
                    ])
                },
            )
        });

        assert!(matches!(result.outcome, OperationOutcome::Succeeded(_)));
        drop(session);
        let records = trace_records(&path);
        let events_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "operation::trace_operation_events"
            })
            .expect("ingresso proiezione eventi");
        let events_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit" && record["call_id"] == events_entry["call_id"]
            })
            .expect("uscita correlata proiezione eventi");
        assert_eq!(
            events_entry["arguments"][0]["content"],
            events_exit["result"]
        );
        let operation_result = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "operation::run_operation_with_trace_result"
            })
            .expect("risultato span operazione");
        assert_eq!(operation_result["result"]["kind"], "data");
        assert_eq!(operation_result["result"]["value"]["outcome"], "succeeded");
        assert_eq!(operation_result["result"]["value"]["value"]["kind"], "data");
        let events = operation_result["result"]["value"]["events"]
            .as_array()
            .expect("eventi sintetici serializzati");
        assert_eq!(events.len(), 3);
        assert_eq!(
            events[0],
            json!({"kind": "started", "operation": "synthetic.operation"})
        );
        assert_eq!(
            events[1],
            json!({"kind": "progress", "phase": "processing", "completed": 2, "total": 3})
        );
        assert_eq!(events[2], json!({"kind": "succeeded"}));
        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("synthetic_result"));
        assert!(contents.contains("secret_omitted"));
        assert!(!contents.contains("synthetic-result-secret"));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn trace_redacts_known_secrets_in_operation_errors_without_changing_them() {
        use crate::logging::{Component, Level, Session};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-secret-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        let original = "password = \"synthetic-secret-value\"";
        let run = session.scoped(|| {
            run_operation("synthetic.error", &CancellationToken::default(), |_| {
                Err::<(), _>(OperationError::new(ErrorCode::Configuration, original))
            })
        });
        let OperationOutcome::Failed(error) = run.outcome else {
            panic!("expected synthetic failure");
        };
        assert_eq!(error.message(), original);
        drop(session);
        let contents = fs::read_to_string(&path).unwrap();
        assert!(!contents.contains("synthetic-secret-value"));
        assert!(contents.contains("secret_omitted"));
        let records = trace_records(&path);
        let operation_result = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "operation::run_operation"
            })
            .expect("risultato span errore");
        let events = operation_result["result"]["value"]["events"]
            .as_array()
            .expect("eventi di errore serializzati");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["kind"], "started");
        assert_eq!(events[0]["operation"], "synthetic.error");
        assert_eq!(events[1]["kind"], "failed");
        assert_eq!(events[1]["code"], "configuration");
        assert_eq!(events[1]["message"]["kind"], "data");
        assert_eq!(
            events[1]["message"]["value"]["format"],
            "text_redacted_known_secret_assignments"
        );
        assert!(
            events[1]["message"]["value"]["value"]
                .as_str()
                .unwrap()
                .contains("[secret_omitted]")
        );
        assert!(
            !events[1]["message"]
                .to_string()
                .contains("synthetic-secret-value")
        );
        assert_trace_spans(
            &records,
            "operation::run_operation",
            &[(
                expected_arguments(vec![
                    trace_data("operation", json!("synthetic.error")),
                    trace_data("cancellation_requested", json!(false)),
                    trace_omission("action", "unsupported_type"),
                ]),
                json!({
                    "kind": "data",
                    "value": {
                        "outcome": "failed",
                        "code": "configuration",
                        "message": {
                            "kind": "data",
                            "value": {
                                "format": "text_redacted_known_secret_assignments",
                                "value": "password = [secret_omitted]",
                            },
                        },
                        "events": [
                            {"kind": "started", "operation": "synthetic.error"},
                            {
                                "kind": "failed",
                                "code": "configuration",
                                "message": {
                                    "kind": "data",
                                    "value": {
                                        "format": "text_redacted_known_secret_assignments",
                                        "value": "password = [secret_omitted]",
                                    },
                                },
                            },
                        ],
                    },
                }),
            )],
        );
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn trace_operation_wrappers_keep_explicit_error_projection() {
        use crate::logging::{Component, Level, Session};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-projection-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        let marker = "synthetic-unclassified-source-marker-9284";
        let message = format!("valore numerico non valido: {marker}");
        let projection = TraceValue::record(&[
            TraceField::new("context", TraceValue::data("valore numerico non valido: ")),
            TraceField::new("source_value", TraceValue::Secret),
        ]);
        let run = session.scoped(|| {
            run_operation(
                "synthetic.classified-error",
                &CancellationToken::default(),
                |_| {
                    Err::<(), _>(OperationError::new_with_trace_projection(
                        ErrorCode::Configuration,
                        message.clone(),
                        projection,
                    ))
                },
            )
        });
        let OperationOutcome::Failed(error) = run.outcome else {
            panic!("expected synthetic failure");
        };
        assert_eq!(error.message(), message);
        drop(session);

        let contents = fs::read_to_string(&path).unwrap();
        assert!(!contents.contains(marker));
        assert!(contents.contains("valore numerico non valido"));
        assert!(contents.contains("secret_omitted"));
        let records = trace_records(&path);
        let operation_result = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "operation::run_operation"
            })
            .expect("risultato span errore");
        assert!(
            operation_result["result"]
                .to_string()
                .contains("secret_omitted")
        );
        assert!(!operation_result["result"].to_string().contains(marker));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn trace_progress_uses_event_counts_and_preserves_each_progress_record() {
        use crate::logging::{Component, Level, Session};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-progress-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        session.scoped(|| {
            run_operation(
                "synthetic.operation",
                &CancellationToken::default(),
                |ctx| {
                    for count in 1..=3 {
                        ctx.report_progress(count, Some(3));
                        let _ = ctx.is_cancelled();
                    }
                    Ok(())
                },
            )
        });
        drop(session);
        let log = fs::read_to_string(&path).unwrap();
        let records: Vec<serde_json::Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let progress: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "operation_progress")
            .collect();
        assert_eq!(progress.len(), 3);
        assert_eq!(
            progress
                .iter()
                .map(|record| record["completed"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert!(log.contains("previous_event_count"));
        assert!(!log.contains("events_debug"));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn minimal_events_capture_phase_progress_and_error_category_without_message() {
        use crate::logging::{Component, Level, Session};
        use std::fs;

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-events-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Events)
                .unwrap();
        let run = session.scoped(|| {
            run_operation::<()>(
                "synthetic.operation",
                &CancellationToken::default(),
                |context| {
                    context.set_phase(OperationPhase::Processing);
                    context.report_progress(2, Some(3));
                    Err(OperationError::new(
                        ErrorCode::Privacy,
                        "dato sanitario sintetico",
                    ))
                },
            )
        });
        assert!(matches!(run.outcome, OperationOutcome::Failed(_)));
        drop(session);
        let log = fs::read_to_string(&path).unwrap();
        assert!(log.contains("\"type\":\"operation_phase\""));
        assert!(log.contains("\"type\":\"operation_progress\""));
        assert!(log.contains("\"completed\":2"));
        assert!(log.contains("\"failure_category\":\"privacy\""));
        assert!(!log.contains("dato sanitario sintetico"));
        assert!(!log.contains("function_exit"));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn success_reports_ordered_progress_and_one_terminal_event() {
        let run = run_operation("cli.info", &CancellationToken::default(), |context| {
            context.set_phase(OperationPhase::Processing);
            context.report_progress(1, Some(1));
            Ok("sanikey")
        });

        assert_eq!(run.outcome, OperationOutcome::Succeeded("sanikey"));
        assert_eq!(
            run.events,
            vec![
                OperationEvent::Started {
                    operation: "cli.info"
                },
                OperationEvent::Progress {
                    phase: OperationPhase::Processing,
                    completed: 1,
                    total: Some(1)
                },
                OperationEvent::Succeeded
            ]
        );
    }

    #[test]
    fn failure_keeps_machine_code_separate_from_italian_message() {
        let error = OperationError::new(ErrorCode::Configuration, "configurazione non valida");
        let run = run_operation("config.validate", &CancellationToken::default(), |_| {
            Err(error.clone())
        });

        assert_eq!(run.outcome, OperationOutcome::<()>::Failed(error.clone()));
        assert_eq!(error.code().as_str(), "configuration");
        assert_eq!(error.message(), "configurazione non valida");
        assert_eq!(run.events.last(), Some(&OperationEvent::Failed(error)));
        assert!(!run.events.contains(&OperationEvent::Succeeded));
    }

    #[test]
    fn cancellation_stops_at_a_safe_point_without_success_event() {
        let token = CancellationToken::default();
        let operation_token = token.clone();
        let run = run_operation("scan.documents", &token, move |context| {
            operation_token.cancel();
            assert!(context.is_cancelled());
            Ok(0)
        });

        assert_eq!(run.outcome, OperationOutcome::Cancelled);
        assert_eq!(run.events.last(), Some(&OperationEvent::Cancelled));
        assert!(!run.events.contains(&OperationEvent::Succeeded));
    }

    #[test]
    fn trace_records_cancelled_operation_event_history() {
        use crate::logging::{Component, Level, Session};

        let directory = std::env::temp_dir().join(format!(
            "sanikey-operation-cancelled-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .unwrap();
        let cancellation = CancellationToken::default();
        let action_cancellation = cancellation.clone();
        let run = session.scoped(|| {
            run_operation("synthetic.cancelled", &cancellation, |context| {
                context.set_phase(OperationPhase::Finalizing);
                context.report_progress(1, Some(2));
                action_cancellation.cancel();
                assert!(context.is_cancelled());
                Ok(())
            })
        });

        assert_eq!(run.outcome, OperationOutcome::Cancelled);
        drop(session);
        let records = trace_records(&path);
        assert_trace_spans(
            &records,
            "operation::run_operation",
            &[(
                expected_arguments(vec![
                    trace_data("operation", json!("synthetic.cancelled")),
                    trace_data("cancellation_requested", json!(false)),
                    trace_omission("action", "unsupported_type"),
                ]),
                json!({
                    "kind": "data",
                    "value": {
                        "outcome": "cancelled",
                        "events": [
                            {"kind": "started", "operation": "synthetic.cancelled"},
                            {
                                "kind": "progress",
                                "phase": "finalizing",
                                "completed": 1,
                                "total": 2,
                            },
                            {"kind": "cancelled"},
                        ],
                    },
                }),
            )],
        );
        let operation_result = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "operation::run_operation"
            })
            .expect("risultato span annullata");
        assert_eq!(operation_result["result"]["value"]["outcome"], "cancelled");
        assert!(
            !operation_result["result"]["value"]
                .as_object()
                .unwrap()
                .contains_key("value")
        );
        let events = operation_result["result"]["value"]["events"]
            .as_array()
            .expect("eventi di annullamento serializzati");
        assert_eq!(events.len(), 3);
        assert_eq!(
            events[0],
            json!({"kind": "started", "operation": "synthetic.cancelled"})
        );
        assert_eq!(
            events[1],
            json!({"kind": "progress", "phase": "finalizing", "completed": 1, "total": 2})
        );
        assert_eq!(events[2], json!({"kind": "cancelled"}));
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
