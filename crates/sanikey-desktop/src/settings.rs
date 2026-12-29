//! Impostazioni desktop persistenti per il solo utente corrente.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use sanikey_core::logging::{Component, TraceValue, trace_current};
use sanikey_core::operation::{LocalizedMessage, OperationLocale, OperationMessageId};
use toml_edit::{DocumentMut, Item, Table, value};

const APP_DIRECTORY: &str = "sanikey";
const SETTINGS_FILE: &str = "settings.toml";

#[derive(Debug)]
/// Dettaglio delle impostazioni nelle lingue supportate dalla GUI.
struct SettingsError {
    italian: String,
    french: String,
}

/// Preserva il testo italiano per i chiamanti che usano `Display`.
impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.italian)
    }
}

/// Consente di distinguere gli errori interni dai dettagli esterni.
impl std::error::Error for SettingsError {}

fn settings_error(
    kind: io::ErrorKind,
    italian: impl Into<String>,
    french: impl Into<String>,
) -> io::Error {
    io::Error::new(
        kind,
        SettingsError {
            italian: italian.into(),
            french: french.into(),
        },
    )
}

/// Traduce gli errori delle preferenze e conserva opachi i dettagli esterni.
pub(crate) fn localized_error(
    error: &io::Error,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
) -> LocalizedMessage {
    let (detail_it, detail_fr) = match error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<SettingsError>())
    {
        Some(detail) => (detail.italian.clone(), detail.french.clone()),
        None => {
            let detail = error.to_string();
            (detail.clone(), detail)
        }
    };
    let message = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let message = [
        (Language::Arabic, OperationLocale::ARABIC),
        (Language::English, OperationLocale::ENGLISH),
        (Language::German, OperationLocale::GERMAN),
        (Language::Spanish, OperationLocale::SPANISH),
        (Language::Chinese, OperationLocale::CHINESE),
    ]
    .into_iter()
    .fold(message, |message, (language, locale)| {
        super::main_i18n::operation_template(language, italian)
            .map_or(message.clone(), |template| {
                message.with_template(locale, template)
            })
    });
    message
        .with_argument("detail_it", detail_it)
        .with_argument("detail_fr", detail_fr)
}

/// Faccia di un font installato; una raccolta può avere più indici nello stesso file.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct InstalledFontFace {
    pub family: String,
    pub path: PathBuf,
    pub index: u32,
}

/// Font installati indicizzati da fontconfig o nelle directory di sistema.
pub fn installed_fonts() -> &'static [InstalledFontFace] {
    static FONTS: std::sync::OnceLock<Vec<InstalledFontFace>> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| {
        let output = Command::new("fc-list")
            .args(["--format", "%{family[0]}\t%{file}\t%{index}\n"])
            .output();
        let mut fonts = output
            .ok()
            .filter(|output| output.status.success())
            .map_or_else(Vec::new, |output| parse_font_list(&output.stdout));
        if fonts.is_empty() {
            fonts = fallback_font_faces(&system_font_directories());
        }
        fonts.sort();
        fonts.dedup();
        fonts
    })
}

fn parse_font_list(bytes: &[u8]) -> Vec<InstalledFontFace> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| {
            let mut columns = line.splitn(3, '\t');
            let family = columns.next()?;
            let path = PathBuf::from(columns.next()?);
            let index = columns.next()?.parse::<u32>().ok()?;
            (!family.is_empty() && supported_font_path(&path)).then(|| InstalledFontFace {
                family: family.to_owned(),
                path,
                index,
            })
        })
        .collect()
}

fn system_font_directories() -> Vec<PathBuf> {
    let mut directories = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from("/System/Library/Fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        directories.push(PathBuf::from(&home).join(".local/share/fonts"));
        directories.push(PathBuf::from(home).join("Library/Fonts"));
    }
    if let Some(windows) = std::env::var_os("WINDIR") {
        directories.push(PathBuf::from(windows).join("Fonts"));
    }
    directories
}

fn fallback_font_faces(directories: &[PathBuf]) -> Vec<InstalledFontFace> {
    fn visit(directory: &Path, depth: usize, fonts: &mut Vec<InstalledFontFace>) {
        if depth == 0 {
            return;
        }
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                visit(&path, depth - 1, fonts);
            } else if kind.is_file()
                && supported_font_path(&path)
                && let Some(name) = path.file_stem().and_then(|name| name.to_str())
            {
                fonts.push(InstalledFontFace {
                    family: name.to_owned(),
                    path,
                    index: 0,
                });
            }
        }
    }

    let mut fonts = Vec::new();
    for directory in directories {
        visit(directory, 8, &mut fonts);
    }
    fonts.sort();
    fonts.dedup();
    fonts
}

fn supported_font_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
}

/// Verifica header SFNT e indice raccolta prima di consegnare i byte a egui.
pub fn validate_font_face(bytes: &[u8], index: u32) -> io::Result<()> {
    fn valid_sfnt_signature(bytes: &[u8]) -> bool {
        bytes == b"\x00\x01\x00\x00" || bytes == b"OTTO" || bytes == b"true" || bytes == b"typ1"
    }
    fn validate_sfnt_tables(bytes: &[u8], offset: usize) -> io::Result<()> {
        let invalid = || {
            settings_error(
                io::ErrorKind::InvalidData,
                "dati font o indice non validi",
                "données de police ou indice invalides",
            )
        };
        let signature_end = offset.checked_add(4).ok_or_else(invalid)?;
        if !valid_sfnt_signature(bytes.get(offset..signature_end).ok_or_else(invalid)?) {
            return Err(invalid());
        }
        let count_range = offset.checked_add(4).ok_or_else(invalid)?
            ..offset.checked_add(6).ok_or_else(invalid)?;
        let table_count = usize::from(u16::from_be_bytes(
            bytes
                .get(count_range)
                .ok_or_else(invalid)?
                .try_into()
                .map_err(|_| invalid())?,
        ));
        if table_count == 0 {
            return Err(invalid());
        }
        let directory_start = offset.checked_add(12).ok_or_else(invalid)?;
        let directory_end = directory_start
            .checked_add(table_count.checked_mul(16).ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        if directory_end > bytes.len() {
            return Err(invalid());
        }
        for record in bytes[directory_start..directory_end].as_chunks::<16>().0 {
            let table_offset = usize::try_from(u32::from_be_bytes(
                record[8..12].try_into().map_err(|_| invalid())?,
            ))
            .map_err(|_| invalid())?;
            let table_length = usize::try_from(u32::from_be_bytes(
                record[12..16].try_into().map_err(|_| invalid())?,
            ))
            .map_err(|_| invalid())?;
            if table_offset
                .checked_add(table_length)
                .is_none_or(|end| end > bytes.len())
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
    let invalid = || {
        settings_error(
            io::ErrorKind::InvalidData,
            "dati font o indice non validi",
            "données de police ou indice invalides",
        )
    };
    let Some(signature) = bytes.get(..4) else {
        return Err(invalid());
    };
    if signature == b"ttcf" {
        let version = bytes.get(4..8).ok_or_else(invalid)?;
        if version != b"\x00\x01\x00\x00" && version != b"\x00\x02\x00\x00" {
            return Err(invalid());
        }
        let count = u32::from_be_bytes(
            bytes
                .get(8..12)
                .ok_or_else(invalid)?
                .try_into()
                .map_err(|_| invalid())?,
        );
        if index >= count {
            return Err(invalid());
        }
        let offsets_end = 12_usize
            .checked_add(
                usize::try_from(count)
                    .map_err(|_| invalid())?
                    .checked_mul(4)
                    .ok_or_else(invalid)?,
            )
            .ok_or_else(invalid)?;
        if offsets_end > bytes.len() {
            return Err(invalid());
        }
        let offset_position = 12_usize
            .checked_add(
                usize::try_from(index)
                    .map_err(|_| invalid())?
                    .checked_mul(4)
                    .ok_or_else(invalid)?,
            )
            .ok_or_else(invalid)?;
        let face_header_end = offset_position.checked_add(4).ok_or_else(invalid)?;
        let offset = u32::from_be_bytes(
            bytes
                .get(offset_position..face_header_end)
                .ok_or_else(invalid)?
                .try_into()
                .map_err(|_| invalid())?,
        );
        let offset = usize::try_from(offset).map_err(|_| invalid())?;
        validate_sfnt_tables(bytes, offset)
    } else if index == 0 && valid_sfnt_signature(signature) {
        validate_sfnt_tables(bytes, 0)
    } else {
        Err(invalid())
    }
}

/// Elenca programmi eseguibili nelle directory di sistema convenzionali.
/// I percorsi completi distinguono programmi omonimi installati in directory diverse.
#[cfg(unix)]
/// Restituisce gli eseguibili disponibili nei percorsi canonici Unix.
pub fn installed_programs() -> &'static [PathBuf] {
    use std::os::unix::fs::PermissionsExt;

    static PROGRAMS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let mut programs = Vec::new();
        for directory in ["/usr/local/bin", "/usr/bin", "/bin"] {
            let Ok(entries) = fs::read_dir(directory) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if fs::metadata(&path).is_ok_and(|metadata| {
                    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
                }) {
                    programs.push(path);
                }
            }
        }
        programs.sort();
        programs.dedup();
        programs
    })
}

#[cfg(windows)]
/// Restituisce gli eseguibili `.exe` individuati nella directory `System32`.
pub fn installed_programs() -> &'static [PathBuf] {
    static PROGRAMS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let Some(root) = std::env::var_os("SystemRoot") else {
            return Vec::new();
        };
        let directory = PathBuf::from(root).join("System32");
        let Ok(entries) = fs::read_dir(directory) else {
            return Vec::new();
        };
        let mut programs = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
            })
            .collect::<Vec<_>>();
        programs.sort();
        programs.dedup();
        programs
    })
}

#[cfg(not(any(unix, windows)))]
/// Restituisce una lista vuota sulle piattaforme senza scansione supportata.
pub fn installed_programs() -> &'static [PathBuf] {
    &[]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditorMode {
    Guided,
    AdvancedToml,
    External,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Language {
    #[default]
    Italian,
    Arabic,
    French,
    English,
    German,
    Spanish,
    Chinese,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    pub language: Language,
    pub background_color: String,
    pub field_background_color: String,
    pub font_path: Option<PathBuf>,
    pub font_index: u32,
    pub text_color: String,
    pub accent_color: String,
    pub ui_font_size: u8,
    pub editor_font_size: u8,
    pub editor_mode: EditorMode,
    /// Programma da avviare direttamente, senza passare da una shell.
    pub external_editor: Option<PathBuf>,
    source: Option<Vec<u8>>,
}

impl Default for Settings {
    fn default() -> Self {
        traced("desktop::settings::Settings::default", || Self {
            language: Language::Italian,
            background_color: "#FFF8D6".to_owned(),
            field_background_color: "#FFFFFF".to_owned(),
            font_path: None,
            font_index: 0,
            text_color: "#0033CC".to_owned(),
            accent_color: "#2056A0".to_owned(),
            ui_font_size: 14,
            editor_font_size: 14,
            editor_mode: EditorMode::Guided,
            external_editor: None,
            source: None,
        })
    }
}

/// Fornisce caricamento, salvataggio e gestione delle impostazioni persistenti.
impl Settings {
    /// Ripristina i valori predefiniti mantenendo la revisione salvata da cui si parte.
    ///
    /// Conservare `source` permette di salvare in seguito il reset con lo stesso
    /// controllo di concorrenza usato per una modifica ordinaria.
    pub fn reset_to_defaults(&mut self) {
        let source = self.source.clone();
        *self = Self {
            source,
            ..Self::default()
        };
    }

    /// Costruisce impostazioni con l'editor esterno selezionato.
    #[cfg(test)]
    pub fn with_external_editor(program: impl Into<PathBuf>) -> Self {
        traced("desktop::settings::with_external_editor", || Self {
            editor_mode: EditorMode::External,
            external_editor: Some(program.into()),
            ..Self::default()
        })
    }

    /// Restituisce la posizione della configurazione dell'utente corrente.
    pub fn path() -> io::Result<PathBuf> {
        traced("desktop::settings::path", config_path_from_env)
    }

    /// Carica le impostazioni dal file indicato e valida ogni valore.
    ///
    /// I campi assenti usano il valore predefinito; quelli non validi causano errore.
    pub fn load(path: &Path) -> io::Result<Self> {
        traced("desktop::settings::load", || Self::load_inner(path))
    }

    fn load_inner(path: &Path) -> io::Result<Self> {
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error),
        };
        let document = contents
            .parse::<DocumentMut>()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        let mut settings = Self::from_document(&document)?;
        settings.source = Some(contents.into_bytes());
        Ok(settings)
    }

    /// Carica la configurazione per l'utente corrente.
    pub fn load_current() -> io::Result<Self> {
        traced("desktop::settings::load_current", || {
            Self::load(&Self::path()?)
        })
    }

    /// Salva le impostazioni in modo atomico, con permessi privati su Unix.
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        traced("desktop::settings::save", || self.save_inner(path))
    }

    fn save_inner(&mut self, path: &Path) -> io::Result<()> {
        self.validate()?;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let lock_path = path.with_extension("toml.lock");
        let _lock = SettingsLock::acquire(&lock_path)?;
        let current = match fs::read(path) {
            Ok(contents) => Some(contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if current != self.source {
            return Err(settings_error(
                io::ErrorKind::WouldBlock,
                "impostazioni modificate da un'altra sessione; ricaricarle prima di salvare",
                "paramètres modifiés par une autre session ; rechargez-les avant d’enregistrer",
            ));
        }
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temporary
                .as_file()
                .set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        let serialized = self.to_document()?.to_string();
        temporary.write_all(serialized.as_bytes())?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
        self.source = Some(serialized.into_bytes());
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    }

    /// Salva nella posizione di configurazione dell'utente corrente.
    pub fn save_current(&mut self) -> io::Result<()> {
        traced("desktop::settings::save_current", || {
            self.save(&Self::path()?)
        })
    }

    /// Avvia l'editor esterno senza shell e gli passa un solo percorso.
    ///
    /// Il chiamante deve fornire un file di bozza privata, mai il file attivo.
    pub fn launch_external_editor(&self, private_draft: &Path) -> io::Result<Child> {
        traced("desktop::settings::launch_external_editor", || {
            self.launch_external_editor_inner(private_draft)
        })
    }

    fn launch_external_editor_inner(&self, private_draft: &Path) -> io::Result<Child> {
        if self.editor_mode != EditorMode::External {
            return Err(settings_error(
                io::ErrorKind::InvalidInput,
                "editor esterno non selezionato",
                "éditeur externe non sélectionné",
            ));
        }
        let program = self
            .external_editor
            .as_ref()
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| {
                settings_error(
                    io::ErrorKind::InvalidInput,
                    "programma editor non configurato",
                    "programme d’édition non configuré",
                )
            })?;
        Command::new(program).arg(private_draft).spawn()
    }

    fn from_document(document: &DocumentMut) -> io::Result<Self> {
        traced("desktop::settings::from_document", || {
            Self::from_document_inner(document)
        })
    }

    fn from_document_inner(document: &DocumentMut) -> io::Result<Self> {
        let defaults = Self::default();
        let Some(item) = document.get("desktop") else {
            return Ok(defaults);
        };
        let table = item.as_table().ok_or_else(|| {
            settings_error(
                io::ErrorKind::InvalidData,
                "valore non valido per desktop",
                "valeur invalide pour desktop",
            )
        })?;
        let invalid = |field: &str| {
            settings_error(
                io::ErrorKind::InvalidData,
                format!("valore non valido per desktop.{field}"),
                format!("valeur invalide pour desktop.{field}"),
            )
        };
        let color = |key: &str, default: &str| -> io::Result<String> {
            match table.get(key) {
                None => Ok(default.to_owned()),
                Some(item) => {
                    let raw = item.as_str().ok_or_else(|| invalid(key))?;
                    parse_color(raw)
                        .map(|_| raw.to_owned())
                        .ok_or_else(|| invalid(key))
                }
            }
        };
        let size = |key: &str, default: u8| -> io::Result<u8> {
            match table.get(key) {
                None => Ok(default),
                Some(item) => item
                    .as_integer()
                    .and_then(|value| u8::try_from(value).ok())
                    .filter(|value| (8..=32).contains(value))
                    .ok_or_else(|| invalid(key)),
            }
        };
        let editor_mode = match table.get("editor_mode").and_then(Item::as_str) {
            None | Some("guided") => EditorMode::Guided,
            Some("advanced_toml") => EditorMode::AdvancedToml,
            Some("external") => EditorMode::External,
            Some(_) => return Err(invalid("editor_mode")),
        };
        if table
            .get("editor_mode")
            .is_some_and(|item| item.as_str().is_none())
        {
            return Err(invalid("editor_mode"));
        }
        if table
            .get("language")
            .is_some_and(|item| item.as_str().is_none())
        {
            return Err(invalid("language"));
        }
        let external_editor = table
            .get("external_editor")
            .map(|item| {
                item.as_str()
                    .filter(|value| !value.trim().is_empty())
                    .map(PathBuf::from)
                    .ok_or_else(|| invalid("external_editor"))
            })
            .transpose()?;
        let settings = Self {
            language: match table.get("language").and_then(Item::as_str) {
                None | Some("it") => Language::Italian,
                Some("ar") => Language::Arabic,
                Some("fr") => Language::French,
                Some("en") => Language::English,
                Some("de") => Language::German,
                Some("es") => Language::Spanish,
                Some("zh-Hans") => Language::Chinese,
                _ => return Err(invalid("language")),
            },
            background_color: color("background_color", &defaults.background_color)?,
            field_background_color: color(
                "field_background_color",
                &defaults.field_background_color,
            )?,
            font_path: table
                .get("font_path")
                .map(|item| {
                    item.as_str()
                        .filter(|value| !value.is_empty())
                        .map(PathBuf::from)
                        .ok_or_else(|| invalid("font_path"))
                })
                .transpose()?,
            font_index: table
                .get("font_index")
                .map(|item| {
                    item.as_integer()
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| invalid("font_index"))
                })
                .transpose()?
                .unwrap_or(defaults.font_index),
            text_color: color("text_color", &defaults.text_color)?,
            accent_color: color("accent_color", &defaults.accent_color)?,
            ui_font_size: size("ui_font_size", defaults.ui_font_size)?,
            editor_font_size: size("editor_font_size", defaults.editor_font_size)?,
            editor_mode,
            external_editor,
            source: None,
        };
        settings.validate()?;
        Ok(settings)
    }

    fn to_document(&self) -> io::Result<DocumentMut> {
        traced("desktop::settings::to_document", || {
            self.to_document_inner()
        })
    }

    fn to_document_inner(&self) -> io::Result<DocumentMut> {
        let mut document = match &self.source {
            Some(source) => std::str::from_utf8(source)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?
                .parse::<DocumentMut>()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?,
            None => DocumentMut::new(),
        };
        if document.get("desktop").is_none() {
            document["desktop"] = Item::Table(Table::new());
        }
        let desktop = document["desktop"].as_table_mut().ok_or_else(|| {
            settings_error(
                io::ErrorKind::InvalidData,
                "valore non valido per desktop",
                "valeur invalide pour desktop",
            )
        })?;
        desktop["background_color"] = value(&self.background_color);
        desktop["language"] = value(match self.language {
            Language::Italian => "it",
            Language::Arabic => "ar",
            Language::French => "fr",
            Language::English => "en",
            Language::German => "de",
            Language::Spanish => "es",
            Language::Chinese => "zh-Hans",
        });
        desktop["field_background_color"] = value(&self.field_background_color);
        if let Some(path) = &self.font_path {
            desktop["font_path"] = value(path.to_string_lossy().as_ref());
            desktop["font_index"] = value(i64::from(self.font_index));
        } else {
            desktop.remove("font_path");
            desktop.remove("font_index");
        }
        desktop["text_color"] = value(&self.text_color);
        desktop["accent_color"] = value(&self.accent_color);
        desktop["ui_font_size"] = value(i64::from(self.ui_font_size.clamp(8, 32)));
        desktop["editor_font_size"] = value(i64::from(self.editor_font_size.clamp(8, 32)));
        desktop["editor_mode"] = value(match self.editor_mode {
            EditorMode::Guided => "guided",
            EditorMode::AdvancedToml => "advanced_toml",
            EditorMode::External => "external",
        });
        if let Some(program) = &self.external_editor {
            desktop["external_editor"] = value(program.to_string_lossy().as_ref());
        } else {
            desktop.remove("external_editor");
        }
        Ok(document)
    }

    fn validate(&self) -> io::Result<()> {
        traced("desktop::settings::validate", || {
            if parse_color(&self.background_color).is_none()
                || parse_color(&self.field_background_color).is_none()
                || parse_color(&self.text_color).is_none()
                || parse_color(&self.accent_color).is_none()
                || !(8..=32).contains(&self.ui_font_size)
                || !(8..=32).contains(&self.editor_font_size)
                || (self.font_path.is_none() && self.font_index != 0)
                || self
                    .external_editor
                    .as_ref()
                    .is_some_and(|path| path.as_os_str().is_empty())
                || (self.editor_mode == EditorMode::External && self.external_editor.is_none())
            {
                return Err(settings_error(
                    io::ErrorKind::InvalidInput,
                    "impostazioni desktop non valide",
                    "paramètres du bureau invalides",
                ));
            }
            Ok(())
        })
    }
}

/// Converte un colore `#RRGGBB` nei componenti RGB.
pub fn parse_color(value: &str) -> Option<[u8; 3]> {
    traced("desktop::settings::parse_color", || {
        if !value.is_ascii() || value.len() != 7 || !value.starts_with('#') {
            return None;
        }
        Some([
            u8::from_str_radix(&value[1..3], 16).ok()?,
            u8::from_str_radix(&value[3..5], 16).ok()?,
            u8::from_str_radix(&value[5..7], 16).ok()?,
        ])
    })
}

fn config_path_from_env() -> io::Result<PathBuf> {
    traced("desktop::settings::config_path_from_env", || {
        config_path_from_env_inner()
    })
}

fn config_path_from_env_inner() -> io::Result<PathBuf> {
    traced(
        "desktop::settings::config_path_from_env_inner",
        config_path_from_env_platform,
    )
}

fn config_path_from_env_platform() -> io::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join("AppData/Roaming"))
        });
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|home| home.join("Library/Application Support"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(".config"))
        });
    base.map(|path| path.join(APP_DIRECTORY).join(SETTINGS_FILE))
        .ok_or_else(|| {
            settings_error(
                io::ErrorKind::NotFound,
                "directory configurazione utente non disponibile",
                "répertoire de configuration utilisateur indisponible",
            )
        })
}

fn traced<T>(name: &'static str, body: impl FnOnce() -> T) -> T {
    let span = trace_current(Component::Desktop, name, Vec::new);
    let result = body();
    if let Some(span) = span {
        let _ = span.finish(TraceValue::Omitted(
            sanikey_core::logging::TraceOmission::UnsupportedType,
        ));
    }
    result
}

struct SettingsLock {
    // The open handle owns the kernel lock; closing or terminating the process releases it.
    _file: fs::File,
}

/// Acquisisce il lock esclusivo che impedisce scritture concorrenti alle impostazioni.
impl SettingsLock {
    fn acquire(path: &Path) -> io::Result<Self> {
        traced("desktop::settings::SettingsLock::acquire", || {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            match file.try_lock() {
                Ok(()) => Ok(Self { _file: file }),
                Err(std::fs::TryLockError::WouldBlock) => Err(settings_error(
                    io::ErrorKind::WouldBlock,
                    "salvataggio impostazioni già in corso",
                    "enregistrement des paramètres déjà en cours",
                )),
                Err(std::fs::TryLockError::Error(error)) => Err(error),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sanikey_core::logging::{Level, Session};

    #[test]
    fn default_settings_are_readable_and_integrated() {
        let settings = Settings::default();
        assert_eq!(settings.editor_mode, EditorMode::Guided);
        assert_eq!(settings.background_color, "#FFF8D6");
        assert_eq!(settings.text_color, "#0033CC");
        assert_eq!(settings.font_index, 0);
    }

    #[test]
    fn font_list_keeps_multiple_faces_from_the_same_collection() {
        let rows = b"AR PL UKai CN\t/usr/share/fonts/ukai.ttc\t0\nAR PL UKai HK\t/usr/share/fonts/ukai.ttc\t1\nAR PL UKai TW\t/usr/share/fonts/ukai.ttc\t2\ninvalid\t/usr/share/fonts/ukai.ttc\tbad\nignored\t/usr/share/fonts/ignored.pcf\t0\n";
        let fonts = parse_font_list(rows);

        assert_eq!(fonts.len(), 3);
        assert_eq!(fonts[0].path, fonts[1].path);
        assert_ne!(fonts[0].index, fonts[1].index);
        assert_eq!(fonts[2].index, 2);
    }

    #[test]
    fn safe_fallback_scans_supported_regular_files_and_collection_first_faces() {
        let directory = tempfile::tempdir().expect("directory fixture");
        let root = directory.path().join("fonts");
        let nested = root.join("nested");
        fs::create_dir_all(&nested).expect("directory font fixture");
        fs::write(nested.join("single.ttf"), b"font fixture").expect("font fixture");
        fs::write(nested.join("collection.ttc"), b"collection fixture")
            .expect("font collection fixture");
        fs::write(root.join("collection.OTC"), b"collection fixture")
            .expect("OpenType collection fixture");
        fs::write(root.join("readme.txt"), b"not a font").expect("non-font fixture");

        #[cfg(unix)]
        {
            let external = directory.path().join("external");
            fs::create_dir_all(&external).expect("directory outside font roots");
            fs::write(external.join("outside.ttf"), b"outside font").expect("outside font");
            std::os::unix::fs::symlink(&external, root.join("linked-font-directory"))
                .expect("directory symlink");
            std::os::unix::fs::symlink(external.join("outside.ttf"), root.join("linked-font.ttf"))
                .expect("font symlink");
        }

        let fonts = fallback_font_faces(std::slice::from_ref(&root));
        assert_eq!(fonts.len(), 3);
        assert!(fonts.iter().all(|font| font.index == 0));
        assert!(
            fonts
                .iter()
                .any(|font| font.path.ends_with("collection.ttc"))
        );
        assert!(
            fonts
                .iter()
                .any(|font| font.path.ends_with("collection.OTC"))
        );
        assert!(
            fonts
                .iter()
                .all(|font| !font.path.to_string_lossy().contains("outside"))
        );
    }

    #[test]
    fn font_collection_face_validation_checks_signatures_and_indices_without_panicking() {
        let mut collection = vec![0_u8; 80];
        collection[..4].copy_from_slice(b"ttcf");
        collection[4..8].copy_from_slice(b"\x00\x01\x00\x00");
        collection[8..12].copy_from_slice(&2_u32.to_be_bytes());
        collection[12..16].copy_from_slice(&20_u32.to_be_bytes());
        collection[16..20].copy_from_slice(&48_u32.to_be_bytes());
        collection[20..24].copy_from_slice(b"OTTO");
        collection[24..26].copy_from_slice(&1_u16.to_be_bytes());
        collection[32..36].copy_from_slice(b"name");
        collection[40..44].copy_from_slice(&76_u32.to_be_bytes());
        collection[44..48].copy_from_slice(&4_u32.to_be_bytes());
        collection[48..52].copy_from_slice(b"\x00\x01\x00\x00");
        collection[52..54].copy_from_slice(&1_u16.to_be_bytes());
        collection[60..64].copy_from_slice(b"name");
        collection[68..72].copy_from_slice(&76_u32.to_be_bytes());
        collection[72..76].copy_from_slice(&4_u32.to_be_bytes());
        collection[76..80].copy_from_slice(b"name");

        assert!(validate_font_face(&collection, 0).is_ok());
        assert!(validate_font_face(&collection, 1).is_ok());
        assert_eq!(
            validate_font_face(&collection, 2)
                .expect_err("indice oltre le facce della raccolta")
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            validate_font_face(b"not a font", 0)
                .expect_err("header non valido")
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            validate_font_face(b"\x00\x01\x00\x00", 1)
                .expect_err("un font singolo non ha faccia 1")
                .kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn installed_collection_face_headers_match_the_reported_fontconfig_index() {
        let Some(face) = installed_fonts().iter().find(|font| {
            font.index > 0
                && font
                    .path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        extension.eq_ignore_ascii_case("ttc")
                            || extension.eq_ignore_ascii_case("otc")
                    })
        }) else {
            return;
        };
        let bytes = fs::read(&face.path).expect("raccolta font installata");
        validate_font_face(&bytes, face.index)
            .expect("indice faccia fornito da fontconfig valido nella raccolta");
    }

    #[test]
    fn valid_settings_round_trip_without_shell_parsing() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        fs::write(
            &path,
            "[desktop]\nbackground_color = '#F0E0D0'\nui_font_size = 18\n",
        )
        .expect("fixture config");
        let mut settings = Settings::load(&path).expect("load fixture");
        assert_eq!(settings.background_color, "#F0E0D0");
        assert_eq!(settings.ui_font_size, 18);
        settings.editor_mode = EditorMode::External;
        settings.language = Language::French;
        settings.field_background_color = "#EEDDCC".to_owned();
        settings.font_path = Some(PathBuf::from("/synthetic/font-collection.ttc"));
        settings.font_index = 2;
        settings.external_editor = Some(PathBuf::from("/usr/bin/editor;touch unsafe"));
        settings.save(&path).expect("save settings");
        assert_eq!(Settings::load(&path).expect("reload settings"), settings);
        let saved = fs::read_to_string(path).expect("saved settings");
        assert!(saved.contains("font_index = 2"));
    }

    #[test]
    fn supported_languages_round_trip_in_settings_toml() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        for language in [
            Language::Italian,
            Language::Arabic,
            Language::French,
            Language::English,
            Language::German,
            Language::Spanish,
            Language::Chinese,
        ] {
            let mut settings = if path.exists() {
                Settings::load(&path).expect("reload settings before editing language")
            } else {
                Settings::default()
            };
            settings.language = language;
            settings.save(&path).expect("save language setting");
            assert_eq!(
                Settings::load(&path).expect("reload language setting"),
                settings
            );
        }
    }

    #[test]
    fn resetting_settings_preserves_the_saved_revision_for_atomic_save() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        fs::write(
            &path,
            "[desktop]\nlanguage = 'zh-Hans'\nui_font_size = 23\n",
        )
        .expect("fixture");
        let mut settings = Settings::load(&path).expect("load fixture");
        settings.reset_to_defaults();
        assert_eq!(settings.language, Language::Italian);
        assert_eq!(settings.ui_font_size, 14);
        settings
            .save(&path)
            .expect("save reset values without stale-source conflict");
        assert_eq!(
            Settings::load(&path).expect("reload defaults").ui_font_size,
            14
        );
    }

    #[test]
    fn invalid_config_is_not_replaced_with_defaults() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        let invalid = b"[desktop]\nbackground_color = 'yellow'\n";
        fs::write(&path, invalid).expect("fixture config");
        assert_eq!(
            Settings::load(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(path).expect("preserved fixture"), invalid);
    }

    #[test]
    fn settings_errors_render_in_both_languages_and_keep_external_details_opaque() {
        fn render(error: &io::Error, language: OperationLocale) -> String {
            localized_error(
                error,
                "desktop.settings.test",
                "Erreur : {detail_it}",
                "Erreur : {detail_fr}",
            )
            .render_for(language)
            .expect("message localizzato")
        }
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        let mut current = Settings::load(&path).expect("impostazioni iniziali");
        let mut stale = current.clone();
        current.save(&path).expect("prima scrittura");
        let conflict = stale.save(&path).expect_err("conflitto");
        assert!(render(&conflict, OperationLocale::ITALIAN).contains("altra sessione"));
        assert!(render(&conflict, OperationLocale::FRENCH).contains("autre session"));

        let lock = SettingsLock::acquire(&path.with_extension("toml.lock")).expect("lock iniziale");
        let busy = match SettingsLock::acquire(&path.with_extension("toml.lock")) {
            Ok(_) => panic!("il secondo lock deve fallire"),
            Err(error) => error,
        };
        assert!(render(&busy, OperationLocale::FRENCH).contains("déjà en cours"));
        drop(lock);

        fs::write(&path, "[desktop]\nui_font_size = 'invalid'\n").expect("fixture invalida");
        let invalid = Settings::load(&path).expect_err("valore invalido");
        assert!(
            render(&invalid, OperationLocale::FRENCH)
                .contains("valeur invalide pour desktop.ui_font_size")
        );
        let external = io::Error::other("SYNTHETIC-OS-DETAIL");
        assert!(render(&external, OperationLocale::FRENCH).contains("SYNTHETIC-OS-DETAIL"));
    }

    #[test]
    fn stale_settings_cannot_overwrite_a_newer_save() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let path = directory.path().join(SETTINGS_FILE);
        let mut first = Settings::load(&path).expect("initial settings");
        let mut stale = first.clone();
        first.ui_font_size = 15;
        first.save(&path).expect("first save");
        stale.editor_font_size = 16;
        assert_eq!(
            stale.save(&path).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(
            Settings::load(&path).expect("latest settings").ui_font_size,
            15
        );
    }

    #[test]
    fn kernel_lock_is_released_when_a_process_terminates() {
        use std::{process::Command, thread, time::Duration};

        let directory = tempfile::tempdir().expect("fixture directory");
        let lock_path = directory.path().join("settings.toml.lock");
        let mut child = Command::new(std::env::current_exe().expect("test executable"))
            .arg("--exact")
            .arg("settings::tests::settings_lock_child_holds_until_process_termination")
            .env("SANIKEY_TEST_SETTINGS_LOCK_PATH", &lock_path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("start lock-holder test process");

        let mut observed_lock = false;
        for _ in 0..500 {
            match SettingsLock::acquire(&lock_path) {
                Ok(lock) => drop(lock),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    observed_lock = true;
                    break;
                }
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("cannot test kernel lock: {error}");
                }
            }
            if child
                .try_wait()
                .expect("check lock-holder process")
                .is_some()
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            observed_lock,
            "child process did not acquire the settings lock"
        );
        child.kill().expect("terminate lock-holder process");
        child.wait().expect("reap lock-holder process");
        let _released = SettingsLock::acquire(&lock_path)
            .expect("kernel releases lock after process termination");
        assert!(
            lock_path.exists(),
            "lock inode remains stable after release"
        );
    }

    #[test]
    fn settings_lock_child_holds_until_process_termination() {
        let Some(path) = std::env::var_os("SANIKEY_TEST_SETTINGS_LOCK_PATH") else {
            return;
        };
        let _lock = SettingsLock::acquire(Path::new(&path)).expect("acquire child lock");
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }

    #[test]
    fn missing_file_returns_defaults() {
        let directory = tempfile::tempdir().expect("fixture directory");
        assert_eq!(
            Settings::load(&directory.path().join(SETTINGS_FILE)).expect("default settings"),
            Settings::default()
        );
    }

    #[test]
    fn guided_mode_cannot_launch_an_external_program() {
        let settings = Settings::default();
        let directory = tempfile::tempdir().expect("fixture directory");
        assert_eq!(
            settings
                .launch_external_editor(&directory.path().join("draft.toml"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn color_parser_requires_rgb_hex() {
        assert_eq!(parse_color("#0033CC"), Some([0, 51, 204]));
        assert_eq!(parse_color("#0033CZ"), None);
        assert_eq!(parse_color("blue"), None);
        assert_eq!(parse_color("#aééx"), None);
    }

    #[test]
    fn trace_does_not_record_settings_values_or_paths() {
        let directory = tempfile::tempdir().expect("fixture directory");
        let trace_directory = directory.path().join("trace");
        fs::create_dir(&trace_directory).expect("trace fixture directory");
        let (session, trace_path) = Session::create_in_directory_with_level(
            &trace_directory,
            Component::Desktop,
            Level::Trace,
        )
        .expect("synthetic trace session");
        let settings_path = directory
            .path()
            .join("PRIVATE-PATH-SYNTHETIC/settings.toml");
        let mut settings =
            Settings::with_external_editor(PathBuf::from("/private/EDITOR-PATH-SYNTHETIC"));
        session
            .scoped(|| settings.save(&settings_path))
            .expect("save settings");
        session.finish(Component::Desktop).expect("finish trace");
        let trace = fs::read_to_string(trace_path).expect("trace contents");
        assert!(trace.contains("desktop::settings::save"));
        assert!(!trace.contains("PRIVATE-PATH-SYNTHETIC"));
        assert!(!trace.contains("EDITOR-PATH-SYNTHETIC"));
        assert!(!trace.contains("#FFF8D6"));
    }
}
