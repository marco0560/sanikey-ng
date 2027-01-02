//! Estrazione confinata e inventario dei membri di archivi e immagini disco.

#[cfg(test)]
mod tests;

mod localization;

use crate::config::{IngestionConfig, PersonConfig};
use crate::inventory::{is_ingestion_excluded, staged_document_record};
use crate::logging::{
    Component as LogComponent, Session, TraceField, TraceOmission, TraceValue,
    redact_secret_assignments, trace_current, trace_sensitive_text,
};
use crate::metadata::DocumentRecord;
use crate::operation::{ErrorCode, OperationError, OperationLocale};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, UNIX_EPOCH};

const CONTAINER_SUFFIXES: &[&str] = &[".7z", ".img", ".iso", ".rar", ".tar.xz", ".zip"];

macro_rules! trace_container_call {
    ($name:literal, [$($field:expr),* $(,)?], result $result_projection:expr, $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $name, || vec![$($field),*]);
        let result = run_container_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish(($result_projection)(&result));
        }
        result
    }};
    ($name:literal, [$($field:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $name, || vec![$($field),*]);
        let result = run_container_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish(result.trace_value());
        }
        result
    }};
}

macro_rules! trace_container_projection {
    ($name:literal, $input:expr, $body:expr) => {
        trace_container_call!(
            $name,
            [TraceField::new("input", $input)],
            result |value: &TraceValue| value.clone(),
            $body
        )
    };
}

/// Converte gli esiti dei helper contenitori nella forma registrabile in Trace.
trait ContainerTraceOutput {
    fn trace_value(&self) -> TraceValue;
}

/// Registra il valore o l'errore con redazione del testo sensibile.
impl<T: std::fmt::Debug> ContainerTraceOutput for Result<T, OperationError> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Result<T, OperationError>>::trace_value",
            match self {
                Ok(_) => TraceValue::Omitted(TraceOmission::UnsupportedType),
                Err(error) => TraceValue::record(&[
                    TraceField::new("code", TraceValue::data(error.code().as_str())),
                    TraceField::new("message", error.trace_message_projection()),
                ]),
            },
            {
                match self {
                    Ok(value) => trace_sensitive_text(&format!("{value:#?}")),
                    Err(error) => TraceValue::Data(json!({
                        "state":"error",
                        "code":error.code().as_str(),
                        "message":error.trace_message_projection().to_json(),
                    })),
                }
            }
        )
    }
}

/// Rappresenta l'esito di un'operazione senza valore di ritorno.
impl ContainerTraceOutput for Result<(), String> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Result<(), String>>::trace_value",
            match self {
                Ok(()) => TraceValue::data("succeeded"),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("message", trace_sensitive_text(error)),
                ]),
            },
            {
                match self {
                    Ok(()) => TraceValue::data("succeeded"),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","message":trace_sensitive_text(error).to_json()}),
                    ),
                }
            }
        )
    }
}

/// Registra un percorso di risultato senza perderne la codifica nativa.
impl ContainerTraceOutput for Result<PathBuf, String> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Result<PathBuf, String>>::trace_value",
            match self {
                Ok(path) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("succeeded")),
                    TraceField::new("path", TraceValue::path(path)),
                ]),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("message", trace_sensitive_text(error)),
                ]),
            },
            {
                match self {
                    Ok(path) => TraceValue::path(path),
                    Err(error) => TraceValue::Data(
                        json!({"state":"error","message":trace_sensitive_text(error).to_json()}),
                    ),
                }
            }
        )
    }
}

/// Registra l'esito senza serializzare l'handle del file.
impl ContainerTraceOutput for Result<File, String> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Result<File, String>>::trace_value",
            match self {
                Ok(_) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("succeeded")),
                    TraceField::new(
                        "file_handle",
                        TraceValue::Omitted(TraceOmission::UnsupportedType)
                    ),
                ]),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("message", trace_sensitive_text(error)),
                ]),
            },
            {
                match self {
                    Ok(_) => TraceValue::record(&[
                        TraceField::new("state", TraceValue::data("succeeded")),
                        TraceField::new(
                            "file_handle",
                            TraceValue::Omitted(TraceOmission::UnsupportedType),
                        ),
                    ]),
                    Err(error) => TraceValue::record(&[
                        TraceField::new("state", TraceValue::data("error")),
                        TraceField::new("message", trace_sensitive_text(error)),
                    ]),
                }
            }
        )
    }
}

/// Registra l'elenco dei percorsi o l'errore di I/O.
impl ContainerTraceOutput for io::Result<Vec<PathBuf>> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<io::Result<Vec<PathBuf>>>::trace_value",
            match self {
                Ok(paths) => TraceValue::Data(Value::Array(
                    paths
                        .iter()
                        .map(|path| TraceValue::path(path).to_json())
                        .collect()
                )),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("message", trace_sensitive_text(&error.to_string())),
                ]),
            },
            {
                match self {
                    Ok(paths) => TraceValue::Data(Value::Array(
                        paths
                            .iter()
                            .map(|path| TraceValue::path(path).to_json())
                            .collect(),
                    )),
                    Err(error) => TraceValue::record(&[
                        TraceField::new("state", TraceValue::data("error")),
                        TraceField::new("message", trace_sensitive_text(&error.to_string())),
                    ]),
                }
            }
        )
    }
}

/// Registra il completamento o l'errore di un'operazione di I/O.
impl ContainerTraceOutput for io::Result<()> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<io::Result<()>>::trace_value",
            match self {
                Ok(()) => TraceValue::data("succeeded"),
                Err(error) => TraceValue::record(&[
                    TraceField::new("state", TraceValue::data("error")),
                    TraceField::new("message", trace_sensitive_text(&error.to_string())),
                ]),
            },
            {
                match self {
                    Ok(()) => TraceValue::data("succeeded"),
                    Err(error) => TraceValue::record(&[
                        TraceField::new("state", TraceValue::data("error")),
                        TraceField::new("message", trace_sensitive_text(&error.to_string())),
                    ]),
                }
            }
        )
    }
}

/// Redige le assegnazioni di segreti nel testo restituito.
impl ContainerTraceOutput for String {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<String>::trace_value",
            trace_sensitive_text(self),
            trace_sensitive_text(self)
        )
    }
}

/// Registra la presenza e il percorso nativo facoltativo.
impl ContainerTraceOutput for Option<PathBuf> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Option<PathBuf>>::trace_value",
            self.as_deref()
                .map_or_else(|| TraceValue::data(false), TraceValue::path),
            self.as_deref()
                .map_or_else(|| TraceValue::data(false), TraceValue::path)
        )
    }
}

/// Registra codice e messaggio redatto dell'errore operativo.
impl ContainerTraceOutput for OperationError {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<OperationError>::trace_value",
            TraceValue::record(&[
                TraceField::new("code", TraceValue::data(self.code().as_str())),
                TraceField::new("message", self.trace_message_projection()),
            ]),
            TraceValue::record(&[
                TraceField::new("state", TraceValue::data("error")),
                TraceField::new("code", TraceValue::data(self.code().as_str())),
                TraceField::new("message", self.trace_message_projection()),
            ])
        )
    }
}

/// Redige la rappresentazione diagnostica dell'errore sevenz.
impl ContainerTraceOutput for sevenz_rust2::Error {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<sevenz_rust2::Error>::trace_value",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
            trace_sensitive_text(&format!("{self:?}"))
        )
    }
}

/// Registra direttamente il risultato booleano.
impl ContainerTraceOutput for bool {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<bool>::trace_value",
            TraceValue::data(*self),
            TraceValue::data(*self)
        )
    }
}

/// Redige e registra ciascuna stringa del risultato.
impl ContainerTraceOutput for Vec<String> {
    fn trace_value(&self) -> TraceValue {
        trace_container_projection!(
            "containers::ContainerTraceOutput<Vec<String>>::trace_value",
            TraceValue::Data(Value::Array(
                self.iter()
                    .map(|value| trace_sensitive_text(value).to_json())
                    .collect(),
            )),
            TraceValue::Data(Value::Array(
                self.iter()
                    .map(|value| trace_sensitive_text(value).to_json())
                    .collect(),
            ))
        )
    }
}

fn run_container_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(LogComponent::Core, "containers::run_container_body", || {
        vec![TraceField::new(
            "body_callback",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

fn trace_document(document: &DocumentRecord) -> TraceValue {
    trace_container_call!(
        "containers::trace_document",
        [
            TraceField::new("document_id", trace_sensitive_text(&document.document_id)),
            TraceField::new("patient_id", trace_sensitive_text(&document.patient_id)),
            TraceField::new("path", TraceValue::path(&document.path)),
            TraceField::new("title", trace_sensitive_text(&document.title)),
            TraceField::new("category", trace_sensitive_text(&document.category)),
            TraceField::new("kind", trace_sensitive_text(&document.kind)),
            TraceField::new("sha256", trace_sensitive_text(&document.sha256)),
            TraceField::new("date", document.date.as_deref().map_or(TraceValue::Data(Value::Null), trace_sensitive_text)),
            TraceField::new("series", document.series.as_deref().map_or(TraceValue::Data(Value::Null), trace_sensitive_text)),
            TraceField::new("tags", TraceValue::Data(Value::Array(document.tags.iter().map(|tag| trace_sensitive_text(tag).to_json()).collect()))),
            TraceField::new("origin", trace_sensitive_text(&document.origin)),
            TraceField::new("container_id", document.container_id.as_deref().map_or(TraceValue::Data(Value::Null), trace_sensitive_text)),
            TraceField::new("internal_path", document.internal_path.as_deref().map_or(TraceValue::Data(Value::Null), trace_sensitive_text)),
        ],
        result |value: &TraceValue| value.clone(),
        TraceValue::Data(json!({
        "document_id": trace_sensitive_text(&document.document_id).to_json(),
        "patient_id": trace_sensitive_text(&document.patient_id).to_json(),
        "path": TraceValue::path(&document.path).to_json(),
        "title": trace_sensitive_text(&document.title).to_json(),
        "category": trace_sensitive_text(&document.category).to_json(),
        "kind": trace_sensitive_text(&document.kind).to_json(),
        "sha256": trace_sensitive_text(&document.sha256).to_json(),
        "date": document.date.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "series": document.series.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "tags": document.tags.iter().map(|value| trace_sensitive_text(value).to_json()).collect::<Vec<_>>(),
        "origin": trace_sensitive_text(&document.origin).to_json(),
        "container_id": document.container_id.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "internal_path": document.internal_path.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        }))
    )
}

fn trace_documents(documents: &[DocumentRecord]) -> TraceValue {
    trace_container_call!(
    "containers::trace_documents",
    [TraceField::new("documents", TraceValue::Data(Value::Array(documents.iter().map(|document| trace_document(document).to_json()).collect())))],
    result |value: &TraceValue| value.clone(),
    TraceValue::Data(Value::Array(
    documents
        .iter()
        .map(|document| trace_document(document).to_json())
        .collect(),
    )))
}

fn trace_staging_result(result: &Result<ContainerStagingResult, OperationError>) -> TraceValue {
    trace_container_call!(
        "containers::trace_staging_result",
        [TraceField::new("result", match result {
            Ok(value) => TraceValue::record(&[
                TraceField::new("state", TraceValue::data("succeeded")),
                TraceField::new("documents", trace_documents(&value.documents)),
                TraceField::new("nested_containers", trace_documents(&value.nested_containers)),
                TraceField::new("members", TraceValue::Data(Value::Array(value.members.iter().map(|member| json!({
                    "container_id": trace_sensitive_text(&member.container_id).to_json(),
                    "document_id": trace_sensitive_text(&member.document_id).to_json(),
                    "internal_path": trace_sensitive_text(&member.internal_path).to_json(),
                    "path": trace_sensitive_text(&member.path).to_json(),
                    "kind": trace_sensitive_text(&member.kind).to_json(),
                    "sha256": trace_sensitive_text(&member.sha256).to_json(),
                    "size": member.size,
                    "mtime_ns": member.mtime_ns,
                })).collect()))),
                TraceField::new("manifest", TraceValue::path(&value.manifest)),
                TraceField::new("warning_messages", TraceValue::Data(Value::Array(value.warning_messages.iter().map(|warning| trace_sensitive_text(warning).to_json()).collect()))),
            ]),
            Err(error) => error.trace_value(),
        })],
        result |value: &TraceValue| value.clone(),
        match result {
        Ok(result) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("succeeded")),
            TraceField::new("documents", trace_documents(&result.documents)),
            TraceField::new(
                "nested_containers",
                trace_documents(&result.nested_containers),
            ),
            TraceField::new(
                "members_debug",
                trace_sensitive_text(&format!("{:#?}", result.members)),
            ),
            TraceField::new(
                "member_path_native_encoding",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new("manifest", TraceValue::path(&result.manifest)),
            TraceField::new(
                "warning_messages",
                TraceValue::Data(Value::Array(
                    result
                        .warning_messages
                        .iter()
                        .map(|warning| trace_sensitive_text(warning).to_json())
                        .collect(),
                )),
            ),
        ]),
        Err(error) => error.trace_value(),
        }
    )
}

fn trace_member_result(
    result: &Result<StagedContainerMember, OperationError>,
    source_path: &Path,
) -> TraceValue {
    trace_container_call!(
        "containers::trace_member_result",
        [
            TraceField::new("result", match result {
                Ok(member) => TraceValue::record(&[
                    TraceField::new("container_id", trace_sensitive_text(&member.container_id)),
                    TraceField::new("document_id", trace_sensitive_text(&member.document_id)),
                    TraceField::new("internal_path", trace_sensitive_text(&member.internal_path)),
                    TraceField::new("path", trace_sensitive_text(&member.path)),
                    TraceField::new("kind", trace_sensitive_text(&member.kind)),
                    TraceField::new("sha256", trace_sensitive_text(&member.sha256)),
                    TraceField::new("size", TraceValue::data(member.size)),
                    TraceField::new("mtime_ns", TraceValue::data(member.mtime_ns.to_string())),
                ]),
                Err(error) => error.trace_value(),
            }),
            TraceField::new("source_path", TraceValue::path(source_path)),
        ],
        result |value: &TraceValue| value.clone(),
        match result {
        Ok(result) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("succeeded")),
            TraceField::new("value_debug", trace_sensitive_text(&format!("{result:#?}"))),
            TraceField::new("source_path_native", TraceValue::path(source_path)),
            TraceField::new(
                "output_path_encoding",
                TraceValue::data("lossy_utf8_string_in_StagedContainerMember"),
            ),
        ]),
        Err(error) => error.trace_value(),
        }
    )
}

/// Rappresenta un file derivato da un membro estratto.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedContainerMember {
    /// Identificatore SHA-256 del documento contenitore.
    pub container_id: String,
    /// Identificatore SHA-256 del file estratto.
    pub document_id: String,
    /// Percorso POSIX del membro dentro il contenitore.
    pub internal_path: String,
    /// Percorso assoluto del file generato nello staging.
    pub path: String,
    /// Tipo documentale classificato dal nome e dal contenuto.
    pub kind: String,
    /// Digest SHA-256 dei byte estratti.
    pub sha256: String,
    /// Dimensione del file in byte.
    pub size: u64,
    /// Tempo di modifica espresso in nanosecondi da Unix epoch.
    pub mtime_ns: u128,
}

/// Risultati dell'estrazione ricorsiva dei contenitori.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContainerStagingResult {
    /// Membri ammessi nella pipeline documentale.
    pub documents: Vec<DocumentRecord>,
    /// Manifest di tutti i file regolari estratti.
    pub members: Vec<StagedContainerMember>,
    /// Errori di singoli contenitori che non interrompono lo staging.
    pub warning_messages: Vec<String>,
    /// Percorso del manifest JSON generato.
    pub manifest: PathBuf,
    /// Percorsi di archivio derivati da membri estratti.
    pub nested_containers: Vec<DocumentRecord>,
}

/// Estrae i contenitori riconosciuti e scrive il manifest di provenienza.
///
/// I membri vengono scritti solo sotto `local_build/staging/containers`.
/// Il riconoscimento mantiene le estensioni della baseline; ogni parser
/// verifica il contenuto del formato prima di estrarre.
///
/// # Errors
///
/// Restituisce `ErrorCode::Configuration` se non è possibile creare o
/// sostituire le directory di staging, acquisire il lock o scrivere il
/// manifest.
pub fn stage_container_documents(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> Result<ContainerStagingResult, OperationError> {
    trace_container_call!(
        "containers::stage_container_documents",
        [
            TraceField::new("person_id", trace_sensitive_text(&person.id)),
            TraceField::new("local_build", TraceValue::path(&person.local_build)),
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "archive_payload",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        result trace_staging_result,
        stage_container_documents_impl(person, documents)
    )
}

fn stage_container_documents_impl(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> Result<ContainerStagingResult, OperationError> {
    trace_container_call!(
        "containers::stage_container_documents_impl",
        [
            TraceField::new("person_id", trace_sensitive_text(&person.id)),
            TraceField::new("local_build", TraceValue::path(&person.local_build)),
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "lock_and_staging_state",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        result trace_staging_result,
        {
            fs::create_dir_all(&person.local_build).map_err(|cause| {
                filesystem_error(
                    ContainerFilesystemError::CreateBuildDirectory,
                    &person.local_build,
                    cause,
                )
            })?;
            let lock_path = person.local_build.join(".container-staging.lock");
            let lock = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&lock_path)
                .map_err(|cause| {
                    filesystem_error(ContainerFilesystemError::OpenLock, &lock_path, cause)
                })?;
            lock.lock().map_err(|cause| {
                filesystem_error(ContainerFilesystemError::AcquireLock, &lock_path, cause)
            })?;

            let staging_parent = person.local_build.join("staging");
            ensure_real_directory(&staging_parent).map_err(|cause| {
                filesystem_error(
                    ContainerFilesystemError::CreateStaging,
                    &staging_parent,
                    cause,
                )
            })?;
            let staging_root = staging_parent.join("containers");
            ensure_real_directory(&staging_root).map_err(|cause| {
                filesystem_error(ContainerFilesystemError::CreateStaging, &staging_root, cause)
            })?;
            let work_root = staging_parent.join("container-work");
            ensure_real_directory(&work_root).map_err(|cause| {
                filesystem_error(ContainerFilesystemError::CreateStaging, &work_root, cause)
            })?;

            let mut initial: Vec<_> = documents
                .iter()
                .filter(|document| is_container_path(&document.path))
                .cloned()
                .collect();
            initial.sort_by(|left, right| left.path.cmp(&right.path));
            let mut queue: VecDeque<_> = initial.into();
            let mut processed = HashSet::new();
            let mut result = ContainerStagingResult {
                documents: Vec::new(),
                members: Vec::new(),
                warning_messages: Vec::new(),
                manifest: person
                    .local_build
                    .join("manifests")
                    .join("container_staging.json"),
                nested_containers: Vec::new(),
            };

            let budget = crate::parallelism::worker_budget().max(1);
            while !queue.is_empty() {
                let mut batch = Vec::new();
                while batch.len() < budget {
                    // External extractors can create their own worker threads.
                    // Run them alone until their concurrency can be controlled.
                    if !batch.is_empty() && queue.front().is_some_and(|item| !cacheable_container(&item.path)) {
                        break;
                    }
                    let Some(container) = queue.pop_front() else { break };
                    let mut components = Path::new(&container.document_id).components();
                    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
                        return Err(filesystem_error(
                            ContainerFilesystemError::CreateContainerStaging,
                            &staging_root,
                            io::Error::new(io::ErrorKind::InvalidInput, "identificatore contenitore non valido"),
                        ));
                    }
                    if processed.insert(container.document_id.clone()) {
                        let external = !cacheable_container(&container.path);
                        batch.push(container);
                        if external { break; }
                    }
                }
                let completed = std::thread::scope(|scope| {
                    let mut handles = Vec::with_capacity(batch.len());
                    for (slot, container) in batch.into_iter().enumerate() {
                        let root = &staging_root;
                        let work = &work_root;
                        let link = Session::current().filter(Session::trace_enabled)
                            .map(|session| session.trace_link());
                        handles.push(scope.spawn(move || {
                            let process = || prepare_staged_container(person, &container, root, work, slot);
                            let staged = match link { Some(link) => link.scoped(process), None => process() };
                            (container, staged)
                        }));
                    }
                    handles.into_iter().map(|handle| handle.join().expect("container staging worker panicked"))
                        .collect::<Vec<_>>()
                });
                for (container, staged) in completed {
                    match staged? {
                        Ok(documents) => for document in documents {
                            result.members.push(member_record(&container, &document)?);
                            if should_ingest_staged_document(&person.ingestion, &document) {
                                result.documents.push(document.clone());
                            }
                            if is_container_path(&document.path) {
                                result.nested_containers.push(document.clone());
                                queue.push_back(document);
                            }
                        },
                        Err(cause) => result.warning_messages.push(format!(
                            "{}: staging contenitore non riuscito: {cause}", container.path.display()
                        )),
                    }
                }
            }

            // Obsolete staged containers must not survive after the source
            // inventory changes. Do this after processing nested archives.
            for entry in fs::read_dir(&staging_root).map_err(|cause| {
                filesystem_error(ContainerFilesystemError::ReadContainerStaging, &staging_root, cause)
            })? {
                let entry = entry.map_err(|cause| {
                    filesystem_error(ContainerFilesystemError::ReadContainerStaging, &staging_root, cause)
                })?;
                if entry.file_name().to_str().is_some_and(|id| processed.contains(id)) { continue; }
                let path = entry.path();
                let kind = entry.file_type().map_err(|cause| {
                    filesystem_error(ContainerFilesystemError::ReplaceStaging, &path, cause)
                })?;
                let removal = if kind.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
                removal.map_err(|cause| filesystem_error(ContainerFilesystemError::ReplaceStaging, &path, cause))?;
            }
            let cache_root = person.local_build.join("staging/container-cache");
            if fs::symlink_metadata(&cache_root).is_ok_and(|metadata| metadata.file_type().is_dir())
                && let Ok(entries) = fs::read_dir(&cache_root) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if name.to_str().and_then(|value| value.strip_suffix(".json"))
                        .is_some_and(|id| processed.contains(id)) { continue; }
                    let path = entry.path();
                    let _ = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                        fs::remove_dir_all(path)
                    } else { fs::remove_file(path) };
                }
            }

            // Temporary paths live outside the final target namespace, so a
            // valid document ID can never collide with another job's scratch.
            cleanup_staging_work(&work_root).map_err(|cause| {
                filesystem_error(ContainerFilesystemError::ReplaceStaging, &work_root, cause)
            })?;

            write_manifest(person, &mut result)?;
            let _ = lock.unlock();
            Ok(result)
        }
    )
}

fn ensure_real_directory(path: &Path) -> io::Result<()> {
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if fs::symlink_metadata(path)?.file_type().is_dir() {
                Ok(())
            } else {
                Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "directory di staging non sicura",
                ))
            }
        }
        Err(error) => Err(error),
    }
}

fn cleanup_staging_work(root: &Path) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(slot) = name.strip_prefix("slot-").and_then(|value| {
            value
                .strip_suffix(".new")
                .or_else(|| value.strip_suffix(".old"))
        }) else {
            continue;
        };
        if slot.is_empty() || !slot.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

// Reuse is limited to parsers whose behavior is provided by this executable.
// External extractors can change independently of the installed SaniKey version.
fn cacheable_container(path: &Path) -> bool {
    matches!(known_suffix(path).as_str(), ".zip" | ".tar.xz")
}

fn staging_cache_path(person: &PersonConfig, container: &DocumentRecord) -> PathBuf {
    person
        .local_build
        .join("staging/container-cache")
        .join(format!("{}.json", container.document_id))
}

fn staging_documents(
    person: &PersonConfig,
    container: &DocumentRecord,
    target: &Path,
) -> Result<Vec<DocumentRecord>, OperationError> {
    let mut paths = regular_files(target).map_err(|cause| {
        filesystem_error(
            ContainerFilesystemError::ReadContainerStaging,
            target,
            cause,
        )
    })?;
    paths.sort();
    paths
        .into_iter()
        .map(|path| staged_document_record(path, target, &person.id, &container.document_id))
        .collect()
}

// Do not accept a staged tree containing symlinks or special files, even if a
// manifest describes only its regular files. This is a cache miss, not an error.
fn staging_tree_is_regular(target: &Path) -> bool {
    if !fs::symlink_metadata(target).is_ok_and(|metadata| metadata.file_type().is_dir()) {
        return false;
    }
    let mut pending = vec![target.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        for entry in entries {
            let Ok(entry) = entry else { return false };
            let Ok(kind) = entry.file_type() else {
                return false;
            };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if !kind.is_file() {
                return false;
            }
        }
    }
    true
}

fn staging_cache_value(
    container: &DocumentRecord,
    target: &Path,
    documents: &[DocumentRecord],
) -> Option<Value> {
    let mut members = Vec::with_capacity(documents.len());
    for document in documents {
        let relative = document.path.strip_prefix(target).ok()?.to_str()?;
        members.push(json!({"path": relative, "sha256": document.sha256}));
    }
    Some(json!({
        "schema_version": 1,
        "extractor_version": env!("CARGO_PKG_VERSION"),
        "source_sha256": container.sha256,
        "suffix": known_suffix(&container.path),
        "members": members,
    }))
}

fn cached_staging(
    person: &PersonConfig,
    container: &DocumentRecord,
    target: &Path,
) -> Option<Vec<DocumentRecord>> {
    if !cacheable_container(&container.path) || !staging_tree_is_regular(target) {
        return None;
    }
    let cache_root = person.local_build.join("staging/container-cache");
    if !fs::symlink_metadata(cache_root).is_ok_and(|metadata| metadata.file_type().is_dir()) {
        return None;
    }
    if source_digest(&container.path).as_deref() != Some(container.sha256.as_str()) {
        return None;
    }
    let cached: Value =
        serde_json::from_slice(&fs::read(staging_cache_path(person, container)).ok()?).ok()?;
    let documents = staging_documents(person, container, target).ok()?;
    if source_digest(&container.path).as_deref() != Some(container.sha256.as_str()) {
        return None;
    }
    (staging_cache_value(container, target, &documents)? == cached).then_some(documents)
}

fn source_digest(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 65536];
    loop {
        let count = file.read(&mut buf).ok()?;
        if count == 0 {
            break;
        }
        hasher.update(&buf[..count]);
    }
    Some(format!("{:x}", hasher.finalize()))
}

fn save_staging_cache(
    person: &PersonConfig,
    container: &DocumentRecord,
    target: &Path,
    documents: &[DocumentRecord],
) {
    if !cacheable_container(&container.path) {
        return;
    }
    if source_digest(&container.path).as_deref() != Some(container.sha256.as_str()) {
        return;
    }
    let Some(value) = staging_cache_value(container, target, documents) else {
        return;
    };
    let path = staging_cache_path(person, container);
    let Some(parent) = path.parent() else { return };
    if ensure_real_directory(parent).is_err() {
        return;
    }
    let temporary = path.with_extension("json.tmp");
    let Ok(bytes) = serde_json::to_vec(&value) else {
        return;
    };
    let _ = fs::remove_file(&temporary);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if options
        .open(&temporary)
        .and_then(|mut file| file.write_all(&bytes))
        .is_ok()
    {
        let _ = fs::rename(&temporary, &path);
    }
    let _ = fs::remove_file(temporary);
}

fn prepare_staged_container(
    person: &PersonConfig,
    container: &DocumentRecord,
    root: &Path,
    work_root: &Path,
    slot: usize,
) -> Result<Result<Vec<DocumentRecord>, String>, OperationError> {
    let target = root.join(&container.document_id);
    if let Some(documents) = cached_staging(person, container, &target) {
        return Ok(Ok(documents));
    }
    let temporary = work_root.join(format!("slot-{slot}.new"));
    let backup = work_root.join(format!("slot-{slot}.old"));
    for path in [&temporary, &backup] {
        match fs::remove_dir_all(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(filesystem_error(
                    ContainerFilesystemError::ReplaceStaging,
                    path,
                    error,
                ));
            }
        }
    }
    fs::create_dir_all(&temporary).map_err(|cause| {
        filesystem_error(
            ContainerFilesystemError::CreateContainerStaging,
            &temporary,
            cause,
        )
    })?;
    if let Err(cause) = extract_container(&container.path, &temporary) {
        let _ = fs::remove_dir_all(&temporary);
        let _ = fs::remove_dir_all(&target);
        let cache_root = person.local_build.join("staging/container-cache");
        if fs::symlink_metadata(cache_root).is_ok_and(|metadata| metadata.file_type().is_dir()) {
            let _ = fs::remove_file(staging_cache_path(person, container));
        }
        return Ok(Err(cause));
    }
    let old_exists = target.exists();
    if old_exists {
        fs::rename(&target, &backup).map_err(|cause| {
            filesystem_error(ContainerFilesystemError::ReplaceStaging, &target, cause)
        })?;
    }
    if let Err(cause) = fs::rename(&temporary, &target) {
        if old_exists {
            let _ = fs::rename(&backup, &target);
        }
        return Err(filesystem_error(
            ContainerFilesystemError::ReplaceStaging,
            &target,
            cause,
        ));
    }
    if old_exists {
        let _ = fs::remove_dir_all(&backup);
    }
    let documents = staging_documents(person, container, &target)?;
    save_staging_cache(person, container, &target, &documents);
    Ok(Ok(documents))
}

fn is_container_path(path: &Path) -> bool {
    trace_container_call!(
        "containers::is_container_path",
        [TraceField::new("path", TraceValue::path(path))],
        is_container_path_impl(path)
    )
}

fn is_container_path_impl(path: &Path) -> bool {
    trace_container_call!(
        "containers::is_container_path_impl",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = name.to_lowercase();
            CONTAINER_SUFFIXES
                .iter()
                .any(|suffix| name.ends_with(suffix))
        }
    )
}

fn should_ingest_staged_document(ingestion: &IngestionConfig, document: &DocumentRecord) -> bool {
    trace_container_call!(
        "containers::should_ingest_staged_document",
        [
            TraceField::new(
                "ingestion",
                trace_sensitive_text(&format!("{ingestion:#?}"))
            ),
            TraceField::new("document", trace_document(document)),
        ],
        should_ingest_staged_document_impl(ingestion, document)
    )
}

fn should_ingest_staged_document_impl(
    ingestion: &IngestionConfig,
    document: &DocumentRecord,
) -> bool {
    trace_container_call!(
        "containers::should_ingest_staged_document_impl",
        [
            TraceField::new(
                "ingestion",
                trace_sensitive_text(&format!("{ingestion:#?}"))
            ),
            TraceField::new("document", trace_document(document)),
        ],
        {
            if document
                .internal_path
                .as_deref()
                .is_some_and(|path| is_ingestion_excluded(ingestion, path))
            {
                return false;
            }
            matches!(
                document.kind.as_str(),
                "dicom_file" | "dicom_img" | "dicom_iso" | "office" | "pdf" | "text"
            )
        }
    )
}

fn extract_container(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_container",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "archive_payload",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_container_impl(source, target)
    )
}

fn extract_container_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_container_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "archive_payload",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            let suffix = known_suffix(source);
            match suffix.as_str() {
                ".zip" => extract_zip(source, target),
                ".7z" => extract_7z(source, target),
                ".tar.xz" => extract_tar_xz(source, target),
                ".rar" => extract_rar(source, target),
                ".img" | ".iso" => extract_disk_image(source, target),
                _ => Err(format!("formato contenitore non supportato {suffix}")),
            }
        }
    )
}

fn extract_zip(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_zip",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::UnsupportedType)
            ),
        ],
        extract_zip_impl(source, target)
    )
}

fn extract_zip_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_zip_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::UnsupportedType)
            )
        ],
        {
            let file = File::open(source).map_err(|cause| cause.to_string())?;
            let mut archive = zip::ZipArchive::new(file).map_err(|cause| cause.to_string())?;
            for index in 0..archive.len() {
                let mut member = archive.by_index(index).map_err(|cause| cause.to_string())?;
                if member.is_dir() {
                    continue;
                }
                let relative = member.enclosed_name().ok_or_else(|| {
                    format!("percorso membro contenitore non sicuro: {}", member.name())
                })?;
                let output = checked_output_path(target, &relative)?;
                write_member(&mut member, &output)?;
            }
            Ok(())
        }
    )
}

fn extract_7z(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_7z",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::UnsupportedType)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_7z_impl(source, target)
    )
}

fn extract_7z_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_7z_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::UnsupportedType)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            )
        ],
        {
            let result = sevenz_rust2::decompress_file_with_extract_fn(
                source,
                target,
                |entry, reader, destination| {
                    if entry.is_directory() || entry.is_anti_item() {
                        return Ok(true);
                    }
                    let safe_path = safe_member_path(target, entry.name()).map_err(sevenz_error)?;
                    if safe_path != *destination {
                        return Err(sevenz_error("percorso membro 7z non confinato"));
                    }
                    let mut output = create_member(&safe_path).map_err(sevenz_error)?;
                    copy_member_stream(reader, &mut output)
                        .map_err(|cause| sevenz_rust2::Error::Io(cause, "read member".into()))?;
                    output
                        .flush()
                        .map_err(|cause| sevenz_rust2::Error::Io(cause, "flush member".into()))?;
                    Ok(true)
                },
            );
            let Err(rust_error) = result else {
                return Ok(());
            };
            let rust_error = rust_error.to_string();
            clear_directory_contents(target).map_err(|cause| cause.to_string())?;
            let seven_zip = find_program("7zz")
                .or_else(|| find_program("7z"))
                .ok_or_else(|| format!("estrazione 7z Rust non riuscita: {rust_error}"))?;
            extract_7z_external_fallback(source, target, &seven_zip, &rust_error)
        }
    )
}

fn extract_7z_external_fallback(
    source: &Path,
    target: &Path,
    seven_zip: &Path,
    rust_error: &str,
) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_7z_external_fallback",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("program", TraceValue::path(seven_zip)),
            TraceField::new("rust_error", trace_sensitive_text(rust_error)),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            let listing = run_archive_process_output(
                "7z_rust_fallback_listing",
                seven_zip,
                &["l", "-slt", "-p-"],
                source,
            )
            .map_err(|cause| cause.to_string())?;
            if !listing.status.success() {
                return Err(format!("estrazione 7z Rust non riuscita: {rust_error}"));
            }
            let names = parse_7z_listing(&String::from_utf8_lossy(&listing.stdout));
            extract_listed_members(seven_zip, source, target, &names, true, None)
        }
    )
}

fn extract_tar_xz(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_tar_xz",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_tar_xz_impl(source, target)
    )
}

fn extract_tar_xz_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_tar_xz_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            )
        ],
        {
            let input = File::open(source).map_err(|cause| cause.to_string())?;
            let decoder = xz2::read::XzDecoder::new_multi_decoder(input);
            let mut archive = tar::Archive::new(decoder);
            let entries = archive.entries().map_err(|cause| cause.to_string())?;
            for entry in entries {
                let mut entry = entry.map_err(|cause| cause.to_string())?;
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let archive_path = entry.path().map_err(|cause| cause.to_string())?;
                let path_trace =
                    trace_current(LogComponent::Core, "containers::tar_member_path", || {
                        vec![TraceField::new(
                            "archive_path_native",
                            TraceValue::path(archive_path.as_ref()),
                        )]
                    });
                let name = archive_path.to_string_lossy().replace('\\', "/");
                if let Some(path_trace) = path_trace {
                    let _ = path_trace.finish(TraceValue::data(json!({
                        "normalized_name_lossy": name,
                        "native_path_conversion": "to_string_lossy",
                    })));
                }
                let relative = safe_member_path(target, &name)?;
                let output = create_member(&relative)?;
                let mut output = output;
                io::copy(&mut entry, &mut output).map_err(|cause| cause.to_string())?;
            }
            Ok(())
        }
    )
}

fn extract_rar(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_rar",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_rar_impl(source, target)
    )
}

fn extract_rar_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_rar_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            )
        ],
        {
            let unrar =
                find_program("unrar").ok_or_else(|| "comando unrar non installato".to_owned())?;
            extract_rar_with_program(source, target, &unrar)
        }
    )
}

fn extract_rar_with_program(source: &Path, target: &Path, unrar: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_rar_with_program",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("program", TraceValue::path(unrar)),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            let validation =
                run_archive_process_status("rar_validation", unrar, &["t", "-p-"], source)
                    .map_err(|cause| cause.to_string())?;
            if !validation.success() {
                return Err("verifica del contenitore RAR non riuscita".to_owned());
            }
            let listing = run_archive_process_output("rar_listing", unrar, &["lb", "-p-"], source)
                .map_err(|cause| cause.to_string())?;
            if !listing.status.success() {
                return Err("elenco RAR non riuscito".to_owned());
            }
            let names = String::from_utf8_lossy(&listing.stdout);
            for name in names
                .lines()
                .filter(|name| !name.is_empty() && !name.ends_with('/') && !name.ends_with('\\'))
            {
                let normalized = name.trim_end_matches(['\r', '/']);
                let relative = safe_member_path(target, normalized)?;
                let output = create_member(&relative)?;
                extract_process_to_file(
                    Command::new(unrar)
                        .args(["p", "-inul", "-idq", "-p-"])
                        .arg(source)
                        .arg(name),
                    output,
                    None,
                )?;
            }
            Ok(())
        }
    )
}

fn extract_disk_image(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_disk_image",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_disk_image_impl(source, target)
    )
}

fn extract_disk_image_impl(source: &Path, target: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_disk_image_impl",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            )
        ],
        {
            let seven_zip = find_program("7zz").or_else(|| find_program("7z"));
            extract_disk_image_with_programs(source, target, seven_zip, || find_program("bsdtar"))
        }
    )
}

fn extract_disk_image_with_programs(
    source: &Path,
    target: &Path,
    seven_zip: Option<PathBuf>,
    find_bsdtar: impl FnOnce() -> Option<PathBuf>,
) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_disk_image_with_programs",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "seven_zip_program",
                seven_zip
                    .as_deref()
                    .map(TraceValue::path)
                    .unwrap_or(TraceValue::data("unavailable"))
            ),
            TraceField::new(
                "bsdtar_discovery",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "archive_password",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            if let Some(seven_zip) = seven_zip {
                let listing =
                    run_disk_image_listing("7z_primary", &seven_zip, &["l", "-slt", "-p-"], source)
                        .map_err(|cause| cause.to_string())?;
                if listing.status.success() {
                    let names = parse_7z_listing(&String::from_utf8_lossy(&listing.stdout));
                    if extract_listed_members(
                        &seven_zip,
                        source,
                        target,
                        &names,
                        true,
                        Some(Duration::from_secs(300)),
                    )
                    .is_ok()
                    {
                        return Ok(());
                    }
                    clear_directory_contents(target).map_err(|cause| cause.to_string())?;
                }
            }

            let bsdtar = find_bsdtar().ok_or_else(|| {
                "comandi 7z e bsdtar non disponibili o immagine non leggibile".to_owned()
            })?;
            let listing = run_disk_image_listing("bsdtar_fallback", &bsdtar, &["-tf"], source)
                .map_err(|cause| cause.to_string())?;
            if !listing.status.success() {
                return Err("elenco dell'immagine con bsdtar non riuscito".to_owned());
            }
            let names: Vec<_> = String::from_utf8_lossy(&listing.stdout)
                .lines()
                .map(str::to_owned)
                .collect();
            extract_listed_members(
                &bsdtar,
                source,
                target,
                &names,
                false,
                Some(Duration::from_secs(300)),
            )
        }
    )
}

fn run_disk_image_listing(
    strategy: &'static str,
    program: &Path,
    arguments: &[&str],
    source: &Path,
) -> std::io::Result<std::process::Output> {
    let trace = trace_current(
        LogComponent::Core,
        "containers::run_disk_image_listing",
        || {
            let mut argv = arguments
                .iter()
                .map(|argument| json!(argument))
                .collect::<Vec<_>>();
            argv.push(TraceValue::path(source).to_json());
            vec![
                TraceField::new("strategy", TraceValue::data(strategy)),
                TraceField::new("fallback", TraceValue::data(strategy == "bsdtar_fallback")),
                TraceField::new("program", TraceValue::path(program)),
                TraceField::new("argv", TraceValue::Data(Value::Array(argv))),
                TraceField::new(
                    "external_internal_execution",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let output = Command::new(program).args(arguments).arg(source).output();
    if let Some(trace) = trace {
        let result = match &output {
            Ok(output) => {
                #[cfg(unix)]
                let signal = {
                    use std::os::unix::process::ExitStatusExt;
                    output.status.signal()
                };
                #[cfg(not(unix))]
                let signal: Option<i32> = None;
                TraceValue::Data(json!({
                    "outcome": "process_exited",
                    "success": output.status.success(),
                    "code": output.status.code(),
                    "signal": signal,
                    "stdout": trace_process_output(&output.stdout).to_json(),
                    "stderr": trace_process_output(&output.stderr).to_json(),
                    "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                }))
            }
            Err(error) => TraceValue::Data(json!({
                "outcome": "spawn_failed",
                "error_kind": format!("{:?}", error.kind()),
                "error": trace_sensitive_text(&error.to_string()).to_json(),
                "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
            })),
        };
        let _ = trace.finish(result);
    }
    output
}

fn trace_process_output(bytes: &[u8]) -> TraceValue {
    trace_container_call!(
        "containers::trace_process_output",
        [TraceField::new(
            "bytes",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )],
        result |value: &TraceValue| value.clone(),
        if let Ok(text) = std::str::from_utf8(bytes) {
            trace_sensitive_text(text)
        } else {
            let lossy = String::from_utf8_lossy(bytes);
            let redacted = redact_secret_assignments(&lossy);
            TraceValue::record(&[
                TraceField::new("redacted_text", trace_sensitive_text(&redacted)),
                TraceField::new("byte_length", TraceValue::data(bytes.len() as u64)),
                TraceField::new(
                    "raw_bytes",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ])
        }
    )
}

fn run_archive_process_output(
    strategy: &'static str,
    program: &Path,
    arguments: &[&str],
    source: &Path,
) -> std::io::Result<std::process::Output> {
    let trace = trace_current(
        LogComponent::Core,
        "containers::run_archive_process_output",
        || {
            let mut argv = arguments
                .iter()
                .map(|argument| json!(argument))
                .collect::<Vec<_>>();
            argv.push(TraceValue::path(source).to_json());
            vec![
                TraceField::new("strategy", TraceValue::data(strategy)),
                TraceField::new("program", TraceValue::path(program)),
                TraceField::new("argv", TraceValue::Data(Value::Array(argv))),
                TraceField::new("stdout_capture", TraceValue::data(true)),
                TraceField::new("stderr_capture", TraceValue::data(false)),
                TraceField::new(
                    "external_internal_execution",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let output = Command::new(program)
        .args(arguments)
        .arg(source)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    if let Some(trace) = trace {
        let result = match &output {
            Ok(output) => {
                #[cfg(unix)]
                let signal = {
                    use std::os::unix::process::ExitStatusExt;
                    output.status.signal()
                };
                #[cfg(not(unix))]
                let signal: Option<i32> = None;
                TraceValue::Data(json!({
                    "outcome": "process_exited",
                    "success": output.status.success(),
                    "code": output.status.code(),
                    "signal": signal,
                    "stdout": trace_process_output(&output.stdout).to_json(),
                    "stderr": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                }))
            }
            Err(error) => TraceValue::Data(json!({
                "outcome": "spawn_failed",
                "error_kind": format!("{:?}", error.kind()),
                "error": trace_sensitive_text(&error.to_string()).to_json(),
                "stdout": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                "stderr": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
            })),
        };
        let _ = trace.finish(result);
    }
    output
}

fn run_archive_process_status(
    strategy: &'static str,
    program: &Path,
    arguments: &[&str],
    source: &Path,
) -> std::io::Result<ExitStatus> {
    let trace = trace_current(
        LogComponent::Core,
        "containers::run_archive_process_status",
        || {
            let mut argv = arguments
                .iter()
                .map(|argument| json!(argument))
                .collect::<Vec<_>>();
            argv.push(TraceValue::path(source).to_json());
            vec![
                TraceField::new("strategy", TraceValue::data(strategy)),
                TraceField::new("program", TraceValue::path(program)),
                TraceField::new("argv", TraceValue::Data(Value::Array(argv))),
                TraceField::new("stdout_capture", TraceValue::data(false)),
                TraceField::new("stderr_capture", TraceValue::data(false)),
                TraceField::new(
                    "external_internal_execution",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let status = Command::new(program)
        .args(arguments)
        .arg(source)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Some(trace) = trace {
        let result = match &status {
            Ok(status) => {
                #[cfg(unix)]
                let signal = {
                    use std::os::unix::process::ExitStatusExt;
                    status.signal()
                };
                #[cfg(not(unix))]
                let signal: Option<i32> = None;
                TraceValue::Data(json!({
                    "outcome": "process_exited",
                    "success": status.success(),
                    "code": status.code(),
                    "signal": signal,
                    "stdout": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "stderr": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                }))
            }
            Err(error) => TraceValue::Data(json!({
                "outcome": "spawn_failed",
                "error_kind": format!("{:?}", error.kind()),
                "error": trace_sensitive_text(&error.to_string()).to_json(),
                "stdout": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                "stderr": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
            })),
        };
        let _ = trace.finish(result);
    }
    status
}

fn extract_listed_members(
    program: &Path,
    source: &Path,
    target: &Path,
    names: &[String],
    seven_zip: bool,
    total_timeout: Option<Duration>,
) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_listed_members",
        [
            TraceField::new("program", TraceValue::path(program)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_names",
                TraceValue::Data(Value::Array(
                    names
                        .iter()
                        .map(|name| trace_sensitive_text(name).to_json())
                        .collect(),
                )),
            ),
            TraceField::new("seven_zip_mode", TraceValue::data(seven_zip)),
            TraceField::new(
                "total_timeout",
                TraceValue::data(format!("{total_timeout:?}"))
            ),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        extract_listed_members_impl(program, source, target, names, seven_zip, total_timeout)
    )
}

fn extract_listed_members_impl(
    program: &Path,
    source: &Path,
    target: &Path,
    names: &[String],
    seven_zip: bool,
    total_timeout: Option<Duration>,
) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_listed_members_impl",
        [
            TraceField::new("program", TraceValue::path(program)),
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "member_names",
                TraceValue::Data(Value::Array(
                    names
                        .iter()
                        .map(|name| trace_sensitive_text(name).to_json())
                        .collect()
                ))
            ),
            TraceField::new("seven_zip_mode", TraceValue::data(seven_zip)),
            TraceField::new(
                "total_timeout",
                TraceValue::data(format!("{total_timeout:?}"))
            ),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            )
        ],
        {
            let started = std::time::Instant::now();
            for name in names
                .iter()
                .filter(|name| !name.is_empty() && !name.ends_with('/') && !name.ends_with('\\'))
            {
                let normalized = name.trim_end_matches(['\r', '/']);
                if normalized.is_empty() {
                    continue;
                }
                let relative = safe_member_path(target, normalized)?;
                let output = create_member(&relative)?;
                let mut command = Command::new(program);
                if seven_zip {
                    command
                        .args(["x", "-so", "-y", "-spd", "-p-"])
                        .arg(source)
                        .arg(name);
                } else {
                    command.args(["-xOf"]).arg(source).arg(name);
                }
                let timeout = total_timeout.map(|limit| limit.saturating_sub(started.elapsed()));
                extract_process_to_file(&mut command, output, timeout)?;
            }
            Ok(())
        }
    )
}

fn parse_7z_listing(listing: &str) -> Vec<String> {
    trace_container_call!(
        "containers::parse_7z_listing",
        [
            TraceField::new("listing", trace_sensitive_text(listing)),
            TraceField::new("encoding", TraceValue::data("utf8_lossy_upstream")),
        ],
        parse_7z_listing_impl(listing)
    )
}

fn parse_7z_listing_impl(listing: &str) -> Vec<String> {
    trace_container_call!(
        "containers::parse_7z_listing_impl",
        [TraceField::new("listing", trace_sensitive_text(listing))],
        {
            let mut in_members = false;
            let mut name = None;
            let mut directory = false;
            let mut result = Vec::new();
            for line in listing.lines().chain(std::iter::once("----------")) {
                if line.starts_with("----------") {
                    if in_members
                        && !directory
                        && let Some(name) = name.take().filter(|name: &String| !name.is_empty())
                    {
                        result.push(name);
                    }
                    in_members = true;
                    name = None;
                    directory = false;
                } else if in_members {
                    if let Some(value) = line.strip_prefix("Path = ") {
                        name = Some(value.to_owned());
                    } else if line == "Folder = +" {
                        directory = true;
                    }
                }
            }
            result
        }
    )
}

fn extract_process_to_file(
    command: &mut Command,
    output: File,
    timeout: Option<Duration>,
) -> Result<(), String> {
    trace_container_call!(
        "containers::extract_process_to_file",
        [
            TraceField::new("command", trace_sensitive_text(&format!("{command:?}"))),
            TraceField::new(
                "output",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new("timeout", TraceValue::data(format!("{timeout:?}"))),
        ],
        extract_process_to_file_impl(command, output, timeout)
    )
}

fn extract_process_to_file_impl(
    command: &mut Command,
    mut output: File,
    timeout: Option<Duration>,
) -> Result<(), String> {
    let outcome = trace_container_call!(
        "containers::extract_process_to_file_impl",
        [
            TraceField::new("command", trace_sensitive_text(&format!("{command:?}"))),
            TraceField::new(
                "stdout_capture",
                TraceValue::data(false),
            ),
            TraceField::new("stderr_capture", TraceValue::data(false)),
            TraceField::new(
                "member_file_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
            TraceField::new("timeout", TraceValue::data(format!("{timeout:?}")))
        ], result |outcome: &ProcessExtractionOutcome| outcome.trace_value(),
        {
            let output_handle = match output.try_clone() {
                Ok(output) => output,
                Err(cause) => return ProcessExtractionOutcome::before_start(cause.to_string()),
            };
            let mut child = match command
                .stdout(Stdio::from(output_handle))
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(cause) => return ProcessExtractionOutcome::before_start(cause.to_string()),
            };
            let started = std::time::Instant::now();
            loop {
                let status = match child.try_wait() {
                    Ok(status) => status,
                    Err(cause) => {
                        return ProcessExtractionOutcome::status_unknown(cause.to_string());
                    }
                };
                match status {
                    Some(status) if status.success() => {
                        let result = output.flush().map_err(|cause| cause.to_string());
                        return ProcessExtractionOutcome::exited(status, result);
                    }
                    Some(status) => {
                        return ProcessExtractionOutcome::exited(
                            status,
                            Err("estrazione del membro non riuscita".to_owned()),
                        );
                    }
                    None if timeout.is_some_and(|limit| started.elapsed() >= limit) => {
                        let _ = child.kill();
                        let status = child.wait().ok();
                        return ProcessExtractionOutcome::timed_out(status);
                    }
                    None => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        }
    );
    outcome.into_result()
}

struct ProcessExtractionOutcome {
    result: Result<(), String>,
    state: &'static str,
    status: Option<ExitStatus>,
}

/// Mantiene separati l'esito applicativo e i dettagli di processo destinati alla traccia.
impl ProcessExtractionOutcome {
    fn before_start(message: String) -> Self {
        trace_container_call!("containers::ProcessExtractionOutcome::before_start",
            [TraceField::new("message", trace_sensitive_text(&message))],
            result |outcome: &Self| outcome.trace_value(), Self {
            result: Err(message),
            state: "not_started",
            status: None,
        })
    }

    fn status_unknown(message: String) -> Self {
        trace_container_call!("containers::ProcessExtractionOutcome::status_unknown",
            [TraceField::new("message", trace_sensitive_text(&message))],
            result |outcome: &Self| outcome.trace_value(), Self {
            result: Err(message),
            state: "status_unknown",
            status: None,
        })
    }

    fn exited(status: ExitStatus, result: Result<(), String>) -> Self {
        trace_container_call!("containers::ProcessExtractionOutcome::exited",
            [TraceField::new("status", trace_sensitive_text(&format!("{status:?}"))), TraceField::new("result", result.trace_value())],
            result |outcome: &Self| outcome.trace_value(), Self {
            result,
            state: "exited",
            status: Some(status),
        })
    }

    fn timed_out(status: Option<ExitStatus>) -> Self {
        trace_container_call!("containers::ProcessExtractionOutcome::timed_out",
            [TraceField::new("status", trace_sensitive_text(&format!("{status:?}")))],
            result |outcome: &Self| outcome.trace_value(), Self {
            result: Err("timeout durante l'estrazione del membro".to_owned()),
            state: "timed_out",
            status,
        })
    }

    fn trace_value(&self) -> TraceValue {
        trace_container_call!(
            "containers::ProcessExtractionOutcome::trace_value",
            [
                TraceField::new("process_state", TraceValue::data(self.state)),
                TraceField::new(
                    "exit_code",
                    TraceValue::data(self.status.as_ref().and_then(ExitStatus::code)),
                ),
                TraceField::new(
                    "signal",
                    TraceValue::data(self.status.as_ref().and_then(process_exit_signal)),
                ),
                TraceField::new(
                    "result_input",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ],
            result |value: &TraceValue| value.clone(),
            {
                let status = self.status.as_ref();
                TraceValue::Data(json!({
                    "process_state": self.state,
                    "exit_code": status.and_then(ExitStatus::code),
                    "signal": status.and_then(process_exit_signal),
                    "stdout": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "stderr": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "member_file_contents": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    "result": match &self.result {
                        Ok(()) => json!({"state": "succeeded"}),
                        Err(error) => json!({
                            "state": "error",
                            "message": trace_sensitive_text(error).to_json(),
                        }),
                    },
                }))
            }
        )
    }

    fn into_result(self) -> Result<(), String> {
        trace_container_call!(
            "containers::ProcessExtractionOutcome::into_result",
            [TraceField::new("outcome", self.trace_value())],
            self.result
        )
    }
}

#[cfg(unix)]
fn process_exit_signal(status: &ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;

    trace_container_call!("containers::process_exit_signal",
        [TraceField::new("status", trace_sensitive_text(&format!("{status:?}")))],
        result |signal: &Option<i32>| TraceValue::data(*signal), status.signal())
}

#[cfg(not(unix))]
fn process_exit_signal(status: &ExitStatus) -> Option<i32> {
    trace_container_call!("containers::process_exit_signal",
        [TraceField::new("status", trace_sensitive_text(&format!("{status:?}")))],
        result |signal: &Option<i32>| TraceValue::data(*signal), None::<i32>)
}

fn safe_member_path(target: &Path, name: &str) -> Result<PathBuf, String> {
    trace_container_call!(
        "containers::safe_member_path",
        [
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("member_name", trace_sensitive_text(name)),
        ],
        safe_member_path_impl(target, name)
    )
}

fn safe_member_path_impl(target: &Path, name: &str) -> Result<PathBuf, String> {
    trace_container_call!(
        "containers::safe_member_path_impl",
        [
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("member_name", trace_sensitive_text(name))
        ],
        {
            let normalized = name.replace('\\', "/");
            let first = normalized.split('/').next().unwrap_or_default();
            let has_drive_prefix = first.as_bytes().get(1) == Some(&b':');
            let path = Path::new(&normalized);
            if normalized.starts_with('/')
                || has_drive_prefix
                || path.components().any(|part| part == Component::ParentDir)
                || (cfg!(windows) && windows_member_has_device_name(path))
            {
                return Err(format!("percorso membro contenitore non sicuro: {name}"));
            }
            let relative = path
                .components()
                .filter(|part| *part != Component::CurDir)
                .collect::<PathBuf>();
            checked_output_path(target, &relative)
        }
    )
}

fn windows_member_has_device_name(path: &Path) -> bool {
    trace_container_call!(
        "containers::windows_member_has_device_name",
        [TraceField::new("path", TraceValue::path(path))],
        path.components().any(|component| {
            let Component::Normal(component) = component else {
                return false;
            };
            let name = component.to_string_lossy();
            if name.contains(':') || name.ends_with(['.', ' ']) {
                return true;
            }
            let stem = name
                .split('.')
                .next()
                .unwrap_or_default()
                .trim_end_matches(['.', ' '])
                .to_ascii_uppercase();
            matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || ["COM", "LPT"].iter().any(|prefix| {
                    stem.strip_prefix(prefix).is_some_and(|suffix| {
                        matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
                    })
                })
        })
    )
}

fn checked_output_path(target: &Path, relative: &Path) -> Result<PathBuf, String> {
    trace_container_call!(
        "containers::checked_output_path",
        [
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("relative", TraceValue::path(relative))
        ],
        {
            if relative.is_absolute()
                || relative
                    .components()
                    .any(|part| part == Component::ParentDir)
            {
                return Err(format!(
                    "percorso membro contenitore non sicuro: {}",
                    relative.display()
                ));
            }
            Ok(target.join(relative))
        }
    )
}

fn write_member(input: &mut impl Read, path: &Path) -> Result<(), String> {
    trace_container_call!(
        "containers::write_member",
        [
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new(
                "member_contents",
                TraceValue::Omitted(TraceOmission::UnsupportedType)
            )
        ],
        {
            let mut output = create_member(path)?;
            copy_member_stream(input, &mut output).map_err(|cause| cause.to_string())?;
            Ok(())
        }
    )
}

fn copy_member_stream<R: Read + ?Sized, W: Write + ?Sized>(
    input: &mut R,
    output: &mut W,
) -> io::Result<u64> {
    let trace = trace_current(LogComponent::Core, "containers::copy_member_stream", || {
        vec![
            TraceField::new(
                "input_bytes",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "output_bytes",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
            TraceField::new(
                "member_payload",
                TraceValue::Omitted(TraceOmission::UnsupportedType),
            ),
        ]
    });
    let result = io::copy(input, output);
    if let Some(trace) = trace {
        let value = match &result {
            Ok(bytes_copied) => TraceValue::Data(json!({
                "state": "succeeded",
                "bytes_copied": bytes_copied,
                "member_payload": TraceValue::Omitted(TraceOmission::UnsupportedType).to_json(),
            })),
            Err(error) => TraceValue::Data(json!({
                "state": "error",
                "error_kind": format!("{:?}", error.kind()),
                "message": trace_sensitive_text(&error.to_string()).to_json(),
                "bytes_copied": TraceValue::Omitted(TraceOmission::UnsupportedType).to_json(),
                "member_payload": TraceValue::Omitted(TraceOmission::UnsupportedType).to_json(),
            })),
        };
        let _ = trace.finish(value);
    }
    result
}

fn create_member(path: &Path) -> Result<File, String> {
    trace_container_call!(
        "containers::create_member",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let parent = path
                .parent()
                .ok_or_else(|| "percorso membro senza directory padre".to_owned())?;
            fs::create_dir_all(parent).map_err(|cause| cause.to_string())?;
            OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(path)
                .map_err(|cause| cause.to_string())
        }
    )
}

fn regular_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    trace_container_call!(
        "containers::regular_files",
        [TraceField::new("root", TraceValue::path(root))],
        {
            let mut files = Vec::new();
            let mut pending = vec![root.to_path_buf()];
            while let Some(directory) = pending.pop() {
                for entry in fs::read_dir(directory)? {
                    let entry = entry?;
                    let file_type = entry.file_type()?;
                    if file_type.is_dir() {
                        pending.push(entry.path());
                    } else if file_type.is_file() {
                        files.push(entry.path());
                    }
                }
            }
            Ok(files)
        }
    )
}

fn clear_directory_contents(path: &Path) -> io::Result<()> {
    trace_container_call!(
        "containers::clear_directory_contents",
        [TraceField::new("path", TraceValue::path(path))],
        {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                let item_path = entry.path();
                if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(item_path)?;
                } else {
                    fs::remove_file(item_path)?;
                }
            }
            Ok(())
        }
    )
}

fn member_record(
    container: &DocumentRecord,
    document: &DocumentRecord,
) -> Result<StagedContainerMember, OperationError> {
    trace_container_call!(
        "containers::member_record",
        [
            TraceField::new("container", trace_document(container)),
            TraceField::new("document", trace_document(document))
        ],
        result |result: &Result<StagedContainerMember, OperationError>| {
            trace_member_result(result, &document.path)
        },
        {
            let metadata = document.path.metadata().map_err(|cause| {
                filesystem_error(
                    ContainerFilesystemError::ReadMemberMetadata,
                    &document.path,
                    cause,
                )
            })?;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |duration| duration.as_nanos());
            Ok(StagedContainerMember {
                container_id: container.document_id.clone(),
                document_id: document.document_id.clone(),
                internal_path: document.internal_path.clone().unwrap_or_default(),
                path: document.path.to_string_lossy().into_owned(),
                kind: document.kind.clone(),
                sha256: document.sha256.clone(),
                size: metadata.len(),
                mtime_ns: modified,
            })
        }
    )
}

fn write_manifest(
    person: &PersonConfig,
    result: &mut ContainerStagingResult,
) -> Result<(), OperationError> {
    trace_container_call!(
        "containers::write_manifest",
        [
            TraceField::new("person_id", trace_sensitive_text(&person.id)),
            TraceField::new("manifest", TraceValue::path(&result.manifest)),
            TraceField::new(
                "members",
                trace_sensitive_text(&format!("{:#?}", result.members))
            ),
            TraceField::new(
                "warnings",
                TraceValue::Data(Value::Array(
                    result
                        .warning_messages
                        .iter()
                        .map(|warning| trace_sensitive_text(warning).to_json())
                        .collect()
                ))
            )
        ],
        {
            let members: Vec<Value> = result
                .members
                .iter()
                .map(|member| {
                    json!({
                        "container_id": member.container_id,
                        "document_id": member.document_id,
                        "internal_path": member.internal_path,
                        "path": member.path,
                        "kind": member.kind,
                        "sha256": member.sha256,
                        "size": member.size,
                        "mtime_ns": member.mtime_ns,
                    })
                })
                .collect();
            let payload = json!({
                "schema_version": 1,
                "patient_id": person.id,
                "members": members,
                "warnings": result.warning_messages,
            });
            let parent = result
                .manifest
                .parent()
                .expect("manifest sotto local_build");
            fs::create_dir_all(parent).map_err(|cause| {
                filesystem_error(ContainerFilesystemError::CreateManifests, parent, cause)
            })?;
            let mut bytes = serde_json::to_vec_pretty(&payload).map_err(|cause| {
                let localized = localization::message(
                    "containers.manifest.serialize",
                    "manifest contenitori non valido: {cause}",
                    "manifeste des conteneurs invalide : {cause}",
                )
                .with_argument("cause", cause.to_string());
                let message = localized
                    .render_for(OperationLocale::ITALIAN)
                    .expect("le template italien est présent");
                OperationError::new_with_localized_message(
                    ErrorCode::Configuration,
                    message,
                    localized,
                )
            })?;
            bytes.push(b'\n');
            fs::write(&result.manifest, bytes).map_err(|cause| {
                filesystem_error(
                    ContainerFilesystemError::WriteManifest,
                    &result.manifest,
                    cause,
                )
            })
        }
    )
}

fn known_suffix(path: &Path) -> String {
    trace_container_call!(
        "containers::known_suffix",
        [TraceField::new("path", TraceValue::path(path))],
        {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = name.to_lowercase();
            if name.ends_with(".tar.xz") {
                return ".tar.xz".to_owned();
            }
            Path::new(&name)
                .extension()
                .map_or_else(String::new, |extension| {
                    format!(".{}", extension.to_string_lossy())
                })
        }
    )
}

fn find_program(name: &str) -> Option<PathBuf> {
    trace_container_call!(
        "containers::find_program",
        [
            TraceField::new("program_name", trace_sensitive_text(name)),
            TraceField::new(
                "path_search_environment",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
            TraceField::new(
                "pathext_environment",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
        ],
        {
            let extensions: Vec<_> = if cfg!(windows) && Path::new(name).extension().is_none() {
                std::env::var_os("PATHEXT")
                    .map(|value| {
                        value
                            .to_string_lossy()
                            .split(';')
                            .filter(|extension| !extension.is_empty())
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec![".COM".to_owned(), ".EXE".to_owned(), ".BAT".to_owned()]
                    })
            } else {
                vec![String::new()]
            };
            std::env::split_paths(&std::env::var_os("PATH")?).find_map(|directory| {
                extensions.iter().find_map(|extension| {
                    let candidate = directory.join(format!("{name}{extension}"));
                    candidate.is_file().then_some(candidate)
                })
            })
        }
    )
}

fn sevenz_error(message: impl Into<String>) -> sevenz_rust2::Error {
    let message = message.into();
    trace_container_call!(
        "containers::sevenz_error",
        [TraceField::new("message", trace_sensitive_text(&message))],
        sevenz_rust2::Error::Other(message.into())
    )
}

#[derive(Clone, Copy)]
enum ContainerFilesystemError {
    CreateBuildDirectory,
    OpenLock,
    AcquireLock,
    ReplaceStaging,
    CreateStaging,
    CreateContainerStaging,
    ReadContainerStaging,
    ReadMemberMetadata,
    CreateManifests,
    WriteManifest,
}

/// Maps container filesystem failures to stable localized diagnostic templates.
impl ContainerFilesystemError {
    fn templates(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::CreateBuildDirectory => (
                "containers.filesystem.create_build_directory",
                "impossibile creare la directory di build",
                "impossibile creare la directory di build {path}: {cause}",
                "impossible de créer le répertoire de compilation : {path} : {cause}",
            ),
            Self::OpenLock => (
                "containers.filesystem.open_lock",
                "impossibile aprire il lock",
                "impossibile aprire il lock {path}: {cause}",
                "impossible d'ouvrir le verrou {path} : {cause}",
            ),
            Self::AcquireLock => (
                "containers.filesystem.acquire_lock",
                "impossibile acquisire il lock",
                "impossibile acquisire il lock {path}: {cause}",
                "impossible d'acquérir le verrou {path} : {cause}",
            ),
            Self::ReplaceStaging => (
                "containers.filesystem.replace_staging",
                "impossibile sostituire lo staging dei contenitori",
                "impossibile sostituire lo staging dei contenitori {path}: {cause}",
                "impossible de remplacer la zone de préparation des conteneurs : {path} : {cause}",
            ),
            Self::CreateStaging => (
                "containers.filesystem.create_staging",
                "impossibile creare lo staging dei contenitori",
                "impossibile creare lo staging dei contenitori {path}: {cause}",
                "impossible de créer la zone de préparation des conteneurs : {path} : {cause}",
            ),
            Self::CreateContainerStaging => (
                "containers.filesystem.create_container_staging",
                "impossibile creare lo staging del contenitore",
                "impossibile creare lo staging del contenitore {path}: {cause}",
                "impossible de créer la zone de préparation du conteneur : {path} : {cause}",
            ),
            Self::ReadContainerStaging => (
                "containers.filesystem.read_container_staging",
                "impossibile leggere lo staging del contenitore",
                "impossibile leggere lo staging del contenitore {path}: {cause}",
                "impossible de lire la zone de préparation du conteneur : {path} : {cause}",
            ),
            Self::ReadMemberMetadata => (
                "containers.filesystem.read_member_metadata",
                "impossibile leggere i metadati del membro",
                "impossibile leggere i metadati del membro {path}: {cause}",
                "impossible de lire les métadonnées du membre {path} : {cause}",
            ),
            Self::CreateManifests => (
                "containers.filesystem.create_manifests",
                "impossibile creare i manifest",
                "impossibile creare i manifest {path}: {cause}",
                "impossible de créer les manifestes {path} : {cause}",
            ),
            Self::WriteManifest => (
                "containers.filesystem.write_manifest",
                "impossibile scrivere il manifest contenitori",
                "impossibile scrivere il manifest contenitori {path}: {cause}",
                "impossible d'écrire le manifeste des conteneurs {path} : {cause}",
            ),
        }
    }
}

fn filesystem_error(
    action: ContainerFilesystemError,
    path: &Path,
    cause: io::Error,
) -> OperationError {
    let (id, italian_action, italian_template, french_template) = action.templates();
    let localized = localization::message(id, italian_template, french_template)
        .with_argument("path", path.display().to_string())
        .with_argument("cause", cause.to_string());
    let message = localized
        .render_for(OperationLocale::ITALIAN)
        .expect("le template italien est présent");
    trace_container_call!(
        "containers::filesystem_error",
        [
            TraceField::new("action", trace_sensitive_text(italian_action)),
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("cause", trace_sensitive_text(&cause.to_string()))
        ],
        OperationError::new_with_localized_message(ErrorCode::Configuration, message, localized)
    )
}
