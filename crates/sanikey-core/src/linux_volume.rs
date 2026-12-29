//! Lettura e controllo dei metadati di un volume Linux prima della copia USB.

use crate::config::AccountsConfig;
use crate::logging::{
    Component, TraceField, TraceOmission, TraceValue, redact_secret_assignments, trace_current,
    trace_json_value, trace_sensitive_text,
};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use rustix::fs::{StatVfs, statvfs};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Metadati letti dal mount Linux che contiene il target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxVolumeInfo {
    /// Punto di mount restituito da `findmnt`, se disponibile.
    pub mount_target: Option<PathBuf>,
    /// Tipo filesystem restituito da `findmnt`, se disponibile.
    pub filesystem: Option<String>,
    /// UUID filesystem restituito da `findmnt`, se disponibile.
    pub uuid: Option<String>,
    /// Byte liberi restituiti dal filesystem.
    pub available_bytes: u64,
}

fn findmnt_command(target: &Path) -> Command {
    let program = "findmnt";
    let fixed_args = ["--json", "--output", "TARGET,FSTYPE,UUID", "--target"];
    let argv = || {
        let mut arguments = fixed_args
            .iter()
            .map(|argument| json!(argument))
            .collect::<Vec<_>>();
        arguments.push(TraceValue::path(target).to_json());
        Value::Array(arguments)
    };
    let trace = trace_current(Component::Core, "linux_volume::findmnt_command", || {
        vec![
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new("program", TraceValue::Data(json!(program))),
            TraceField::new("argv", TraceValue::Data(argv())),
        ]
    });

    let mut command = Command::new(program);
    command.args(fixed_args).arg(target);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({
            "program": program,
            "argv": argv(),
        })));
    }
    command
}

/// Legge spazio libero e, quando `findmnt` è disponibile, i metadati del mount.
///
/// La funzione richiede un target già esistente e non crea directory né scrive
/// sul volume. Un risultato senza metadati mount è ammesso; il validatore lo
/// rifiuta se la configurazione richiede UUID o exFAT.
pub fn inspect_linux_volume(target: &Path) -> Result<LinuxVolumeInfo, OperationError> {
    let trace = trace_current(
        Component::Core,
        "linux_volume::inspect_linux_volume",
        || vec![TraceField::new("target", TraceValue::path(target))],
    );
    let (result, statvfs_trace) = inspect_linux_volume_with(
        target,
        trace.is_some(),
        |path| statvfs(path),
        |path| findmnt_command(path).output(),
    );
    if let Some(trace) = trace {
        let statvfs_trace = statvfs_trace
            .unwrap_or_else(|| json!({"outcome":"not_called","reason":"target_not_directory"}));
        let result_value = match &result {
            Ok(info) => json!({
                "outcome": "succeeded",
                "statvfs_result": statvfs_trace,
                "mount_target": info.mount_target.as_ref().map(|path| TraceValue::path(path).to_json()),
                "filesystem": info.filesystem.as_deref().map(redact_secret_assignments),
                "uuid": info.uuid.as_deref().map(redact_secret_assignments),
                "available_bytes": info.available_bytes,
            }),
            Err(error) => {
                json!({"outcome": "failed", "code": error.code().as_str(), "message": error.trace_message_projection().to_json(), "statvfs_result": statvfs_trace})
            }
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    result
}

fn inspect_linux_volume_with(
    target: &Path,
    public_trace_enabled: bool,
    run_statvfs: impl FnOnce(&Path) -> rustix::io::Result<StatVfs>,
    run_findmnt: impl FnOnce(&Path) -> std::io::Result<Output>,
) -> (Result<LinuxVolumeInfo, OperationError>, Option<Value>) {
    let trace = trace_current(
        Component::Core,
        "linux_volume::inspect_linux_volume_with",
        || {
            vec![
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new(
                    "public_trace_enabled",
                    TraceValue::Data(json!(public_trace_enabled)),
                ),
                TraceField::new(
                    "statvfs_callback",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
                TraceField::new(
                    "findmnt_callback",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let mut statvfs_trace = None;
    let result = (|| {
        if !target.is_dir() {
            return Err(localized_usb_error(
                "il target Linux deve essere una directory esistente",
                "usb.linux.target_directory_required",
                "il target Linux deve essere una directory esistente",
                "la cible Linux doit être un répertoire existant",
                &[],
            ));
        }

        let statistics_result = run_statvfs(target);
        if trace.is_some() || public_trace_enabled {
            statvfs_trace = Some(trace_statvfs_result(&statistics_result));
        }
        let statistics = statistics_result.map_err(|error| {
            let detail = error.to_string();
            localized_usb_error(
                format!("lettura spazio del volume Linux fallita: {detail}"),
                "usb.linux.space_read_failed",
                "lettura spazio del volume Linux fallita: {detail}",
                "échec de la lecture de l’espace du volume Linux : {detail}",
                &[("detail", detail)],
            )
        })?;
        let available_bytes = calculate_available_bytes(&statistics)?;

        let mount = find_mount_info(target, || run_findmnt(target));
        Ok(LinuxVolumeInfo {
            mount_target: mount
                .as_ref()
                .and_then(|info| info.get("target"))
                .map(PathBuf::from),
            filesystem: mount.as_ref().and_then(|info| info.get("fstype")).cloned(),
            uuid: mount.and_then(|info| info.get("uuid").cloned()),
            available_bytes,
        })
    })();
    if let Some(trace) = trace {
        let projected_statvfs = statvfs_trace
            .clone()
            .unwrap_or_else(|| json!({"outcome":"not_called","reason":"target_not_directory"}));
        let result_value = match &result {
            Ok(info) => json!({
                "outcome": "succeeded",
                "statvfs_result": projected_statvfs,
                "mount_target": info.mount_target.as_ref().map(|path| TraceValue::path(path).to_json()),
                "filesystem": info.filesystem.as_deref().map(redact_secret_assignments),
                "uuid": info.uuid.as_deref().map(redact_secret_assignments),
                "available_bytes": info.available_bytes,
            }),
            Err(error) => {
                json!({"outcome": "failed", "code": error.code().as_str(), "message": error.trace_message_projection().to_json(), "statvfs_result": projected_statvfs})
            }
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    (result, statvfs_trace)
}

fn trace_statvfs_result(result: &rustix::io::Result<StatVfs>) -> serde_json::Value {
    let project = || match result {
        Ok(statistics) => json!({
            "outcome": "succeeded",
            "f_bsize": statistics.f_bsize,
            "f_frsize": statistics.f_frsize,
            "f_blocks": statistics.f_blocks,
            "f_bfree": statistics.f_bfree,
            "f_bavail": statistics.f_bavail,
            "f_files": statistics.f_files,
            "f_ffree": statistics.f_ffree,
            "f_favail": statistics.f_favail,
            "f_fsid": statistics.f_fsid,
            "f_flag_bits": statistics.f_flag.bits(),
            "f_namemax": statistics.f_namemax,
        }),
        Err(error) => json!({
            "outcome": "failed",
            "error": trace_sensitive_text(&error.to_string()).to_json(),
        }),
    };
    let trace = trace_current(
        Component::Core,
        "linux_volume::trace_statvfs_result",
        || {
            vec![TraceField::new(
                "statvfs_result",
                TraceValue::Data(project()),
            )]
        },
    );
    let projected = project();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(projected.clone()));
    }
    projected
}

fn calculate_available_bytes(statistics: &StatVfs) -> Result<u64, OperationError> {
    let trace = trace_current(
        Component::Core,
        "linux_volume::calculate_available_bytes",
        || {
            vec![
                TraceField::new("f_bfree", TraceValue::Data(json!(statistics.f_bfree))),
                TraceField::new("f_bavail", TraceValue::Data(json!(statistics.f_bavail))),
                TraceField::new("f_frsize", TraceValue::Data(json!(statistics.f_frsize))),
                TraceField::new("f_bsize", TraceValue::Data(json!(statistics.f_bsize))),
            ]
        },
    );
    let block_size = if statistics.f_frsize == 0 {
        statistics.f_bsize
    } else {
        statistics.f_frsize
    };
    let result = statistics.f_bavail.checked_mul(block_size).ok_or_else(|| {
        localized_usb_error(
            "spazio disponibile Linux fuori intervallo",
            "usb.linux.available_space_out_of_range",
            "spazio disponibile Linux fuori intervallo",
            "espace disponible sur Linux hors limites",
            &[],
        )
    });
    if let Some(trace) = trace {
        let result_value = match &result {
            Ok(available_bytes) => json!({"outcome":"succeeded","available_bytes":available_bytes}),
            Err(error) => {
                json!({"outcome":"failed","code":error.code().as_str(),"message":error.trace_message_projection().to_json()})
            }
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    result
}

/// Controlla UUID, filesystem e margine libero secondo la configurazione.
///
/// `image_bytes` è la dimensione dell'immagine già preparata; la funzione
/// aggiunge il margine configurato e resta in sola lettura.
pub fn validate_linux_volume(
    config: &AccountsConfig,
    target: &Path,
    image_bytes: u64,
) -> Result<LinuxVolumeInfo, OperationError> {
    let trace = trace_current(
        Component::Core,
        "linux_volume::validate_linux_volume",
        || {
            vec![
                TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("image_bytes", TraceValue::Data(json!(image_bytes))),
            ]
        },
    );
    let result = (|| {
        let info = inspect_linux_volume(target)?;
        validate_volume_info(config, target, image_bytes, info)
    })();
    if let Some(trace) = trace {
        let result_value = match &result {
            Ok(info) => json!({
                "outcome": "succeeded",
                "mount_target": info.mount_target.as_ref().map(|path| TraceValue::path(path).to_json()),
                "filesystem": info.filesystem.as_deref().map(redact_secret_assignments),
                "uuid": info.uuid.as_deref().map(redact_secret_assignments),
                "available_bytes": info.available_bytes,
            }),
            Err(error) => {
                json!({"outcome": "failed", "code": error.code().as_str(), "message": error.trace_message_projection().to_json()})
            }
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    result
}

fn validate_volume_info(
    config: &AccountsConfig,
    target: &Path,
    image_bytes: u64,
    info: LinuxVolumeInfo,
) -> Result<LinuxVolumeInfo, OperationError> {
    let trace = trace_current(
        Component::Core,
        "linux_volume::validate_volume_info",
        || {
            vec![
                TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
                TraceField::new("target", TraceValue::path(target)),
                TraceField::new("image_bytes", TraceValue::Data(json!(image_bytes))),
                TraceField::new("volume_info", trace_sensitive_text(&format!("{info:#?}"))),
            ]
        },
    );
    let result = (|| {
        let reserve_bytes = u64::try_from(config.usb.min_free_space_mb)
            .ok()
            .and_then(|megabytes| megabytes.checked_mul(1024 * 1024))
            .ok_or_else(|| {
                localized_usb_error(
                    "margine minimo dello spazio USB non valido",
                    "usb.linux.reserve_invalid",
                    "margine minimo dello spazio USB non valido",
                    "marge minimale d’espace USB invalide",
                    &[],
                )
            })?;
        let required_bytes = image_bytes.checked_add(reserve_bytes).ok_or_else(|| {
            localized_usb_error(
                "spazio richiesto per l'export USB fuori intervallo",
                "usb.linux.required_space_out_of_range",
                "spazio richiesto per l'export USB fuori intervallo",
                "espace requis pour l’export USB hors limites",
                &[],
            )
        })?;
        if info.available_bytes < required_bytes {
            return Err(localized_usb_error(
                "target USB Linux con spazio libero insufficiente",
                "usb.linux.insufficient_free_space",
                "target USB Linux con spazio libero insufficiente",
                "espace libre insuffisant sur la cible USB Linux",
                &[],
            ));
        }

        let Some(filesystem) = info.filesystem.as_deref() else {
            if config.usb.usb_uuid.is_some() || config.usb.require_exfat {
                return Err(localized_usb_error(
                    "impossibile determinare i metadati filesystem Linux richiesti",
                    "usb.linux.filesystem_metadata_required",
                    "impossibile determinare i metadati filesystem Linux richiesti",
                    "impossible de déterminer les métadonnées requises du système de fichiers Linux",
                    &[],
                ));
            }
            return Ok(info);
        };

        let expected_uuid = expected_uuid(config, is_likely_physical_target(target));
        if expected_uuid.is_some_and(|expected| info.uuid.as_deref() != Some(expected)) {
            return Err(localized_usb_error(
                "UUID filesystem USB Linux non corrispondente",
                "usb.linux.filesystem_uuid_mismatch",
                "UUID filesystem USB Linux non corrispondente",
                "l’UUID du système de fichiers USB Linux ne correspond pas",
                &[],
            ));
        }
        if config.usb.require_exfat && filesystem != "exfat" {
            return Err(localized_usb_error(
                "il filesystem del volume USB Linux deve essere exFAT",
                "usb.linux.exfat_required",
                "il filesystem del volume USB Linux deve essere exFAT",
                "le système de fichiers du volume USB Linux doit être exFAT",
                &[],
            ));
        }
        Ok(info)
    })();
    if let Some(trace) = trace {
        let result_value = match &result {
            Ok(info) => json!({
                "outcome": "succeeded",
                "mount_target": info.mount_target.as_ref().map(|path| TraceValue::path(path).to_json()),
                "filesystem": info.filesystem.as_deref().map(redact_secret_assignments),
                "uuid": info.uuid.as_deref().map(redact_secret_assignments),
                "available_bytes": info.available_bytes,
            }),
            Err(error) => {
                json!({"outcome": "failed", "code": error.code().as_str(), "message": error.trace_message_projection().to_json()})
            }
        };
        let _ = trace.finish(TraceValue::Data(result_value));
    }
    result
}

fn expected_uuid(config: &AccountsConfig, enforce_person_uuid: bool) -> Option<&str> {
    let trace = trace_current(Component::Core, "linux_volume::expected_uuid", || {
        vec![
            TraceField::new("config", trace_sensitive_text(&format!("{config:#?}"))),
            TraceField::new(
                "enforce_person_uuid",
                TraceValue::Data(json!(enforce_person_uuid)),
            ),
        ]
    });
    let result = if let Some(uuid) = config.usb.usb_uuid.as_deref() {
        Some(uuid)
    } else if !enforce_person_uuid {
        None
    } else {
        let mut uuids = config
            .enabled_people()
            .map(|person| person.usb_uuid.as_str())
            .filter(|uuid| !uuid.is_empty());
        let first = uuids.next();
        first.filter(|first| uuids.all(|uuid| uuid == *first))
    };
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!(
            result.map(redact_secret_assignments)
        )));
    }
    result
}

fn is_likely_physical_target(target: &Path) -> bool {
    let trace = trace_current(
        Component::Core,
        "linux_volume::is_likely_physical_target",
        || vec![TraceField::new("target", TraceValue::path(target))],
    );
    let resolved = target
        .canonicalize()
        .unwrap_or_else(|_| target.to_path_buf());
    let likely_physical = resolved.starts_with("/media") || resolved.starts_with("/run/media");
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(json!({"resolved": TraceValue::path(&resolved).to_json(), "likely_physical": likely_physical})));
    }
    likely_physical
}

fn find_mount_info(
    target: &Path,
    run_findmnt: impl FnOnce() -> std::io::Result<Output>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let trace = trace_current(Component::Core, "linux_volume::find_mount_info", || {
        vec![
            TraceField::new("target", TraceValue::path(target)),
            TraceField::new(
                "command",
                TraceValue::Data(json!([
                    "findmnt",
                    "--json",
                    "--output",
                    "TARGET,FSTYPE,UUID",
                    "--target",
                    TraceValue::path(target).to_json(),
                ])),
            ),
            TraceField::new(
                "external_internal_execution",
                TraceValue::Omitted(TraceOmission::ExternalComponent),
            ),
        ]
    });
    let output = run_findmnt();
    let result = match &output {
        Ok(output) if output.status.success() => parse_findmnt_output(&output.stdout),
        Ok(_) | Err(_) => None,
    };
    if let Some(trace) = trace {
        use std::os::unix::process::ExitStatusExt;

        let process_result = match &output {
            Ok(output) => json!({
                "outcome": "process_exited",
                "success": output.status.success(),
                "code": output.status.code(),
                "signal": output.status.signal(),
                "stdout": trace_findmnt_payload(&output.stdout).to_json(),
                "stderr": trace_findmnt_payload(&output.stderr).to_json(),
                "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
            }),
            Err(error) => json!({
                "outcome": "spawn_failed",
                "error_kind": format!("{:?}", error.kind()),
                "error": trace_sensitive_text(&error.to_string()).to_json(),
                "external_internal_execution": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
            }),
        };
        let _ = trace.finish(TraceValue::Data(json!({
            "process_result": process_result,
            "mount_info": result.as_ref().map(|info| info.iter().map(|(key, value)|
                (key, redact_secret_assignments(value))).collect::<std::collections::BTreeMap<_, _>>()),
        })));
    }
    result
}

fn parse_findmnt_output(bytes: &[u8]) -> Option<std::collections::BTreeMap<String, String>> {
    let payload_for_trace = || match serde_json::from_slice::<Value>(bytes) {
        Ok(payload) => trace_json_value(&payload),
        Err(_) => std::str::from_utf8(bytes).map_or_else(
            |_| TraceValue::Omitted(TraceOmission::UnsupportedType),
            trace_sensitive_text,
        ),
    };
    let trace = trace_current(
        Component::Core,
        "linux_volume::parse_findmnt_output",
        || vec![TraceField::new("findmnt_json", payload_for_trace())],
    );
    let result = (|| {
        let payload: Value = serde_json::from_slice(bytes).ok()?;
        let selected = payload
            .get("filesystems")?
            .as_array()?
            .first()?
            .as_object()?;
        let mut info = std::collections::BTreeMap::new();
        for key in ["target", "fstype", "uuid"] {
            let value = selected
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !value.is_empty() {
                info.insert(key.to_owned(), value.to_owned());
            }
        }
        Some(info)
    })();
    if let Some(trace) = trace {
        let _ = trace.finish(trace_json_value(&json!(result)));
    }
    result
}

fn trace_findmnt_payload(bytes: &[u8]) -> TraceValue {
    let project = || match serde_json::from_slice::<Value>(bytes) {
        Ok(payload) => trace_json_value(&payload),
        Err(_) => std::str::from_utf8(bytes).map_or_else(
            |_| TraceValue::Omitted(TraceOmission::UnsupportedType),
            trace_sensitive_text,
        ),
    };
    let trace = trace_current(
        Component::Core,
        "linux_volume::trace_findmnt_payload",
        || {
            let input = std::str::from_utf8(bytes).map_or_else(
                |_| TraceValue::Omitted(TraceOmission::UnsupportedType),
                trace_sensitive_text,
            );
            vec![TraceField::new("payload_bytes", input)]
        },
    );
    let projected = project();
    if let Some(trace) = trace {
        let result = match &projected {
            TraceValue::Data(value) => TraceValue::Data(value.clone()),
            TraceValue::Secret => TraceValue::Secret,
            TraceValue::Omitted(reason) => TraceValue::Omitted(*reason),
        };
        let _ = trace.finish(result);
    }
    projected
}

fn usb_error(message: impl Into<String>) -> OperationError {
    let message = message.into();
    let trace = trace_current(Component::Core, "linux_volume::usb_error", || {
        vec![TraceField::new("message", trace_sensitive_text(&message))]
    });
    let error = OperationError::new(ErrorCode::Usb, message);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(
            json!({"code": error.code().as_str(), "message": error.trace_message_projection().to_json()}),
        ));
    }
    error
}

fn translated_linux_message(id: &str, message: LocalizedMessage) -> LocalizedMessage {
    let [english, german, spanish, chinese, arabic] = match id {
        "usb.linux.target_directory_required" => [
            "The Linux target must be an existing directory",
            "Das Linux-Ziel muss ein vorhandenes Verzeichnis sein",
            "El destino Linux debe ser una carpeta existente",
            "Linux 目标必须是现有目录",
            "يجب أن تكون وجهة Linux مجلدًا موجودًا",
        ],
        "usb.linux.space_read_failed" => [
            "Cannot read Linux volume space: {detail}",
            "Speicherplatz des Linux-Volumes kann nicht gelesen werden: {detail}",
            "No se puede leer el espacio del volumen Linux: {detail}",
            "无法读取 Linux 卷空间：{detail}",
            "تعذرت قراءة مساحة وحدة Linux: {detail}",
        ],
        "usb.linux.available_space_out_of_range" => [
            "Available Linux space out of range",
            "Verfügbarer Linux-Speicherplatz außerhalb des gültigen Bereichs",
            "Espacio disponible de Linux fuera de rango",
            "Linux 可用空间超出范围",
            "المساحة المتاحة في Linux خارج النطاق",
        ],
        "usb.linux.reserve_invalid" => [
            "Invalid minimum USB free space margin",
            "Ungültige Mindestreserve für freien USB-Speicherplatz",
            "Margen mínimo de espacio libre USB no válido",
            "USB 最小剩余空间余量无效",
            "هامش المساحة الحرة الأدنى لـ USB غير صالح",
        ],
        "usb.linux.required_space_out_of_range" => [
            "Required USB export space out of range",
            "Erforderlicher Speicherplatz für USB-Export außerhalb des gültigen Bereichs",
            "Espacio necesario para exportar a USB fuera de rango",
            "USB 导出所需空间超出范围",
            "المساحة المطلوبة لتصدير USB خارج النطاق",
        ],
        "usb.linux.insufficient_free_space" => [
            "Insufficient free space on the Linux USB target",
            "Unzureichender freier Speicherplatz auf dem Linux-USB-Ziel",
            "Espacio libre insuficiente en el destino USB de Linux",
            "Linux USB 目标的可用空间不足",
            "المساحة الحرة غير كافية على وجهة USB في Linux",
        ],
        "usb.linux.filesystem_metadata_required" => [
            "Cannot determine required Linux filesystem metadata",
            "Erforderliche Metadaten des Linux-Dateisystems können nicht ermittelt werden",
            "No se pueden determinar los metadatos necesarios del sistema de archivos Linux",
            "无法确定所需的 Linux 文件系统元数据",
            "تعذر تحديد البيانات الوصفية المطلوبة لنظام ملفات Linux",
        ],
        "usb.linux.filesystem_uuid_mismatch" => [
            "Linux USB filesystem UUID mismatch",
            "UUID des Linux-USB-Dateisystems stimmt nicht überein",
            "El UUID del sistema de archivos USB de Linux no coincide",
            "Linux USB 文件系统 UUID 不匹配",
            "عدم تطابق UUID لنظام ملفات USB في Linux",
        ],
        "usb.linux.exfat_required" => [
            "The Linux USB volume filesystem must be exFAT",
            "Das Dateisystem des Linux-USB-Volumes muss exFAT sein",
            "El sistema de archivos del volumen USB de Linux debe ser exFAT",
            "Linux USB 卷的文件系统必须是 exFAT",
            "يجب أن يكون نظام ملفات وحدة USB في Linux هو exFAT",
        ],
        _ => return message,
    };
    message
        .with_template(OperationLocale::ENGLISH, english)
        .with_template(OperationLocale::GERMAN, german)
        .with_template(OperationLocale::SPANISH, spanish)
        .with_template(OperationLocale::CHINESE, chinese)
        .with_template(OperationLocale::ARABIC, arabic)
}

fn localized_usb_error(
    message: impl Into<String>,
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: &[(&'static str, String)],
) -> OperationError {
    let mut localized = translated_linux_message(
        id,
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french),
    );
    for (name, value) in arguments {
        localized = localized.with_argument(name, value.clone());
    }
    usb_error(message).with_localized_message(localized)
}

#[cfg(test)]
mod tests {
    use super::{
        LinuxVolumeInfo, calculate_available_bytes, expected_uuid, find_mount_info,
        findmnt_command, inspect_linux_volume, inspect_linux_volume_with,
        is_likely_physical_target, localized_usb_error, parse_findmnt_output,
        trace_findmnt_payload, trace_statvfs_result, usb_error, validate_linux_volume,
        validate_volume_info,
    };
    use crate::config::{AccountsConfig, PersonConfig, UsbConfig};
    use crate::logging::{Component, Level, Session, TraceValue};
    use crate::operation::OperationLocale;
    use rustix::fs::{StatVfs, StatVfsMountFlags};
    use serde_json::{Value, json};
    use std::cell::Cell;
    use std::fs;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{ExitStatus, Output};

    #[test]
    fn linux_volume_messages_cover_all_supported_languages() {
        let templates = [
            (
                "usb.linux.target_directory_required",
                "il target Linux deve essere una directory esistente",
            ),
            (
                "usb.linux.space_read_failed",
                "lettura spazio del volume Linux fallita: {detail}",
            ),
            (
                "usb.linux.available_space_out_of_range",
                "spazio disponibile Linux fuori intervallo",
            ),
            (
                "usb.linux.reserve_invalid",
                "margine minimo dello spazio USB non valido",
            ),
            (
                "usb.linux.required_space_out_of_range",
                "spazio richiesto per l'export USB fuori intervallo",
            ),
            (
                "usb.linux.insufficient_free_space",
                "target USB Linux con spazio libero insufficiente",
            ),
            (
                "usb.linux.filesystem_metadata_required",
                "impossibile determinare i metadati filesystem Linux richiesti",
            ),
            (
                "usb.linux.filesystem_uuid_mismatch",
                "UUID filesystem USB Linux non corrispondente",
            ),
            (
                "usb.linux.exfat_required",
                "il filesystem del volume USB Linux deve essere exFAT",
            ),
        ];
        for (id, italian) in templates {
            let error = localized_usb_error(
                "raw",
                id,
                italian,
                "fr",
                &[("detail", "synthetic {detail}".to_owned())],
            );
            for locale in [
                OperationLocale::ENGLISH,
                OperationLocale::GERMAN,
                OperationLocale::SPANISH,
                OperationLocale::CHINESE,
                OperationLocale::ARABIC,
            ] {
                let translated = error
                    .localized_message(locale)
                    .expect("translated Linux error");
                assert!(!translated.is_empty());
                if italian.contains("{detail}") {
                    assert!(translated.ends_with("synthetic {detail}"));
                } else {
                    assert!(!translated.contains('{'));
                }
            }
        }
    }

    #[test]
    fn linux_volume_error_keeps_raw_message_and_uses_localized_template() {
        let error = localized_usb_error(
            "lettura spazio del volume Linux fallita: synthetic detail",
            "usb.linux.space_read_failed",
            "lettura spazio del volume Linux fallita: {detail}",
            "échec de la lecture de l’espace du volume Linux : {detail}",
            &[("detail", "synthetic detail".to_owned())],
        );

        assert_eq!(
            error.message(),
            "lettura spazio del volume Linux fallita: synthetic detail"
        );
        assert_eq!(
            error.localized_message(OperationLocale::FRENCH).as_deref(),
            Some("échec de la lecture de l’espace du volume Linux : synthetic detail")
        );
        assert_eq!(
            error.localized_message_id().map(|id| id.as_str()),
            Some("usb.linux.space_read_failed")
        );
    }

    fn process_output(code: i32, stdout: &[u8], stderr: &[u8]) -> Output {
        Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: stdout.to_vec(),
            stderr: stderr.to_vec(),
        }
    }

    #[test]
    fn findmnt_trace_redacts_secrets_in_returned_mount_metadata() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-findmnt-secret-{}-{:?}-{}",
            std::process::id(),
            std::thread::current().id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("orologio sintetico")
                .as_nanos()
        ));
        let (session, path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione sintetica");
        let output = br#"{"filesystems":[{"target":"/media/token=SYNTH-MOUNT-SECRET","fstype":"api_key=SYNTH-TYPE-SECRET","uuid":"password=SYNTH-UUID-SECRET"}]}"#;
        let actual = session.scoped(|| {
            let actual = find_mount_info(Path::new("/media/fixture"), || {
                Ok(process_output(0, output, b""))
            });
            let (volume, _) = inspect_linux_volume_with(
                &directory,
                true,
                |_| Ok(statvfs_fixture(5, 1024, 4096)),
                |_| Ok(process_output(0, output, b"")),
            );
            let volume = volume.unwrap();
            assert_eq!(volume.uuid.as_deref(), Some("password=SYNTH-UUID-SECRET"));
            let mut validation_config = config(None, &[]);
            validation_config.usb.require_exfat = false;
            validation_config.usb.min_free_space_mb = 0;
            let validated = validate_volume_info(&validation_config, &directory, 0, volume)
                .expect("volume sintetico");
            assert_eq!(
                validated.filesystem.as_deref(),
                Some("api_key=SYNTH-TYPE-SECRET")
            );
            let configuration = config(Some("password=SYNTH-CONFIG-SECRET"), &[]);
            assert_eq!(
                expected_uuid(&configuration, false),
                Some("password=SYNTH-CONFIG-SECRET")
            );
            actual
        });
        assert_eq!(actual.unwrap()["uuid"], "password=SYNTH-UUID-SECRET");
        session.finish(Component::Core).expect("chiusura");
        let log = fs::read_to_string(&path).expect("log sintetico");
        for secret in [
            "SYNTH-MOUNT-SECRET",
            "SYNTH-TYPE-SECRET",
            "SYNTH-UUID-SECRET",
            "SYNTH-CONFIG-SECRET",
        ] {
            assert!(!log.contains(secret), "segreto nel log: {secret}");
        }
        let (events, events_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Events)
                .expect("sessione Eventi sintetica");
        assert_eq!(
            events
                .scoped(|| find_mount_info(Path::new("/media/fixture"), || {
                    Ok(process_output(0, output, b""))
                }))
                .unwrap()["uuid"],
            "password=SYNTH-UUID-SECRET"
        );
        events.finish(Component::Core).expect("chiusura Eventi");
        let events_log = fs::read_to_string(&events_path).expect("log Eventi sintetico");
        assert!(!events_log.contains("SYNTH-UUID-SECRET"));
        assert!(!events_log.contains("/media/fixture"));
        fs::remove_file(events_path).expect("rimozione log Eventi");
        fs::remove_file(path).expect("rimozione log");
        fs::remove_dir(directory).expect("rimozione directory");
    }

    fn statvfs_fixture(free_blocks: u64, fragment_size: u64, block_size: u64) -> StatVfs {
        StatVfs {
            f_bsize: block_size,
            f_frsize: fragment_size,
            f_blocks: 100,
            f_bfree: free_blocks,
            f_bavail: free_blocks.saturating_sub(1),
            f_files: 50,
            f_ffree: 25,
            f_favail: 24,
            f_fsid: 42,
            f_flag: StatVfsMountFlags::RDONLY | StatVfsMountFlags::NOEXEC,
            f_namemax: 255,
        }
    }

    fn assert_correlated_spans(records: &[Value], function: &str, expected_count: usize) {
        let entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        let exits: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_exit" && record["function"] == function)
            .collect();
        assert_eq!(entries.len(), expected_count, "ingressi {function}");
        assert_eq!(exits.len(), expected_count, "uscite {function}");
        for entry in entries {
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let matching: Vec<_> = exits
                .iter()
                .filter(|exit| exit["call_id"] == call_id)
                .collect();
            assert_eq!(matching.len(), 1, "uscita correlata {function}#{call_id}");
            assert_eq!(matching[0]["outcome"], "returned");
            assert!(
                matching[0]["duration_ms"].is_u64(),
                "durata assente {function}#{call_id}"
            );
        }
    }

    fn config(global_uuid: Option<&str>, people: &[(&str, bool)]) -> AccountsConfig {
        AccountsConfig {
            config_version: 1,
            people: people
                .iter()
                .map(|(uuid, enabled)| PersonConfig {
                    id: "fixture-person".to_owned(),
                    display_name: "Persona sintetica".to_owned(),
                    source_documents: PathBuf::new(),
                    metadata_directory: PathBuf::new(),
                    local_build: PathBuf::new(),
                    usb_uuid: (*uuid).to_owned(),
                    enabled: *enabled,
                    ui: Default::default(),
                    search: Default::default(),
                    ingestion: Default::default(),
                })
                .collect(),
            path: PathBuf::new(),
            ui: Default::default(),
            search: Default::default(),
            ingestion: Default::default(),
            usb: UsbConfig {
                usb_uuid: global_uuid.map(str::to_owned),
                require_exfat: false,
                min_free_space_mb: 1,
                copy_strategy: "portable".to_owned(),
            },
        }
    }

    fn volume(
        filesystem: Option<&str>,
        uuid: Option<&str>,
        available_bytes: u64,
    ) -> LinuxVolumeInfo {
        LinuxVolumeInfo {
            mount_target: Some(PathBuf::from("/media/synthetic")),
            filesystem: filesystem.map(str::to_owned),
            uuid: uuid.map(str::to_owned),
            available_bytes,
        }
    }

    #[test]
    fn parses_findmnt_json_fields_and_missing_values() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-findmnt-parser-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let valid_bytes =
            br#"{"filesystems":[{"target":"/media/synthetic","fstype":"exfat","uuid":"FIXTURE-UUID"}]}"#;
        let empty_bytes = br#"{"filesystems":[]}"#;
        let invalid_bytes = b"not-json";

        let (parsed, empty, invalid) = session.scoped(|| {
            (
                parse_findmnt_output(valid_bytes),
                parse_findmnt_output(empty_bytes),
                parse_findmnt_output(invalid_bytes),
            )
        });
        drop(session);

        let parsed = parsed.expect("fixture JSON valido");

        assert_eq!(
            parsed.get("target").map(String::as_str),
            Some("/media/synthetic")
        );
        assert_eq!(parsed.get("fstype").map(String::as_str), Some("exfat"));
        assert_eq!(parsed.get("uuid").map(String::as_str), Some("FIXTURE-UUID"));
        assert!(empty.is_none());
        assert!(invalid.is_none());

        let contents = fs::read_to_string(&log_path).expect("log parser sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        let function = "linux_volume::parse_findmnt_output";
        assert_correlated_spans(&records, function, 3);
        let entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        let expected_outcomes = [Some("/media/synthetic"), None, None];
        for (index, (entry, expected_target)) in entries.iter().zip(expected_outcomes).enumerate() {
            let call_id = entry["call_id"].as_u64().expect("call_id parser");
            let argument = &entry["arguments"][0];
            assert_eq!(argument["name"], "findmnt_json");
            match index {
                0 => {
                    assert_eq!(argument["content"]["kind"], "data");
                    assert_eq!(
                        argument["content"]["value"]["filesystems"][0]["target"],
                        "/media/synthetic"
                    );
                }
                1 => {
                    assert_eq!(argument["content"]["kind"], "data");
                    assert_eq!(argument["content"]["value"]["filesystems"], json!([]));
                }
                2 => {
                    assert_eq!(argument["content"]["kind"], "data");
                    assert_eq!(argument["content"]["value"]["value"], "not-json");
                }
                _ => unreachable!("tre payload sintetici"),
            }
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == call_id
                })
                .expect("uscita parser correlata");
            if let Some(target) = expected_target {
                assert_eq!(exit["result"]["value"]["target"], target);
                assert_eq!(exit["result"]["value"]["fstype"], "exfat");
                assert_eq!(exit["result"]["value"]["uuid"], "FIXTURE-UUID");
            } else {
                assert!(exit["result"]["value"].is_null());
            }
        }
        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn expected_uuid_prefers_global_and_requires_shared_enabled_person_uuid_on_media() {
        let global = config(Some("GLOBAL-UUID"), &[("PERSON-UUID", true)]);
        assert_eq!(expected_uuid(&global, true), Some("GLOBAL-UUID"));

        let shared = config(None, &[("SHARED-UUID", true), ("SHARED-UUID", true)]);
        assert_eq!(expected_uuid(&shared, true), Some("SHARED-UUID"));
        assert_eq!(expected_uuid(&shared, false), None);

        let disabled_conflict = config(None, &[("SHARED-UUID", true), ("OTHER", false)]);
        assert_eq!(expected_uuid(&disabled_conflict, true), Some("SHARED-UUID"));
    }

    #[test]
    fn detects_only_linux_removable_media_prefixes() {
        assert!(is_likely_physical_target(
            PathBuf::from("/media/fixture").as_path()
        ));
        assert!(is_likely_physical_target(
            PathBuf::from("/run/media/user/fixture").as_path()
        ));
        assert!(!is_likely_physical_target(
            PathBuf::from("/tmp/fixture").as_path()
        ));
    }

    #[test]
    fn volume_info_keeps_unavailable_mount_fields_explicit() {
        let info = LinuxVolumeInfo {
            mount_target: None,
            filesystem: None,
            uuid: None,
            available_bytes: 123,
        };
        assert_eq!(info.available_bytes, 123);
        assert_eq!(info.uuid, None);
    }

    #[test]
    fn inspects_repository_filesystem_without_modifying_it() {
        let info = inspect_linux_volume(PathBuf::from(".").as_path())
            .expect("repository directory is on a readable Linux filesystem");
        assert!(info.available_bytes > 0);
    }

    #[test]
    fn inspect_seam_traces_statvfs_permission_error_without_running_findmnt() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-inspect-statvfs-error-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let statvfs_calls = Cell::new(0);
        let findmnt_calls = Cell::new(0);

        let (result, statvfs_projection) = session.scoped(|| {
            inspect_linux_volume_with(
                &directory,
                true,
                |path| {
                    assert_eq!(path, directory.as_path());
                    statvfs_calls.set(statvfs_calls.get() + 1);
                    Err(rustix::io::Errno::PERM)
                },
                |path| {
                    assert_eq!(path, directory.as_path());
                    findmnt_calls.set(findmnt_calls.get() + 1);
                    Err(std::io::Error::other("findmnt non atteso"))
                },
            )
        });
        drop(session);

        assert_eq!(statvfs_calls.get(), 1);
        assert_eq!(findmnt_calls.get(), 0, "Err(PERM) deve fermare findmnt");
        let error = result.expect_err("errore statvfs sintetico propagato");
        assert_eq!(error.code().as_str(), "usb");
        assert!(
            error
                .message()
                .contains(&rustix::io::Errno::PERM.to_string())
        );
        assert_eq!(
            statvfs_projection.as_ref().expect("proiezione statvfs")["outcome"],
            "failed"
        );

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, count) in [
            ("linux_volume::inspect_linux_volume_with", 1),
            ("linux_volume::trace_statvfs_result", 1),
            ("linux_volume::usb_error", 1),
            ("linux_volume::find_mount_info", 0),
        ] {
            assert_correlated_spans(&records, function, count);
        }

        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
            })
            .expect("ingresso inspection seam");
        assert_eq!(entry["arguments"][0]["name"], "target");
        assert_eq!(
            entry["arguments"][0]["content"]["value"]["value"],
            directory.to_string_lossy().as_ref()
        );
        for name in ["statvfs_callback", "findmnt_callback"] {
            let callback = entry["arguments"]
                .as_array()
                .expect("argomenti seam")
                .iter()
                .find(|argument| argument["name"] == name)
                .expect("callback omesso");
            assert_eq!(callback["content"]["kind"], "omitted");
            assert_eq!(callback["content"]["reason"], "external_component");
        }
        let call_id = entry["call_id"].as_u64().expect("call_id seam");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
                    && record["call_id"] == call_id
            })
            .expect("uscita seam correlata");
        assert_eq!(exit["result"]["value"]["outcome"], "failed");
        assert_eq!(exit["result"]["value"]["code"], "usb");
        assert_eq!(
            exit["result"]["value"]["statvfs_result"]["outcome"],
            "failed"
        );
        assert_eq!(
            exit["result"]["value"]["statvfs_result"]["error"]["value"]["value"],
            rustix::io::Errno::PERM.to_string()
        );

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn inspect_seam_traces_complete_and_missing_findmnt_metadata() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-inspect-findmnt-metadata-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let complete_json =
            br#"{"filesystems":[{"target":"/media/synthetic","fstype":"exfat","uuid":"FIXTURE-UUID"}]}"#;
        let missing_json = br#"{"filesystems":[]}"#;
        let statvfs_calls = Cell::new(0);
        let findmnt_calls = Cell::new(0);

        let (complete, missing) = session.scoped(|| {
            (
                inspect_linux_volume_with(
                    &directory,
                    true,
                    |path| {
                        assert_eq!(path, directory.as_path());
                        statvfs_calls.set(statvfs_calls.get() + 1);
                        Ok(statvfs_fixture(5, 1024, 4096))
                    },
                    |path| {
                        assert_eq!(path, directory.as_path());
                        findmnt_calls.set(findmnt_calls.get() + 1);
                        Ok(process_output(0, complete_json, b"synthetic warning"))
                    },
                ),
                inspect_linux_volume_with(
                    &directory,
                    true,
                    |path| {
                        assert_eq!(path, directory.as_path());
                        statvfs_calls.set(statvfs_calls.get() + 1);
                        Ok(statvfs_fixture(5, 1024, 4096))
                    },
                    |path| {
                        assert_eq!(path, directory.as_path());
                        findmnt_calls.set(findmnt_calls.get() + 1);
                        Ok(process_output(0, missing_json, b""))
                    },
                ),
            )
        });
        drop(session);
        assert_eq!(statvfs_calls.get(), 2);
        assert_eq!(findmnt_calls.get(), 2);

        let complete_info = complete.0.expect("volume con metadati completi");
        assert_eq!(
            complete_info.mount_target.as_deref(),
            Some(Path::new("/media/synthetic"))
        );
        assert_eq!(complete_info.filesystem.as_deref(), Some("exfat"));
        assert_eq!(complete_info.uuid.as_deref(), Some("FIXTURE-UUID"));
        assert_eq!(complete_info.available_bytes, 4 * 1024);
        let missing_info = missing.0.expect("statvfs riuscito con metadati assenti");
        assert_eq!(missing_info.mount_target, None);
        assert_eq!(missing_info.filesystem, None);
        assert_eq!(missing_info.uuid, None);
        assert_eq!(missing_info.available_bytes, 4 * 1024);
        assert_eq!(
            complete.1.as_ref().expect("proiezione statvfs")["outcome"],
            "succeeded"
        );
        assert_eq!(
            missing.1.as_ref().expect("proiezione statvfs")["outcome"],
            "succeeded"
        );

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, count) in [
            ("linux_volume::inspect_linux_volume_with", 2),
            ("linux_volume::trace_statvfs_result", 2),
            ("linux_volume::calculate_available_bytes", 2),
            ("linux_volume::find_mount_info", 2),
            ("linux_volume::parse_findmnt_output", 2),
        ] {
            assert_correlated_spans(&records, function, count);
        }

        let entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
            })
            .collect();
        assert_eq!(entries.len(), 2);
        for (entry, expected_metadata) in entries.iter().zip([
            json!({
                "mount_target": {"kind":"data","value":{"encoding":"utf8","value":"/media/synthetic"}},
                "filesystem": "exfat",
                "uuid": "FIXTURE-UUID",
            }),
            json!({
                "mount_target": null,
                "filesystem": null,
                "uuid": null,
            }),
        ]) {
            for name in ["statvfs_callback", "findmnt_callback"] {
                let callback = entry["arguments"]
                    .as_array()
                    .expect("argomenti seam")
                    .iter()
                    .find(|argument| argument["name"] == name)
                    .expect("callback omesso");
                assert_eq!(callback["content"]["kind"], "omitted");
                assert_eq!(callback["content"]["reason"], "external_component");
            }
            let call_id = entry["call_id"].as_u64().expect("call_id seam");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::inspect_linux_volume_with"
                        && record["call_id"] == call_id
                })
                .expect("uscita seam correlata");
            assert_eq!(exit["result"]["value"]["outcome"], "succeeded");
            assert_eq!(exit["result"]["value"]["available_bytes"], 4 * 1024);
            assert_eq!(exit["result"]["value"]["statvfs_result"]["outcome"], "succeeded");
            assert_eq!(
                exit["result"]["value"]["mount_target"],
                expected_metadata["mount_target"]
            );
            assert_eq!(exit["result"]["value"]["filesystem"], expected_metadata["filesystem"]);
            assert_eq!(exit["result"]["value"]["uuid"], expected_metadata["uuid"]);
        }

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn statvfs_permission_error_projection_is_explicit() {
        let result: rustix::io::Result<StatVfs> = Err(rustix::io::Errno::PERM);
        let projected = trace_statvfs_result(&result);

        assert_eq!(projected["outcome"], "failed");
        assert_eq!(
            projected["error"]["value"]["value"],
            rustix::io::Errno::PERM.to_string()
        );
        assert_eq!(
            projected["error"]["value"]["format"],
            "text_redacted_known_secret_assignments"
        );
    }

    #[test]
    fn statvfs_projection_traces_success_and_permission_error() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-statvfs-projection-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let success: rustix::io::Result<StatVfs> = Ok(statvfs_fixture(5, 1024, 4096));
        let failure: rustix::io::Result<StatVfs> = Err(rustix::io::Errno::PERM);

        let (success_projection, failure_projection) = session.scoped(|| {
            (
                trace_statvfs_result(&success),
                trace_statvfs_result(&failure),
            )
        });
        drop(session);

        assert_eq!(success_projection["outcome"], "succeeded");
        assert_eq!(success_projection["f_bfree"], 5);
        assert_eq!(failure_projection["outcome"], "failed");
        assert_eq!(
            failure_projection["error"]["value"]["value"],
            rustix::io::Errno::PERM.to_string()
        );

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        let function = "linux_volume::trace_statvfs_result";
        assert_correlated_spans(&records, function, 2);
        for entry in records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        {
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == call_id
                })
                .expect("uscita statvfs correlata");
            assert_eq!(
                entry["arguments"][0]["content"]["value"],
                exit["result"]["value"]
            );
        }
        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn findmnt_payload_projection_traces_json_text_and_non_utf8() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-findmnt-payload-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let json_payload =
            br#"{"filesystems":[{"uuid":"FIXTURE-UUID","api_key":"synthetic-findmnt-secret"}]}"#;
        let text_payload = b"not-json api_key=synthetic-findmnt-secret";
        let invalid_payload = [0xff, 0xfe];
        let target = PathBuf::from("/media/synthetic");

        let (json_projection, text_projection, invalid_projection, parsed, mounted) = session
            .scoped(|| {
                (
                    trace_findmnt_payload(json_payload).to_json(),
                    trace_findmnt_payload(text_payload).to_json(),
                    trace_findmnt_payload(&invalid_payload).to_json(),
                    parse_findmnt_output(json_payload),
                    find_mount_info(&target, || {
                        Ok(process_output(0, json_payload, b"synthetic warning"))
                    }),
                )
            });
        drop(session);

        assert_eq!(
            json_projection["value"]["filesystems"][0]["api_key"]["kind"],
            "secret_omitted"
        );
        assert_eq!(
            text_projection["value"]["value"],
            "not-json api_key=[secret_omitted]"
        );
        assert_eq!(invalid_projection["kind"], "omitted");
        assert_eq!(invalid_projection["reason"], "unsupported_type");
        assert!(parsed.is_some());
        assert!(mounted.is_some());

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        assert!(!contents.contains("synthetic-findmnt-secret"));
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        let function = "linux_volume::trace_findmnt_payload";
        assert_correlated_spans(&records, function, 5);
        let helper_entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        assert_eq!(helper_entries[0]["arguments"][0]["name"], "payload_bytes");
        let json_input = helper_entries[0]["arguments"][0]["content"]["value"]["value"]
            .as_str()
            .expect("input JSON classificato come testo");
        assert!(json_input.contains("filesystems") && json_input.contains("secret_omitted"));
        assert!(!json_input.contains("synthetic-findmnt-secret"));
        assert!(
            helper_entries[1]["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("input testuale classificato")
                .contains("api_key=[secret_omitted]")
        );
        assert_eq!(
            helper_entries[2]["arguments"][0]["content"]["kind"],
            "omitted"
        );
        assert_eq!(
            helper_entries[2]["arguments"][0]["content"]["reason"],
            "unsupported_type"
        );
        for (entry, expected_result) in helper_entries.iter().take(3).zip([
            &json_projection,
            &text_projection,
            &invalid_projection,
        ]) {
            let call_id = entry["call_id"].as_u64().expect("call_id numerico");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == call_id
                })
                .expect("uscita payload correlata");
            assert_eq!(&exit["result"], expected_result);
        }

        let parse_entry_index = records
            .iter()
            .position(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::parse_findmnt_output"
            })
            .expect("ingresso parser");
        let parse_entries_before_parser = records[..parse_entry_index]
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .count();
        assert_eq!(
            parse_entries_before_parser, 3,
            "il parser non apre una span helper durante la preparazione degli argomenti"
        );

        let findmnt_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::find_mount_info"
            })
            .expect("ingresso findmnt");
        let findmnt_call_id = findmnt_entry["call_id"].as_u64().expect("call_id findmnt");
        let nested_helpers: Vec<_> = helper_entries
            .iter()
            .filter(|entry| entry["parent_call_id"] == findmnt_call_id)
            .collect();
        assert_eq!(nested_helpers.len(), 2, "payload stdout/stderr annidati");
        let parse_exit_index = records
            .iter()
            .rposition(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::parse_findmnt_output"
            })
            .expect("uscita parser del comando");
        for helper in nested_helpers {
            let helper_index = records
                .iter()
                .position(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == function
                        && record["call_id"] == helper["call_id"]
                })
                .expect("ingresso helper annidato");
            assert!(parse_exit_index < helper_index);
        }
        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn validates_missing_target_and_traces_nested_directory_error() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-validate-missing-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let target = directory.join("missing-target");
        assert!(!target.exists(), "il target sintetico deve mancare");
        let configured = config(None, &[]);
        let image_bytes = 0;

        let result = session.scoped(|| validate_linux_volume(&configured, &target, image_bytes));
        drop(session);

        let error = result.expect_err("target inesistente rifiutato");
        assert_eq!(error.code().as_str(), "usb");
        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, expected_count) in [
            ("linux_volume::validate_linux_volume", 1),
            ("linux_volume::inspect_linux_volume", 1),
            ("linux_volume::inspect_linux_volume_with", 1),
            ("linux_volume::usb_error", 1),
        ] {
            assert_correlated_spans(&records, function, expected_count);
        }
        let inspect_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume"
            })
            .expect("uscita inspect");
        assert_eq!(inspect_exit["result"]["value"]["outcome"], "failed");
        assert_eq!(inspect_exit["result"]["value"]["code"], "usb");
        assert_eq!(
            inspect_exit["result"]["value"]["statvfs_result"]["outcome"],
            "not_called"
        );
        assert_eq!(
            inspect_exit["result"]["value"]["statvfs_result"]["reason"],
            "target_not_directory"
        );
        let validate_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::validate_linux_volume"
            })
            .expect("uscita validate");
        let validate_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::validate_linux_volume"
            })
            .expect("ingresso validate");
        let validate_call_id = validate_entry["call_id"]
            .as_u64()
            .expect("call_id validate");
        assert_eq!(validate_exit["call_id"], validate_call_id);
        assert_eq!(validate_entry["arguments"][0]["name"], "config");
        assert!(
            validate_entry["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("config tracciata")
                .contains("config_version: 1")
        );
        assert_eq!(validate_entry["arguments"][1]["name"], "target");
        assert_eq!(
            validate_entry["arguments"][1]["content"]["value"]["value"],
            target.to_string_lossy().as_ref()
        );
        assert_eq!(validate_entry["arguments"][2]["name"], "image_bytes");
        assert_eq!(
            validate_entry["arguments"][2]["content"]["value"],
            image_bytes
        );
        assert_eq!(validate_exit["result"]["value"]["outcome"], "failed");
        assert_eq!(validate_exit["result"]["value"]["code"], "usb");
        assert_eq!(
            validate_exit["result"]["value"]["message"]["value"]["value"],
            "il target Linux deve essere una directory esistente"
        );

        let inspect_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume"
            })
            .expect("ingresso inspect annidato");
        assert_eq!(inspect_entry["parent_call_id"], validate_call_id);
        assert_eq!(inspect_entry["arguments"][0]["name"], "target");
        assert_eq!(
            inspect_entry["arguments"][0]["content"]["value"]["value"],
            target.to_string_lossy().as_ref()
        );
        let inspect_call_id = inspect_entry["call_id"].as_u64().expect("call_id inspect");
        let inspect_helper_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
            })
            .expect("ingresso seam annidato");
        assert_eq!(inspect_helper_entry["parent_call_id"], inspect_call_id);
        assert_eq!(
            inspect_helper_entry["arguments"][1]["name"],
            "public_trace_enabled"
        );
        assert_eq!(
            inspect_helper_entry["arguments"][1]["content"]["value"],
            true
        );
        let inspect_helper_call_id = inspect_helper_entry["call_id"]
            .as_u64()
            .expect("call_id inspect seam");
        let inspect_helper_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
                    && record["call_id"] == inspect_helper_call_id
            })
            .expect("uscita seam correlata");
        assert_eq!(inspect_helper_exit["result"]["value"]["outcome"], "failed");
        assert_eq!(
            inspect_helper_exit["result"]["value"]["statvfs_result"]["outcome"],
            "not_called"
        );

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    // Directory temporanea dell'host: prova read-only, non qualifica una USB.
    fn validates_local_temporary_filesystem_without_usb_requirements() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-validate-local-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let mut configured = config(None, &[]);
        configured.usb.min_free_space_mb = 0;

        let result = session.scoped(|| validate_linux_volume(&configured, &directory, 0));
        drop(session);

        let info = result.expect("filesystem temporaneo leggibile e senza requisiti USB");
        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for function in [
            "linux_volume::validate_linux_volume",
            "linux_volume::inspect_linux_volume",
            "linux_volume::calculate_available_bytes",
            "linux_volume::find_mount_info",
            "linux_volume::validate_volume_info",
        ] {
            assert_correlated_spans(&records, function, 1);
        }
        let validate_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::validate_linux_volume"
            })
            .expect("uscita validate locale");
        let validate_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::validate_linux_volume"
            })
            .expect("ingresso validate locale");
        let validate_call_id = validate_entry["call_id"]
            .as_u64()
            .expect("call_id validate locale");
        assert_eq!(validate_exit["call_id"], validate_call_id);
        let arguments = validate_entry["arguments"]
            .as_array()
            .expect("argomenti validate locali");
        assert_eq!(arguments.len(), 3);
        assert_eq!(arguments[0]["name"], "config");
        let config_text = arguments[0]["content"]["value"]["value"]
            .as_str()
            .expect("config locale classificata");
        assert!(config_text.contains("min_free_space_mb: 0"));
        assert!(config_text.contains("require_exfat: false"));
        assert_eq!(arguments[1]["name"], "target");
        assert_eq!(
            arguments[1]["content"]["value"]["value"],
            directory.to_string_lossy().as_ref()
        );
        assert_eq!(arguments[2]["name"], "image_bytes");
        assert_eq!(arguments[2]["content"]["value"], 0);
        assert_eq!(validate_exit["result"]["value"]["outcome"], "succeeded");
        assert_eq!(
            validate_exit["result"]["value"]["filesystem"],
            json!(info.filesystem)
        );
        assert_eq!(validate_exit["result"]["value"]["uuid"], json!(info.uuid));
        assert_eq!(
            validate_exit["result"]["value"]["available_bytes"],
            info.available_bytes
        );
        assert_eq!(
            validate_exit["result"]["value"]["mount_target"],
            json!(
                info.mount_target
                    .as_ref()
                    .map(|path| crate::logging::TraceValue::path(path).to_json())
            )
        );

        let inspect_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume"
            })
            .expect("ingresso inspect locale");
        assert_eq!(inspect_entry["parent_call_id"], validate_call_id);
        assert_eq!(
            inspect_entry["arguments"][0]["content"]["value"]["value"],
            directory.to_string_lossy().as_ref()
        );
        let inspect_call_id = inspect_entry["call_id"]
            .as_u64()
            .expect("call_id inspect locale");
        let inspect_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume"
                    && record["call_id"] == inspect_call_id
            })
            .expect("uscita inspect locale correlata");
        assert_eq!(inspect_exit["result"]["value"]["outcome"], "succeeded");
        assert_eq!(
            inspect_exit["result"]["value"]["available_bytes"],
            info.available_bytes
        );

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn synthetic_statvfs_fields_and_available_space_calculation_are_traced() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-statvfs-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let fragment_stats = statvfs_fixture(5, 1024, 4096);
        let fallback_stats = statvfs_fixture(3, 0, 4096);
        let fragment_result: rustix::io::Result<StatVfs> = Ok(fragment_stats);
        let projected = trace_statvfs_result(&fragment_result);
        assert_eq!(projected["f_bfree"], 5);
        assert_eq!(projected["f_bavail"], 4);
        assert_eq!(projected["f_frsize"], 1024);
        assert_eq!(projected["f_bsize"], 4096);
        assert_eq!(projected["f_blocks"], 100);
        assert_eq!(projected["f_bavail"], 4);
        assert_eq!(projected["f_files"], 50);
        assert_eq!(projected["f_ffree"], 25);
        assert_eq!(projected["f_favail"], 24);
        assert_eq!(projected["f_fsid"], 42);
        assert_eq!(projected["f_namemax"], 255);
        assert_eq!(
            projected["f_flag_bits"],
            (StatVfsMountFlags::RDONLY | StatVfsMountFlags::NOEXEC).bits()
        );

        let (available_frag, available_fallback, inspected) = session.scoped(|| {
            (
                calculate_available_bytes(fragment_result.as_ref().unwrap())
                    .expect("fragmentsize sintetico"),
                calculate_available_bytes(&fallback_stats).expect("fallback block size sintetico"),
                inspect_linux_volume(&directory).expect("statvfs directory sintetica"),
            )
        });
        drop(session);

        assert_eq!(available_frag, 4 * 1024);
        assert_eq!(available_fallback, 2 * 4096);
        assert!(inspected.available_bytes > 0);
        let contents = fs::read_to_string(&log_path).expect("log statvfs sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        assert_correlated_spans(&records, "linux_volume::calculate_available_bytes", 3);
        assert_correlated_spans(&records, "linux_volume::inspect_linux_volume", 1);
        assert_correlated_spans(&records, "linux_volume::inspect_linux_volume_with", 1);
        assert_correlated_spans(&records, "linux_volume::find_mount_info", 1);
        assert_correlated_spans(&records, "linux_volume::findmnt_command", 1);
        assert!(contents.contains("\"name\":\"f_frsize\""));
        assert!(contents.contains("\"value\":1024"));
        assert!(contents.contains("\"available_bytes\":4096"));
        assert!(contents.contains("\"value\":0"));
        assert!(contents.contains("\"available_bytes\":8192"));
        let inspect_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume"
            })
            .expect("ingresso inspect_linux_volume");
        assert_eq!(inspect_entry["arguments"][0]["name"], "target");
        assert_eq!(
            inspect_entry["arguments"][0]["content"]["value"]["value"],
            directory.to_string_lossy().as_ref()
        );
        let inspect_call_id = inspect_entry["call_id"]
            .as_u64()
            .expect("call_id inspect sintetico");
        let inspect_helper_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
            })
            .expect("ingresso seam annidato");
        assert_eq!(inspect_helper_entry["parent_call_id"], inspect_call_id);
        assert_eq!(
            inspect_helper_entry["arguments"][1]["name"],
            "public_trace_enabled"
        );
        assert_eq!(
            inspect_helper_entry["arguments"][1]["content"]["value"],
            true
        );
        let inspect_helper_call_id = inspect_helper_entry["call_id"]
            .as_u64()
            .expect("call_id inspect seam");
        let inspect_helper_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume_with"
                    && record["call_id"] == inspect_helper_call_id
            })
            .expect("uscita seam correlata");
        assert_eq!(
            inspect_helper_exit["result"]["value"]["outcome"],
            "succeeded"
        );
        assert_eq!(
            inspect_helper_exit["result"]["value"]["statvfs_result"]["outcome"],
            "succeeded"
        );

        let findmnt_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::find_mount_info"
            })
            .expect("ingresso findmnt del wrapper reale");
        let findmnt_call_id = findmnt_entry["call_id"].as_u64().expect("call_id findmnt");
        let command_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::findmnt_command"
            })
            .expect("ingresso builder dal wrapper reale");
        assert_eq!(command_entry["parent_call_id"], findmnt_call_id);
        assert_eq!(command_entry["arguments"][0]["name"], "target");
        assert_eq!(
            command_entry["arguments"][0]["content"],
            json!(TraceValue::path(&directory).to_json())
        );
        let expected_argv = json!([
            "--json",
            "--output",
            "TARGET,FSTYPE,UUID",
            "--target",
            TraceValue::path(&directory).to_json(),
        ]);
        assert_eq!(command_entry["arguments"][1]["content"]["value"], "findmnt");
        assert_eq!(
            command_entry["arguments"][2]["content"]["value"],
            expected_argv
        );
        let command_call_id = command_entry["call_id"]
            .as_u64()
            .expect("call_id builder wrapper");
        let command_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::findmnt_command"
                    && record["call_id"] == command_call_id
            })
            .expect("uscita builder wrapper correlata");
        assert_eq!(command_exit["result"]["value"]["program"], "findmnt");
        assert_eq!(command_exit["result"]["value"]["argv"], expected_argv);
        let findmnt_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::find_mount_info"
                    && record["call_id"] == findmnt_call_id
            })
            .expect("uscita findmnt correlata al wrapper");
        assert!(matches!(
            findmnt_exit["result"]["value"]["process_result"]["outcome"].as_str(),
            Some("process_exited" | "spawn_failed")
        ));

        let inspect_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::inspect_linux_volume"
                    && record["call_id"] == inspect_call_id
            })
            .expect("uscita inspect_linux_volume correlata");
        assert_eq!(inspect_exit["result"]["value"]["outcome"], "succeeded");
        assert_eq!(
            inspect_exit["result"]["value"]["statvfs_result"]["outcome"],
            "succeeded"
        );
        assert_eq!(
            inspect_exit["result"]["value"]["available_bytes"],
            inspected.available_bytes
        );
        assert_eq!(
            inspect_exit["result"]["value"]["filesystem"],
            json!(inspected.filesystem)
        );
        assert_eq!(
            inspect_exit["result"]["value"]["uuid"],
            json!(inspected.uuid)
        );
        let traced_mount_info = findmnt_exit["result"]["value"]["mount_info"].as_object();
        let observed_mount_field = |name: &str| {
            traced_mount_info
                .and_then(|mount_info| mount_info.get(name))
                .and_then(Value::as_str)
        };
        assert_eq!(
            observed_mount_field("target"),
            inspect_exit["result"]["value"]["mount_target"]["value"]["value"].as_str()
        );
        assert_eq!(
            observed_mount_field("fstype"),
            inspect_exit["result"]["value"]["filesystem"].as_str()
        );
        assert_eq!(
            observed_mount_field("uuid"),
            inspect_exit["result"]["value"]["uuid"].as_str()
        );
        assert!(inspect_exit["result"]["value"]["statvfs_result"]["f_bfree"].is_number());
        assert!(inspect_exit["result"]["value"]["statvfs_result"]["f_frsize"].is_number());
        assert!(inspect_exit["result"]["value"]["statvfs_result"]["f_bsize"].is_number());
        assert!(inspect_exit["result"]["value"]["statvfs_result"]["f_namemax"].is_number());
        assert!(inspect_exit["result"]["value"]["statvfs_result"]["f_flag_bits"].is_number());
        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn linux_volume_error_and_non_utf8_trace_branches_are_correlated() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-volume-error-trace-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let overflowing = statvfs_fixture(u64::MAX, 2, 4096);
        let target = PathBuf::from("/media/synthetic");

        let (overflow_result, payload_value, findmnt_result, error) = session.scoped(|| {
            let overflow_result = calculate_available_bytes(&overflowing);
            let payload_value = trace_findmnt_payload(&[0xff, 0xfe]).to_json();
            let findmnt_result =
                find_mount_info(&target, || Ok(process_output(0, &[0xff, 0xfe], &[0xfd])));
            let error = usb_error("errore USB sintetico");
            (overflow_result, payload_value, findmnt_result, error)
        });
        drop(session);

        let overflow_error = overflow_result.expect_err("overflow rifiutato");
        assert_eq!(overflow_error.code().as_str(), "usb");
        assert_eq!(payload_value["kind"], "omitted");
        assert_eq!(payload_value["reason"], "unsupported_type");
        assert!(findmnt_result.is_none());
        assert_eq!(error.code().as_str(), "usb");
        assert_eq!(error.message(), "errore USB sintetico");

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, expected_count) in [
            ("linux_volume::calculate_available_bytes", 1),
            ("linux_volume::find_mount_info", 1),
            ("linux_volume::parse_findmnt_output", 1),
            ("linux_volume::usb_error", 2),
        ] {
            assert_correlated_spans(&records, function, expected_count);
        }
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::calculate_available_bytes"
            })
            .expect("ingresso overflow");
        let arguments = entry["arguments"].as_array().expect("argomenti overflow");
        assert!(arguments.iter().any(|argument| {
            argument["name"] == "f_bfree" && argument["content"]["value"] == u64::MAX
        }));
        let overflow_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::calculate_available_bytes"
            })
            .expect("uscita overflow");
        assert_eq!(overflow_exit["result"]["value"]["outcome"], "failed");
        assert_eq!(overflow_exit["result"]["value"]["code"], "usb");

        let usb_error_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::usb_error"
                    && record["arguments"][0]["content"]["value"]["value"] == "errore USB sintetico"
            })
            .expect("ingresso usb_error");
        assert_eq!(
            usb_error_entry["arguments"][0]["content"]["value"]["value"],
            "errore USB sintetico"
        );
        let usb_error_call_id = usb_error_entry["call_id"]
            .as_u64()
            .expect("call_id di usb_error");
        let usb_error_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::usb_error"
                    && record["call_id"] == usb_error_call_id
            })
            .expect("uscita usb_error");
        assert_eq!(usb_error_exit["result"]["value"]["code"], "usb");
        assert_eq!(
            usb_error_exit["result"]["value"]["message"]["value"]["value"],
            "errore USB sintetico"
        );

        let findmnt_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::find_mount_info"
            })
            .expect("uscita findmnt non UTF-8");
        assert_eq!(
            findmnt_exit["result"]["value"]["process_result"]["stdout"]["kind"],
            "omitted"
        );
        assert_eq!(
            findmnt_exit["result"]["value"]["process_result"]["stderr"]["kind"],
            "omitted"
        );

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn validates_synthetic_volume_uuid_filesystem_and_space_constraints() {
        let mut configured = config(Some("FIXTURE-UUID"), &[]);
        configured.usb.require_exfat = true;
        let enough_space = 2 * 1024 * 1024;
        let target = PathBuf::from("/media/synthetic");

        assert!(
            validate_volume_info(
                &configured,
                &target,
                1024,
                volume(Some("exfat"), Some("FIXTURE-UUID"), enough_space),
            )
            .is_ok()
        );
        assert!(
            validate_volume_info(
                &configured,
                &target,
                1024,
                volume(Some("ext4"), Some("FIXTURE-UUID"), enough_space),
            )
            .is_err()
        );
        assert!(
            validate_volume_info(
                &configured,
                &target,
                1024,
                volume(Some("exfat"), Some("OTHER-UUID"), enough_space),
            )
            .is_err()
        );
        assert!(
            validate_volume_info(
                &configured,
                &target,
                enough_space,
                volume(Some("exfat"), Some("FIXTURE-UUID"), enough_space),
            )
            .is_err()
        );
    }

    #[test]
    fn missing_mount_metadata_is_allowed_only_without_global_mount_requirements() {
        let optional = config(None, &[("PERSON-UUID", true)]);
        let info = volume(None, None, 2 * 1024 * 1024);
        let target = PathBuf::from("/tmp/synthetic");
        assert!(validate_volume_info(&optional, &target, 0, info.clone()).is_ok());

        let required = config(Some("GLOBAL-UUID"), &[]);
        assert!(validate_volume_info(&required, &target, 0, info).is_err());
    }

    #[test]
    fn synthetic_volume_policy_spans_cover_uuid_paths_and_validation_results() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-volume-policy-spans-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");

        let global_uuid = config(Some("GLOBAL-UUID"), &[("PERSON-UUID", true)]);
        let conflicting_people = config(None, &[("FIRST-UUID", true), ("SECOND-UUID", true)]);
        let configured_people = config(None, &[("PERSON-UUID", true)]);
        let mut validation_config = config(Some("FIXTURE-UUID"), &[]);
        validation_config.usb.require_exfat = true;

        let pid = std::process::id();
        let media_target = PathBuf::from(format!("/media/sanikey-synthetic-{pid}"));
        let run_media_target = PathBuf::from(format!("/run/media/sanikey-synthetic-{pid}"));
        let local_target = PathBuf::from(format!("/tmp/sanikey-synthetic-{pid}"));
        let image_bytes = 1024;
        let enough_space = 2 * 1024 * 1024;
        let canonical_directory = directory.canonicalize().expect("directory temporanea");
        let directory_is_physical = canonical_directory.starts_with("/media")
            || canonical_directory.starts_with("/run/media");

        let (uuid_results, physical_results, validation_results) = session.scoped(|| {
            let uuid_results = [
                expected_uuid(&global_uuid, true),
                expected_uuid(&conflicting_people, true),
                expected_uuid(&configured_people, false),
            ];
            let physical_results = [
                is_likely_physical_target(&media_target),
                is_likely_physical_target(&run_media_target),
                is_likely_physical_target(&local_target),
                is_likely_physical_target(&directory),
            ];
            let validation_results = [
                validate_volume_info(
                    &validation_config,
                    &local_target,
                    image_bytes,
                    volume(Some("exfat"), Some("FIXTURE-UUID"), enough_space),
                ),
                validate_volume_info(
                    &validation_config,
                    &local_target,
                    image_bytes,
                    volume(Some("exfat"), Some("FIXTURE-UUID"), 0),
                ),
                validate_volume_info(
                    &validation_config,
                    &local_target,
                    image_bytes,
                    volume(Some("exfat"), Some("OTHER-UUID"), enough_space),
                ),
                validate_volume_info(
                    &validation_config,
                    &local_target,
                    image_bytes,
                    volume(Some("ext4"), Some("FIXTURE-UUID"), enough_space),
                ),
            ];
            (uuid_results, physical_results, validation_results)
        });
        drop(session);

        assert_eq!(uuid_results, [Some("GLOBAL-UUID"), None, None]);
        assert_eq!(physical_results, [true, true, false, directory_is_physical]);
        assert!(validation_results[0].is_ok());
        assert_eq!(
            validation_results[1]
                .as_ref()
                .expect_err("spazio insufficiente rifiutato")
                .message(),
            "target USB Linux con spazio libero insufficiente"
        );
        assert_eq!(
            validation_results[2]
                .as_ref()
                .expect_err("UUID discordante rifiutato")
                .message(),
            "UUID filesystem USB Linux non corrispondente"
        );
        assert_eq!(
            validation_results[3]
                .as_ref()
                .expect_err("filesystem errato rifiutato")
                .message(),
            "il filesystem del volume USB Linux deve essere exFAT"
        );

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, count) in [
            ("linux_volume::expected_uuid", 6),
            ("linux_volume::is_likely_physical_target", 7),
            ("linux_volume::validate_volume_info", 4),
        ] {
            assert_correlated_spans(&records, function, count);
        }

        let uuid_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::expected_uuid"
            })
            .collect();
        for (entry, (expected_uuid, expected_enforce, expected_config_values)) in
            uuid_entries.iter().take(3).zip([
                (json!("GLOBAL-UUID"), true, &["GLOBAL-UUID"] as &[_]),
                (Value::Null, true, &["FIRST-UUID", "SECOND-UUID"] as &[_]),
                (Value::Null, false, &["PERSON-UUID"] as &[_]),
            ])
        {
            let arguments = entry["arguments"].as_array().expect("argomenti UUID");
            assert_eq!(arguments[0]["name"], "config");
            let config_text = arguments[0]["content"]["value"]["value"]
                .as_str()
                .expect("config sintetica classificata");
            for expected_value in expected_config_values {
                assert!(config_text.contains(expected_value));
            }
            assert!(arguments.iter().any(|argument| {
                argument["name"] == "enforce_person_uuid"
                    && argument["content"]["value"] == expected_enforce
            }));
            let call_id = entry["call_id"].as_u64().expect("call_id UUID");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::expected_uuid"
                        && record["call_id"] == call_id
                })
                .expect("uscita UUID correlata");
            assert_eq!(exit["result"]["value"], expected_uuid);
        }

        let physical_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::is_likely_physical_target"
            })
            .collect();
        for (entry, (target, expected_physical)) in physical_entries.iter().take(4).zip([
            (media_target.to_string_lossy(), true),
            (run_media_target.to_string_lossy(), true),
            (local_target.to_string_lossy(), false),
            (directory.to_string_lossy(), directory_is_physical),
        ]) {
            assert_eq!(entry["arguments"][0]["name"], "target");
            assert_eq!(
                entry["arguments"][0]["content"]["value"]["value"],
                target.as_ref()
            );
            let call_id = entry["call_id"].as_u64().expect("call_id target");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::is_likely_physical_target"
                        && record["call_id"] == call_id
                })
                .expect("uscita target correlata");
            assert_eq!(
                exit["result"]["value"]["likely_physical"],
                expected_physical
            );
            if target == directory.to_string_lossy() {
                assert_eq!(
                    exit["result"]["value"]["resolved"]["value"]["value"],
                    canonical_directory.to_string_lossy().as_ref()
                );
            }
        }

        let validation_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::validate_volume_info"
            })
            .collect();
        for (index, (entry, (filesystem, uuid, available_bytes, expected_outcome))) in
            validation_entries
                .iter()
                .zip([
                    ("exfat", "FIXTURE-UUID", enough_space, "succeeded"),
                    ("exfat", "FIXTURE-UUID", 0, "failed"),
                    ("exfat", "OTHER-UUID", enough_space, "failed"),
                    ("ext4", "FIXTURE-UUID", enough_space, "failed"),
                ])
                .enumerate()
        {
            let arguments = entry["arguments"].as_array().expect("argomenti volume");
            assert_eq!(arguments.len(), 4);
            assert_eq!(arguments[0]["name"], "config");
            let config_text = arguments[0]["content"]["value"]["value"]
                .as_str()
                .expect("config validazione classificata");
            assert!(config_text.contains("FIXTURE-UUID"));
            assert!(config_text.contains("require_exfat: true"));
            assert_eq!(arguments[1]["name"], "target");
            assert_eq!(
                arguments[1]["content"]["value"]["value"],
                local_target.to_string_lossy().as_ref()
            );
            assert_eq!(arguments[2]["name"], "image_bytes");
            assert_eq!(arguments[2]["content"]["value"], image_bytes);
            assert_eq!(arguments[3]["name"], "volume_info");
            let volume_text = arguments[3]["content"]["value"]["value"]
                .as_str()
                .expect("metadati volume classificati");
            assert!(volume_text.contains("filesystem: Some("));
            assert!(volume_text.contains(&format!("\"{filesystem}\"")));
            assert!(volume_text.contains("uuid: Some("));
            assert!(volume_text.contains(&format!("\"{uuid}\"")));
            assert!(volume_text.contains(&format!("available_bytes: {available_bytes}")));

            let call_id = entry["call_id"].as_u64().expect("call_id validazione");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::validate_volume_info"
                        && record["call_id"] == call_id
                })
                .expect("uscita validazione correlata");
            assert_eq!(exit["result"]["value"]["outcome"], expected_outcome);
            if expected_outcome == "failed" {
                assert_eq!(exit["result"]["value"]["code"], "usb");
                assert_eq!(
                    exit["result"]["value"]["message"]["value"]["value"],
                    validation_results[index].as_ref().unwrap_err().message()
                );
            } else {
                assert_eq!(
                    exit["result"]["value"]["mount_target"]["value"]["value"],
                    "/media/synthetic"
                );
                assert_eq!(exit["result"]["value"]["filesystem"], filesystem);
                assert_eq!(exit["result"]["value"]["uuid"], uuid);
                assert_eq!(exit["result"]["value"]["available_bytes"], available_bytes);
            }
        }

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn volume_validation_boundaries_and_missing_findmnt_keys_are_traced() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-volume-boundaries-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");

        let target = PathBuf::from("/media/sanikey-synthetic");
        let mut negative_reserve = config(None, &[]);
        negative_reserve.usb.min_free_space_mb = -1;
        let mut overflowing_reserve = config(None, &[]);
        overflowing_reserve.usb.min_free_space_mb = i64::MAX;
        let mut shared_uuid = config(None, &[("SHARED-UUID", true), ("SHARED-UUID", true)]);
        shared_uuid.usb.require_exfat = true;
        let missing_keys_json = br#"{"filesystems":[{"target":"/media/synthetic"}]}"#;

        let (
            negative_result,
            reserve_overflow_result,
            image_overflow_result,
            shared_result,
            parsed,
        ) = session.scoped(|| {
            (
                validate_volume_info(
                    &negative_reserve,
                    &target,
                    0,
                    volume(Some("exfat"), Some("SHARED-UUID"), 2 * 1024 * 1024),
                ),
                validate_volume_info(
                    &overflowing_reserve,
                    &target,
                    0,
                    volume(Some("exfat"), Some("SHARED-UUID"), u64::MAX),
                ),
                validate_volume_info(
                    &config(None, &[]),
                    &target,
                    u64::MAX,
                    volume(Some("exfat"), None, u64::MAX),
                ),
                validate_volume_info(
                    &shared_uuid,
                    &target,
                    1024,
                    volume(Some("exfat"), Some("SHARED-UUID"), 2 * 1024 * 1024),
                ),
                parse_findmnt_output(missing_keys_json),
            )
        });
        drop(session);

        for (result, expected_message) in [
            (
                &negative_result,
                "margine minimo dello spazio USB non valido",
            ),
            (
                &reserve_overflow_result,
                "margine minimo dello spazio USB non valido",
            ),
            (
                &image_overflow_result,
                "spazio richiesto per l'export USB fuori intervallo",
            ),
        ] {
            let error = result
                .as_ref()
                .expect_err("input spazio non valido rifiutato");
            assert_eq!(error.code().as_str(), "usb");
            assert_eq!(error.message(), expected_message);
        }
        let shared_info = shared_result.expect("UUID condiviso valido");
        assert_eq!(shared_info.uuid.as_deref(), Some("SHARED-UUID"));
        assert_eq!(shared_info.filesystem.as_deref(), Some("exfat"));
        assert_eq!(shared_info.available_bytes, 2 * 1024 * 1024);
        let parsed = parsed.expect("payload JSON con chiavi opzionali mancanti");
        assert_eq!(
            parsed.get("target").map(String::as_str),
            Some("/media/synthetic")
        );
        assert_eq!(parsed.get("fstype"), None);
        assert_eq!(parsed.get("uuid"), None);

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        for (function, count) in [
            ("linux_volume::validate_volume_info", 4),
            ("linux_volume::expected_uuid", 1),
            ("linux_volume::is_likely_physical_target", 1),
            ("linux_volume::parse_findmnt_output", 1),
            ("linux_volume::usb_error", 3),
        ] {
            assert_correlated_spans(&records, function, count);
        }

        let validation_entries: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::validate_volume_info"
            })
            .collect();
        let largest_reserve_fragment = format!("min_free_space_mb: {}", i64::MAX);
        let expected_errors = [
            (
                "min_free_space_mb: -1",
                0,
                "margine minimo dello spazio USB non valido",
            ),
            (
                largest_reserve_fragment.as_str(),
                0,
                "margine minimo dello spazio USB non valido",
            ),
            (
                "min_free_space_mb: 1",
                u64::MAX,
                "spazio richiesto per l'export USB fuori intervallo",
            ),
        ];
        for (entry, (config_fragment, image_bytes, expected_message)) in
            validation_entries.iter().take(3).zip(expected_errors)
        {
            let arguments = entry["arguments"]
                .as_array()
                .expect("argomenti validazione");
            let config_text = entry["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("config errore classificata");
            assert!(config_text.contains(config_fragment));
            assert_eq!(arguments[1]["name"], "target");
            assert_eq!(
                arguments[1]["content"]["value"]["value"],
                target.to_string_lossy().as_ref()
            );
            assert_eq!(arguments[2]["name"], "image_bytes");
            assert_eq!(arguments[2]["content"]["value"], image_bytes);
            let call_id = entry["call_id"].as_u64().expect("call_id validazione");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::validate_volume_info"
                        && record["call_id"] == call_id
                })
                .expect("uscita validazione correlata");
            assert_eq!(exit["result"]["value"]["outcome"], "failed");
            assert_eq!(exit["result"]["value"]["code"], "usb");
            assert_eq!(
                exit["result"]["value"]["message"]["value"]["value"],
                expected_message
            );

            let usb_entry = records
                .iter()
                .find(|record| {
                    record["type"] == "function_enter"
                        && record["function"] == "linux_volume::usb_error"
                        && record["parent_call_id"] == call_id
                })
                .expect("ingresso usb_error annidato");
            assert_eq!(
                usb_entry["arguments"][0]["content"]["value"]["value"],
                expected_message
            );
            let usb_call_id = usb_entry["call_id"].as_u64().expect("call_id usb_error");
            let usb_exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == "linux_volume::usb_error"
                        && record["call_id"] == usb_call_id
                })
                .expect("uscita usb_error correlata");
            assert_eq!(usb_exit["result"]["value"]["code"], "usb");
            assert_eq!(
                usb_exit["result"]["value"]["message"]["value"]["value"],
                expected_message
            );
        }

        let shared_entry = validation_entries[3];
        let shared_call_id = shared_entry["call_id"]
            .as_u64()
            .expect("call_id UUID condiviso");
        let shared_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::validate_volume_info"
                    && record["call_id"] == shared_call_id
            })
            .expect("uscita UUID condiviso correlata");
        assert_eq!(shared_exit["result"]["value"]["outcome"], "succeeded");
        assert_eq!(shared_exit["result"]["value"]["uuid"], "SHARED-UUID");
        assert_eq!(shared_exit["result"]["value"]["filesystem"], "exfat");
        assert_eq!(
            shared_exit["result"]["value"]["available_bytes"],
            2 * 1024 * 1024
        );

        let uuid_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::expected_uuid"
            })
            .expect("ingresso UUID condiviso");
        assert_eq!(uuid_entry["parent_call_id"], shared_call_id);
        assert!(
            uuid_entry["arguments"][0]["content"]["value"]["value"]
                .as_str()
                .expect("config UUID classificata")
                .contains("SHARED-UUID")
        );
        assert_eq!(uuid_entry["arguments"][1]["name"], "enforce_person_uuid");
        assert_eq!(uuid_entry["arguments"][1]["content"]["value"], true);
        let uuid_call_id = uuid_entry["call_id"].as_u64().expect("call_id UUID");
        let uuid_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::expected_uuid"
                    && record["call_id"] == uuid_call_id
            })
            .expect("uscita UUID condiviso correlata");
        assert_eq!(uuid_exit["result"]["value"], "SHARED-UUID");

        let parser_entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "linux_volume::parse_findmnt_output"
            })
            .expect("ingresso parser chiavi mancanti");
        assert_eq!(
            parser_entry["arguments"][0]["content"]["value"]["filesystems"][0]["target"],
            "/media/synthetic"
        );
        let parser_call_id = parser_entry["call_id"].as_u64().expect("call_id parser");
        let parser_exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "linux_volume::parse_findmnt_output"
                    && record["call_id"] == parser_call_id
            })
            .expect("uscita parser correlata");
        assert_eq!(parser_exit["result"]["value"]["target"], "/media/synthetic");
        assert_eq!(parser_exit["result"]["value"].get("fstype"), None);
        assert_eq!(parser_exit["result"]["value"].get("uuid"), None);

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    // Fixture sintetiche e directory locale: non è una prova con USB fisica.
    fn synthetic_logging_separates_trace_details_from_events() {
        for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
            let directory = std::env::temp_dir().join(format!(
                "sanikey-linux-volume-{suffix}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let (session, path) =
                Session::create_in_directory_with_level(&directory, Component::Core, level)
                    .expect("sessione sintetica");
            let configured = config(Some("FIXTURE-UUID"), &[("FIXTURE-UUID", true)]);
            let target = PathBuf::from("/media/synthetic");
            let payload = br#"{"filesystems":[{"target":"/media/synthetic","fstype":"exfat","uuid":"FIXTURE-UUID","api_key":"synthetic-findmnt-secret","label":"private-mount-label"}]}"#;
            session.scoped(|| {
                assert_eq!(expected_uuid(&configured, true), Some("FIXTURE-UUID"));
                assert!(is_likely_physical_target(&target));
                assert!(parse_findmnt_output(payload).is_some());
                assert!(
                    find_mount_info(std::env::temp_dir().as_path(), || {
                        Ok(process_output(0, payload, b"synthetic findmnt warning"))
                    })
                    .is_some()
                );
                validate_volume_info(
                    &configured,
                    &target,
                    1024,
                    volume(Some("exfat"), Some("FIXTURE-UUID"), 2 * 1024 * 1024),
                )
                .expect("fixture volume valida");
                assert!(
                    validate_volume_info(
                        &configured,
                        &target,
                        1024,
                        volume(Some("exfat"), Some("OTHER-UUID"), 2 * 1024 * 1024),
                    )
                    .is_err()
                );
            });
            drop(session);

            let contents = fs::read_to_string(&path).expect("log sintetico");
            if level == Level::Trace {
                assert!(contents.contains("linux_volume::expected_uuid"));
                assert!(contents.contains("linux_volume::is_likely_physical_target"));
                assert!(contents.contains("linux_volume::parse_findmnt_output"));
                assert!(contents.contains("linux_volume::find_mount_info"));
                assert!(contents.contains("linux_volume::validate_volume_info"));
                assert!(contents.contains("linux_volume::usb_error"));
                assert!(contents.contains("external_component"));
                assert!(contents.contains("config_version"));
                assert!(contents.contains("Persona sintetica"));
                assert!(contents.contains("FIXTURE-UUID"));
                assert!(contents.contains("private-mount-label"));
                assert!(contents.contains("synthetic findmnt warning"));
                assert!(contents.contains("secret_omitted"));
                assert!(!contents.contains("synthetic-findmnt-secret"));
            } else {
                assert!(!contents.contains("function_enter"));
                assert!(!contents.contains("FIXTURE-UUID"));
                assert!(!contents.contains("Persona sintetica"));
                assert!(!contents.contains("synthetic findmnt warning"));
                assert!(!contents.contains("synthetic-findmnt-secret"));
            }
            fs::remove_file(path).expect("rimozione log sintetico");
            fs::remove_dir_all(directory).expect("rimozione directory sintetica");
        }
    }

    #[test]
    fn findmnt_command_builds_exact_argv_and_traces_quoted_target_without_execution() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-findmnt-command-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let target = PathBuf::from("/tmp/sanikey volume 'quoted target'");

        let command = session.scoped(|| findmnt_command(&target));
        drop(session);

        assert_eq!(command.get_program().to_string_lossy(), "findmnt");
        let actual_args: Vec<_> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            actual_args,
            [
                "--json",
                "--output",
                "TARGET,FSTYPE,UUID",
                "--target",
                "/tmp/sanikey volume 'quoted target'",
            ]
        );

        let contents = fs::read_to_string(&log_path).expect("log Trace sintetico");
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        let function = "linux_volume::findmnt_command";
        assert_correlated_spans(&records, function, 1);
        let entry = records
            .iter()
            .find(|record| record["type"] == "function_enter" && record["function"] == function)
            .expect("ingresso builder findmnt");
        assert_eq!(entry["arguments"][0]["name"], "target");
        assert_eq!(
            entry["arguments"][0]["content"],
            json!(TraceValue::path(&target).to_json())
        );
        assert_eq!(entry["arguments"][1]["name"], "program");
        assert_eq!(entry["arguments"][1]["content"]["value"], "findmnt");
        let expected_argv = json!([
            "--json",
            "--output",
            "TARGET,FSTYPE,UUID",
            "--target",
            TraceValue::path(&target).to_json(),
        ]);
        assert_eq!(entry["arguments"][2]["name"], "argv");
        assert_eq!(entry["arguments"][2]["content"]["value"], expected_argv);
        let call_id = entry["call_id"].as_u64().expect("call_id builder");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit"
                    && record["function"] == function
                    && record["call_id"] == call_id
            })
            .expect("uscita builder correlata");
        assert_eq!(exit["result"]["value"]["program"], "findmnt");
        assert_eq!(exit["result"]["value"]["argv"], expected_argv);

        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }

    #[test]
    fn findmnt_trace_records_exit_streams_and_spawn_errors() {
        let directory = std::env::temp_dir().join(format!(
            "sanikey-linux-findmnt-boundary-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (session, log_path) =
            Session::create_in_directory_with_level(&directory, Component::Core, Level::Trace)
                .expect("sessione Trace sintetica");
        let target = PathBuf::from("/media/synthetic");
        let success_stdout = br#"{"filesystems":[{"target":"/media/synthetic","fstype":"exfat","uuid":"FIXTURE-UUID"}]}"#;
        let success_stderr = b"synthetic findmnt success warning";
        let nonzero_stdout = br#"{"filesystems":[]}"#;
        let nonzero_stderr = b"synthetic findmnt exit failure";

        let success = session.scoped(|| {
            find_mount_info(&target, || {
                Ok(process_output(0, success_stdout, success_stderr))
            })
        });
        let failed_exit = session.scoped(|| {
            find_mount_info(&target, || {
                Ok(process_output(7, nonzero_stdout, nonzero_stderr))
            })
        });
        let failed_spawn = session.scoped(|| {
            find_mount_info(&target, || {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "synthetic findmnt executable missing",
                ))
            })
        });
        drop(session);

        let success = success.expect("fixture findmnt valida");
        assert_eq!(
            success.get("target").map(String::as_str),
            Some("/media/synthetic")
        );
        assert_eq!(success.get("fstype").map(String::as_str), Some("exfat"));
        assert_eq!(
            success.get("uuid").map(String::as_str),
            Some("FIXTURE-UUID")
        );
        assert!(failed_exit.is_none());
        assert!(failed_spawn.is_none());
        let contents = fs::read_to_string(&log_path).expect("log findmnt sintetico");
        assert!(contents.contains("synthetic findmnt success warning"));
        assert!(contents.contains("synthetic findmnt exit failure"));
        assert!(contents.contains("synthetic findmnt executable missing"));
        assert!(contents.contains("\"code\":7"));
        assert!(contents.contains("\"code\":0"));
        assert!(contents.contains("\"outcome\":\"spawn_failed\""));
        assert!(contents.contains("\"error_kind\":\"NotFound\""));
        assert!(contents.contains("external_internal_execution"));
        assert!(contents.contains("external_component"));
        let records: Vec<Value> = contents
            .lines()
            .map(|line| serde_json::from_str(line).expect("record JSON"))
            .collect();
        assert_correlated_spans(&records, "linux_volume::find_mount_info", 3);
        let expected_command = json!([
            "findmnt",
            "--json",
            "--output",
            "TARGET,FSTYPE,UUID",
            "--target",
            {
                "kind": "data",
                "value": {
                    "encoding": "utf8",
                    "value": target.to_str().expect("target sintetico UTF-8"),
                }
            }
        ]);
        let function = "linux_volume::find_mount_info";
        let entries: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "function_enter" && record["function"] == function)
            .collect();
        assert_eq!(entries.len(), 3);
        for (index, entry) in entries.iter().enumerate() {
            let command = entry["arguments"]
                .as_array()
                .expect("argomenti")
                .iter()
                .find(|argument| argument["name"] == "command")
                .expect("argv findmnt");
            assert_eq!(command["content"]["value"], expected_command);

            let call_id = entry["call_id"].as_u64().expect("call_id findmnt");
            let exit = records
                .iter()
                .find(|record| {
                    record["type"] == "function_exit"
                        && record["function"] == function
                        && record["call_id"] == call_id
                })
                .expect("uscita findmnt correlata");
            let result = &exit["result"]["value"];
            match index {
                0 => {
                    assert_eq!(result["process_result"]["outcome"], "process_exited");
                    assert_eq!(result["process_result"]["success"], true);
                    assert_eq!(result["process_result"]["code"], 0);
                    assert_eq!(
                        result["process_result"]["stdout"]["value"]["filesystems"][0]["uuid"],
                        "FIXTURE-UUID"
                    );
                    assert_eq!(
                        result["process_result"]["stderr"]["value"]["value"],
                        "synthetic findmnt success warning"
                    );
                    assert_eq!(
                        result["mount_info"],
                        json!({
                            "target": "/media/synthetic",
                            "fstype": "exfat",
                            "uuid": "FIXTURE-UUID",
                        })
                    );
                }
                1 => {
                    assert_eq!(result["process_result"]["outcome"], "process_exited");
                    assert_eq!(result["process_result"]["success"], false);
                    assert_eq!(result["process_result"]["code"], 7);
                    assert_eq!(
                        result["process_result"]["stdout"]["value"]["filesystems"],
                        json!([])
                    );
                    assert_eq!(
                        result["process_result"]["stderr"]["value"]["value"],
                        "synthetic findmnt exit failure"
                    );
                    assert!(result["mount_info"].is_null());
                }
                2 => {
                    assert_eq!(result["process_result"]["outcome"], "spawn_failed");
                    assert_eq!(result["process_result"]["error_kind"], "NotFound");
                    assert_eq!(
                        result["process_result"]["error"]["value"]["value"],
                        "synthetic findmnt executable missing"
                    );
                    assert!(result["mount_info"].is_null());
                }
                _ => unreachable!("tre fixture findmnt"),
            }
        }
        fs::remove_file(log_path).expect("rimozione log sintetico");
        fs::remove_dir_all(directory).expect("rimozione directory sintetica");
    }
}
