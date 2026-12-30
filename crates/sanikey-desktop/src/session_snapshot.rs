//! Snapshot privato per riprendere una seduta desktop senza rifare elaborazioni.

use sanikey_core::build::PatientBuildResult;
use sanikey_core::config::AccountsConfig;
use sanikey_core::logging::default_log_directory;
use sanikey_core::usb_image::UsbImageResult;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const SCHEMA_VERSION: u64 = 2;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
static BUILD_TOOL_FINGERPRINT: OnceLock<Result<String, String>> = OnceLock::new();

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonState {
    pub id: String,
    pub selected: bool,
    pub source_documents: PathBuf,
    pub metadata_directory: PathBuf,
    pub local_build: PathBuf,
    pub external_inputs: Vec<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildState {
    pub patient_id: String,
    pub build_root: PathBuf,
    pub input_fingerprint: String,
    pub database: PathBuf,
    pub manifest: PathBuf,
    pub checksums: PathBuf,
    pub report: PathBuf,
    pub counts: [u64; 6],
    pub duplicates: u64,
    pub warnings: u64,
    pub warning_messages: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageState {
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub patients: u64,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictChoice {
    pub person_id: String,
    pub point_id: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftState {
    pub key: String,
    pub path: Option<PathBuf>,
    pub contents: String,
    pub dirty: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsbCopyState {
    pub target: PathBuf,
    pub strategy: String,
    pub previous_outcome: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionSnapshot {
    pub profile_path: PathBuf,
    profile_fingerprint: String,
    profile_context_fingerprint: String,
    pub people: Vec<PersonState>,
    person_fingerprints: BTreeMap<String, String>,
    pub exclusions: Vec<(String, PathBuf)>,
    pub builds: Vec<BuildState>,
    build_fingerprints: BTreeMap<String, String>,
    pub image: Option<ImageState>,
    image_fingerprint: Option<String>,
    pub conflict_choices: Vec<ConflictChoice>,
    pub drafts: Vec<DraftState>,
    pub usb_copy: Option<UsbCopyState>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreState {
    pub snapshot: SessionSnapshot,
    /// Persone i cui input corrispondono ancora al fingerprint salvato.
    pub valid_person_ids: HashSet<String>,
    /// Build i cui artefatti coincidono ancora con il fingerprint salvato.
    pub valid_build_ids: HashSet<String>,
    /// L'immagine salvata coincide ancora con il fingerprint salvato.
    pub image_valid: bool,
    /// La copia su dispositivo richiede sempre una verifica attuale prima di riuso.
    pub usb_copy_requires_revalidation: bool,
}

#[derive(Debug)]
pub enum SnapshotError {
    Io(String),
    Invalid(String),
    ProfileChanged,
}

/// Percorso privato stabile in state dir locale, senza incorporare il path profilo.
pub fn path_for_profile(profile_path: &Path) -> Result<PathBuf, SnapshotError> {
    ensure_snapshot_storage_supported()?;
    let profile_path = canonical_regular_file(profile_path)?;
    let base = default_log_directory().map_err(|error| SnapshotError::Io(error.to_string()))?;
    let parent = base
        .parent()
        .ok_or_else(|| SnapshotError::Invalid("state directory senza parent".into()))?;
    let directory = ensure_private_session_directory(parent)?;
    let mut digest = Sha256::new();
    let path_bytes = lossless_path_bytes(&profile_path);
    digest.update((path_bytes.len() as u64).to_le_bytes());
    digest.update(path_bytes);
    Ok(directory.join(format!("session-{}.json", hex(&digest.finalize()))))
}

/// Restituisce il fingerprint del file profilo regolare e canonico.
pub fn profile_fingerprint(profile_path: impl AsRef<Path>) -> Result<String, SnapshotError> {
    let profile_path = canonical_regular_file(profile_path.as_ref())?;
    fingerprint(&profile_path)
}

/// Fingerprint deterministico della configurazione già validata, inclusi i
/// contenuti dei dizionari caricati dal profilo.
pub fn profile_context_fingerprint(config: &AccountsConfig) -> String {
    let mut digest = Sha256::new();
    digest.update(format!("{config:?}").as_bytes());
    hex(&digest.finalize())
}

fn ensure_private_session_directory(parent: &Path) -> Result<PathBuf, SnapshotError> {
    fs::create_dir_all(parent).map_err(|error| SnapshotError::Io(error.to_string()))?;
    let parent_metadata =
        fs::symlink_metadata(parent).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if parent_metadata.file_type().is_symlink() || !parent_metadata.is_dir() {
        return Err(SnapshotError::Invalid("state directory non sicura".into()));
    }
    let directory = parent.join("sessions");
    match fs::symlink_metadata(&directory) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(SnapshotError::Invalid(
                "directory privata sedute non sicura".into(),
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir(&directory).map_err(|error| SnapshotError::Io(error.to_string()))?;
        }
        Err(error) => return Err(SnapshotError::Io(error.to_string())),
    }
    let metadata =
        fs::symlink_metadata(&directory).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(SnapshotError::Invalid(
            "directory privata sedute non sicura".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
            .map_err(|error| SnapshotError::Io(error.to_string()))?;
    }
    Ok(directory)
}

/// Presenta il messaggio associato all'errore di acquisizione o ripristino.
impl std::fmt::Display for SnapshotError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(message) | Self::Invalid(message) => formatter.write_str(message),
            Self::ProfileChanged => {
                formatter.write_str("il profilo è cambiato dopo il salvataggio")
            }
        }
    }
}

/// Espone gli errori della seduta tramite il contratto standard degli errori.
impl std::error::Error for SnapshotError {}

/// Acquisisce e gestisce lo stato persistito per il ripristino della seduta.
impl SessionSnapshot {
    /// Cattura solo stato già presente; non avvia build, importazioni o copie.
    #[allow(clippy::too_many_arguments)]
    pub fn capture(
        profile_path: impl AsRef<Path>,
        people: Vec<PersonState>,
        exclusions: Vec<(String, PathBuf)>,
        builds: &[PatientBuildResult],
        image: Option<&UsbImageResult>,
        expected_profile_fingerprint: Option<&str>,
        profile_context_fingerprint: &str,
        build_input_fingerprints: Option<&BTreeMap<String, String>>,
    ) -> Result<Self, SnapshotError> {
        let profile_path = canonical_regular_file(profile_path.as_ref())?;
        let profile_fingerprint = fingerprint(&profile_path)?;
        if expected_profile_fingerprint.is_some_and(|expected| expected != profile_fingerprint) {
            return Err(SnapshotError::ProfileChanged);
        }
        let mut person_fingerprints = BTreeMap::new();
        for person in &people {
            person_fingerprints.insert(person.id.clone(), person_fingerprint(person)?);
        }
        let mut build_states = Vec::new();
        let mut build_fingerprints = BTreeMap::new();
        for build in builds {
            let root = canonical_directory(&build.build_root)?;
            let person = people
                .iter()
                .find(|person| person.id == build.patient_id)
                .ok_or_else(|| {
                    SnapshotError::Invalid(format!(
                        "build senza persona corrispondente: {}",
                        build.patient_id
                    ))
                })?;
            if canonical_directory(&person.local_build)? != root {
                return Err(SnapshotError::Invalid(format!(
                    "la build di {} non corrisponde alla destinazione configurata",
                    build.patient_id
                )));
            }
            let input_fingerprint = build_input_fingerprints
                .map(|fingerprints| {
                    fingerprints.get(&build.patient_id).cloned().ok_or_else(|| {
                        SnapshotError::Invalid(format!(
                            "impronta input mancante per la build di {}",
                            build.patient_id
                        ))
                    })
                })
                .transpose()?
                .unwrap_or(person_input_fingerprint(person)?);
            build_fingerprints.insert(build.patient_id.clone(), fingerprint(&root)?);
            build_states.push(BuildState {
                patient_id: build.patient_id.clone(),
                build_root: root,
                input_fingerprint,
                database: build.database.clone(),
                manifest: build.manifest.clone(),
                checksums: build.checksums.clone(),
                report: build.report.clone(),
                counts: [
                    build.counts.documents as u64,
                    build.counts.derived_documents as u64,
                    build.counts.dicom_instances as u64,
                    build.counts.total_records as u64,
                    build.counts.extracted_documents as u64,
                    build.counts.cached_documents as u64,
                ],
                duplicates: build.duplicates as u64,
                warnings: build.warnings as u64,
                warning_messages: build.warning_messages.clone(),
            });
        }
        let (image, image_fingerprint) = if let Some(image) = image {
            let root = canonical_directory(&image.root)?;
            (
                Some(ImageState {
                    root: root.clone(),
                    manifest: image.manifest.clone(),
                    patients: image.patients as u64,
                    files: image.files as u64,
                    bytes: image.bytes,
                }),
                Some(fingerprint(&root)?),
            )
        } else {
            (None, None)
        };
        Ok(Self {
            profile_path,
            profile_fingerprint,
            profile_context_fingerprint: profile_context_fingerprint.to_owned(),
            people,
            person_fingerprints,
            exclusions,
            builds: build_states,
            build_fingerprints,
            image,
            image_fingerprint,
            conflict_choices: Vec::new(),
            drafts: Vec::new(),
            usb_copy: None,
        })
    }

    /// Aggiunge scelte conflitti, bozze e riepilogo copia già osservato.
    pub fn with_resume_details(
        mut self,
        conflict_choices: Vec<ConflictChoice>,
        drafts: Vec<DraftState>,
        usb_copy: Option<UsbCopyState>,
    ) -> Self {
        self.conflict_choices = conflict_choices;
        self.drafts = drafts;
        self.usb_copy = usb_copy;
        self
    }
}

/// Scrive il JSON con mode 0600 tramite file temporaneo e rename nello stesso parent.
pub fn save(path: impl AsRef<Path>, snapshot: &SessionSnapshot) -> Result<(), SnapshotError> {
    ensure_snapshot_storage_supported()?;
    validate_snapshot(snapshot)?;
    let path = path.as_ref();
    let parent = path
        .parent()
        .ok_or_else(|| SnapshotError::Invalid("percorso snapshot senza directory parent".into()))?;
    if let Ok(metadata) = fs::symlink_metadata(path)
        && (metadata.file_type().is_symlink() || !metadata.is_file())
    {
        return Err(SnapshotError::Invalid(
            "destinazione snapshot non sicura".into(),
        ));
    }
    let temporary = parent.join(format!(
        ".session-snapshot-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let bytes = serde_json::to_vec(&encode(snapshot))
        .map_err(|error| SnapshotError::Invalid(error.to_string()))?;
    let result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        File::open(parent)?.sync_all()?;
        Ok::<(), io::Error>(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        return Err(SnapshotError::Io(error.to_string()));
    }
    Ok(())
}

/// Carica snapshot validato e marca artefatti mutati; non ricalcola alcun risultato.
pub fn restore(
    path: impl AsRef<Path>,
    expected_profile_context_fingerprint: Option<&str>,
) -> Result<RestoreState, SnapshotError> {
    ensure_snapshot_storage_supported()?;
    let path = path.as_ref();
    let metadata =
        fs::symlink_metadata(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(SnapshotError::Invalid(
            "snapshot non è un file regolare".into(),
        ));
    }
    let bytes = fs::read(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| SnapshotError::Invalid(error.to_string()))?;
    let snapshot = decode(&value)?;
    if fingerprint(&snapshot.profile_path)? != snapshot.profile_fingerprint {
        return Err(SnapshotError::ProfileChanged);
    }
    if expected_profile_context_fingerprint
        .is_some_and(|expected| expected != snapshot.profile_context_fingerprint)
    {
        return Err(SnapshotError::ProfileChanged);
    }
    let mut valid_person_ids = HashSet::new();
    for person in &snapshot.people {
        let Some(expected) = snapshot.person_fingerprints.get(&person.id) else {
            continue;
        };
        if person_fingerprint(person).is_ok_and(|actual| actual == *expected) {
            valid_person_ids.insert(person.id.clone());
        }
    }
    let mut valid_build_ids = HashSet::new();
    for build in &snapshot.builds {
        let Some(expected) = snapshot.build_fingerprints.get(&build.patient_id) else {
            continue;
        };
        if valid_person_ids.contains(&build.patient_id)
            && snapshot
                .people
                .iter()
                .find(|person| person.id == build.patient_id)
                .and_then(|person| person_input_fingerprint(person).ok())
                .is_some_and(|actual| actual == build.input_fingerprint)
            && fingerprint(&build.build_root).is_ok_and(|actual| actual == *expected)
        {
            valid_build_ids.insert(build.patient_id.clone());
        }
    }
    let image_tree_valid = match (&snapshot.image, &snapshot.image_fingerprint) {
        (Some(image), Some(expected)) => {
            fingerprint(&image.root).is_ok_and(|actual| actual == *expected)
        }
        (None, None) => false,
        _ => {
            return Err(SnapshotError::Invalid(
                "fingerprint immagine incoerente".into(),
            ));
        }
    };
    let selected_ids = snapshot
        .people
        .iter()
        .filter(|person| person.selected)
        .map(|person| person.id.as_str())
        .collect::<Vec<_>>();
    let image_valid = image_tree_valid
        && !selected_ids.is_empty()
        && selected_ids.iter().all(|id| valid_build_ids.contains(*id))
        && snapshot
            .image
            .as_ref()
            .is_some_and(|image| image.patients == selected_ids.len() as u64);
    Ok(RestoreState {
        snapshot,
        valid_person_ids,
        valid_build_ids,
        image_valid,
        usb_copy_requires_revalidation: true,
    })
}

/// Rifiuta la persistenza dove non è implementata una verifica ACL privata.
fn ensure_snapshot_storage_supported() -> Result<(), SnapshotError> {
    #[cfg(windows)]
    {
        return Err(SnapshotError::Invalid(
            "salvataggio e ripresa della seduta disabilitati: ACL Windows non verificate".into(),
        ));
    }
    #[cfg(not(windows))]
    Ok(())
}

fn validate_snapshot(snapshot: &SessionSnapshot) -> Result<(), SnapshotError> {
    if fingerprint(&snapshot.profile_path)? != snapshot.profile_fingerprint {
        return Err(SnapshotError::ProfileChanged);
    }
    for person in &snapshot.people {
        if snapshot.person_fingerprints.get(&person.id) != Some(&person_fingerprint(person)?) {
            return Err(SnapshotError::Invalid(
                "gli input sono cambiati dopo la cattura".into(),
            ));
        }
    }
    Ok(())
}

fn person_fingerprint(person: &PersonState) -> Result<String, SnapshotError> {
    let mut digest = Sha256::new();
    digest.update(person_input_fingerprint(person)?.as_bytes());
    digest.update(b"local_build\0");
    let local_build = lossless_path_bytes(&person.local_build);
    digest.update((local_build.len() as u64).to_le_bytes());
    digest.update(local_build);
    Ok(hex(&digest.finalize()))
}

/// Fingerprint dei dati letti dalla build, esclusa la destinazione generata.
pub fn input_fingerprint(
    source_documents: impl AsRef<Path>,
    metadata_directory: impl AsRef<Path>,
    external_inputs: &[PathBuf],
) -> Result<String, SnapshotError> {
    let person = PersonState {
        id: String::new(),
        selected: false,
        source_documents: source_documents.as_ref().to_path_buf(),
        metadata_directory: metadata_directory.as_ref().to_path_buf(),
        local_build: PathBuf::new(),
        external_inputs: external_inputs.to_vec(),
    };
    person_input_fingerprint(&person)
}

fn person_input_fingerprint(person: &PersonState) -> Result<String, SnapshotError> {
    let tool_fingerprint = build_tool_fingerprint()?;
    person_input_fingerprint_with_tool(person, &tool_fingerprint)
}

fn person_input_fingerprint_with_tool(
    person: &PersonState,
    tool_fingerprint: &str,
) -> Result<String, SnapshotError> {
    let mut digest = Sha256::new();
    digest.update(b"build_tool\0");
    digest.update(sanikey_core::version().as_bytes());
    digest.update(tool_fingerprint.as_bytes());
    digest.update(b"source_documents\0");
    digest.update(person.source_documents.to_string_lossy().as_bytes());
    hash_fingerprint(&mut digest, &person.source_documents)?;
    digest.update(b"metadata_directory\0");
    digest.update(person.metadata_directory.to_string_lossy().as_bytes());
    hash_fingerprint(&mut digest, &person.metadata_directory)?;
    let mut external_inputs = person.external_inputs.clone();
    external_inputs.sort();
    external_inputs.dedup();
    for path in external_inputs {
        digest.update(b"external_input\0");
        let path_bytes = lossless_path_bytes(&path);
        digest.update((path_bytes.len() as u64).to_le_bytes());
        digest.update(path_bytes);
        match fs::symlink_metadata(&path) {
            Ok(_) => hash_fingerprint(&mut digest, &path)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                digest.update(b"MISSING");
            }
            Err(error) => return Err(SnapshotError::Io(error.to_string())),
        }
    }
    Ok(hex(&digest.finalize()))
}

fn build_tool_fingerprint() -> Result<String, SnapshotError> {
    BUILD_TOOL_FINGERPRINT
        .get_or_init(|| {
            let executable = std::env::current_exe().map_err(|error| error.to_string())?;
            fingerprint(&executable).map_err(|error| error.to_string())
        })
        .clone()
        .map_err(SnapshotError::Io)
}

fn canonical_regular_file(path: &Path) -> Result<PathBuf, SnapshotError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(SnapshotError::Invalid(
            "profilo non è un file regolare".into(),
        ));
    }
    fs::canonicalize(path).map_err(|error| SnapshotError::Io(error.to_string()))
}

fn canonical_directory(path: &Path) -> Result<PathBuf, SnapshotError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(SnapshotError::Invalid(
            "artefatto non è una directory regolare".into(),
        ));
    }
    fs::canonicalize(path).map_err(|error| SnapshotError::Io(error.to_string()))
}

fn fingerprint(path: &Path) -> Result<String, SnapshotError> {
    let mut digest = Sha256::new();
    hash_fingerprint(&mut digest, path)?;
    Ok(hex(&digest.finalize()))
}

fn hash_fingerprint(digest: &mut Sha256, path: &Path) -> Result<(), SnapshotError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
    if metadata.file_type().is_symlink() {
        return Err(SnapshotError::Invalid(
            "symlink negli input o artefatti snapshot".into(),
        ));
    }
    let path_bytes = lossless_path_bytes(path);
    digest.update((path_bytes.len() as u64).to_le_bytes());
    digest.update(path_bytes);
    if metadata.is_file() {
        digest.update(b"F");
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        digest.update((name.len() as u64).to_le_bytes());
        digest.update(name.as_bytes());
        digest.update(metadata.len().to_le_bytes());
        let mut file = File::open(path).map_err(|error| SnapshotError::Io(error.to_string()))?;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|error| SnapshotError::Io(error.to_string()))?;
            if count == 0 {
                break;
            }
            digest.update(&buffer[..count]);
        }
    } else if metadata.is_dir() {
        digest.update(b"D");
        let mut entries = fs::read_dir(path)
            .map_err(|error| SnapshotError::Io(error.to_string()))?
            .map(|entry| {
                entry
                    .map(|entry| entry.path())
                    .map_err(|error| SnapshotError::Io(error.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort();
        digest.update((entries.len() as u64).to_le_bytes());
        for entry in entries {
            hash_fingerprint(digest, &entry)?;
        }
    } else {
        return Err(SnapshotError::Invalid(
            "tipo file non supportato negli input snapshot".into(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn lossless_path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(windows)]
fn lossless_path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(not(any(unix, windows)))]
fn lossless_path_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn encode(snapshot: &SessionSnapshot) -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "profile_path": snapshot.profile_path,
        "profile_fingerprint": snapshot.profile_fingerprint,
        "profile_context_fingerprint": snapshot.profile_context_fingerprint,
        "people": snapshot.people.iter().map(|person| json!({"id":person.id,"selected":person.selected,"source_documents":person.source_documents,"metadata_directory":person.metadata_directory,"local_build":person.local_build,"external_inputs":person.external_inputs,"fingerprint":snapshot.person_fingerprints.get(&person.id)})).collect::<Vec<_>>(),
        "exclusions": snapshot.exclusions.iter().map(|(person,path)| json!([person,path])).collect::<Vec<_>>(),
        "builds": snapshot.builds.iter().map(|build| json!({"patient_id":build.patient_id,"build_root":build.build_root,"input_fingerprint":build.input_fingerprint,"database":build.database,"manifest":build.manifest,"checksums":build.checksums,"report":build.report,"counts":build.counts,"duplicates":build.duplicates,"warnings":build.warnings,"warning_messages":build.warning_messages,"fingerprint":snapshot.build_fingerprints.get(&build.patient_id)})).collect::<Vec<_>>(),
        "image": snapshot.image.as_ref().map(|image| json!({"root":image.root,"manifest":image.manifest,"patients":image.patients,"files":image.files,"bytes":image.bytes,"fingerprint":snapshot.image_fingerprint})),
        "conflict_choices": snapshot.conflict_choices.iter().map(|choice| json!({"person_id":choice.person_id,"point_id":choice.point_id,"selected":choice.selected})).collect::<Vec<_>>(),
        "drafts": snapshot.drafts.iter().map(|draft| json!({"key":draft.key,"path":draft.path,"contents":draft.contents,"dirty":draft.dirty})).collect::<Vec<_>>(),
        "usb_copy": snapshot.usb_copy.as_ref().map(|copy| json!({"target":copy.target,"strategy":copy.strategy,"previous_outcome":copy.previous_outcome})),
    })
}

fn decode(value: &Value) -> Result<SessionSnapshot, SnapshotError> {
    let invalid = || SnapshotError::Invalid("snapshot incompleto o versione non supportata".into());
    if value["schema_version"].as_u64() != Some(SCHEMA_VERSION) {
        return Err(invalid());
    }
    let profile_path = PathBuf::from(value["profile_path"].as_str().ok_or_else(invalid)?);
    let profile_fingerprint = value["profile_fingerprint"]
        .as_str()
        .ok_or_else(invalid)?
        .to_owned();
    let profile_context_fingerprint = value["profile_context_fingerprint"]
        .as_str()
        .ok_or_else(invalid)?
        .to_owned();
    let mut people = Vec::new();
    let mut person_fingerprints = BTreeMap::new();
    for item in value["people"].as_array().ok_or_else(invalid)? {
        let id = item["id"].as_str().ok_or_else(invalid)?.to_owned();
        people.push(PersonState {
            id: id.clone(),
            selected: item["selected"].as_bool().ok_or_else(invalid)?,
            source_documents: PathBuf::from(item["source_documents"].as_str().ok_or_else(invalid)?),
            metadata_directory: PathBuf::from(
                item["metadata_directory"].as_str().ok_or_else(invalid)?,
            ),
            local_build: PathBuf::from(item["local_build"].as_str().ok_or_else(invalid)?),
            external_inputs: item["external_inputs"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .map(|value| value.as_str().map(PathBuf::from).ok_or_else(invalid))
                .collect::<Result<Vec<_>, SnapshotError>>()?,
        });
        person_fingerprints.insert(
            id,
            item["fingerprint"].as_str().ok_or_else(invalid)?.to_owned(),
        );
    }
    let exclusions = value["exclusions"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|item| {
            let pair = item
                .as_array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(invalid)?;
            Ok((
                PathBuf::from(pair[0].as_str().ok_or_else(invalid)?)
                    .to_string_lossy()
                    .into_owned(),
                PathBuf::from(pair[1].as_str().ok_or_else(invalid)?),
            ))
        })
        .collect::<Result<Vec<_>, SnapshotError>>()?;
    let mut builds = Vec::new();
    let mut build_fingerprints = BTreeMap::new();
    for item in value["builds"].as_array().ok_or_else(invalid)? {
        let patient_id = item["patient_id"].as_str().ok_or_else(invalid)?.to_owned();
        let raw_counts = item["counts"]
            .as_array()
            .filter(|counts| counts.len() == 6)
            .ok_or_else(invalid)?;
        let mut counts = [0_u64; 6];
        for (index, count) in raw_counts.iter().enumerate() {
            counts[index] = count.as_u64().ok_or_else(invalid)?;
        }
        builds.push(BuildState {
            patient_id: patient_id.clone(),
            build_root: PathBuf::from(item["build_root"].as_str().ok_or_else(invalid)?),
            input_fingerprint: item["input_fingerprint"]
                .as_str()
                .ok_or_else(invalid)?
                .to_owned(),
            database: PathBuf::from(item["database"].as_str().ok_or_else(invalid)?),
            manifest: PathBuf::from(item["manifest"].as_str().ok_or_else(invalid)?),
            checksums: PathBuf::from(item["checksums"].as_str().ok_or_else(invalid)?),
            report: PathBuf::from(item["report"].as_str().ok_or_else(invalid)?),
            counts,
            duplicates: item["duplicates"].as_u64().ok_or_else(invalid)?,
            warnings: item["warnings"].as_u64().ok_or_else(invalid)?,
            warning_messages: item["warning_messages"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .map(|value| value.as_str().map(str::to_owned).ok_or_else(invalid))
                .collect::<Result<Vec<_>, _>>()?,
        });
        build_fingerprints.insert(
            patient_id,
            item["fingerprint"].as_str().ok_or_else(invalid)?.to_owned(),
        );
    }
    let (image, image_fingerprint) = if value["image"].is_null() {
        (None, None)
    } else {
        let item = &value["image"];
        (
            Some(ImageState {
                root: PathBuf::from(item["root"].as_str().ok_or_else(invalid)?),
                manifest: PathBuf::from(item["manifest"].as_str().ok_or_else(invalid)?),
                patients: item["patients"].as_u64().ok_or_else(invalid)?,
                files: item["files"].as_u64().ok_or_else(invalid)?,
                bytes: item["bytes"].as_u64().ok_or_else(invalid)?,
            }),
            Some(item["fingerprint"].as_str().ok_or_else(invalid)?.to_owned()),
        )
    };
    let conflict_choices = value["conflict_choices"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|item| {
            Ok(ConflictChoice {
                person_id: item["person_id"].as_str().ok_or_else(invalid)?.to_owned(),
                point_id: item["point_id"].as_str().ok_or_else(invalid)?.to_owned(),
                selected: item["selected"].as_bool().ok_or_else(invalid)?,
            })
        })
        .collect::<Result<Vec<_>, SnapshotError>>()?;
    let drafts = value["drafts"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|item| {
            Ok(DraftState {
                key: item["key"].as_str().ok_or_else(invalid)?.to_owned(),
                path: item["path"].as_str().map(PathBuf::from),
                contents: item["contents"].as_str().ok_or_else(invalid)?.to_owned(),
                dirty: item["dirty"].as_bool().ok_or_else(invalid)?,
            })
        })
        .collect::<Result<Vec<_>, SnapshotError>>()?;
    let usb_copy = if value["usb_copy"].is_null() {
        None
    } else {
        Some(UsbCopyState {
            target: PathBuf::from(value["usb_copy"]["target"].as_str().ok_or_else(invalid)?),
            strategy: value["usb_copy"]["strategy"]
                .as_str()
                .ok_or_else(invalid)?
                .to_owned(),
            previous_outcome: value["usb_copy"]["previous_outcome"]
                .as_str()
                .ok_or_else(invalid)?
                .to_owned(),
        })
    };
    Ok(SessionSnapshot {
        profile_path,
        profile_fingerprint,
        profile_context_fingerprint,
        people,
        person_fingerprints,
        exclusions,
        builds,
        build_fingerprints,
        image,
        image_fingerprint,
        conflict_choices,
        drafts,
        usb_copy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, SessionSnapshot) {
        let temp = tempfile::tempdir().unwrap();
        let profile = temp.path().join("accounts.toml");
        fs::write(&profile, "synthetic profile").unwrap();
        let source = temp.path().join("source");
        let metadata = temp.path().join("metadata");
        let build = temp.path().join("build");
        let image = temp.path().join("image");
        for path in [&source, &metadata, &build, &image] {
            fs::create_dir_all(path).unwrap();
        }
        fs::write(source.join("doc.txt"), b"synthetic input").unwrap();
        fs::write(metadata.join("curated.toml"), b"synthetic metadata").unwrap();
        fs::write(build.join("manifest.json"), b"synthetic build").unwrap();
        fs::write(image.join("manifest.json"), b"synthetic image").unwrap();
        let build_result = PatientBuildResult {
            patient_id: "synthetic-person".into(),
            build_root: build.clone(),
            counts: sanikey_core::build::BuildCounts::default(),
            duplicates: 0,
            warnings: 0,
            warning_messages: Vec::new(),
            database: build.join("data.sqlite"),
            manifest: build.join("manifest.json"),
            checksums: build.join("checksums.json"),
            report: build.join("report.txt"),
        };
        fs::write(&build_result.database, b"synthetic database").unwrap();
        fs::write(&build_result.checksums, b"synthetic checksums").unwrap();
        fs::write(&build_result.report, b"synthetic report").unwrap();
        let snapshot = SessionSnapshot::capture(
            profile,
            vec![PersonState {
                id: "synthetic-person".into(),
                selected: true,
                source_documents: source,
                metadata_directory: metadata.clone(),
                local_build: build.clone(),
                external_inputs: Vec::new(),
            }],
            vec![("synthetic-person".into(), PathBuf::from("duplicate.txt"))],
            &[build_result],
            Some(&UsbImageResult {
                root: image.clone(),
                manifest: image.join("manifest.json"),
                patients: 1,
                files: 1,
                bytes: 14,
            }),
            None,
            "synthetic-context",
            None,
        )
        .unwrap()
        .with_resume_details(
            vec![ConflictChoice {
                person_id: "synthetic-person".into(),
                point_id: "synthetic-point".into(),
                selected: true,
            }],
            vec![DraftState {
                key: "metadata_editor".into(),
                path: Some(metadata.join("draft.toml")),
                contents: "synthetic draft".into(),
                dirty: true,
            }],
            Some(UsbCopyState {
                target: PathBuf::from("/media/synthetic"),
                strategy: "portable".into(),
                previous_outcome: "succeeded".into(),
            }),
        );
        (temp, snapshot)
    }

    #[cfg(windows)]
    #[test]
    fn windows_snapshot_storage_fails_closed_without_verified_private_acl() {
        let (temp, snapshot) = fixture();
        let path = temp.path().join("session.json");
        assert!(matches!(
            save(&path, &snapshot),
            Err(SnapshotError::Invalid(message)) if message.contains("ACL Windows non verificate")
        ));
        assert!(!path.exists());
        assert!(matches!(
            restore(&path, None),
            Err(SnapshotError::Invalid(message)) if message.contains("ACL Windows non verificate")
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn snapshot_roundtrip_is_private_and_detects_changed_image() {
        let (temp, snapshot) = fixture();
        let path = temp.path().join("session.json");
        save(&path, &snapshot).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let restored = restore(&path, None).unwrap();
        assert!(restored.image_valid);
        assert_eq!(restored.snapshot.exclusions, snapshot.exclusions);
        assert!(restored.usb_copy_requires_revalidation);
        assert!(restored.snapshot.drafts[0].dirty);
        fs::write(
            snapshot.image.as_ref().unwrap().root.join("changed.txt"),
            b"changed",
        )
        .unwrap();
        let restored = restore(&path, None).unwrap();
        assert!(!restored.image_valid);
    }

    #[cfg(not(windows))]
    #[test]
    fn changed_profile_blocks_restore_and_changed_inputs_or_build_are_invalidated() {
        let (temp, snapshot) = fixture();
        let path = temp.path().join("session.json");
        save(&path, &snapshot).unwrap();
        assert!(
            restore(&path, None)
                .unwrap()
                .valid_person_ids
                .contains("synthetic-person")
        );
        fs::write(
            snapshot.people[0].source_documents.join("new.txt"),
            b"changed",
        )
        .unwrap();
        let input_changed = restore(&path, None).unwrap();
        assert!(!input_changed.valid_person_ids.contains("synthetic-person"));
        assert!(!input_changed.image_valid);
        fs::write(snapshot.people[0].local_build.join("new.txt"), b"changed").unwrap();
        let build_changed = restore(&path, None).unwrap();
        assert!(build_changed.valid_build_ids.is_empty());
        fs::write(&snapshot.profile_path, "changed profile").unwrap();
        assert!(matches!(
            restore(&path, None),
            Err(SnapshotError::ProfileChanged)
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn changed_profile_context_blocks_restore() {
        let (temp, snapshot) = fixture();
        let path = temp.path().join("session.json");
        save(&path, &snapshot).unwrap();
        assert!(matches!(
            restore(&path, Some("different-context")),
            Err(SnapshotError::ProfileChanged)
        ));
    }

    #[test]
    fn old_snapshot_schema_is_rejected_fail_closed() {
        let error = decode(&json!({"schema_version": 1}))
            .expect_err("lo schema precedente non deve riprendere build non fingerprintate");
        assert!(error.to_string().contains("versione non supportata"));
    }

    #[test]
    fn executable_identity_participates_in_build_input_fingerprint() {
        let (_temp, snapshot) = fixture();
        let person = &snapshot.people[0];
        let first = person_input_fingerprint_with_tool(person, "synthetic-tool-v1").unwrap();
        let second = person_input_fingerprint_with_tool(person, "synthetic-tool-v2").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn build_for_a_different_configured_destination_is_rejected() {
        let (temp, snapshot) = fixture();
        let build = &snapshot.builds[0];
        let build_result = PatientBuildResult {
            patient_id: build.patient_id.clone(),
            build_root: build.build_root.clone(),
            counts: sanikey_core::build::BuildCounts {
                documents: build.counts[0] as usize,
                derived_documents: build.counts[1] as usize,
                dicom_instances: build.counts[2] as usize,
                total_records: build.counts[3] as usize,
                extracted_documents: build.counts[4] as usize,
                cached_documents: build.counts[5] as usize,
            },
            duplicates: build.duplicates as usize,
            warnings: build.warnings as usize,
            warning_messages: build.warning_messages.clone(),
            database: build.database.clone(),
            manifest: build.manifest.clone(),
            checksums: build.checksums.clone(),
            report: build.report.clone(),
        };
        let different_destination = temp.path().join("different-build");
        fs::create_dir(&different_destination).unwrap();
        let mut people = snapshot.people.clone();
        people[0].local_build = different_destination;
        let error = SessionSnapshot::capture(
            snapshot.profile_path,
            people,
            snapshot.exclusions,
            &[build_result],
            None,
            None,
            "synthetic-context",
            None,
        )
        .expect_err("destinazione build incoerente");
        assert!(error.to_string().contains("non corrisponde"));
    }

    #[cfg(not(windows))]
    #[test]
    fn input_changed_after_build_invalidates_build_even_when_snapshot_is_new() {
        let (temp, original) = fixture();
        let build = &original.builds[0];
        let build_result = PatientBuildResult {
            patient_id: build.patient_id.clone(),
            build_root: build.build_root.clone(),
            counts: sanikey_core::build::BuildCounts {
                documents: build.counts[0] as usize,
                derived_documents: build.counts[1] as usize,
                dicom_instances: build.counts[2] as usize,
                total_records: build.counts[3] as usize,
                extracted_documents: build.counts[4] as usize,
                cached_documents: build.counts[5] as usize,
            },
            duplicates: build.duplicates as usize,
            warnings: build.warnings as usize,
            warning_messages: build.warning_messages.clone(),
            database: build.database.clone(),
            manifest: build.manifest.clone(),
            checksums: build.checksums.clone(),
            report: build.report.clone(),
        };
        let input_fingerprint = input_fingerprint(
            &original.people[0].source_documents,
            &original.people[0].metadata_directory,
            &[],
        )
        .unwrap();
        fs::write(
            original.people[0]
                .metadata_directory
                .join("parameters.toml"),
            "[parameters.synthetic]\nvalue = 2\n",
        )
        .unwrap();
        let build_inputs = BTreeMap::from([("synthetic-person".to_owned(), input_fingerprint)]);
        let current = SessionSnapshot::capture(
            original.profile_path,
            original.people,
            original.exclusions,
            &[build_result],
            None,
            None,
            "synthetic-context",
            Some(&build_inputs),
        )
        .unwrap();
        let path = temp.path().join("session.json");
        save(&path, &current).unwrap();
        let restored = restore(&path, None).unwrap();
        assert!(restored.valid_person_ids.contains("synthetic-person"));
        assert!(restored.valid_build_ids.is_empty());
    }

    #[test]
    fn directory_rename_changes_fingerprint_even_when_contents_match() {
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("first");
        let second = temp.path().join("second");
        fs::create_dir(&first).unwrap();
        fs::write(first.join("same.txt"), b"same").unwrap();
        let before = fingerprint(&first).unwrap();
        fs::rename(&first, &second).unwrap();
        assert_ne!(before, fingerprint(&second).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn private_state_directory_rejects_symlink_without_chmod_target() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o755)).unwrap();
        let parent = temp.path().join("state");
        fs::create_dir(&parent).unwrap();
        std::os::unix::fs::symlink(&outside, parent.join("sessions")).unwrap();
        assert!(ensure_private_session_directory(&parent).is_err());
        assert_eq!(
            fs::metadata(&outside).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
}
