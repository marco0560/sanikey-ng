//! Editing sessions for TOML files without exposing drafts to active files.

use crate::logging::{Component, TraceOmission, TraceValue, trace_current};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_TEMP_FILE: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
enum EditorErrorKind {
    InvalidPathParent,
    InvalidDraftParent,
    InvalidFileName,
    ResolveParent,
    InvalidUtf8,
    SavedDraftRegular,
    InspectSavedDraft,
    InvalidSavedDraft,
    SavedDraftInvalidUtf8,
    RemoveSavedDraft,
    InvalidToml,
    ChangedSinceOpen,
    ReadActiveFile,
    TargetNotRegular,
    CheckReadActiveFile,
    OpenSavedDraft,
    PrivateDraftPermissions,
    ReadSavedDraft,
    CreatePrivateDraft,
    WritePrivateDraft,
    SyncPrivateDraft,
    SavePrivateDraft,
    LockNotRegular,
    InspectLock,
    ProtectFile,
    AcquireLock,
    CheckFilePermissions,
    ChangedDuringEdit,
    CreateTempFile,
    WriteTempFile,
    SyncTempFile,
    ReadTempPermissions,
    RestoreFilePermissions,
    #[cfg(not(unix))]
    PreserveFilePermissions,
    SyncPermissions,
    ReplaceAtomically,
    FileAppearedDuringCreate,
}

/// Associates editor failures with stable translated messages.
impl EditorErrorKind {
    fn translations(self) -> [&'static str; 5] {
        match self {
            Self::InvalidPathParent => [
                "The file path has no parent directory.",
                "Der Dateipfad hat kein übergeordnetes Verzeichnis.",
                "La ruta del archivo no tiene carpeta superior.",
                "文件路径没有父目录。",
                "لا يحتوي مسار الملف على مجلد أب.",
            ],
            Self::InvalidDraftParent => [
                "The draft path has no parent directory.",
                "Der Entwurfspfad hat kein übergeordnetes Verzeichnis.",
                "La ruta del borrador no tiene carpeta superior.",
                "草稿路径没有父目录。",
                "لا يحتوي مسار المسودة على مجلد أب.",
            ],
            Self::InvalidFileName => [
                "Invalid file name.",
                "Ungültiger Dateiname.",
                "Nombre de archivo no válido.",
                "文件名无效。",
                "اسم الملف غير صالح.",
            ],
            Self::ResolveParent => [
                "Cannot resolve the file directory.",
                "Das Dateiverzeichnis kann nicht aufgelöst werden.",
                "No se puede resolver la carpeta del archivo.",
                "无法解析文件目录。",
                "تعذر تحديد مجلد الملف.",
            ],
            Self::InvalidUtf8 => [
                "The file does not contain valid UTF-8 text.",
                "Die Datei enthält keinen gültigen UTF-8-Text.",
                "El archivo no contiene texto UTF-8 válido.",
                "文件不包含有效的 UTF-8 文本。",
                "لا يحتوي الملف على نص UTF-8 صالح.",
            ],
            Self::SavedDraftRegular => [
                "The saved draft must be a regular file.",
                "Der gespeicherte Entwurf muss eine reguläre Datei sein.",
                "El borrador guardado debe ser un archivo normal.",
                "已保存的草稿必须是普通文件。",
                "يجب أن تكون المسودة المحفوظة ملفًا عاديًا.",
            ],
            Self::InspectSavedDraft => [
                "Cannot inspect the saved draft.",
                "Der gespeicherte Entwurf kann nicht geprüft werden.",
                "No se puede comprobar el borrador guardado.",
                "无法检查已保存的草稿。",
                "تعذر فحص المسودة المحفوظة.",
            ],
            Self::InvalidSavedDraft => [
                "The saved draft is invalid.",
                "Der gespeicherte Entwurf ist ungültig.",
                "El borrador guardado no es válido.",
                "已保存的草稿无效。",
                "المسودة المحفوظة غير صالحة.",
            ],
            Self::SavedDraftInvalidUtf8 => [
                "The saved draft is not valid UTF-8 text.",
                "Der gespeicherte Entwurf ist kein gültiger UTF-8-Text.",
                "El borrador guardado no es texto UTF-8 válido.",
                "已保存的草稿不是有效的 UTF-8 文本。",
                "المسودة المحفوظة ليست نص UTF-8 صالحًا.",
            ],
            Self::RemoveSavedDraft => [
                "Cannot remove the saved draft.",
                "Der gespeicherte Entwurf kann nicht entfernt werden.",
                "No se puede eliminar el borrador guardado.",
                "无法删除已保存的草稿。",
                "تعذر حذف المسودة المحفوظة.",
            ],
            Self::InvalidToml => [
                "The draft contains TOML syntax errors.",
                "Der Entwurf enthält TOML-Syntaxfehler.",
                "El borrador contiene errores de sintaxis TOML.",
                "草稿包含 TOML 语法错误。",
                "تحتوي المسودة على أخطاء في صياغة TOML.",
            ],
            Self::ChangedSinceOpen => [
                "The file changed after opening; reload it before applying.",
                "Die Datei wurde seit dem Öffnen geändert; laden Sie sie vor dem Anwenden neu.",
                "El archivo ha cambiado desde su apertura; vuelva a cargarlo antes de aplicar.",
                "文件在打开后发生了更改；请在应用前重新加载。",
                "تغير الملف بعد فتحه؛ أعد تحميله قبل التطبيق.",
            ],
            Self::ReadActiveFile => [
                "Cannot read the active file.",
                "Die aktive Datei kann nicht gelesen werden.",
                "No se puede leer el archivo activo.",
                "无法读取当前文件。",
                "تعذرت قراءة الملف النشط.",
            ],
            Self::TargetNotRegular => [
                "The target must be a regular file.",
                "Das Ziel muss eine reguläre Datei sein.",
                "El destino debe ser un archivo normal.",
                "目标必须是普通文件。",
                "يجب أن تكون الوجهة ملفًا عاديًا.",
            ],
            Self::CheckReadActiveFile => [
                "Cannot inspect or read the active file.",
                "Die aktive Datei kann nicht geprüft oder gelesen werden.",
                "No se puede comprobar ni leer el archivo activo.",
                "无法检查或读取当前文件。",
                "تعذر فحص الملف النشط أو قراءته.",
            ],
            Self::OpenSavedDraft => [
                "Cannot open the saved draft.",
                "Der gespeicherte Entwurf kann nicht geöffnet werden.",
                "No se puede abrir el borrador guardado.",
                "无法打开已保存的草稿。",
                "تعذر فتح المسودة المحفوظة.",
            ],
            Self::PrivateDraftPermissions => [
                "The saved draft does not have private permissions.",
                "Der gespeicherte Entwurf hat keine privaten Zugriffsrechte.",
                "El borrador guardado no tiene permisos privados.",
                "已保存的草稿不具有私有访问权限。",
                "لا تتمتع المسودة المحفوظة بصلاحيات وصول خاصة.",
            ],
            Self::ReadSavedDraft => [
                "Cannot read the saved draft.",
                "Der gespeicherte Entwurf kann nicht gelesen werden.",
                "No se puede leer el borrador guardado.",
                "无法读取已保存的草稿。",
                "تعذرت قراءة المسودة المحفوظة.",
            ],
            Self::CreatePrivateDraft => [
                "Cannot create the private draft.",
                "Der private Entwurf kann nicht erstellt werden.",
                "No se puede crear el borrador privado.",
                "无法创建私有草稿。",
                "تعذر إنشاء المسودة الخاصة.",
            ],
            Self::WritePrivateDraft => [
                "Cannot write the private draft.",
                "Der private Entwurf kann nicht geschrieben werden.",
                "No se puede escribir el borrador privado.",
                "无法写入私有草稿。",
                "تعذرت كتابة المسودة الخاصة.",
            ],
            Self::SyncPrivateDraft => [
                "Cannot synchronize the private draft.",
                "Der private Entwurf kann nicht synchronisiert werden.",
                "No se puede sincronizar el borrador privado.",
                "无法同步私有草稿。",
                "تعذرت مزامنة المسودة الخاصة.",
            ],
            Self::SavePrivateDraft => [
                "Cannot save the private draft.",
                "Der private Entwurf kann nicht gespeichert werden.",
                "No se puede guardar el borrador privado.",
                "无法保存私有草稿。",
                "تعذر حفظ المسودة الخاصة.",
            ],
            Self::LockNotRegular => [
                "The lock must be a regular file.",
                "Die Sperre muss eine reguläre Datei sein.",
                "El bloqueo debe ser un archivo normal.",
                "锁文件必须是普通文件。",
                "يجب أن يكون ملف القفل ملفًا عاديًا.",
            ],
            Self::InspectLock => [
                "Cannot inspect the lock.",
                "Die Sperre kann nicht geprüft werden.",
                "No se puede comprobar el bloqueo.",
                "无法检查锁文件。",
                "تعذر فحص القفل.",
            ],
            Self::ProtectFile => [
                "Cannot protect the file while editing.",
                "Die Datei kann während der Bearbeitung nicht geschützt werden.",
                "No se puede proteger el archivo durante la edición.",
                "无法在编辑期间保护文件。",
                "تعذرت حماية الملف أثناء تعديله.",
            ],
            Self::AcquireLock => [
                "Cannot acquire the file lock.",
                "Die Dateisperre kann nicht erworben werden.",
                "No se puede obtener el bloqueo del archivo.",
                "无法获取文件锁。",
                "تعذر الحصول على قفل الملف.",
            ],
            Self::CheckFilePermissions => [
                "Cannot inspect file permissions.",
                "Die Dateiberechtigungen können nicht geprüft werden.",
                "No se pueden comprobar los permisos del archivo.",
                "无法检查文件权限。",
                "تعذر فحص صلاحيات الملف.",
            ],
            Self::ChangedDuringEdit => [
                "The file changed during editing.",
                "Die Datei wurde während der Bearbeitung geändert.",
                "El archivo ha cambiado durante la edición.",
                "文件在编辑期间发生了更改。",
                "تغير الملف أثناء تعديله.",
            ],
            Self::CreateTempFile => [
                "Cannot create the private temporary file.",
                "Die private temporäre Datei kann nicht erstellt werden.",
                "No se puede crear el archivo temporal privado.",
                "无法创建私有临时文件。",
                "تعذر إنشاء الملف المؤقت الخاص.",
            ],
            Self::WriteTempFile => [
                "Cannot write the temporary file.",
                "Die temporäre Datei kann nicht geschrieben werden.",
                "No se puede escribir el archivo temporal.",
                "无法写入临时文件。",
                "تعذرت كتابة الملف المؤقت.",
            ],
            Self::SyncTempFile => [
                "Cannot synchronize the temporary file.",
                "Die temporäre Datei kann nicht synchronisiert werden.",
                "No se puede sincronizar el archivo temporal.",
                "无法同步临时文件。",
                "تعذرت مزامنة الملف المؤقت.",
            ],
            Self::ReadTempPermissions => [
                "Cannot read temporary file permissions.",
                "Die Berechtigungen der temporären Datei können nicht gelesen werden.",
                "No se pueden leer los permisos del archivo temporal.",
                "无法读取临时文件权限。",
                "تعذرت قراءة صلاحيات الملف المؤقت.",
            ],
            Self::RestoreFilePermissions => [
                "Cannot restore file permissions.",
                "Die Dateiberechtigungen können nicht wiederhergestellt werden.",
                "No se pueden restaurar los permisos del archivo.",
                "无法恢复文件权限。",
                "تعذرت استعادة صلاحيات الملف.",
            ],
            #[cfg(not(unix))]
            Self::PreserveFilePermissions => [
                "Cannot preserve file permissions.",
                "Die Dateiberechtigungen können nicht beibehalten werden.",
                "No se pueden conservar los permisos del archivo.",
                "无法保留文件权限。",
                "تعذر الحفاظ على صلاحيات الملف.",
            ],
            Self::SyncPermissions => [
                "Cannot synchronize permissions.",
                "Die Berechtigungen können nicht synchronisiert werden.",
                "No se pueden sincronizar los permisos.",
                "无法同步权限。",
                "تعذرت مزامنة الصلاحيات.",
            ],
            Self::ReplaceAtomically => [
                "Cannot replace the file atomically.",
                "Die Datei kann nicht atomar ersetzt werden.",
                "No se puede sustituir el archivo de forma atómica.",
                "无法以原子方式替换文件。",
                "تعذر استبدال الملف بشكل ذري.",
            ],
            Self::FileAppearedDuringCreate => [
                "The file appeared during creation.",
                "Die Datei ist während der Erstellung erschienen.",
                "El archivo ha aparecido durante la creación.",
                "文件在创建过程中出现。",
                "ظهر الملف أثناء الإنشاء.",
            ],
        }
    }

    const fn descriptor(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::InvalidPathParent => (
                "editor.path.parent_missing",
                "Il percorso del file non ha una cartella.",
                "Le chemin du fichier ne contient pas de dossier parent.",
            ),
            Self::InvalidDraftParent => (
                "editor.draft_path.parent_missing",
                "Il percorso della bozza non ha una cartella.",
                "Le chemin du brouillon ne contient pas de dossier parent.",
            ),
            Self::InvalidFileName => (
                "editor.path.invalid_name",
                "Nome file non valido.",
                "Le nom du fichier est invalide.",
            ),
            Self::ResolveParent => (
                "editor.path.parent_unavailable",
                "Impossibile risolvere la cartella del file.",
                "Impossible de résoudre le dossier du fichier.",
            ),
            Self::InvalidUtf8 => (
                "editor.file.invalid_utf8",
                "Il file non contiene testo UTF-8 valido.",
                "Le fichier ne contient pas de texte UTF-8 valide.",
            ),
            Self::SavedDraftRegular => (
                "editor.saved_draft.not_regular",
                "La bozza salvata deve essere un file regolare.",
                "Le brouillon enregistré doit être un fichier ordinaire.",
            ),
            Self::InspectSavedDraft => (
                "editor.saved_draft.inspect_failed",
                "Impossibile controllare la bozza salvata.",
                "Impossible de vérifier le brouillon enregistré.",
            ),
            Self::InvalidSavedDraft => (
                "editor.saved_draft.invalid",
                "La bozza salvata non è valida.",
                "Le brouillon enregistré est invalide.",
            ),
            Self::SavedDraftInvalidUtf8 => (
                "editor.saved_draft.invalid_utf8",
                "La bozza salvata non è testo UTF-8 valido.",
                "Le brouillon enregistré n’est pas un texte UTF-8 valide.",
            ),
            Self::RemoveSavedDraft => (
                "editor.saved_draft.remove_failed",
                "Impossibile rimuovere la bozza salvata.",
                "Impossible de supprimer le brouillon enregistré.",
            ),
            Self::InvalidToml => (
                "editor.draft.invalid_toml",
                "La bozza contiene errori di sintassi TOML.",
                "Le brouillon contient des erreurs de syntaxe TOML.",
            ),
            Self::ChangedSinceOpen => (
                "editor.file.changed_since_open",
                "Il file è cambiato dopo l'apertura; ricaricarlo prima di applicare.",
                "Le fichier a changé depuis son ouverture ; rechargez-le avant de l’appliquer.",
            ),
            Self::ReadActiveFile => (
                "editor.file.read_failed",
                "Impossibile leggere il file attivo.",
                "Impossible de lire le fichier actif.",
            ),
            Self::TargetNotRegular => (
                "editor.file.target_not_regular",
                "Il target deve essere un file regolare.",
                "La cible doit être un fichier ordinaire.",
            ),
            Self::CheckReadActiveFile => (
                "editor.file.inspect_read_failed",
                "Impossibile controllare o leggere il file attivo.",
                "Impossible de vérifier ou de lire le fichier actif.",
            ),
            Self::OpenSavedDraft => (
                "editor.saved_draft.open_failed",
                "Impossibile aprire la bozza salvata.",
                "Impossible d’ouvrir le brouillon enregistré.",
            ),
            Self::PrivateDraftPermissions => (
                "editor.saved_draft.permissions_not_private",
                "La bozza salvata non ha permessi privati.",
                "Les permissions du brouillon enregistré ne sont pas privées.",
            ),
            Self::ReadSavedDraft => (
                "editor.saved_draft.read_failed",
                "Impossibile leggere la bozza salvata.",
                "Impossible de lire le brouillon enregistré.",
            ),
            Self::CreatePrivateDraft => (
                "editor.private_draft.create_failed",
                "Impossibile creare la bozza privata.",
                "Impossible de créer le brouillon privé.",
            ),
            Self::WritePrivateDraft => (
                "editor.private_draft.write_failed",
                "Impossibile scrivere la bozza privata.",
                "Impossible d’écrire le brouillon privé.",
            ),
            Self::SyncPrivateDraft => (
                "editor.private_draft.sync_failed",
                "Impossibile sincronizzare la bozza privata.",
                "Impossible de synchroniser le brouillon privé.",
            ),
            Self::SavePrivateDraft => (
                "editor.private_draft.save_failed",
                "Impossibile salvare la bozza privata.",
                "Impossible d’enregistrer le brouillon privé.",
            ),
            Self::LockNotRegular => (
                "editor.lock.not_regular",
                "Il lock deve essere un file regolare.",
                "Le verrou doit être un fichier ordinaire.",
            ),
            Self::InspectLock => (
                "editor.lock.inspect_failed",
                "Impossibile controllare il lock.",
                "Impossible de vérifier le verrou.",
            ),
            Self::ProtectFile => (
                "editor.lock.protect_failed",
                "Impossibile proteggere il file durante la modifica.",
                "Impossible de protéger le fichier pendant sa modification.",
            ),
            Self::AcquireLock => (
                "editor.lock.acquire_failed",
                "Impossibile acquisire il lock del file.",
                "Impossible d’acquérir le verrou du fichier.",
            ),
            Self::CheckFilePermissions => (
                "editor.file.permissions_check_failed",
                "Impossibile controllare i permessi del file.",
                "Impossible de vérifier les permissions du fichier.",
            ),
            Self::ChangedDuringEdit => (
                "editor.file.changed_during_edit",
                "Il file è cambiato durante la modifica.",
                "Le fichier a changé pendant sa modification.",
            ),
            Self::CreateTempFile => (
                "editor.temp_file.create_failed",
                "Impossibile creare il file temporaneo privato.",
                "Impossible de créer le fichier temporaire privé.",
            ),
            Self::WriteTempFile => (
                "editor.temp_file.write_failed",
                "Impossibile scrivere il file temporaneo.",
                "Impossible d’écrire le fichier temporaire.",
            ),
            Self::SyncTempFile => (
                "editor.temp_file.sync_failed",
                "Impossibile sincronizzare il file temporaneo.",
                "Impossible de synchroniser le fichier temporaire.",
            ),
            Self::ReadTempPermissions => (
                "editor.temp_file.permissions_read_failed",
                "Impossibile leggere i permessi temporanei.",
                "Impossible de lire les permissions du fichier temporaire.",
            ),
            Self::RestoreFilePermissions => (
                "editor.file.permissions_restore_failed",
                "Impossibile ripristinare i permessi del file.",
                "Impossible de rétablir les permissions du fichier.",
            ),
            #[cfg(not(unix))]
            Self::PreserveFilePermissions => (
                "editor.file.permissions_preserve_failed",
                "Impossibile preservare i permessi del file.",
                "Impossible de préserver les permissions du fichier.",
            ),
            Self::SyncPermissions => (
                "editor.file.permissions_sync_failed",
                "Impossibile sincronizzare i permessi.",
                "Impossible de synchroniser les permissions.",
            ),
            Self::ReplaceAtomically => (
                "editor.file.atomic_replace_failed",
                "Impossibile sostituire atomicamente il file.",
                "Impossible de remplacer le fichier de manière atomique.",
            ),
            Self::FileAppearedDuringCreate => (
                "editor.file.appeared_during_create",
                "Il file è comparso durante la creazione.",
                "Le fichier est apparu pendant sa création.",
            ),
        }
    }
}

fn run_editor_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(Component::Core, "editor::run_editor_body", || {
        vec![crate::logging::TraceField::new(
            "body",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

macro_rules! trace_editor_call {
    ($function:literal, $fields:expr, $body:expr, $project:expr) => {{
        let trace = trace_current(Component::Core, $function, || $fields);
        let result = run_editor_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish($project(&result));
        }
        result
    }};
}

fn omitted_field() -> Vec<crate::logging::TraceField> {
    trace_editor_call!(
        "editor::omitted_field",
        Vec::new(),
        vec![crate::logging::TraceField::new(
            "private_context",
            TraceValue::Secret,
        )],
        |_| TraceValue::data("classified")
    )
}

fn state_projection(state: &'static str) -> TraceValue {
    trace_editor_call!(
        "editor::state_projection",
        vec![crate::logging::TraceField::new(
            "state",
            TraceValue::data(state)
        )],
        TraceValue::data(state),
        |result: &TraceValue| result.clone()
    )
}

/// Patient identity kept within the editor session and excluded from Trace.
#[derive(Clone, Eq, PartialEq)]
pub struct PatientIdentity(String);

/// Constructs and traces patient identity without exposing its value.
impl PatientIdentity {
    /// Creates a private patient identity for the editing context.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        trace_editor_call!(
            "editor::PatientIdentity::new",
            vec![crate::logging::TraceField::new(
                "identity",
                TraceValue::Secret
            )],
            Self(value.into()),
            |_| state_projection("created")
        )
    }
}

/// Result of parsing a draft as TOML with a local diagnostic for the editor.
#[derive(Clone, Eq, PartialEq)]
pub struct SyntaxValidation {
    /// Whether the draft is valid TOML.
    pub valid: bool,
    /// One-based error line, when parsing failed.
    pub line: Option<usize>,
    /// One-based error column, when parsing failed.
    pub column: Option<usize>,
    /// Parser diagnostic shown only within the local editing session.
    pub message: Option<String>,
}

/// An isolated TOML editing session tied to one patient and one active file.
///
/// The draft is held in memory until the explicit save or apply operation.
/// Saved drafts are separate files. Patient identity, file path, draft text,
/// and TOML values are not included in Trace records.
pub struct EditorSession {
    patient: Option<PatientIdentity>,
    path: PathBuf,
    baseline_digest: Option<[u8; 32]>,
    draft: String,
}

/// Opens, validates, saves, and applies drafts within one isolated edit session.
impl EditorSession {
    /// Opens an existing TOML file as a separate draft for the given patient.
    pub fn open(
        path: impl Into<PathBuf>,
        patient: Option<PatientIdentity>,
    ) -> Result<Self, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::open",
            omitted_field(),
            {
                let requested_path = path.into();
                let parent = requested_path
                    .parent()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidPathParent))?;
                let file_name = requested_path
                    .file_name()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidFileName))?;
                let canonical_parent = fs::canonicalize(parent)
                    .map_err(|_| editor_error(EditorErrorKind::ResolveParent))?;
                let path = canonical_parent.join(file_name);
                let existing = read_optional_regular_file(&path)?;
                let baseline_digest = existing.as_ref().map(|bytes| digest(bytes));
                let draft = String::from_utf8(existing.unwrap_or_default())
                    .map_err(|_| editor_error(EditorErrorKind::InvalidUtf8))?;
                Ok(Self {
                    patient,
                    path,
                    baseline_digest,
                    draft,
                })
            },
            |result: &Result<Self, OperationError>| state_projection(if result.is_ok() {
                "opened"
            } else {
                "error"
            })
        )
    }

    /// Returns the patient context associated with this session.
    #[must_use]
    pub fn patient(&self) -> Option<&PatientIdentity> {
        trace_editor_call!(
            "editor::EditorSession::patient",
            omitted_field(),
            self.patient.as_ref(),
            |_| TraceValue::Secret
        )
    }

    /// Returns the active file path associated with this session.
    #[must_use]
    pub fn path(&self) -> &Path {
        trace_editor_call!(
            "editor::EditorSession::path",
            omitted_field(),
            self.path.as_path(),
            |_| TraceValue::Secret
        )
    }

    /// Returns the current in-memory draft, including invalid TOML text.
    #[must_use]
    pub fn draft(&self) -> &str {
        trace_editor_call!(
            "editor::EditorSession::draft",
            vec![crate::logging::TraceField::new("draft", TraceValue::Secret,)],
            self.draft.as_str(),
            |_| TraceValue::Secret
        )
    }

    /// Replaces the in-memory draft without touching the active file.
    pub fn set_draft(&mut self, draft: impl Into<String>) {
        let draft = draft.into();
        let length = draft.len();
        trace_editor_call!(
            "editor::EditorSession::set_draft",
            vec![
                crate::logging::TraceField::new("draft", TraceValue::Secret),
                crate::logging::TraceField::new("draft_bytes", TraceValue::data(length as u64)),
            ],
            {
                self.draft = draft;
            },
            |_| state_projection("updated")
        )
    }

    /// Parses the latest draft as TOML and returns only safe location details.
    #[must_use]
    pub fn validate_syntax(&self) -> SyntaxValidation {
        trace_editor_call!(
            "editor::EditorSession::validate_syntax",
            vec![
                crate::logging::TraceField::new("draft", TraceValue::Secret),
                crate::logging::TraceField::new(
                    "draft_bytes",
                    TraceValue::data(self.draft.len() as u64)
                ),
            ],
            {
                match toml::from_str::<toml::Value>(&self.draft) {
                    Ok(_) => SyntaxValidation {
                        valid: true,
                        line: None,
                        column: None,
                        message: None,
                    },
                    Err(error) => SyntaxValidation {
                        valid: false,
                        line: Some(error.span().map_or(1, |span| {
                            self.draft[..span.start.min(self.draft.len())]
                                .bytes()
                                .filter(|byte| *byte == b'\n')
                                .count()
                                + 1
                        })),
                        message: Some(error.to_string()),
                        column: Some(error.span().map_or(1, |span| {
                            let start = span.start.min(self.draft.len());
                            self.draft[..start]
                                .rsplit('\n')
                                .next()
                                .map_or(1, |line| line.chars().count() + 1)
                        })),
                    },
                }
            },
            |validation: &SyntaxValidation| TraceValue::Data(serde_json::json!({
                "valid": validation.valid,
                "line": validation.line,
                "column": validation.column
            }))
        )
    }

    /// Detects whether the active file differs from the version initially read.
    pub fn has_external_modification(&self) -> Result<bool, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::has_external_modification",
            omitted_field(),
            {
                let current = read_optional_regular_file(&self.path)?;
                Ok(current.as_ref().map(|bytes| digest(bytes)) != self.baseline_digest)
            },
            |result: &Result<bool, OperationError>| match result {
                Ok(changed) => TraceValue::Data(serde_json::json!({"changed": changed})),
                Err(_) => state_projection("error"),
            }
        )
    }

    /// Saves the draft separately, scoped to this patient and target.
    ///
    /// On Unix the saved file is created with mode 0600. On other platforms,
    /// ACLs are inherited from the parent directory and are not verified here;
    /// use only in a directory already private to the current user.
    pub fn save_draft(&self) -> Result<(), OperationError> {
        trace_editor_call!(
            "editor::EditorSession::save_draft",
            vec![
                crate::logging::TraceField::new("draft", TraceValue::Secret),
                crate::logging::TraceField::new(
                    "draft_bytes",
                    TraceValue::data(self.draft.len() as u64)
                ),
                crate::logging::TraceField::new("identity", TraceValue::Secret),
            ],
            {
                let parent = self
                    .path
                    .parent()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidPathParent))?;
                let _lock = acquire_lock(parent, &self.path)?;
                write_saved_draft(
                    &self.saved_draft_path()?,
                    self.baseline_digest,
                    self.draft.as_bytes(),
                )
            },
            |result: &Result<(), OperationError>| state_projection(if result.is_ok() {
                "saved"
            } else {
                "error"
            })
        )
    }

    /// Reports whether a regular saved draft exists for this patient and file.
    ///
    /// # Errors
    ///
    /// Returns an error if the draft path cannot be inspected or is not a
    /// regular file. Its contents and permissions are checked when restored.
    pub fn has_saved_draft(&self) -> Result<bool, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::has_saved_draft",
            omitted_field(),
            {
                match fs::symlink_metadata(self.saved_draft_path()?) {
                    Ok(metadata) if metadata.file_type().is_file() => Ok(true),
                    Ok(_) => Err(editor_error(EditorErrorKind::SavedDraftRegular)),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
                    Err(_) => Err(editor_error(EditorErrorKind::InspectSavedDraft)),
                }
            },
            |result: &Result<bool, OperationError>| match result {
                Ok(exists) => TraceValue::data(*exists),
                Err(_) => state_projection("error"),
            }
        )
    }

    /// Restores this patient and target's draft, including stale drafts.
    ///
    /// A restored stale draft keeps its original baseline, so external changes
    /// remain detectable and prevent application.
    pub fn restore_saved_draft(&mut self) -> Result<bool, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::restore_saved_draft",
            omitted_field(),
            {
                let path = self.saved_draft_path()?;
                let Some(bytes) = read_private_draft(&path)? else {
                    return Ok(false);
                };
                const HEADER: &[u8] = b"SKDRAFT1";
                if bytes.len() < HEADER.len() + 1 + 32 || &bytes[..HEADER.len()] != HEADER {
                    return Err(editor_error(EditorErrorKind::InvalidSavedDraft));
                }
                let has_baseline = bytes[HEADER.len()] == 1;
                let digest_start = HEADER.len() + 1;
                let saved_digest: [u8; 32] = bytes[digest_start..digest_start + 32]
                    .try_into()
                    .map_err(|_| editor_error(EditorErrorKind::InvalidSavedDraft))?;
                if bytes[HEADER.len()] > 1 {
                    return Err(editor_error(EditorErrorKind::InvalidSavedDraft));
                }
                let saved_baseline = has_baseline.then_some(saved_digest);
                let draft = String::from_utf8(bytes[digest_start + 32..].to_vec())
                    .map_err(|_| editor_error(EditorErrorKind::SavedDraftInvalidUtf8))?;
                self.baseline_digest = saved_baseline;
                self.draft = draft;
                Ok(true)
            },
            |result: &Result<bool, OperationError>| match result {
                Ok(restored) => TraceValue::Data(serde_json::json!({"restored": restored})),
                Err(_) => state_projection("error"),
            }
        )
    }

    /// Explicitly discards this patient and target's saved draft, if present.
    pub fn discard_saved_draft(&self) -> Result<bool, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::discard_saved_draft",
            omitted_field(),
            {
                let parent = self
                    .path
                    .parent()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidPathParent))?;
                let _lock = acquire_lock(parent, &self.path)?;
                match fs::remove_file(self.saved_draft_path()?) {
                    Ok(()) => Ok(true),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
                    Err(_) => Err(editor_error(EditorErrorKind::RemoveSavedDraft)),
                }
            },
            |result: &Result<bool, OperationError>| match result {
                Ok(discarded) => TraceValue::Data(serde_json::json!({"discarded": discarded})),
                Err(_) => state_projection("error"),
            }
        )
    }

    fn saved_draft_path(&self) -> Result<PathBuf, OperationError> {
        trace_editor_call!(
            "editor::EditorSession::saved_draft_path",
            omitted_field(),
            {
                let mut identity = Sha256::new();
                identity.update(self.path.as_os_str().to_string_lossy().as_bytes());
                identity.update([0]);
                if let Some(patient) = &self.patient {
                    identity.update(patient.0.as_bytes());
                }
                let key = identity.finalize();
                let short_key = key[..16]
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                let parent = self
                    .path
                    .parent()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidPathParent))?;
                Ok(parent.join(format!(".sanikey-draft-{short_key}")))
            },
            |result: &Result<PathBuf, OperationError>| state_projection(if result.is_ok() {
                "resolved"
            } else {
                "error"
            })
        )
    }

    /// Validates syntax and semantics, then atomically applies the draft.
    ///
    /// The callback receives parsed TOML and may reject it with a user-facing
    /// message. The active file is rechecked while holding the cooperating
    /// editor lock and immediately before replacement. The lock is advisory:
    /// a non-cooperating writer can still race the final check. Unix mode bits
    /// are preserved; Windows ACL and replacement behavior are not qualified.
    pub fn apply(
        &mut self,
        semantic_validator: impl FnOnce(&toml::Value) -> Result<(), String>,
    ) -> Result<(), OperationError> {
        self.apply_with_operation_error(|parsed| {
            semantic_validator(parsed).map_err(|message| editor_validation_error(&message))
        })
    }

    /// Validates and applies a draft while preserving structured validation errors.
    pub fn apply_with_operation_error(
        &mut self,
        semantic_validator: impl FnOnce(&toml::Value) -> Result<(), OperationError>,
    ) -> Result<(), OperationError> {
        trace_editor_call!(
            "editor::EditorSession::apply",
            vec![
                crate::logging::TraceField::new("draft", TraceValue::Secret),
                crate::logging::TraceField::new(
                    "draft_bytes",
                    TraceValue::data(self.draft.len() as u64)
                ),
            ],
            {
                let parsed = toml::from_str::<toml::Value>(&self.draft)
                    .map_err(|_| editor_error(EditorErrorKind::InvalidToml))?;
                let parent = self
                    .path
                    .parent()
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidPathParent))?;
                let _lock = acquire_lock(parent, &self.path)?;
                let current = read_optional_regular_file(&self.path)?;
                if current.as_ref().map(|bytes| digest(bytes)) != self.baseline_digest {
                    return Err(editor_error(EditorErrorKind::ChangedSinceOpen));
                }
                semantic_validator(&parsed)?;
                write_atomically(
                    parent,
                    &self.path,
                    self.draft.as_bytes(),
                    current.as_deref(),
                )?;
                self.baseline_digest = Some(digest(self.draft.as_bytes()));
                Ok(())
            },
            |result: &Result<(), OperationError>| state_projection(if result.is_ok() {
                "applied"
            } else {
                "rejected"
            })
        )
    }
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    trace_editor_call!(
        "editor::digest",
        vec![crate::logging::TraceField::new("bytes", TraceValue::Secret)],
        Sha256::digest(bytes).into(),
        |_| TraceValue::Secret
    )
}

fn editor_error(kind: EditorErrorKind) -> OperationError {
    trace_editor_call!(
        "editor::editor_error",
        vec![crate::logging::TraceField::new(
            "descriptor",
            TraceValue::data(kind.descriptor().0)
        ),],
        {
            let (id, italian, french) = kind.descriptor();
            let [english, german, spanish, chinese, arabic] = kind.translations();
            let localized = LocalizedMessage::new(OperationMessageId::new(id))
                .with_template(OperationLocale::ITALIAN, italian)
                .with_template(OperationLocale::FRENCH, french)
                .with_template(OperationLocale::ENGLISH, english)
                .with_template(OperationLocale::GERMAN, german)
                .with_template(OperationLocale::SPANISH, spanish)
                .with_template(OperationLocale::CHINESE, chinese)
                .with_template(OperationLocale::ARABIC, arabic);
            OperationError::new_with_trace_projection(
                ErrorCode::Configuration,
                italian,
                TraceValue::Secret,
            )
            .with_localized_message(localized)
        },
        |_| state_projection("error")
    )
}

fn editor_validation_error(message: &str) -> OperationError {
    trace_editor_call!(
        "editor::editor_validation_error",
        vec![crate::logging::TraceField::new(
            "message",
            TraceValue::Secret
        )],
        OperationError::new_with_trace_projection(
            ErrorCode::Configuration,
            message,
            TraceValue::Secret,
        ),
        |_| state_projection("error")
    )
}

fn read_optional_regular_file(path: &Path) -> Result<Option<Vec<u8>>, OperationError> {
    trace_editor_call!(
        "editor::read_optional_regular_file",
        vec![crate::logging::TraceField::new("path", TraceValue::Secret),],
        {
            let mut options = OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
            }
            match options.open(path) {
                Ok(mut file) if file.metadata().is_ok_and(|metadata| metadata.is_file()) => {
                    let mut bytes = Vec::new();
                    std::io::Read::read_to_end(&mut file, &mut bytes)
                        .map(|_| Some(bytes))
                        .map_err(|_| editor_error(EditorErrorKind::ReadActiveFile))
                }
                Ok(_) => Err(editor_error(EditorErrorKind::TargetNotRegular)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(_) => Err(editor_error(EditorErrorKind::CheckReadActiveFile)),
            }
        },
        |result: &Result<Option<Vec<u8>>, OperationError>| state_projection(match result {
            Ok(Some(_)) => "present",
            Ok(None) => "absent",
            Err(_) => "error",
        })
    )
}

fn read_private_draft(path: &Path) -> Result<Option<Vec<u8>>, OperationError> {
    trace_editor_call!(
        "editor::read_private_draft",
        vec![crate::logging::TraceField::new("path", TraceValue::Secret)],
        {
            let mut options = OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
            }
            let mut file = match options.open(path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(_) => return Err(editor_error(EditorErrorKind::OpenSavedDraft)),
            };
            let metadata = file
                .metadata()
                .map_err(|_| editor_error(EditorErrorKind::InspectSavedDraft))?;
            if !metadata.is_file() {
                return Err(editor_error(EditorErrorKind::SavedDraftRegular));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if metadata.permissions().mode() & 0o077 != 0 {
                    return Err(editor_error(EditorErrorKind::PrivateDraftPermissions));
                }
            }
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut bytes)
                .map(|_| Some(bytes))
                .map_err(|_| editor_error(EditorErrorKind::ReadSavedDraft))
        },
        |result: &Result<Option<Vec<u8>>, OperationError>| state_projection(match result {
            Ok(Some(_)) => "loaded",
            Ok(None) => "absent",
            Err(_) => "error",
        })
    )
}

fn write_saved_draft(
    path: &Path,
    baseline_digest: Option<[u8; 32]>,
    draft: &[u8],
) -> Result<(), OperationError> {
    trace_editor_call!(
        "editor::write_saved_draft",
        vec![
            crate::logging::TraceField::new("path", TraceValue::Secret),
            crate::logging::TraceField::new("draft", TraceValue::Secret),
            crate::logging::TraceField::new("draft_bytes", TraceValue::data(draft.len() as u64)),
        ],
        {
            let parent = path
                .parent()
                .ok_or_else(|| editor_error(EditorErrorKind::InvalidDraftParent))?;
            let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
            let temporary = parent.join(format!(
                ".sanikey-draft-{}-{sequence}.tmp",
                std::process::id()
            ));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(&temporary)
                .map_err(|_| editor_error(EditorErrorKind::CreatePrivateDraft))?;
            let result = (|| {
                file.write_all(b"SKDRAFT1")
                    .map_err(|_| editor_error(EditorErrorKind::WritePrivateDraft))?;
                file.write_all(&[u8::from(baseline_digest.is_some())])
                    .map_err(|_| editor_error(EditorErrorKind::WritePrivateDraft))?;
                file.write_all(&baseline_digest.unwrap_or([0; 32]))
                    .map_err(|_| editor_error(EditorErrorKind::WritePrivateDraft))?;
                file.write_all(draft)
                    .map_err(|_| editor_error(EditorErrorKind::WritePrivateDraft))?;
                file.sync_all()
                    .map_err(|_| editor_error(EditorErrorKind::SyncPrivateDraft))?;
                drop(file);
                fs::rename(&temporary, path)
                    .map_err(|_| editor_error(EditorErrorKind::SavePrivateDraft))?;
                #[cfg(unix)]
                if let Ok(directory) = File::open(parent) {
                    let _ = directory.sync_all();
                }
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }
            result
        },
        |result: &Result<(), OperationError>| state_projection(if result.is_ok() {
            "saved"
        } else {
            "error"
        })
    )
}

fn acquire_lock(directory: &Path, target: &Path) -> Result<File, OperationError> {
    trace_editor_call!(
        "editor::acquire_lock",
        omitted_field(),
        {
            let name = if target.file_name().and_then(|name| name.to_str())
                == Some("medication_leaflets.toml")
            {
                ".medication_leaflets.lock".to_owned()
            } else {
                let file_name = target
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| editor_error(EditorErrorKind::InvalidFileName))?;
                format!(".{file_name}.sanikey-editor.lock")
            };
            let lock_path = directory.join(name);
            match fs::symlink_metadata(&lock_path) {
                Ok(metadata) if metadata.file_type().is_file() => {}
                Ok(_) => return Err(editor_error(EditorErrorKind::LockNotRegular)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(editor_error(EditorErrorKind::InspectLock)),
            }
            let mut options = OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
                options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
            }
            let lock = options
                .open(&lock_path)
                .map_err(|_| editor_error(EditorErrorKind::ProtectFile))?;
            lock.lock()
                .map_err(|_| editor_error(EditorErrorKind::AcquireLock))?;
            Ok(lock)
        },
        |result: &Result<File, OperationError>| state_projection(if result.is_ok() {
            "locked"
        } else {
            "error"
        })
    )
}

fn write_atomically(
    directory: &Path,
    target: &Path,
    contents: &[u8],
    previous_contents: Option<&[u8]>,
) -> Result<(), OperationError> {
    trace_editor_call!(
        "editor::write_atomically",
        vec![
            crate::logging::TraceField::new("target", TraceValue::Secret),
            crate::logging::TraceField::new("contents", TraceValue::Secret),
        ],
        {
            let previous_metadata = match fs::symlink_metadata(target) {
                Ok(metadata) if metadata.file_type().is_file() => Some(metadata),
                Ok(_) => return Err(editor_error(EditorErrorKind::TargetNotRegular)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(_) => return Err(editor_error(EditorErrorKind::CheckFilePermissions)),
            };
            if previous_metadata.is_some() != previous_contents.is_some() {
                return Err(editor_error(EditorErrorKind::ChangedDuringEdit));
            }
            let previous_permissions = previous_metadata
                .as_ref()
                .map(|metadata| metadata.permissions());
            #[cfg(unix)]
            let previous_mode = {
                use std::os::unix::fs::PermissionsExt;
                previous_permissions
                    .as_ref()
                    .map_or(0o600, |permissions| permissions.mode() & 0o777)
            };
            let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
            let temp_path = directory.join(format!(
                ".sanikey-editor-{}-{sequence}.tmp",
                std::process::id()
            ));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut temp = options
                .open(&temp_path)
                .map_err(|_| editor_error(EditorErrorKind::CreateTempFile))?;
            let result = (|| {
                temp.write_all(contents)
                    .map_err(|_| editor_error(EditorErrorKind::WriteTempFile))?;
                temp.sync_all()
                    .map_err(|_| editor_error(EditorErrorKind::SyncTempFile))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut permissions = temp
                        .metadata()
                        .map_err(|_| editor_error(EditorErrorKind::ReadTempPermissions))?
                        .permissions();
                    permissions.set_mode(previous_mode);
                    temp.set_permissions(permissions)
                        .map_err(|_| editor_error(EditorErrorKind::RestoreFilePermissions))?;
                }
                #[cfg(not(unix))]
                if let Some(permissions) = previous_permissions {
                    temp.set_permissions(permissions)
                        .map_err(|_| editor_error(EditorErrorKind::PreserveFilePermissions))?;
                }
                temp.sync_all()
                    .map_err(|_| editor_error(EditorErrorKind::SyncPermissions))?;
                drop(temp);
                let latest = read_optional_regular_file(target)?;
                if latest.as_deref() != previous_contents {
                    return Err(editor_error(EditorErrorKind::ChangedDuringEdit));
                }
                if previous_contents.is_some() {
                    fs::rename(&temp_path, target)
                        .map_err(|_| editor_error(EditorErrorKind::ReplaceAtomically))?;
                } else {
                    fs::hard_link(&temp_path, target)
                        .map_err(|_| editor_error(EditorErrorKind::FileAppearedDuringCreate))?;
                    let _ = fs::remove_file(&temp_path);
                }
                #[cfg(unix)]
                if let Ok(directory) = File::open(directory) {
                    let _ = directory.sync_all();
                }
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temp_path);
            }
            result
        },
        |result: &Result<(), OperationError>| state_projection(if result.is_ok() {
            "written"
        } else {
            "error"
        })
    )
}

#[cfg(test)]
mod tests {
    use super::{EditorSession, PatientIdentity};
    use crate::operation::{OperationLocale, OperationMessageId};
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn editor_errors_have_specific_translations_in_every_supported_language() {
        use super::{EditorErrorKind, editor_error};
        let kinds = [
            EditorErrorKind::InvalidPathParent,
            EditorErrorKind::InvalidDraftParent,
            EditorErrorKind::InvalidFileName,
            EditorErrorKind::ResolveParent,
            EditorErrorKind::InvalidUtf8,
            EditorErrorKind::SavedDraftRegular,
            EditorErrorKind::InspectSavedDraft,
            EditorErrorKind::InvalidSavedDraft,
            EditorErrorKind::SavedDraftInvalidUtf8,
            EditorErrorKind::RemoveSavedDraft,
            EditorErrorKind::InvalidToml,
            EditorErrorKind::ChangedSinceOpen,
            EditorErrorKind::ReadActiveFile,
            EditorErrorKind::TargetNotRegular,
            EditorErrorKind::CheckReadActiveFile,
            EditorErrorKind::OpenSavedDraft,
            EditorErrorKind::PrivateDraftPermissions,
            EditorErrorKind::ReadSavedDraft,
            EditorErrorKind::CreatePrivateDraft,
            EditorErrorKind::WritePrivateDraft,
            EditorErrorKind::SyncPrivateDraft,
            EditorErrorKind::SavePrivateDraft,
            EditorErrorKind::LockNotRegular,
            EditorErrorKind::InspectLock,
            EditorErrorKind::ProtectFile,
            EditorErrorKind::AcquireLock,
            EditorErrorKind::CheckFilePermissions,
            EditorErrorKind::ChangedDuringEdit,
            EditorErrorKind::CreateTempFile,
            EditorErrorKind::WriteTempFile,
            EditorErrorKind::SyncTempFile,
            EditorErrorKind::ReadTempPermissions,
            EditorErrorKind::RestoreFilePermissions,
            #[cfg(not(unix))]
            EditorErrorKind::PreserveFilePermissions,
            EditorErrorKind::SyncPermissions,
            EditorErrorKind::ReplaceAtomically,
            EditorErrorKind::FileAppearedDuringCreate,
        ];
        for kind in kinds {
            let error = editor_error(kind);
            for locale in [
                OperationLocale::ENGLISH,
                OperationLocale::GERMAN,
                OperationLocale::SPANISH,
                OperationLocale::CHINESE,
                OperationLocale::ARABIC,
            ] {
                let text = error
                    .localized_message(locale)
                    .expect("translated editor error");
                assert_ne!(text, error.message());
                assert!(!text.contains('{'));
            }
        }
        assert_eq!(
            editor_error(EditorErrorKind::InvalidUtf8)
                .localized_message(OperationLocale::ENGLISH)
                .as_deref(),
            Some("The file does not contain valid UTF-8 text.")
        );
    }

    #[test]
    fn open_error_keeps_legacy_message_and_localized_descriptor() {
        let (directory, path) = temp_file("");
        fs::write(&path, [0xff]).unwrap();

        let error = match EditorSession::open(&path, None) {
            Ok(_) => panic!("expected invalid UTF-8 to fail"),
            Err(error) => error,
        };
        assert_eq!(error.message(), "Il file non contiene testo UTF-8 valido.");
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some("editor.file.invalid_utf8")
        );
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some("Il file non contiene testo UTF-8 valido.")
        );
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("Le fichier ne contient pas de texte UTF-8 valide.")
        );
        assert_eq!(
            error.trace_message_projection().to_json()["kind"],
            "secret_omitted"
        );

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn corrupt_saved_draft_keeps_the_open_session_unchanged() {
        let (directory, path) = temp_file("value = 1\n");
        let mut session = EditorSession::open(&path, None).unwrap();
        let mut corrupt = b"SKDRAFT1\x01".to_vec();
        corrupt.extend_from_slice(&[42; 32]);
        corrupt.push(0xff);
        fs::write(session.saved_draft_path().unwrap(), corrupt).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                session.saved_draft_path().unwrap(),
                fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
        assert!(session.restore_saved_draft().is_err());
        assert_eq!(session.draft(), "value = 1\n");
        assert!(!session.has_external_modification().unwrap());
        fs::remove_dir_all(directory).unwrap();
    }

    fn temp_file(contents: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-editor-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("settings.toml");
        fs::write(&path, contents).unwrap();
        (directory, path)
    }

    #[test]
    fn invalid_draft_stays_separate_from_active_file() {
        let (directory, path) = temp_file("name = \"safe\"\n");
        let mut session =
            EditorSession::open(&path, Some(PatientIdentity::new("synthetic-1"))).unwrap();
        session.set_draft("name = [\n");

        assert!(!session.validate_syntax().valid);
        assert!(session.apply(|_| Ok(())).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "name = \"safe\"\n");
        assert_eq!(session.draft(), "name = [\n");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn semantic_rejection_and_external_change_prevent_apply() {
        let (directory, path) = temp_file("enabled = true\n");
        let mut session = EditorSession::open(&path, None).unwrap();
        session.set_draft("enabled = false\n");
        assert!(
            session
                .apply(|_| Err("synthetic rejection".into()))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "enabled = true\n");

        fs::write(&path, "enabled = true\n# external\n").unwrap();
        assert!(session.has_external_modification().unwrap());
        assert!(session.apply(|_| Ok(())).is_err());
        assert!(fs::read_to_string(&path).unwrap().ends_with("# external\n"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn saved_invalid_draft_is_private_and_scoped_to_patient() {
        let (directory, path) = temp_file("value = 1\n");
        let patient = Some(PatientIdentity::new("synthetic-patient-a"));
        let mut session = EditorSession::open(&path, patient.clone()).unwrap();
        assert!(!session.has_saved_draft().unwrap());
        session.set_draft("value = [\n");
        session.save_draft().unwrap();
        assert!(session.has_saved_draft().unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "value = 1\n");

        let mut same_patient = EditorSession::open(&path, patient).unwrap();
        assert!(same_patient.has_saved_draft().unwrap());
        assert!(same_patient.restore_saved_draft().unwrap());
        assert_eq!(same_patient.draft(), "value = [\n");
        let draft_file = fs::read_dir(&directory)
            .unwrap()
            .map(Result::unwrap)
            .map(|entry| entry.path())
            .find(|candidate| {
                candidate
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(".sanikey-draft-"))
            })
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(draft_file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert!(
            !EditorSession::open(&path, Some(PatientIdentity::new("synthetic-patient-b")))
                .unwrap()
                .restore_saved_draft()
                .unwrap()
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stale_saved_draft_restores_but_keeps_apply_conflict() {
        let (directory, path) = temp_file("value = 1\n");
        let patient = Some(PatientIdentity::new("synthetic-stale-patient"));
        let mut original = EditorSession::open(&path, patient.clone()).unwrap();
        original.set_draft("value = [\n");
        original.save_draft().unwrap();
        fs::write(&path, "value = 2\n").unwrap();

        let mut recovered = EditorSession::open(&path, patient).unwrap();
        assert!(recovered.restore_saved_draft().unwrap());
        assert_eq!(recovered.draft(), "value = [\n");
        assert!(recovered.has_external_modification().unwrap());
        assert!(recovered.apply(|_| Ok(())).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "value = 2\n");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn absent_target_can_be_created_without_overwriting_a_racing_file() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-editor-create-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("optional.toml");
        let mut session = EditorSession::open(&path, None).unwrap();
        session.set_draft("enabled = true\n");
        assert!(!session.has_external_modification().unwrap());
        session.apply(|_| Ok(())).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "enabled = true\n");
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn open_rejects_a_symlink_target() {
        use std::os::unix::fs::symlink;

        let (directory, path) = temp_file("value = 1\n");
        let link = directory.join("linked.toml");
        symlink(&path, &link).unwrap();
        assert!(EditorSession::open(&link, None).is_err());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn trace_records_editor_spans_without_patient_path_or_draft_text() {
        use crate::logging::{Component, Level, Session};
        use serde_json::Value;

        let (directory, path) = temp_file("value = 1\n");
        let trace_directory = directory.join("trace");
        let (session, trace_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Core,
            Level::Trace,
        )
        .unwrap();
        session.scoped(|| {
            let patient = Some(PatientIdentity::new("patient-private-synthetic"));
            let mut editor = EditorSession::open(&path, patient.clone()).unwrap();
            editor.set_draft("value = \"draft-private-synthetic\"\n");
            assert!(editor.validate_syntax().valid);
            editor.save_draft().unwrap();
            assert!(
                editor
                    .apply(|_| Err("semantic-private-detail".to_owned()))
                    .is_err()
            );
            let mut recovered = EditorSession::open(&path, patient).unwrap();
            assert!(recovered.restore_saved_draft().unwrap());
        });
        drop(session);

        let trace = fs::read_to_string(&trace_path).unwrap();
        assert!(!trace.contains("patient-private-synthetic"));
        assert!(!trace.contains("draft-private-synthetic"));
        assert!(!trace.contains("semantic-private-detail"));
        assert!(!trace.contains("settings.toml"));
        let records = trace
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        for function in [
            "editor::EditorSession::open",
            "editor::EditorSession::set_draft",
            "editor::EditorSession::validate_syntax",
            "editor::EditorSession::save_draft",
            "editor::EditorSession::apply",
            "editor::EditorSession::restore_saved_draft",
        ] {
            assert!(records.iter().any(|record| {
                record["function"] == function && record["type"] == "function_enter"
            }));
            assert!(records.iter().any(|record| {
                record["function"] == function && record["type"] == "function_exit"
            }));
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn apply_preserves_file_permissions_and_writes_valid_toml() {
        use std::os::unix::fs::PermissionsExt;

        let (directory, path) = temp_file("value = 1\n");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let mut session = EditorSession::open(&path, None).unwrap();
        session.set_draft("value = 2\n");
        session
            .apply(|value| {
                if value["value"].as_integer() == Some(2) {
                    Ok(())
                } else {
                    Err("unexpected synthetic value".into())
                }
            })
            .unwrap();

        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(
            toml::from_str::<toml::Value>(&written).unwrap()["value"].as_integer(),
            Some(2)
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        fs::remove_dir_all(directory).unwrap();
    }
}
