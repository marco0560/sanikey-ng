//! Impostazioni desktop persistenti per il solo utente corrente.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use sanikey_core::logging::{Component, TraceValue, trace_current};
use toml_edit::{DocumentMut, Item, Table, value};

const APP_DIRECTORY: &str = "sanikey";
const SETTINGS_FILE: &str = "settings.toml";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditorMode {
    Guided,
    AdvancedToml,
    External,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    pub background_color: String,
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
            background_color: "#FFF8D6".to_owned(),
            text_color: "#0033CC".to_owned(),
            accent_color: "#3875D7".to_owned(),
            ui_font_size: 14,
            editor_font_size: 14,
            editor_mode: EditorMode::Guided,
            external_editor: None,
            source: None,
        })
    }
}

impl Settings {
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
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "impostazioni modificate da un'altra sessione; ricaricarle prima di salvare",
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
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "editor esterno non selezionato",
            ));
        }
        let program = self
            .external_editor
            .as_ref()
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "programma editor non configurato",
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
            io::Error::new(io::ErrorKind::InvalidData, "valore non valido per desktop")
        })?;
        let invalid = |field: &str| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("valore non valido per desktop.{field}"),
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
            background_color: color("background_color", &defaults.background_color)?,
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
            io::Error::new(io::ErrorKind::InvalidData, "valore non valido per desktop")
        })?;
        desktop["background_color"] = value(&self.background_color);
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
                || parse_color(&self.text_color).is_none()
                || parse_color(&self.accent_color).is_none()
                || !(8..=32).contains(&self.ui_font_size)
                || !(8..=32).contains(&self.editor_font_size)
                || self
                    .external_editor
                    .as_ref()
                    .is_some_and(|path| path.as_os_str().is_empty())
                || (self.editor_mode == EditorMode::External && self.external_editor.is_none())
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "impostazioni desktop non valide",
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
            io::Error::new(
                io::ErrorKind::NotFound,
                "directory configurazione utente non disponibile",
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
                Err(std::fs::TryLockError::WouldBlock) => Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "salvataggio impostazioni già in corso",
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
        settings.external_editor = Some(PathBuf::from("/usr/bin/editor;touch unsafe"));
        settings.save(&path).expect("save settings");
        assert_eq!(Settings::load(&path).expect("reload settings"), settings);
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
