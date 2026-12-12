//! Catalogazione degli studi DICOM senza decodifica delle immagini.

#[cfg(test)]
mod tests;

use crate::config::PersonConfig;
use crate::logging::{
    Component, TraceField, TraceOmission, TraceValue, trace_current, trace_json_value,
    trace_sensitive_text,
};
use crate::metadata::DocumentRecord;
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use dcmnorm::dicom_io::{DicomdirEntry, DicomdirOptions, build_dicomdir};
use dicom_core::Tag;
use dicom_object::{DicomAttribute, DicomObject, file::OpenFileOptions};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const STUDY_INSTANCE_UID: Tag = Tag(0x0020, 0x000d);
const STUDY_DATE: Tag = Tag(0x0008, 0x0020);
const STUDY_DESCRIPTION: Tag = Tag(0x0008, 0x1030);
const DIRECTORY_RECORD_SEQUENCE: Tag = Tag(0x0004, 0x1220);
const DIRECTORY_RECORD_TYPE: Tag = Tag(0x0004, 0x1430);
const REFERENCED_FILE_ID: Tag = Tag(0x0004, 0x1500);
const PIXEL_DATA: Tag = Tag(0x7fe0, 0x0010);

macro_rules! trace_dicom_call {
    ($function:literal, [$($field:expr),* $(,)?], $body:expr, $output:expr) => {{
        let trace = trace_current(Component::Core, $function, || vec![$($field),*]);
        let result = run_dicom_body(|| $body);
        if let Some(trace) = trace {
            let output = $output(&result);
            let _ = trace.finish(TraceValue::Data(json!({
                "output": output.to_json(),
            })));
        }
        result
    }};
}

macro_rules! trace_dicom_projection {
    ($function:literal, [$($field:expr),* $(,)?], $body:expr, $output:expr) => {{
        let trace = trace_current(Component::Core, $function, || vec![$($field),*]);
        let result = $body;
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::Data(json!({
                "output": ($output)(&result),
            })));
        }
        result
    }};
}

fn run_dicom_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(Component::Core, "dicom::run_dicom_body", || {
        vec![TraceField::new(
            "body",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "output": TraceValue::Omitted(TraceOmission::UnsupportedType).to_json(),
        })));
    }
    result
}

fn trace_path_list(paths: &[PathBuf]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_path_list",
        [TraceField::new(
            "paths",
            TraceValue::Data(Value::Array(
                paths
                    .iter()
                    .map(|path| TraceValue::path(path).to_json())
                    .collect()
            )),
        )],
        TraceValue::Data(Value::Array(
            paths
                .iter()
                .enumerate()
                .map(|(index, path)| {
                    json!({
                        "index": index,
                        "path": TraceValue::path(path).to_json(),
                    })
                })
                .collect(),
        )),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_file_ids(file_ids: &HashMap<PathBuf, PathBuf>) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_file_ids",
        [TraceField::new(
            "file_ids",
            TraceValue::Data(Value::Array({
                let mut entries = file_ids.iter().collect::<Vec<_>>();
                entries.sort_by_key(|(source, _)| *source);
                entries
                    .into_iter()
                    .map(|(source, file_id)| {
                        json!({
                            "source": TraceValue::path(source).to_json(),
                            "file_id": TraceValue::path(file_id).to_json(),
                        })
                    })
                    .collect()
            })),
        )],
        {
            let mut entries = file_ids.iter().collect::<Vec<_>>();
            entries.sort_by_key(|(left, _)| *left);
            TraceValue::Data(Value::Array(
                entries
                    .into_iter()
                    .map(|(source, file_id)| {
                        json!({
                            "source": TraceValue::path(source).to_json(),
                            "file_id": TraceValue::path(file_id).to_json(),
                        })
                    })
                    .collect(),
            ))
        },
        |result: &TraceValue| result.to_json()
    )
}

fn trace_warnings(warnings: &[String]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_warnings",
        [TraceField::new(
            "warnings",
            TraceValue::Data(Value::Array(
                warnings
                    .iter()
                    .map(|warning| trace_sensitive_text(warning).to_json())
                    .collect(),
            )),
        )],
        TraceValue::Data(Value::Array(
            warnings
                .iter()
                .map(|warning| trace_sensitive_text(warning).to_json())
                .collect(),
        )),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_person_paths(person: &PersonConfig) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_person_paths",
        [TraceField::new(
            "person",
            trace_sensitive_text(&format!("{person:#?}"))
        )],
        TraceValue::Data(json!({
            "source_documents": TraceValue::path(&person.source_documents).to_json(),
            "metadata_directory": TraceValue::path(&person.metadata_directory).to_json(),
            "local_build": TraceValue::path(&person.local_build).to_json(),
            "background_image": person.ui.background_image.as_deref().map(|path| TraceValue::path(path).to_json()),
            "search_dictionary": person.search.dictionary.as_deref().map(|path| TraceValue::path(path).to_json()),
        })),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_document(document: &DocumentRecord) -> Value {
    trace_dicom_projection!(
        "dicom::trace_document",
        [TraceField::new(
            "document",
            trace_sensitive_text(&format!("{document:#?}"))
        )],
        trace_json_value(&json!({
            "document_id": document.document_id,
            "patient_id": document.patient_id,
            "path": TraceValue::path(&document.path).to_json(),
            "title": document.title,
            "category": document.category,
            "kind": document.kind,
            "sha256": document.sha256,
            "date": document.date,
            "series": document.series,
            "tags": document.tags,
            "origin": document.origin,
            "container_id": document.container_id,
            "internal_path": document.internal_path,
        }))
        .to_json(),
        |result: &Value| result.clone()
    )
}

fn trace_documents(documents: &[DocumentRecord]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_documents",
        [TraceField::new(
            "documents",
            TraceValue::Data(Value::Array(documents.iter().map(trace_document).collect())),
        )],
        TraceValue::Data(Value::Array(documents.iter().map(trace_document).collect())),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_study(study: &DicomStudy) -> Value {
    trace_dicom_projection!(
        "dicom::trace_study",
        [TraceField::new("study", trace_sensitive_text(&format!("{study:#?}")))],
        trace_json_value(&json!({
            "study_id": study.study_id,
            "patient_id": study.patient_id,
            "support_path": TraceValue::path(&study.support_path).to_json(),
            "support_kind": study.support_kind,
            "extracted_path": study.extracted_path.as_deref().map(|path| TraceValue::path(path).to_json()),
            "viewer_paths": trace_path_list(&study.viewer_paths).to_json(),
            "html_viewer_path": study.html_viewer_path.as_deref().map(|path| TraceValue::path(path).to_json()),
            "warnings": study.warnings,
            "study_instance_uid": study.study_instance_uid,
            "study_date": study.study_date,
            "study_description": study.study_description,
            "instance_count": study.instance_count,
            "support_paths": trace_path_list(&study.support_paths).to_json(),
        })).to_json(),
        |result: &Value| result.clone()
    )
}

fn trace_studies(studies: &[DicomStudy]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_studies",
        [TraceField::new(
            "studies",
            TraceValue::Data(Value::Array(studies.iter().map(trace_study).collect())),
        )],
        TraceValue::Data(Value::Array(studies.iter().map(trace_study).collect())),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_media(media: &[DicomMedia]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_media",
        [TraceField::new(
            "media",
            trace_sensitive_text(&format!("{media:#?}"))
        )],
        TraceValue::Data(Value::Array(
            media
                .iter()
                .map(|entry| {
                    trace_json_value(&json!({
                        "media_id": entry.media_id,
                        "study_ids": entry.study_ids,
                        "directory": TraceValue::path(&entry.directory).to_json(),
                        "instance_count": entry.instance_count,
                        "warnings": entry.warnings,
                    }))
                    .to_json()
                })
                .collect(),
        )),
        |result: &TraceValue| result.to_json()
    )
}

fn trace_previews(previews: &[DicomPreview]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_previews",
        [TraceField::new(
            "previews",
            trace_sensitive_text(&format!("{previews:#?}"))
        )],
        trace_json_value(&json!(
            previews
                .iter()
                .map(|entry| {
                    json!({
                        "study_id": entry.study_id,
                        "instance_count": entry.instance_count,
                        "warnings": entry.warnings,
                    })
                })
                .collect::<Vec<_>>()
        )),
        |result: &TraceValue| result.to_json()
    )
}

/// Metadati DICOM usati per identificare e descrivere uno studio.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DicomMetadata {
    /// Study Instance UID, quando presente e leggibile.
    pub study_instance_uid: Option<String>,
    /// Data normalizzata a `YYYY-MM-DD` quando la forma DICOM è valida.
    pub study_date: Option<String>,
    /// Descrizione leggibile dello studio.
    pub study_description: Option<String>,
}

/// Uno studio DICOM catalogato con i percorsi che ne documentano l'origine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DicomStudy {
    /// Identificatore SHA-256 stabile, derivato da paziente e UID o documento.
    pub study_id: String,
    /// Persona proprietaria dello studio.
    pub patient_id: String,
    /// Percorso del supporto originale preferito.
    pub support_path: PathBuf,
    /// Tipo del supporto o record che ha originato lo studio.
    pub support_kind: String,
    /// Directory di staging, se le istanze derivano da un contenitore.
    pub extracted_path: Option<PathBuf>,
    /// File simili a viewer individuati sotto il supporto estratto.
    pub viewer_paths: Vec<PathBuf>,
    /// Pagina HTML compatibile scelta come viewer preferito.
    pub html_viewer_path: Option<PathBuf>,
    /// Avvisi non bloccanti prodotti dalla lettura dei media.
    pub warnings: Vec<String>,
    /// Study Instance UID DICOM.
    pub study_instance_uid: Option<String>,
    /// Data DICOM dello studio, quando disponibile.
    pub study_date: Option<String>,
    /// Descrizione DICOM dello studio, quando disponibile.
    pub study_description: Option<String>,
    /// Numero di istanze leggibili raggruppate nello studio.
    pub instance_count: usize,
    /// Percorsi delle istanze DICOM che contribuiscono allo studio.
    pub support_paths: Vec<PathBuf>,
}

/// Media DICOM standardizzato preparato da un supporto espanso.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DicomMedia {
    /// Identificatore stabile del supporto derivato.
    pub media_id: String,
    /// Studi presenti nel supporto.
    pub study_ids: Vec<String>,
    /// Directory di output del media.
    pub directory: PathBuf,
    /// Istanze DICOM copiate byte per byte.
    pub instance_count: usize,
    /// Anomalie non bloccanti del media.
    pub warnings: Vec<String>,
}

/// Esito delle anteprime statiche per uno studio.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DicomPreview {
    /// Identificatore dello studio.
    pub study_id: String,
    /// Numero di JPEG generati.
    pub instance_count: usize,
    /// Anomalie di decodifica o scrittura.
    pub warnings: Vec<String>,
}

/// Cataloga i supporti DICOM, raggruppa le istanze e conserva la provenienza.
///
/// `documents` può contenere sia record originali sia record dei membri
/// prodotti da [`crate::containers::stage_container_documents`]. Il catalogo
/// legge solo i metadati necessari; non decodifica Pixel Data né certifica la
/// leggibilità delle immagini.
///
/// # Examples
///
/// ```
/// use sanikey_core::dicom::catalog_dicom_studies;
/// # use sanikey_core::config::{PersonConfig, IngestionConfig, SearchConfig, UiConfig};
/// # use sanikey_core::metadata::DocumentRecord;
/// # use std::path::PathBuf;
/// # let person = PersonConfig { id: "persona".into(), display_name: "Persona".into(), source_documents: PathBuf::new(), metadata_directory: PathBuf::new(), local_build: PathBuf::new(), usb_uuid: String::new(), enabled: true, ui: UiConfig::default(), search: SearchConfig::default(), ingestion: IngestionConfig::default() };
/// let studies = catalog_dicom_studies(&person, &[]);
/// assert!(studies.is_empty());
/// ```
#[must_use]
pub fn catalog_dicom_studies(
    person: &PersonConfig,
    documents: &[DocumentRecord],
) -> Vec<DicomStudy> {
    trace_dicom_call!(
        "dicom::catalog_dicom_studies",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("documents", trace_documents(documents)),
        ],
        {
            let support_documents: HashMap<_, _> = documents
                .iter()
                .map(|document| (document.document_id.as_str(), document))
                .collect();
            let mut studies = Vec::new();
            let mut dicom_files = Vec::new();

            for document in documents {
                if document
                    .path
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("DICOMDIR"))
                {
                    let directory_studies = studies_from_dicomdir(person, document);
                    if directory_studies.is_empty() {
                        dicom_files.push(document);
                    } else {
                        studies.extend(directory_studies);
                    }
                } else if document.kind == "dicom_file" {
                    dicom_files.push(document);
                } else if is_dicom_support(document) {
                    let extracted_path = documents
                        .iter()
                        .filter(|child| {
                            child.container_id.as_deref() == Some(&document.document_id)
                        })
                        .min_by(|left, right| left.path.cmp(&right.path))
                        .and_then(|child| staging_root(&child.path, &document.document_id));
                    let (viewer_paths, html_viewer_path) = extracted_path
                        .as_deref()
                        .map(|root| discover_viewers(person, root))
                        .unwrap_or_default();
                    studies.push(DicomStudy {
                        study_id: document.document_id.clone(),
                        patient_id: document.patient_id.clone(),
                        support_path: document.path.clone(),
                        support_kind: document.kind.clone(),
                        extracted_path: extracted_path.clone(),
                        viewer_paths,
                        html_viewer_path,
                        warnings: if extracted_path.is_some() {
                            Vec::new()
                        } else {
                            vec!["contenitore DICOM non espanso".to_owned()]
                        },
                        study_instance_uid: None,
                        study_date: None,
                        study_description: None,
                        instance_count: 1,
                        support_paths: Vec::new(),
                    });
                }
            }

            let mut grouped: BTreeMap<String, Vec<(&DocumentRecord, DicomMetadata)>> =
                BTreeMap::new();
            let mut fallback = Vec::new();
            for document in dicom_files {
                match read_dicom_metadata(&document.path) {
                    Some(metadata) if metadata.study_instance_uid.is_some() => {
                        if let Some(uid) = metadata.study_instance_uid.clone() {
                            grouped.entry(uid).or_default().push((document, metadata));
                        }
                    }
                    Some(_) => fallback.push(fallback_study(
                        document,
                        "istanza DICOM senza Study Instance UID",
                    )),
                    None => fallback.push(fallback_study(document, "metadati DICOM non leggibili")),
                }
            }

            for (uid, mut instances) in grouped {
                instances.sort_by(|left, right| left.0.path.cmp(&right.0.path));
                let first = &instances[0];
                let instance_paths: Vec<_> = instances
                    .iter()
                    .map(|(document, _)| document.path.clone())
                    .collect();
                let support = instances
                    .iter()
                    .filter_map(|(document, _)| document.container_id.as_deref())
                    .filter_map(|id| support_documents.get(id).copied())
                    .min_by(|left, right| left.path.cmp(&right.path));
                let extracted_path = support.and_then(|container| {
                    instances
                        .iter()
                        .find(|(document, _)| {
                            document.container_id.as_deref() == Some(&container.document_id)
                        })
                        .and_then(|(document, _)| {
                            staging_root(&document.path, &container.document_id)
                        })
                });
                studies.push(DicomStudy {
                    study_id: study_id(&person.id, &uid),
                    patient_id: person.id.clone(),
                    support_path: support
                        .map_or_else(|| first.0.path.clone(), |record| record.path.clone()),
                    support_kind: "dicom_study".to_owned(),
                    extracted_path,
                    viewer_paths: Vec::new(),
                    html_viewer_path: None,
                    warnings: Vec::new(),
                    study_instance_uid: Some(uid),
                    study_date: first.1.study_date.clone(),
                    study_description: first.1.study_description.clone(),
                    instance_count: instances.len(),
                    support_paths: instance_paths,
                });
            }
            studies.extend(fallback);
            coalesce_and_link(studies)
        },
        |result: &Vec<DicomStudy>| trace_studies(result)
    )
}

/// Prepara il File-set DICOM e conserva i viewer HTML relativi.
///
/// Gli originali non vengono spostati o modificati. Un DICOMDIR sorgente
/// assente o non valido viene rigenerato quando le istanze hanno i metadati
/// richiesti dal File-set; in caso contrario le istanze restano disponibili
/// senza indice standard e viene aggiunto un avviso.
///
/// # Errors
///
/// Restituisce un errore se non è possibile preparare la directory di output
/// o scrivere il manifest.
pub fn prepare_dicom_media(
    person: &PersonConfig,
    studies: &[DicomStudy],
) -> Result<Vec<DicomMedia>, OperationError> {
    trace_dicom_call!(
        "dicom::prepare_dicom_media",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("studies", trace_studies(studies)),
        ],
        {
            let target_root = person.local_build.join("dicom-media");
            reset_directory(&target_root)?;
            let mut grouped: BTreeMap<PathBuf, Vec<&DicomStudy>> = BTreeMap::new();
            for study in studies {
                if let Some(source) = study.extracted_path.as_ref().filter(|path| path.is_dir()) {
                    grouped.entry(source.clone()).or_default().push(study);
                }
            }

            let mut entries = Vec::new();
            for (source, source_studies) in grouped {
                let relative = source.strip_prefix(&person.local_build).unwrap_or(&source);
                let media_id = short_digest(relative.to_string_lossy().as_bytes());
                let destination = target_root.join(&media_id);
                fs::create_dir_all(&destination).map_err(|error| {
                    filesystem_error(DicomFilesystemError::CreateMedia, &destination, error)
                })?;
                let mut files = Vec::new();
                collect_files(&source, &mut files);
                files.sort();
                let viewer_roots = source_studies
                    .iter()
                    .filter_map(|study| study.html_viewer_path.as_deref())
                    .map(|path| viewer_root(&source, path))
                    .collect::<Vec<_>>();
                let instance_paths = files
                    .iter()
                    .filter(|path| {
                        !path
                            .file_name()
                            .is_some_and(|name| name.eq_ignore_ascii_case("DICOMDIR"))
                            && is_dicom_instance_path(path)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                let viewer_paths = files
                    .iter()
                    .filter(|path| {
                        viewer_roots.iter().any(|root| path.starts_with(root))
                            && !is_executable_or_installer(path)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                let source_dicomdirs = files
                    .iter()
                    .filter(|path| {
                        path.file_name()
                            .is_some_and(|name| name.eq_ignore_ascii_case("DICOMDIR"))
                    })
                    .collect::<Vec<_>>();
                let has_valid_dicomdir = source_dicomdirs
                    .iter()
                    .any(|path| validate_dicomdir(path, &source));
                let mut copied = 0;
                let mut warnings = Vec::new();

                if has_valid_dicomdir {
                    let mut dicomdir_copied = false;
                    for path in &files {
                        let Ok(relative) = path.strip_prefix(&source) else {
                            continue;
                        };
                        if source_dicomdirs.contains(&path) {
                            if validate_dicomdir(path, &source) {
                                dicomdir_copied |=
                                    copy_file(path, &destination.join(relative), &mut warnings);
                            }
                        } else if instance_paths.contains(path) || viewer_paths.contains(path) {
                            let copied_ok =
                                copy_file(path, &destination.join(relative), &mut warnings);
                            if instance_paths.contains(path) && copied_ok {
                                copied += 1;
                            }
                        }
                    }
                    if copied > 0 && !dicomdir_copied {
                        warnings.push(format!(
                            "{}: DICOMDIR sorgente non copiato; istanze originali conservate senza indice standard",
                            source.display()
                        ));
                    }
                } else if !instance_paths.is_empty() {
                    let generated_file_ids = match generate_dicom_media_index(
                        &instance_paths,
                        &source,
                        &destination,
                        &media_id,
                        &mut warnings,
                    ) {
                        Ok(file_ids) => Some(file_ids),
                        Err(reason) => {
                            reset_directory(&destination)?;
                            warnings.push(format!(
                                "{}: DICOMDIR non rigenerato ({reason}); istanze originali conservate",
                                source.display()
                            ));
                            for path in &instance_paths {
                                let Ok(relative) = path.strip_prefix(&source) else {
                                    continue;
                                };
                                if copy_file(path, &destination.join(relative), &mut warnings) {
                                    copied += 1;
                                }
                            }
                            None
                        }
                    };
                    if generated_file_ids.is_some() {
                        // FileSet drops duplicate SOP Instance UIDs, but reports the source count.
                        copied = instance_paths.len();
                    }
                    for path in &viewer_paths {
                        if let Ok(relative) = path.strip_prefix(&source) {
                            let target = destination.join(relative);
                            if copy_file(path, &target, &mut warnings)
                                && let Some(file_ids) = generated_file_ids.as_ref()
                            {
                                rewrite_viewer_dicom_links(
                                    &target,
                                    relative,
                                    file_ids,
                                    &mut warnings,
                                );
                            }
                        }
                    }
                } else {
                    for path in &viewer_paths {
                        if let Ok(relative) = path.strip_prefix(&source) {
                            copy_file(path, &destination.join(relative), &mut warnings);
                        }
                    }
                }
                if copied == 0 {
                    warnings.push(format!(
                        "{}: supporto senza istanze DICOM leggibili",
                        source.display()
                    ));
                }
                let mut study_ids = source_studies
                    .iter()
                    .map(|study| study.study_id.clone())
                    .collect::<Vec<_>>();
                study_ids.sort();
                study_ids.dedup();
                entries.push(DicomMedia {
                    media_id,
                    study_ids,
                    directory: destination,
                    instance_count: copied,
                    warnings,
                });
            }

            let manifest = person
                .local_build
                .join("manifests")
                .join("dicom_media.json");
            write_json_manifest(
                &manifest,
                serde_json::json!({
                    "schema_version": 1,
                    "media": entries.iter().map(|entry| serde_json::json!({
                        "media_id": entry.media_id,
                        "study_ids": entry.study_ids,
                        "instance_count": entry.instance_count,
                        "warnings": entry.warnings,
                    })).collect::<Vec<_>>(),
                }),
            )?;
            Ok(entries)
        },
        |result: &Result<Vec<DicomMedia>, OperationError>| match result {
            Ok(entries) => trace_media(entries),
            Err(error) => TraceValue::Data(json!({
                "state": "failed",
                "code": error.code().as_str(),
                "message": error.trace_message_projection().to_json(),
            })),
        }
    )
}

fn generate_dicom_media_index(
    instance_paths: &[PathBuf],
    source_root: &Path,
    destination: &Path,
    media_id: &str,
    warnings: &mut Vec<String>,
) -> Result<HashMap<PathBuf, PathBuf>, &'static str> {
    trace_dicom_call!(
        "dicom::generate_dicom_media_index",
        [
            TraceField::new("instance_paths", trace_path_list(instance_paths)),
            TraceField::new("source_root", TraceValue::path(source_root)),
            TraceField::new("destination", TraceValue::path(destination)),
            TraceField::new("media_id", trace_sensitive_text(media_id)),
            TraceField::new("warnings", trace_warnings(warnings)),
        ],
        {
            if instance_paths.is_empty() {
                return Err("nessuna istanza DICOM disponibile");
            }

            let mut entries = Vec::new();
            let mut selected_paths = Vec::new();
            let mut sop_instance_uids = HashSet::new();
            let mut sop_file_ids = HashMap::new();
            let mut source_file_ids = HashMap::new();
            for (index, path) in instance_paths.iter().enumerate() {
                let sequence = index + 1;
                if sequence > 999_999 {
                    return Err("il supporto supera il limite di nomi del File-set");
                }
                let file_id = vec![
                    format!("PT{sequence:06}"),
                    format!("ST{sequence:06}"),
                    format!("SE{sequence:06}"),
                    format!("IM{sequence:06}"),
                ];
                let entry = DicomdirEntry::from_file(file_id, path)
                    .map_err(|_| "un'istanza non è leggibile come file DICOM standard")?;
                let sop_instance_uid = entry
                    .sop_instance_uid
                    .as_deref()
                    .filter(|uid| !uid.trim().is_empty())
                    .ok_or("un'istanza non contiene un SOP Instance UID")?;
                let source_relative = path
                    .strip_prefix(source_root)
                    .map_err(|_| "un'istanza è fuori dalla radice del supporto")?
                    .to_path_buf();
                if !sop_instance_uids.insert(sop_instance_uid.to_owned()) {
                    if let Some(file_id) = sop_file_ids.get(sop_instance_uid).cloned() {
                        source_file_ids.insert(source_relative, file_id);
                    }
                    continue;
                }
                let file_id_path =
                    entry
                        .file_id
                        .iter()
                        .fold(PathBuf::new(), |mut path, component| {
                            path.push(component);
                            path
                        });
                sop_file_ids.insert(sop_instance_uid.to_owned(), file_id_path.clone());
                source_file_ids.insert(source_relative, file_id_path);
                selected_paths.push(path);
                entries.push(entry);
            }

            let mut sop_uid_seed = String::with_capacity(media_id.len() + 19);
            sop_uid_seed.push_str("sanikey-dicomdir:");
            sop_uid_seed.push_str(media_id);
            let digest = Sha256::digest(sop_uid_seed.as_bytes());
            let mut uid_bytes = [0_u8; 16];
            uid_bytes.copy_from_slice(&digest[..16]);
            let options = DicomdirOptions {
                file_set_id: format!("SANIKEY_{}", media_id[..8].to_ascii_uppercase()),
                sop_instance_uid: Some(format!("2.25.{}", u128::from_be_bytes(uid_bytes))),
            };
            let (dicomdir, report) = build_dicomdir(&entries, &options)
                .map_err(|_| "non è possibile costruire il DICOMDIR")?;

            // Missing synthesized attributes stop generation only when the
            // corresponding DICOM directory-record rule marks them required.
            if report
                .synthesized
                .iter()
                .any(|field| index_requires_attribute(&field.record_type, &field.attribute))
                || report.warnings.iter().any(|warning| {
                    dcmnorm_warning_requires_dicomdir_fallback(warning) == Some(true)
                })
            {
                return Err("mancano chiavi obbligatorie per i record del File-set");
            }
            if !report.warnings.is_empty() {
                warnings.push(
                    "DICOMDIR generato con metadati non completi; verificare le istanze originali"
                        .to_owned(),
                );
            }

            let canonical_paths = entries
                .iter()
                .map(|entry| {
                    entry
                        .file_id
                        .iter()
                        .fold(PathBuf::new(), |mut path, component| {
                            path.push(component);
                            path
                        })
                })
                .collect::<HashSet<_>>();
            for (entry, source) in entries.iter().zip(selected_paths) {
                let mut target = destination.to_path_buf();
                for component in &entry.file_id {
                    target.push(component);
                }
                if !copy_file(source, &target, warnings) {
                    return Err("impossibile copiare un'istanza nel File-set");
                }
            }
            // Keep source-relative instance paths too: existing offline viewers can
            // address them directly, including links assembled by JavaScript.
            for source_relative in source_file_ids.keys() {
                if canonical_paths.contains(source_relative) {
                    continue;
                }
                let Some(source) = source_root_join(source_root, source_relative) else {
                    continue;
                };
                if !copy_file(&source, &destination.join(source_relative), warnings) {
                    return Err("impossibile conservare il percorso originale di un'istanza");
                }
            }
            fs::write(destination.join("DICOMDIR"), dicomdir)
                .map_err(|_| "impossibile scrivere il DICOMDIR")?;
            Ok(source_file_ids)
        },
        |result: &Result<HashMap<PathBuf, PathBuf>, &'static str>| match result {
            Ok(file_ids) => trace_json_value(&json!({
                "state": "ok",
                "source_file_ids": trace_file_ids(file_ids).to_json(),
                "warnings": trace_warnings(warnings).to_json(),
            })),
            Err(reason) => trace_json_value(&json!({
                "state": "error",
                "reason": reason,
                "warnings": trace_warnings(warnings).to_json(),
            })),
        }
    )
}

fn index_requires_attribute(record_type: &str, attribute: &str) -> bool {
    trace_dicom_call!(
        "dicom::index_requires_attribute",
        [
            TraceField::new("record_type", trace_sensitive_text(record_type)),
            TraceField::new("attribute", trace_sensitive_text(attribute)),
        ],
        {
            let required = match record_type {
                "PATIENT" => &["PatientID"][..],
                "STUDY" => &["StudyDate", "StudyTime", "StudyID"],
                "SERIES" => &["Modality", "SeriesInstanceUID", "SeriesNumber"],
                "IMAGE" => &["InstanceNumber"],
                "RT DOSE" => &["InstanceNumber", "DoseSummationType"],
                "RT STRUCTURE SET" => &["InstanceNumber", "StructureSetLabel"],
                "RT PLAN" => &["InstanceNumber", "RTPlanLabel"],
                "RT TREAT RECORD" => &["InstanceNumber"],
                "PRESENTATION" => &[
                    "PresentationCreationDate",
                    "PresentationCreationTime",
                    "InstanceNumber",
                    "ContentLabel",
                ],
                "SR DOCUMENT" => &[
                    "InstanceNumber",
                    "CompletionFlag",
                    "VerificationFlag",
                    "ContentDate",
                    "ContentTime",
                    "ConceptNameCodeSequence",
                ],
                "KEY OBJECT DOC" => &[
                    "InstanceNumber",
                    "ContentDate",
                    "ContentTime",
                    "ConceptNameCodeSequence",
                ],
                "SPECTROSCOPY" => &[
                    "ImageType",
                    "ContentDate",
                    "ContentTime",
                    "InstanceNumber",
                    "NumberOfFrames",
                    "Rows",
                    "Columns",
                    "DataPointRows",
                    "DataPointColumns",
                ],
                "HANGING PROTOCOL" => &[
                    "HangingProtocolCreator",
                    "HangingProtocolCreationDateTime",
                    "HangingProtocolDefinitionSequence",
                    "NumberOfPriorsReferenced",
                ],
                "ENCAP DOC" => &["InstanceNumber", "MIMETypeOfEncapsulatedDocument"],
                "PALETTE" => &["ContentLabel"],
                "IMPLANT" => &["Manufacturer", "ImplantName", "ImplantPartNumber"],
                "IMPLANT ASSY" => &[
                    "ImplantAssemblyTemplateName",
                    "Manufacturer",
                    "ProcedureTypeCodeSequence",
                ],
                "IMPLANT GROUP" => &["ImplantTemplateGroupName", "ImplantTemplateGroupIssuer"],
                "SURFACE SCAN" => &["ContentDate", "ContentTime"],
                "ASSESSMENT" => &["InstanceNumber", "InstanceCreationDate"],
                "RADIOTHERAPY" => &["InstanceNumber"],
                "WAVEFORM" | "RAW DATA" => &["InstanceNumber", "ContentDate", "ContentTime"],
                "REGISTRATION" | "FIDUCIAL" | "VALUE MAP" | "MEASUREMENT" | "SURFACE" | "TRACT" => {
                    &[
                        "InstanceNumber",
                        "ContentDate",
                        "ContentTime",
                        "ContentLabel",
                    ]
                }
                // Preserve unknown record types; synthesize no required attributes
                // without format-specific evidence.
                _ => &[],
            };
            required.contains(&attribute)
        },
        |result: &bool| trace_json_value(&json!(result))
    )
}

fn dcmnorm_warning_requires_dicomdir_fallback(warning: &str) -> Option<bool> {
    trace_dicom_call!(
        "dicom::dcmnorm_warning_requires_dicomdir_fallback",
        [TraceField::new("warning", trace_sensitive_text(warning))],
        {
            const MISSING_TYPE1_SUFFIX: &str = " is missing in the instance; written empty";
            const MISSING_TYPE1_PREFIX: &str = ": Type 1 key ";
            const RECORD_TYPES: &[&str] = &[
                "RT STRUCTURE SET",
                "RT TREAT RECORD",
                "RT DOSE",
                "RT PLAN",
                "KEY OBJECT DOC",
                "SR DOCUMENT",
                "HANGING PROTOCOL",
                "IMPLANT GROUP",
                "IMPLANT ASSY",
                "SURFACE SCAN",
                "SPECTROSCOPY",
                "PRESENTATION",
                "RADIOTHERAPY",
                "REGISTRATION",
                "ASSESSMENT",
                "STEREOMETRIC",
                "ENCAP DOC",
                "MEASUREMENT",
                "FIDUCIAL",
                "PALETTE",
                "IMPLANT",
                "WAVEFORM",
                "RAW DATA",
                "VALUE MAP",
                "SURFACE",
                "TRACT",
                "PATIENT",
                "STUDY",
                "SERIES",
                "IMAGE",
                "PLAN",
            ];

            if let Some((record_and_file_id, tail)) = warning.split_once(MISSING_TYPE1_PREFIX) {
                let attribute = tail.strip_suffix(MISSING_TYPE1_SUFFIX).unwrap_or_default();
                let Some(record_type) = RECORD_TYPES.iter().find(|record_type| {
                    record_and_file_id
                        .strip_prefix(**record_type)
                        .is_some_and(|suffix| suffix.starts_with(' '))
                }) else {
                    return Some(true);
                };
                if attribute.is_empty() {
                    return Some(true);
                }
                return Some(index_requires_attribute(record_type, attribute));
            }

            // VerificationDateTime is optional for a VERIFIED SR record;
            // preserve the DICOMDIR and report the incomplete metadata.
            if warning.starts_with("SR DOCUMENT ")
                && warning.ends_with(
                    ": VERIFIED but no Verifying Observer Sequence > Verification DateTime",
                )
            {
                return Some(false);
            }

            None
        },
        |result: &Option<bool>| trace_json_value(&json!(result))
    )
}

fn source_root_join(source_root: &Path, relative: &Path) -> Option<PathBuf> {
    trace_dicom_call!(
        "dicom::source_root_join",
        [
            TraceField::new("source_root", TraceValue::path(source_root)),
            TraceField::new("relative", TraceValue::path(relative)),
        ],
        relative
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
            .then(|| source_root.join(relative)),
        |result: &Option<PathBuf>| result
            .as_deref()
            .map(TraceValue::path)
            .unwrap_or(TraceValue::Data(Value::Null))
    )
}

fn rewrite_viewer_dicom_links(
    media_page: &Path,
    source_page_relative: &Path,
    source_file_ids: &HashMap<PathBuf, PathBuf>,
    warnings: &mut Vec<String>,
) {
    trace_dicom_call!(
        "dicom::rewrite_viewer_dicom_links",
        [
            TraceField::new("media_page", TraceValue::path(media_page)),
            TraceField::new(
                "source_page_relative",
                TraceValue::path(source_page_relative)
            ),
            TraceField::new("source_file_ids", trace_file_ids(source_file_ids)),
            TraceField::new("warnings", trace_warnings(warnings)),
        ],
        {
            let Ok(mut html) = fs::read_to_string(media_page) else {
                return;
            };
            let Some(page_directory) = source_page_relative.parent() else {
                return;
            };
            let mut changed = false;
            for (source_file, file_id) in source_file_ids {
                let (Some(source_url), Some(media_url)) = (
                    relative_path_url(page_directory, source_file),
                    relative_path_url(page_directory, file_id),
                ) else {
                    continue;
                };
                if source_url != media_url && html.contains(&source_url) {
                    html = html.replace(&source_url, &media_url);
                    changed = true;
                }
            }
            if changed && fs::write(media_page, html).is_err() {
                warnings.push(format!(
                    "{}: link relativo a un'istanza DICOM non aggiornato nel viewer",
                    media_page.display()
                ));
            }
        },
        |_: &()| trace_json_value(&json!({ "warnings": trace_warnings(warnings).to_json() }))
    );
}

fn relative_path_url(from_directory: &Path, target: &Path) -> Option<String> {
    trace_dicom_call!(
        "dicom::relative_path_url",
        [
            TraceField::new("from_directory", TraceValue::path(from_directory)),
            TraceField::new("target", TraceValue::path(target)),
        ],
        {
            let from = from_directory
                .components()
                .map(|component| match component {
                    std::path::Component::Normal(value) => value.to_str(),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            let target = target
                .components()
                .map(|component| match component {
                    std::path::Component::Normal(value) => value.to_str(),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            let common = from
                .iter()
                .zip(&target)
                .take_while(|(left, right)| left == right)
                .count();
            let mut components = vec![".."; from.len() - common];
            components.extend(target[common..].iter().copied());
            Some(components.join("/"))
        },
        |result: &Option<String>| result
            .as_deref()
            .map(trace_sensitive_text)
            .unwrap_or_else(|| TraceValue::data(Value::Null))
    )
}

/// Genera anteprime JPEG statiche e non diagnostiche per gli studi leggibili.
///
/// Si converte il primo frame in scala di grigi. Sintassi di trasferimento o
/// istanze non decodificabili restano nel media standard e producono avvisi.
///
/// # Errors
///
/// Restituisce un errore se non è possibile preparare il percorso di output o
/// il manifest delle anteprime.
pub fn generate_dicom_previews(
    person: &PersonConfig,
    studies: &[DicomStudy],
) -> Result<Vec<DicomPreview>, OperationError> {
    trace_dicom_call!(
        "dicom::generate_dicom_previews",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("studies", trace_studies(studies)),
        ],
        {
            use dicom_pixeldata::PixelDecoder;
            use image::ImageEncoder;
            use image::codecs::jpeg::JpegEncoder;

            let root = person.local_build.join("dicom-previews");
            reset_directory(&root)?;
            let mut previews = Vec::new();
            for study in studies {
                let mut paths = study.support_paths.clone();
                if paths.is_empty()
                    && let Some(extracted) = study.extracted_path.as_ref()
                {
                    collect_files(extracted, &mut paths);
                }
                paths.sort();
                paths.dedup();
                let target = root.join(&study.study_id);
                fs::create_dir_all(&target).map_err(|error| {
                    filesystem_error(DicomFilesystemError::CreatePreviews, &target, error)
                })?;
                let mut images = Vec::new();
                let mut warnings = Vec::new();
                for (index, path) in paths
                    .iter()
                    .filter(|path| {
                        !path
                            .file_name()
                            .is_some_and(|name| name.eq_ignore_ascii_case("DICOMDIR"))
                            && is_dicom_instance_path(path)
                    })
                    .enumerate()
                {
                    if study.study_instance_uid.as_deref().is_some_and(|uid| {
                        read_dicom_metadata(path).and_then(|metadata| metadata.study_instance_uid)
                            != Some(uid.to_owned())
                    }) {
                        continue;
                    }
                    let mut preview_path = None;
                    let mut dimensions = None;
                    let trace =
                        trace_current(Component::Core, "dicom::pixel_decoder_boundary", || {
                            vec![
                                TraceField::new("source_path", TraceValue::path(path)),
                                TraceField::new(
                                    "study_id",
                                    TraceValue::data(study.study_id.as_str()),
                                ),
                                TraceField::new(
                                    "pixel_data",
                                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                                ),
                                TraceField::new(
                                    "decoded_image_bytes",
                                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                                ),
                                TraceField::new("jpeg_quality", TraceValue::data(95)),
                            ]
                        });
                    let result = (|| -> Result<(), String> {
                        let object = OpenFileOptions::new()
                            .open_file(path)
                            .map_err(|error| error.to_string())?;
                        let decoded = object
                            .decode_pixel_data()
                            .map_err(|error| error.to_string())?;
                        let image = decoded
                            .to_dynamic_image(0)
                            .map_err(|error| error.to_string())?
                            .to_luma8();
                        dimensions = Some([image.width(), image.height()]);
                        let name = format!("{:05}.jpg", index + 1);
                        let target_path = target.join(&name);
                        preview_path = Some(target_path.clone());
                        let file =
                            fs::File::create(&target_path).map_err(|error| error.to_string())?;
                        JpegEncoder::new_with_quality(file, 95)
                            .write_image(
                                &image,
                                image.width(),
                                image.height(),
                                image::ExtendedColorType::L8,
                            )
                            .map_err(|error| error.to_string())?;
                        images.push(name);
                        Ok(())
                    })();
                    if let Some(trace) = trace {
                        let _ = trace.finish(TraceValue::Data(json!({
                            "return": result.as_ref().map(|_| json!("ok")).unwrap_or_else(|error| trace_sensitive_text(error).to_json()),
                            "output": {
                                "preview_path": preview_path.as_deref().map(|path| TraceValue::path(path).to_json()),
                                "dimensions": dimensions,
                                "jpeg_bytes": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                            },
                        })));
                    }
                    if let Err(error) = result {
                        warnings.push(format!(
                            "{}: anteprima DICOM non generata: {error}",
                            path.display()
                        ));
                    }
                }
                warnings.sort();
                warnings.dedup();
                if !images.is_empty() {
                    let html = preview_html(&images);
                    fs::write(target.join("index.html"), html).map_err(|error| {
                        filesystem_error(DicomFilesystemError::WritePreviewPage, &target, error)
                    })?;
                }
                previews.push(DicomPreview {
                    study_id: study.study_id.clone(),
                    instance_count: images.len(),
                    warnings,
                });
            }
            previews.sort_by(|left, right| left.study_id.cmp(&right.study_id));
            let manifest = person
                .local_build
                .join("manifests")
                .join("dicom_previews.json");
            write_json_manifest(
                &manifest,
                serde_json::json!({
                    "schema_version": 1,
                    "previews": previews.iter().map(|preview| serde_json::json!({
                        "study_id": preview.study_id,
                        "instances": preview.instance_count,
                        "warnings": preview.warnings,
                    })).collect::<Vec<_>>(),
                }),
            )?;
            Ok(previews)
        },
        |result: &Result<Vec<DicomPreview>, OperationError>| match result {
            Ok(previews) => trace_previews(previews),
            Err(error) => TraceValue::Data(json!({
                "state": "failed",
                "code": error.code().as_str(),
                "message": error.trace_message_projection().to_json(),
            })),
        }
    )
}

fn is_dicom_support(document: &DocumentRecord) -> bool {
    trace_dicom_call!(
        "dicom::is_dicom_support",
        [TraceField::new(
            "document",
            TraceValue::Data(trace_document(document))
        )],
        matches!(
            document.kind.as_str(),
            "dicom_img" | "dicom_iso" | "dicom_7z" | "dicom_rar" | "dicom_tar_xz" | "dicom_zip"
        ),
        |result: &bool| TraceValue::data(*result)
    )
}

fn fallback_study(document: &DocumentRecord, warning: &str) -> DicomStudy {
    trace_dicom_call!(
        "dicom::fallback_study",
        [
            TraceField::new("document", TraceValue::Data(trace_document(document))),
            TraceField::new("warning", TraceValue::data(warning)),
        ],
        DicomStudy {
            study_id: document.document_id.clone(),
            patient_id: document.patient_id.clone(),
            support_path: document.path.clone(),
            support_kind: document.kind.clone(),
            extracted_path: None,
            viewer_paths: Vec::new(),
            html_viewer_path: None,
            warnings: vec![warning.to_owned()],
            study_instance_uid: None,
            study_date: None,
            study_description: None,
            instance_count: 1,
            support_paths: vec![document.path.clone()],
        },
        |result: &DicomStudy| TraceValue::Data(trace_study(result))
    )
}

fn read_dicom_metadata(path: &Path) -> Option<DicomMetadata> {
    let mut parser_error = None;
    trace_dicom_call!(
        "dicom::read_dicom_metadata",
        [
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new(
                "dicom_dataset_bytes",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
            TraceField::new(
                "read_until_tag",
                TraceValue::data(format!("{PIXEL_DATA:?}"))
            ),
        ],
        {
            let object = match OpenFileOptions::new()
                .read_until(PIXEL_DATA)
                .open_file(path)
            {
                Ok(object) => object,
                Err(error) => {
                    parser_error = Some(error.to_string());
                    return None;
                }
            };
            Some(DicomMetadata {
                study_instance_uid: element_text(&object, STUDY_INSTANCE_UID),
                study_date: element_text(&object, STUDY_DATE).map(normalize_date),
                study_description: element_text(&object, STUDY_DESCRIPTION),
            })
        },
        |result: &Option<DicomMetadata>| trace_json_value(&json!({
            "metadata": result.as_ref().map(|metadata| json!({
                "study_instance_uid": metadata.study_instance_uid,
                "study_date": metadata.study_date,
                "study_description": metadata.study_description,
            })),
            "parser_error": parser_error.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        }))
    )
}

fn studies_from_dicomdir(person: &PersonConfig, document: &DocumentRecord) -> Vec<DicomStudy> {
    let mut directory_record_sequence_state = "not_read";
    let mut directory_record_item_count = None;
    let mut study_record_count = None;
    let mut parser_error = None;
    trace_dicom_call!(
        "dicom::studies_from_dicomdir",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("document", TraceValue::Data(trace_document(document))),
            TraceField::new(
                "directory_record_sequence",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
        ],
        {
            let object = match OpenFileOptions::new().open_file(&document.path) {
                Ok(object) => object,
                Err(error) => {
                    directory_record_sequence_state = "open_failed";
                    parser_error = Some(error.to_string());
                    return Vec::new();
                }
            };
            let element = match object.element_opt(DIRECTORY_RECORD_SEQUENCE) {
                Ok(Some(element)) => element,
                Ok(None) => {
                    directory_record_sequence_state = "sequence_missing";
                    return Vec::new();
                }
                Err(error) => {
                    directory_record_sequence_state = "sequence_lookup_failed";
                    parser_error = Some(error.to_string());
                    return Vec::new();
                }
            };
            let Some(items) = element.value().items() else {
                directory_record_sequence_state = "sequence_not_sequence";
                return Vec::new();
            };
            directory_record_item_count = Some(items.len());
            if items.is_empty() {
                directory_record_sequence_state = "sequence_empty";
                study_record_count = Some(0);
                return Vec::new();
            }
            directory_record_sequence_state = "sequence_read";
            let mut by_uid = BTreeMap::new();
            for item in items {
                if element_text(&item, DIRECTORY_RECORD_TYPE).as_deref() != Some("STUDY") {
                    continue;
                }
                let metadata = DicomMetadata {
                    study_instance_uid: element_text(&item, STUDY_INSTANCE_UID),
                    study_date: element_text(&item, STUDY_DATE).map(normalize_date),
                    study_description: element_text(&item, STUDY_DESCRIPTION),
                };
                if let Some(uid) = metadata.study_instance_uid.clone() {
                    by_uid.entry(uid).or_insert(metadata);
                }
            }
            study_record_count = Some(by_uid.len());
            by_uid
                .into_iter()
                .map(|(uid, metadata)| DicomStudy {
                    study_id: study_id(&person.id, &uid),
                    patient_id: person.id.clone(),
                    support_path: document.path.clone(),
                    support_kind: "dicomdir_study".to_owned(),
                    extracted_path: document.path.parent().map(Path::to_path_buf),
                    viewer_paths: Vec::new(),
                    html_viewer_path: None,
                    warnings: Vec::new(),
                    study_instance_uid: Some(uid),
                    study_date: metadata.study_date,
                    study_description: metadata.study_description,
                    instance_count: 0,
                    support_paths: Vec::new(),
                })
                .collect()
        },
        |result: &Vec<DicomStudy>| {
            TraceValue::Data(json!({
                "studies": trace_studies(result).to_json(),
                "directory_record_sequence_state": directory_record_sequence_state,
                "directory_record_item_count": directory_record_item_count,
                "distinct_study_count": study_record_count,
                "parser_error": parser_error.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
            }))
        }
    )
}

fn element_text(object: &impl DicomObject, tag: Tag) -> Option<String> {
    trace_dicom_call!(
        "dicom::element_text",
        [
            TraceField::new("tag", TraceValue::data(format!("{tag:?}"))),
            TraceField::new(
                "dicom_object",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        object
            .attr_opt(tag)
            .ok()??
            .to_str()
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty()),
        |result: &Option<String>| trace_json_value(&json!(result))
    )
}

fn normalize_date(value: String) -> String {
    trace_dicom_call!(
        "dicom::normalize_date",
        [TraceField::new(
            "value",
            trace_sensitive_text(value.as_str())
        )],
        if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
            format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..])
        } else {
            value
        },
        |result: &String| trace_sensitive_text(result)
    )
}

fn study_id(patient_id: &str, uid: &str) -> String {
    trace_dicom_call!(
        "dicom::study_id",
        [
            TraceField::new("patient_id", TraceValue::data(patient_id)),
            TraceField::new("study_instance_uid", TraceValue::data(uid)),
        ],
        {
            let identity = format!("dicom-study\0{patient_id}\0{uid}");
            format!("{:x}", Sha256::digest(identity.as_bytes()))
        },
        |result: &String| TraceValue::data(result.as_str())
    )
}

fn staging_root(path: &Path, container_id: &str) -> Option<PathBuf> {
    trace_dicom_call!(
        "dicom::staging_root",
        [
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("container_id", TraceValue::data(container_id)),
        ],
        path.ancestors()
            .find(|ancestor| {
                ancestor
                    .file_name()
                    .is_some_and(|name| name == container_id)
                    && ancestor
                        .parent()
                        .and_then(Path::file_name)
                        .is_some_and(|name| name == "containers")
            })
            .map(Path::to_path_buf),
        |result: &Option<PathBuf>| TraceValue::Data(json!(
            result
                .as_deref()
                .map(TraceValue::path)
                .map(|path| path.to_json())
        ))
    )
}

fn discover_viewers(person: &PersonConfig, root: &Path) -> (Vec<PathBuf>, Option<PathBuf>) {
    trace_dicom_call!(
        "dicom::discover_viewers",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("root", TraceValue::path(root)),
        ],
        {
            let mut paths = Vec::new();
            collect_files(root, &mut paths);
            paths.retain(|path| !is_excluded_path(person, root, path));
            paths.sort();
            let viewer_paths = paths
                .iter()
                .filter(|path| {
                    path.file_name().is_some_and(|name| {
                        matches!(
                            name.to_string_lossy().to_ascii_lowercase().as_str(),
                            "viewer.exe" | "start.exe" | "autorun.inf" | "index.html" | "index.htm"
                        )
                    })
                })
                .cloned()
                .collect();
            let html = paths
                .iter()
                .filter(|path| {
                    path.extension().is_some_and(|extension| {
                        matches!(
                            extension.to_string_lossy().to_ascii_lowercase().as_str(),
                            "htm" | "html"
                        )
                    })
                })
                .filter(|path| viewer_is_offline_compatible(path))
                .min_by_key(|path| (viewer_priority(root, path), (*path).clone()))
                .filter(|path| viewer_priority(root, path) < 3)
                .cloned();
            (viewer_paths, html)
        },
        |result: &(Vec<PathBuf>, Option<PathBuf>)| TraceValue::Data(json!({
            "viewer_paths": trace_path_list(&result.0).to_json(),
            "html_viewer_path": result.1.as_deref().map(|path| TraceValue::path(path).to_json()),
        }))
    )
}

fn viewer_is_offline_compatible(path: &Path) -> bool {
    let trace = trace_current(
        Component::Core,
        "dicom::viewer_is_offline_compatible",
        || vec![TraceField::new("path", TraceValue::path(path))],
    );
    let mut source_contents = None;
    let result = (|| {
        let Ok(source) = fs::read_to_string(path) else {
            return false;
        };
        if trace.is_some() {
            source_contents = Some(source.clone());
        }
        let source = source.to_ascii_lowercase();
        !["http://", "https://", "fetch(", "xmlhttprequest"]
            .iter()
            .any(|forbidden| source.contains(forbidden))
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "return": result,
            "output": {
                "compatible": result,
                "source_contents": source_contents
                    .map(|contents| trace_sensitive_text(&contents).to_json())
                    .unwrap_or_else(|| TraceValue::Omitted(TraceOmission::ExternalComponent).to_json()),
            },
        })));
    }
    result
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let files_before = files.len();
    let trace = trace_current(Component::Core, "dicom::collect_files", || {
        vec![
            TraceField::new("directory", TraceValue::path(directory)),
            TraceField::new("files_before", trace_path_list(files)),
        ]
    });
    collect_files_recursive(directory, directory, files);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "output": {
                "paths_added": files[files_before..].iter().enumerate().map(|(offset, path)| json!({
                    "index": files_before + offset,
                    "path": TraceValue::path(path).to_json(),
                })).collect::<Vec<_>>(),
                "files_after": trace_path_list(files).to_json(),
            },
        })));
    }
}

fn collect_files_recursive(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) {
    let files_before = files.len();
    let mut errors = Vec::new();
    let mut paths_added = Vec::new();
    let trace = trace_current(Component::Core, "dicom::collect_files_recursive", || {
        vec![
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("directory", TraceValue::path(directory)),
            TraceField::new("files_length_at_entry", TraceValue::data(files_before)),
        ]
    });
    match fs::read_dir(directory) {
        Ok(entries) => {
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        errors.push(format!("{:?}: {error}", error.kind()));
                        continue;
                    }
                };
                let path = entry.path();
                let file_type = match entry.file_type() {
                    Ok(file_type) => file_type,
                    Err(error) => {
                        errors.push(format!("{}: {:?}: {error}", path.display(), error.kind()));
                        continue;
                    }
                };
                if file_type.is_dir() {
                    collect_files_recursive(root, &path, files);
                } else if file_type.is_file() {
                    files.push(path);
                    let index = files.len() - 1;
                    paths_added.push(json!({
                        "index": index,
                        "path": TraceValue::path(&files[index]).to_json(),
                    }));
                }
            }
        }
        Err(error) => errors.push(format!("{:?}: {error}", error.kind())),
    }
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "output": {
                "paths_added": paths_added,
                "files_length_after": files.len(),
                "errors": errors
                    .iter()
                    .map(|error| trace_sensitive_text(error).to_json())
                    .collect::<Vec<_>>(),
            },
        })));
    }
}

fn is_dicom_instance_path(path: &Path) -> bool {
    let trace = trace_current(Component::Core, "dicom::is_dicom_instance_path", || {
        vec![TraceField::new("path", TraceValue::path(path))]
    });
    let mut marker = None;
    let result = (|| {
        let Ok(mut file) = fs::File::open(path) else {
            return false;
        };
        if file.seek(SeekFrom::Start(128)).is_err() {
            return false;
        }
        let mut bytes = [0; 4];
        if file.read_exact(&mut bytes).is_ok() {
            marker = Some(bytes);
            bytes == *b"DICM"
        } else {
            false
        }
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "return": result,
            "output": {"preamble_marker": marker, "is_dicom": result},
        })));
    }
    result
}

fn is_excluded_path(person: &PersonConfig, root: &Path, path: &Path) -> bool {
    trace_dicom_call!(
        "dicom::is_excluded_path",
        [
            TraceField::new("person", trace_sensitive_text(&format!("{person:#?}"))),
            TraceField::new("person_paths", trace_person_paths(person)),
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("path", TraceValue::path(path)),
        ],
        {
            let Ok(relative) = path.strip_prefix(root) else {
                return false;
            };
            crate::inventory::is_ingestion_excluded(
                &person.ingestion,
                &relative.to_string_lossy().replace('\\', "/"),
            )
        },
        |result: &bool| TraceValue::data(*result)
    )
}

fn viewer_priority(root: &Path, path: &Path) -> u8 {
    trace_dicom_call!(
        "dicom::viewer_priority",
        [
            TraceField::new("root", TraceValue::path(root)),
            TraceField::new("path", TraceValue::path(path)),
        ],
        {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .to_ascii_lowercase()
                .replace('\\', "/");
            if relative.contains("ihe_pdi/pages/studies/") {
                0
            } else if relative.contains("ihe_pdi/pages/") {
                1
            } else if path.file_name().is_some_and(|name| {
                matches!(
                    name.to_string_lossy().to_ascii_lowercase().as_str(),
                    "index.html" | "index.htm" | "default.htm" | "start.htm"
                )
            }) {
                2
            } else {
                3
            }
        },
        |result: &u8| TraceValue::data(*result)
    )
}

fn viewer_root(extracted: &Path, html: &Path) -> PathBuf {
    trace_dicom_call!(
        "dicom::viewer_root",
        [
            TraceField::new("extracted", TraceValue::path(extracted)),
            TraceField::new("html", TraceValue::path(html)),
        ],
        {
            if let Some(root) = html.ancestors().find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("IHE_PDI"))
            }) {
                return root.to_path_buf();
            }
            if html.file_name().is_some_and(|name| {
                matches!(
                    name.to_string_lossy().to_ascii_lowercase().as_str(),
                    "index.html" | "index.htm"
                )
            }) && html.parent() == Some(extracted)
            {
                return extracted.to_path_buf();
            }
            html.parent().unwrap_or(extracted).to_path_buf()
        },
        |result: &PathBuf| TraceValue::path(result)
    )
}

fn is_executable_or_installer(path: &Path) -> bool {
    trace_dicom_call!(
        "dicom::is_executable_or_installer",
        [TraceField::new("path", TraceValue::path(path))],
        path.extension().is_some_and(|extension| {
            matches!(
                extension.to_string_lossy().to_ascii_lowercase().as_str(),
                "app" | "bat" | "cmd" | "com" | "dll" | "dmg" | "exe" | "jar" | "msi" | "sh"
            )
        }) || path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("autorun.inf")),
        |result: &bool| TraceValue::data(*result)
    )
}

fn validate_dicomdir(path: &Path, source_root: &Path) -> bool {
    trace_dicom_call!(
        "dicom::validate_dicomdir",
        [
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("source_root", TraceValue::path(source_root)),
            TraceField::new(
                "directory_record_sequence",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            let Ok(object) = OpenFileOptions::new().open_file(path) else {
                return false;
            };
            let Some(items) = object
                .element(DIRECTORY_RECORD_SEQUENCE)
                .ok()
                .and_then(|element| element.value().items())
            else {
                return false;
            };
            let mut image_records = 0;
            for item in items {
                if element_text(item, DIRECTORY_RECORD_TYPE).as_deref() != Some("IMAGE") {
                    continue;
                }
                image_records += 1;
                let Some(referenced) = element_text(item, REFERENCED_FILE_ID) else {
                    return false;
                };
                let mut target = source_root.to_path_buf();
                for component in referenced.split('\\') {
                    if component.is_empty()
                        || matches!(component, "." | "..")
                        || component.contains('/')
                    {
                        return false;
                    }
                    target.push(component);
                }
                if !target.is_file() || !is_dicom_instance_path(&target) {
                    return false;
                }
            }
            image_records > 0
        },
        |result: &bool| TraceValue::data(*result)
    )
}

fn copy_file(source: &Path, target: &Path, warnings: &mut Vec<String>) -> bool {
    let warnings_before = warnings.len();
    let mut copied_bytes = None;
    trace_dicom_call!(
        "dicom::copy_file",
        [
            TraceField::new("source", TraceValue::path(source)),
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "transferred_contents",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            if let Some(parent) = target.parent()
                && let Err(error) = fs::create_dir_all(parent)
            {
                warnings.push(format!(
                    "{}: directory media non creata: {error}",
                    parent.display()
                ));
                return false;
            }
            match fs::copy(source, target) {
                Ok(bytes) => {
                    copied_bytes = Some(bytes);
                    true
                }
                Err(error) => {
                    warnings.push(format!(
                        "{}: copia nel media non riuscita: {error}",
                        source.display()
                    ));
                    false
                }
            }
        },
        |result: &bool| trace_json_value(&json!({
            "copied": result,
            "bytes_copied": copied_bytes,
            "warnings_added": &warnings[warnings_before..],
        }))
    )
}

fn reset_directory(path: &Path) -> Result<(), OperationError> {
    trace_dicom_call!(
        "dicom::reset_directory",
        [TraceField::new("path", TraceValue::path(path))],
        {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.file_type().is_symlink() || metadata.is_file() => {
                    fs::remove_file(path).map_err(|error| {
                        filesystem_error(DicomFilesystemError::RemovePreviousOutput, path, error)
                    })?;
                }
                Ok(metadata) if metadata.is_dir() => {
                    fs::remove_dir_all(path).map_err(|error| {
                        filesystem_error(DicomFilesystemError::ReplacePreviousOutput, path, error)
                    })?;
                }
                Ok(_) => {
                    return Err(unsupported_output_type_error(path));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(filesystem_error(
                        DicomFilesystemError::InspectOutputPath,
                        path,
                        error,
                    ));
                }
            }
            fs::create_dir_all(path).map_err(|error| {
                filesystem_error(DicomFilesystemError::CreateOutputDirectory, path, error)
            })
        },
        |result: &Result<(), OperationError>| TraceValue::Data(json!(
            result
                .as_ref()
                .map(|_| json!("ok"))
                .unwrap_or_else(|error| json!({
                    "state":"error",
                    "code":error.code().as_str(),
                    "message":error.trace_message_projection().to_json(),
                }))
        ))
    )
}

fn unsupported_output_type_error(path: &Path) -> OperationError {
    let localized = LocalizedMessage::new(OperationMessageId::new("dicom.output.unsupported_kind"))
        .with_template(
            OperationLocale::ITALIAN,
            "tipo di output non supportato: {path}",
        )
        .with_template(
            OperationLocale::FRENCH,
            "type de sortie non pris en charge : {path}",
        )
        .with_argument("path", path.display().to_string());
    let message = localized
        .render_for(OperationLocale::ITALIAN)
        .expect("le template italien est présent");
    OperationError::new_with_localized_message(ErrorCode::Configuration, message, localized)
}

#[derive(Clone, Copy)]
enum DicomFilesystemError {
    CreateMedia,
    CreatePreviews,
    WritePreviewPage,
    RemovePreviousOutput,
    ReplacePreviousOutput,
    InspectOutputPath,
    CreateOutputDirectory,
    CreateManifestDirectory,
    WriteManifest,
}

/// Maps DICOM filesystem failures to stable localized diagnostic templates.
impl DicomFilesystemError {
    fn templates(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::CreateMedia => (
                "dicom.filesystem.create_media",
                "impossibile creare il media DICOM",
                "impossibile creare il media DICOM: {path}: {cause}",
                "impossible de créer le média DICOM : {path} : {cause}",
            ),
            Self::CreatePreviews => (
                "dicom.filesystem.create_previews",
                "impossibile creare le anteprime DICOM",
                "impossibile creare le anteprime DICOM: {path}: {cause}",
                "impossible de créer les aperçus DICOM : {path} : {cause}",
            ),
            Self::WritePreviewPage => (
                "dicom.filesystem.write_preview_page",
                "impossibile scrivere la pagina anteprime",
                "impossibile scrivere la pagina anteprime: {path}: {cause}",
                "impossible d'écrire la page des aperçus : {path} : {cause}",
            ),
            Self::RemovePreviousOutput => (
                "dicom.filesystem.remove_previous_output",
                "impossibile rimuovere l'output precedente",
                "impossibile rimuovere l'output precedente: {path}: {cause}",
                "impossible de supprimer la sortie précédente : {path} : {cause}",
            ),
            Self::ReplacePreviousOutput => (
                "dicom.filesystem.replace_previous_output",
                "impossibile sostituire l'output precedente",
                "impossibile sostituire l'output precedente: {path}: {cause}",
                "impossible de remplacer la sortie précédente : {path} : {cause}",
            ),
            Self::InspectOutputPath => (
                "dicom.filesystem.inspect_output_path",
                "impossibile esaminare il percorso di output",
                "impossibile esaminare il percorso di output: {path}: {cause}",
                "impossible d'examiner le chemin de sortie : {path} : {cause}",
            ),
            Self::CreateOutputDirectory => (
                "dicom.filesystem.create_output_directory",
                "impossibile creare la directory di output",
                "impossibile creare la directory di output: {path}: {cause}",
                "impossible de créer le répertoire de sortie : {path} : {cause}",
            ),
            Self::CreateManifestDirectory => (
                "dicom.filesystem.create_manifest_directory",
                "impossibile creare la directory dei manifest",
                "impossibile creare la directory dei manifest: {path}: {cause}",
                "impossible de créer le répertoire des manifestes : {path} : {cause}",
            ),
            Self::WriteManifest => (
                "dicom.filesystem.write_manifest",
                "impossibile scrivere il manifest",
                "impossibile scrivere il manifest: {path}: {cause}",
                "impossible d'écrire le manifeste : {path} : {cause}",
            ),
        }
    }
}

fn filesystem_error(
    context: DicomFilesystemError,
    path: &Path,
    cause: std::io::Error,
) -> OperationError {
    let (id, italian_prefix, italian_template, french_template) = context.templates();
    let localized = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian_template)
        .with_template(OperationLocale::FRENCH, french_template)
        .with_argument("path", path.display().to_string())
        .with_argument("cause", cause.to_string());
    let message = localized
        .render_for(OperationLocale::ITALIAN)
        .expect("le template italien est présent");
    let io_error = json!({
        "kind": format!("{:?}", cause.kind()),
        "raw_os_error": cause.raw_os_error(),
        "message": trace_sensitive_text(&cause.to_string()).to_json(),
    });
    trace_dicom_call!(
        "dicom::filesystem_error",
        [
            TraceField::new("message", trace_sensitive_text(italian_prefix)),
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("io_error", TraceValue::Data(io_error)),
        ],
        OperationError::new_with_localized_message(ErrorCode::Configuration, message, localized,),
        |result: &OperationError| result.trace_message_projection()
    )
}

fn write_json_manifest(path: &Path, value: serde_json::Value) -> Result<(), OperationError> {
    let mut serialized_length = None;
    trace_dicom_call!(
        "dicom::write_json_manifest",
        [
            TraceField::new("path", TraceValue::path(path)),
            TraceField::new("value", trace_json_value(&value)),
        ],
        {
            let mut bytes = serde_json::to_vec_pretty(&value).map_err(|error| {
                let localized =
                    LocalizedMessage::new(OperationMessageId::new("dicom.manifest.serialize"))
                        .with_template(
                            OperationLocale::ITALIAN,
                            "manifest DICOM non serializzabile: {cause}",
                        )
                        .with_template(
                            OperationLocale::FRENCH,
                            "manifeste DICOM non sérialisable : {cause}",
                        )
                        .with_argument("cause", error.to_string());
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
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    filesystem_error(DicomFilesystemError::CreateManifestDirectory, parent, error)
                })?;
            }
            serialized_length = Some(bytes.len());
            fs::write(path, bytes)
                .map_err(|error| filesystem_error(DicomFilesystemError::WriteManifest, path, error))
        },
        |result: &Result<(), OperationError>| TraceValue::Data(json!({
            "result": result.as_ref().map(|_| json!("ok")).unwrap_or_else(|error| json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            })),
            "serialized_length": serialized_length,
        }))
    )
}

fn short_digest(bytes: &[u8]) -> String {
    trace_dicom_call!(
        "dicom::short_digest",
        [TraceField::new("bytes", trace_dicom_bytes(bytes))],
        format!("{:x}", Sha256::digest(bytes))[..16].to_owned(),
        |result: &String| TraceValue::data(result.as_str())
    )
}

fn trace_dicom_bytes(bytes: &[u8]) -> TraceValue {
    trace_dicom_projection!(
        "dicom::trace_dicom_bytes",
        [TraceField::new(
            "bytes",
            match std::str::from_utf8(bytes) {
                Ok(text) => trace_sensitive_text(text),
                Err(_) => TraceValue::Omitted(TraceOmission::UnsupportedType),
            },
        )],
        match std::str::from_utf8(bytes) {
            Ok(text) => trace_sensitive_text(text),
            Err(_) => TraceValue::Omitted(TraceOmission::UnsupportedType),
        },
        |result: &TraceValue| result.to_json()
    )
}

fn preview_html(images: &[String]) -> String {
    trace_dicom_call!(
        "dicom::preview_html",
        [TraceField::new("images", trace_json_value(&json!(images)))],
        {
            let image_list = serde_json::to_string(images).unwrap_or_else(|_| "[]".to_owned());
            format!(
                "<!doctype html><html lang=\"it\"><meta charset=\"utf-8\"><title>Anteprima DICOM</title><style>body{{font-family:sans-serif;margin:1rem;max-width:1100px}}img{{max-width:100%;max-height:78vh;display:block;margin:auto}}button{{margin:.5rem}}</style><h1>Anteprima DICOM non diagnostica</h1><p>Usare il DICOMDIR con un lettore professionale per valutazioni cliniche.</p><button id=\"previous\">Precedente</button><button id=\"next\">Successiva</button><span id=\"count\"></span><img id=\"image\" alt=\"Istanza DICOM\"><script>const images={image_list};let index=0;const image=document.querySelector('#image');const count=document.querySelector('#count');function show(){{image.src=images[index];count.textContent=`${{index+1}} / ${{images.length}}`;}}document.querySelector('#previous').onclick=()=>{{index=(index+images.length-1)%images.length;show();}};document.querySelector('#next').onclick=()=>{{index=(index+1)%images.length;show();}};show();</script></html>"
            )
        },
        |result: &String| trace_sensitive_text(result)
    )
}

fn coalesce_and_link(mut studies: Vec<DicomStudy>) -> Vec<DicomStudy> {
    trace_dicom_call!(
        "dicom::coalesce_and_link",
        [TraceField::new("studies", trace_studies(&studies))],
        {
            studies.sort_by(|left, right| {
                (left.instance_count == 0, &left.support_path)
                    .cmp(&(right.instance_count == 0, &right.support_path))
            });
            let mut positions = HashMap::new();
            let mut merged: Vec<DicomStudy> = Vec::new();
            for study in studies {
                if let Some(index) = positions.get(&study.study_id).copied() {
                    let existing: &mut DicomStudy = &mut merged[index];
                    if existing.extracted_path.is_none() {
                        existing.extracted_path = study.extracted_path;
                    }
                    if existing.study_date.is_none() {
                        existing.study_date = study.study_date;
                    }
                    if existing.study_description.is_none() {
                        existing.study_description = study.study_description;
                    }
                    existing.instance_count = existing.instance_count.max(study.instance_count);
                    append_unique(&mut existing.viewer_paths, study.viewer_paths);
                    if existing.html_viewer_path.is_none() {
                        existing.html_viewer_path = study.html_viewer_path;
                    }
                    append_unique(&mut existing.support_paths, study.support_paths);
                    append_unique(&mut existing.warnings, study.warnings);
                } else {
                    positions.insert(study.study_id.clone(), merged.len());
                    merged.push(study);
                }
            }
            let mut result = merged;
            let supports: Vec<_> = result
                .iter()
                .filter(|study| study.extracted_path.is_some())
                .cloned()
                .collect();
            for study in &mut result {
                if study.extracted_path.is_some() || study.support_paths.is_empty() {
                    continue;
                }
                if let Some(support) = supports
                    .iter()
                    .filter(|support| {
                        study.support_paths.iter().any(|path| {
                            support
                                .extracted_path
                                .as_ref()
                                .is_some_and(|root| path.starts_with(root))
                        })
                    })
                    .min_by(|left, right| left.support_path.cmp(&right.support_path))
                {
                    study.extracted_path = support.extracted_path.clone();
                    append_unique(&mut study.viewer_paths, support.viewer_paths.clone());
                    if study.html_viewer_path.is_none() {
                        study.html_viewer_path = support.html_viewer_path.clone();
                    }
                    if study.support_kind == "dicomdir_study" {
                        study.support_path = support.support_path.clone();
                    }
                }
            }
            result.sort_by(|left, right| left.support_path.cmp(&right.support_path));
            result
        },
        |result: &Vec<DicomStudy>| trace_studies(result)
    )
}

fn append_unique<T: Eq + std::fmt::Debug>(target: &mut Vec<T>, source: Vec<T>) {
    let target_length_before = target.len();
    let source_length = source.len();
    let trace = trace_current(Component::Core, "dicom::append_unique", || {
        vec![
            TraceField::new(
                "target_values",
                trace_sensitive_text(&format!("{target:?}")),
            ),
            TraceField::new(
                "source_values",
                trace_sensitive_text(&format!("{source:?}")),
            ),
            TraceField::new("target_length", TraceValue::data(target_length_before)),
            TraceField::new("source_length", TraceValue::data(source_length)),
        ]
    });
    for item in source {
        if !target.contains(&item) {
            target.push(item);
        }
    }
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "target_values": trace_sensitive_text(&format!("{target:?}")).to_json(),
            "target_length_before": target_length_before,
            "source_length": source_length,
            "target_length_after": target.len(),
            "items_added": target.len().saturating_sub(target_length_before),
        })));
    }
}
