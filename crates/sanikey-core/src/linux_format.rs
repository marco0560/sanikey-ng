//! Formattazione esplicita di un intero dispositivo USB tramite UDisks2.
//!
//! Il modulo non usa shell né invoca strumenti privilegiati. UDisks2 gestisce
//! autorizzazione polkit e serializza le operazioni sul dispositivo.
//!
//! La chiamata di formattazione è distruttiva: l'applicazione chiamante deve
//! presentare identificatore, seriale e capacità e richiedere una conferma
//! esplicita prima di invocarla. Gli errori riportano le fasi già completate.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, Value};

const SERVICE: &str = "org.freedesktop.UDisks2";
const ROOT: &str = "/org/freedesktop/UDisks2";

/// Identità stabile nel contesto del boot per un dispositivo USB intero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxUsbDeviceIdentity {
    /// Nome kernel osservato, per esempio `sdb`.
    pub kernel_name: String,
    /// Major/minor del block device.
    pub device_number: String,
    /// Percorso sysfs canonico che identifica il collegamento fisico corrente.
    pub sysfs_path: PathBuf,
    /// Capacità in byte al momento della selezione.
    pub size_bytes: u64,
    /// Serial number USB fisico, usato per rilevare sostituzioni sullo stesso port.
    pub serial_number: String,
}

/// Destinazione selezionata e nome filesystem richiesto.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxUsbFormatRequest {
    /// Identità restituita dalla discovery, da ricontrollare prima di ogni fase.
    pub device: LinuxUsbDeviceIdentity,
    /// Etichetta exFAT (1..=15 caratteri ASCII ammessi da exFAT).
    pub label: String,
}

/// Fasi completate e fase eventualmente fallita; un errore non annulla le fasi già scritte.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxUsbFormatReport {
    /// Passaggi persistenti completati in ordine.
    pub completed: Vec<LinuxUsbFormatStage>,
}

/// Fasi persistenti del formato GPT/exFAT.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinuxUsbFormatStage {
    /// Smontati i filesystem delle partizioni esistenti.
    Unmounted,
    /// Tabella GPT ricreata, eliminando le partizioni precedenti.
    GptCreated,
    /// Partizione singola estesa creata.
    PartitionCreated,
    /// Partizione formattata exFAT con l’etichetta richiesta.
    ExfatCreated,
}

/// Elenca device USB interi solo quando sono escludibili i backing device di
/// root, boot ed EFI in tutti i namespace dei processi accessibili.
/// Scopre device USB interi escludendo backing device protetti.
pub fn discover_linux_usb_devices() -> Result<Vec<LinuxUsbDeviceIdentity>, String> {
    let sys = Path::new("/sys");
    let mut protected = Vec::new();
    for mountinfo in process_mountinfos(Path::new("/proc"))? {
        protected.extend(protected_sysfs_paths(sys, &mountinfo)?);
    }
    discover_with_protected(sys, protected)
}

fn process_mountinfos(proc_root: &Path) -> Result<Vec<String>, String> {
    let entries =
        fs::read_dir(proc_root).map_err(|e| format!("enumerazione processi non riuscita: {e}"))?;
    let mut snapshots = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("lettura elenco processi fallita: {e}"))?;
        let pid = entry.file_name();
        if pid.to_string_lossy().parse::<u32>().is_err() {
            continue;
        }
        let process_path = entry.path();
        match fs::read_to_string(process_path.join("mountinfo")) {
            Ok(data) if !data.is_empty() => snapshots.push(data),
            // Un mountinfo vuoto non prova che il namespace sia privo di mount:
            // si può ignorare solo un task senza link al namespace.
            Ok(_) => match fs::read_link(process_path.join("ns/mnt")) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                _ => {
                    return Err(format!(
                        "mountinfo del processo {} vuoto e non verificabile",
                        pid.to_string_lossy()
                    ));
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match fs::metadata(&process_path) {
                    Err(disappeared) if disappeared.kind() == std::io::ErrorKind::NotFound => {}
                    _ => {
                        return Err(format!(
                            "mountinfo del processo {} non verificabile: {error}",
                            pid.to_string_lossy()
                        ));
                    }
                }
            }
            Err(error) => {
                return Err(format!(
                    "mountinfo del processo {} non verificabile: {error}",
                    pid.to_string_lossy()
                ));
            }
        }
    }
    if snapshots.is_empty() {
        return Err("nessun namespace mount accessibile".into());
    }
    Ok(snapshots)
}

#[cfg(test)]
fn discover_with(sys: &Path, mountinfo: &Path) -> Result<Vec<LinuxUsbDeviceIdentity>, String> {
    let data =
        fs::read_to_string(mountinfo).map_err(|e| format!("lettura mountinfo fallita: {e}"))?;
    let protected = protected_sysfs_paths(sys, &data)?;
    discover_with_protected(sys, protected)
}

fn discover_with_protected(
    sys: &Path,
    protected: Vec<PathBuf>,
) -> Result<Vec<LinuxUsbDeviceIdentity>, String> {
    let mut devices = Vec::new();
    let entries = fs::read_dir(sys.join("class/block"))
        .map_err(|e| format!("lettura sysfs block fallita: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("lettura entry sysfs fallita: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let base = entry.path();
        if base.join("partition").exists() {
            continue;
        }
        let removable = read_trimmed(&base.join("removable")).unwrap_or_default();
        if removable != "1" {
            continue;
        }
        let canonical = fs::canonicalize(&base)
            .map_err(|e| format!("risoluzione sysfs {name} fallita: {e}"))?;
        if !canonical.to_string_lossy().contains("/usb") {
            continue;
        }
        let Some(serial_number) = usb_serial_number(&base, &canonical) else {
            continue;
        };
        if protected.iter().any(|path| canonical.starts_with(path)) {
            continue;
        }
        let dev = read_trimmed(&base.join("dev"))
            .ok_or_else(|| format!("major/minor assente per {name}"))?;
        let sectors: u64 = read_trimmed(&base.join("size"))
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("dimensione non disponibile per {name}"))?;
        devices.push(LinuxUsbDeviceIdentity {
            kernel_name: name,
            device_number: dev,
            sysfs_path: canonical,
            size_bytes: sectors.saturating_mul(512),
            serial_number,
        });
    }
    devices.sort_by(|a, b| a.kernel_name.cmp(&b.kernel_name));
    Ok(devices)
}

fn protected_sysfs_paths(sys: &Path, data: &str) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for line in data.lines() {
        let mut fields = line.split_whitespace();
        let _id = fields.next();
        let _parent = fields.next();
        let dev = fields.next().unwrap_or_default();
        let _root = fields.next();
        let mount = fields.next().unwrap_or_default().replace("\\040", " ");
        if mount != "/"
            && mount != "/boot"
            && !mount.starts_with("/boot/")
            && mount != "/efi"
            && !mount.starts_with("/efi/")
        {
            continue;
        }
        if dev == "0:0" {
            return Err(format!(
                "impossibile provare il backing device del mount protetto {mount}"
            ));
        }
        protected_stack_devices(sys, dev, &mut std::collections::HashSet::new(), &mut paths)?;
    }
    Ok(paths)
}

fn protected_stack_devices(
    sys: &Path,
    dev: &str,
    visited: &mut std::collections::HashSet<String>,
    paths: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !visited.insert(dev.to_owned()) {
        return Ok(());
    }
    let path = fs::canonicalize(sys.join("dev/block").join(dev))
        .map_err(|e| format!("impossibile risolvere device protetto {dev}: {e}"))?;
    paths.push(if path.join("partition").exists() {
        path.parent().unwrap_or(&path).to_path_buf()
    } else {
        path.clone()
    });
    let slaves = path.join("slaves");
    if slaves.exists() {
        for entry in
            fs::read_dir(slaves).map_err(|e| format!("impossibile leggere slave di {dev}: {e}"))?
        {
            let slave = entry.map_err(|e| format!("lettura slave fallita: {e}"))?;
            let slave_path = fs::canonicalize(slave.path())
                .map_err(|e| format!("risoluzione slave fallita: {e}"))?;
            let slave_dev = read_trimmed(&slave_path.join("dev"))
                .ok_or_else(|| format!("major/minor slave assente per {}", slave_path.display()))?;
            protected_stack_devices(sys, &slave_dev, visited, paths)?;
        }
    }
    Ok(())
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

/// Trova il seriale sul device USB fisico, anche quando il disco è esposto via SCSI.
fn usb_serial_number(block: &Path, canonical: &Path) -> Option<String> {
    read_trimmed(&block.join("device/serial"))
        .filter(|value| !value.is_empty())
        .or_else(|| {
            canonical.ancestors().find_map(|ancestor| {
                if ancestor.join("idVendor").is_file() && ancestor.join("idProduct").is_file() {
                    read_trimmed(&ancestor.join("serial")).filter(|value| !value.is_empty())
                } else {
                    None
                }
            })
        })
}

/// Formatta il dispositivo selezionato con GPT, una partizione exFAT e label.
/// Le fasi non sono transazionali: ogni errore riporta le fasi già completate.
/// Formatta il dispositivo con GPT e una partizione exFAT.
///
/// Questa operazione cancella l'intero dispositivo. Deve essere eseguita solo
/// dopo una conferma esplicita dell'utente sulla destinazione mostrata.
pub fn format_linux_usb(request: &LinuxUsbFormatRequest) -> Result<LinuxUsbFormatReport, String> {
    validate_label(&request.label)?;
    let connection = Connection::system()
        .map_err(|e| format!("connessione UDisks2/polkit non disponibile: {e}"))?;
    format_using(request, &connection)
}

fn format_using(
    request: &LinuxUsbFormatRequest,
    connection: &Connection,
) -> Result<LinuxUsbFormatReport, String> {
    let mut backend = UDisksBackend { connection };
    format_with_backend(request, &mut backend)
}

/// Operazioni e controlli richiesti dalle fasi di formattazione USB.
trait FormatBackend {
    fn revalidate(&mut self, expected: &LinuxUsbDeviceIdentity) -> Result<(), String>;
    fn mounted_blocks(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<Vec<String>, String>;
    fn unmount(&mut self, kernel_name: &str) -> Result<(), String>;
    fn ensure_clear(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<(), String>;
    fn create_gpt(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<(), String>;
    fn create_partition(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<String, String>;
    fn validate_partition_target(
        &mut self,
        device: &LinuxUsbDeviceIdentity,
        partition_path: &str,
    ) -> Result<(), String>;
    fn format_exfat(&mut self, partition_path: &str, label: &str) -> Result<(), String>;
    fn verify_exfat(
        &mut self,
        device: &LinuxUsbDeviceIdentity,
        partition_path: &str,
        label: &str,
    ) -> Result<(), String>;
}

struct UDisksBackend<'a> {
    connection: &'a Connection,
}

/// Esegue i controlli locali e le operazioni di formattazione tramite UDisks2.
impl FormatBackend for UDisksBackend<'_> {
    fn revalidate(&mut self, expected: &LinuxUsbDeviceIdentity) -> Result<(), String> {
        verify_identity(expected, &discover_linux_usb_devices()?)?;
        let path = format!("{ROOT}/block_devices/{}", expected.kernel_name);
        let proxy = Proxy::new(
            self.connection,
            SERVICE,
            path.as_str(),
            "org.freedesktop.UDisks2.Block",
        )
        .map_err(|e| format!("proxy UDisks2 fallita: {e}"))?;
        verify_udisks_device(&proxy, expected)
    }
    fn mounted_blocks(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<Vec<String>, String> {
        let children = partition_children(device)?;
        reject_active_holders(device, &children)?;
        let mounted = mounted_device_numbers_all(Path::new("/proc"))?;
        let mut names = Vec::new();
        if mounted.contains(&device.device_number) {
            names.push(device.kernel_name.clone());
        }
        for child in children {
            let dev = read_trimmed(&Path::new("/sys/class/block").join(&child).join("dev"))
                .ok_or_else(|| format!("identità major/minor assente per la partizione {child}"))?;
            if mounted.contains(&dev) {
                names.push(child);
            }
        }
        Ok(names)
    }
    fn unmount(&mut self, kernel_name: &str) -> Result<(), String> {
        let mut report = LinuxUsbFormatReport {
            completed: Vec::new(),
        };
        unmount_block(self.connection, kernel_name, &mut report)
    }
    fn ensure_clear(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<(), String> {
        self.revalidate(device)?;
        if self.mounted_blocks(device)?.is_empty() {
            Ok(())
        } else {
            Err(
                "un mount o holder è comparso durante la preparazione; formattazione annullata"
                    .into(),
            )
        }
    }
    fn create_gpt(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<(), String> {
        self.ensure_clear(device)?;
        self.revalidate(device)?;
        let path = format!("{ROOT}/block_devices/{}", device.kernel_name);
        let proxy = Proxy::new(
            self.connection,
            SERVICE,
            path.as_str(),
            "org.freedesktop.UDisks2.Block",
        )
        .map_err(|e| format!("proxy UDisks2 fallita: {e}"))?;
        let _: () = proxy
            .call("Format", &("gpt", HashMap::<String, Value<'_>>::new()))
            .map_err(|e| format!("creazione GPT fallita: {e}"))?;
        Ok(())
    }
    fn create_partition(&mut self, device: &LinuxUsbDeviceIdentity) -> Result<String, String> {
        let path = format!("{ROOT}/block_devices/{}", device.kernel_name);
        let table = Proxy::new(
            self.connection,
            SERVICE,
            path.as_str(),
            "org.freedesktop.UDisks2.PartitionTable",
        )
        .map_err(|e| format!("proxy tabella UDisks2 fallita: {e}"))?;
        let child: OwnedObjectPath = table
            .call(
                "CreatePartition",
                &(
                    0_u64,
                    0_u64,
                    "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7",
                    "",
                    HashMap::<String, Value<'_>>::new(),
                ),
            )
            .map_err(|e| format!("creazione partizione fallita: {e}"))?;
        Ok(child.to_string())
    }
    fn format_exfat(&mut self, partition_path: &str, label: &str) -> Result<(), String> {
        let proxy = Proxy::new(
            self.connection,
            SERVICE,
            partition_path,
            "org.freedesktop.UDisks2.Block",
        )
        .map_err(|e| format!("proxy partizione fallita: {e}"))?;
        let mut options = HashMap::<String, Value<'_>>::new();
        options.insert("label".into(), Value::from(label));
        let _: () = proxy
            .call("Format", &("exfat", options))
            .map_err(|e| format!("formattazione exFAT fallita: {e}"))?;
        Ok(())
    }
    fn validate_partition_target(
        &mut self,
        device: &LinuxUsbDeviceIdentity,
        partition_path: &str,
    ) -> Result<(), String> {
        let children = partition_children(device)?;
        validate_single_partition(&children, partition_path)
    }
    fn verify_exfat(
        &mut self,
        device: &LinuxUsbDeviceIdentity,
        partition_path: &str,
        label: &str,
    ) -> Result<(), String> {
        let children = partition_children(device)?;
        validate_single_partition(&children, partition_path)?;
        let proxy = Proxy::new(
            self.connection,
            SERVICE,
            partition_path,
            "org.freedesktop.UDisks2.Block",
        )
        .map_err(|e| format!("proxy verifica filesystem fallita: {e}"))?;
        let fs_type: String = proxy
            .get_property("IdType")
            .map_err(|e| format!("readback tipo filesystem fallito: {e}"))?;
        let fs_label: String = proxy
            .get_property("IdLabel")
            .map_err(|e| format!("readback label fallito: {e}"))?;
        let partition = Proxy::new(
            self.connection,
            SERVICE,
            partition_path,
            "org.freedesktop.UDisks2.Partition",
        )
        .map_err(|e| format!("proxy readback partizione fallita: {e}"))?;
        let partition_type: String = partition
            .get_property("Type")
            .map_err(|e| format!("readback tipo GPT fallito: {e}"))?;
        let offset: u64 = partition
            .get_property("Offset")
            .map_err(|e| format!("readback offset partizione fallito: {e}"))?;
        let size: u64 = partition
            .get_property("Size")
            .map_err(|e| format!("readback dimensione partizione fallito: {e}"))?;
        if fs_type.eq_ignore_ascii_case("exfat")
            && fs_label == label
            && partition_type.eq_ignore_ascii_case("EBD0A0A2-B9E5-4433-87C0-68B6B72699C7")
            && partition_fills_disk(device.size_bytes, offset, size)
        {
            Ok(())
        } else {
            Err("readback exFAT/GPT/label non coincide con i valori richiesti".into())
        }
    }
}

/// Ammette solo spazio marginale per GPT e allineamento alle estremità.
fn partition_fills_disk(disk_size: u64, offset: u64, size: u64) -> bool {
    const ALIGNMENT_ALLOWANCE: u64 = 16 * 1024 * 1024;
    size > 0
        && offset > 0
        && offset <= ALIGNMENT_ALLOWANCE
        && offset
            .checked_add(size)
            .is_some_and(|end| end <= disk_size && disk_size - end <= ALIGNMENT_ALLOWANCE)
}

fn format_with_backend(
    request: &LinuxUsbFormatRequest,
    backend: &mut impl FormatBackend,
) -> Result<LinuxUsbFormatReport, String> {
    let mut report = LinuxUsbFormatReport {
        completed: Vec::new(),
    };
    backend.revalidate(&request.device)?;
    let mounted = backend.mounted_blocks(&request.device)?;
    for name in mounted {
        backend.revalidate(&request.device)?;
        backend.unmount(&name).map_err(|e| {
            format!("smontaggio {name} fallito; nessuna formattazione avviata: {e}")
        })?;
        if !report.completed.contains(&LinuxUsbFormatStage::Unmounted) {
            report.completed.push(LinuxUsbFormatStage::Unmounted);
        }
    }
    backend.revalidate(&request.device)?;
    backend
        .ensure_clear(&request.device)
        .map_err(|e| format!("preflight immediato prima di GPT fallito: {e}"))?;
    backend.revalidate(&request.device)?;
    backend.create_gpt(&request.device).map_err(|e| {
        format!(
            "creazione GPT fallita; completate={:?}: {e}",
            report.completed
        )
    })?;
    report.completed.push(LinuxUsbFormatStage::GptCreated);
    backend.revalidate(&request.device)?;
    let partition_path = backend.create_partition(&request.device).map_err(|e| {
        format!(
            "creazione partizione fallita; completate={:?}: {e}",
            report.completed
        )
    })?;
    report.completed.push(LinuxUsbFormatStage::PartitionCreated);
    backend.revalidate(&request.device)?;
    backend
        .validate_partition_target(&request.device, &partition_path)
        .map_err(|e| {
            format!(
                "target partizione non valido; completate={:?}: {e}",
                report.completed
            )
        })?;
    backend.revalidate(&request.device)?;
    backend
        .format_exfat(&partition_path, &request.label)
        .map_err(|e| {
            format!(
                "formattazione exFAT fallita; completate={:?}: {e}",
                report.completed
            )
        })?;
    report.completed.push(LinuxUsbFormatStage::ExfatCreated);
    backend.revalidate(&request.device)?;
    backend
        .verify_exfat(&request.device, &partition_path, &request.label)
        .map_err(|e| {
            format!(
                "readback filesystem fallito; fasi tentate={:?}: {e}",
                report.completed
            )
        })?;
    Ok(report)
}

fn reject_active_holders(
    device: &LinuxUsbDeviceIdentity,
    children: &[String],
) -> Result<(), String> {
    let candidates = std::iter::once(device.kernel_name.clone()).chain(children.iter().cloned());
    for name in candidates {
        let holders = Path::new("/sys/class/block").join(&name).join("holders");
        let entries = fs::read_dir(&holders)
            .map_err(|e| format!("impossibile verificare holder di {name}: {e}"))?;
        if entries.into_iter().next().is_some() {
            return Err(format!(
                "il dispositivo USB ha mapping/holder attivi su {name}; chiuderli prima della formattazione"
            ));
        }
    }
    Ok(())
}

fn unmount_block(
    connection: &Connection,
    kernel_name: &str,
    report: &mut LinuxUsbFormatReport,
) -> Result<(), String> {
    let path = format!("{ROOT}/block_devices/{kernel_name}");
    let fs_proxy = Proxy::new(
        connection,
        SERVICE,
        path.as_str(),
        "org.freedesktop.UDisks2.Filesystem",
    )
    .map_err(|e| format!("proxy filesystem UDisks2 fallita per {kernel_name}: {e}"))?;
    let _: () = fs_proxy
        .call("Unmount", &(HashMap::<String, Value<'_>>::new(),))
        .map_err(|e| {
            format!(
                "smontaggio {kernel_name} fallito; completate={:?}: {e}",
                report.completed
            )
        })?;
    if !report.completed.contains(&LinuxUsbFormatStage::Unmounted) {
        report.completed.push(LinuxUsbFormatStage::Unmounted);
    }
    Ok(())
}

fn verify_udisks_device(
    proxy: &Proxy<'_>,
    expected: &LinuxUsbDeviceIdentity,
) -> Result<(), String> {
    let device: Vec<u8> = proxy
        .get_property("Device")
        .map_err(|e| format!("lettura device UDisks2 fallita: {e}"))?;
    let device = String::from_utf8_lossy(&device)
        .trim_end_matches('\0')
        .to_owned();
    if device == format!("/dev/{}", expected.kernel_name) {
        Ok(())
    } else {
        Err(
            "device UDisks2 non coincide con l’identità USB selezionata; operazione interrotta"
                .into(),
        )
    }
}

fn partition_children(device: &LinuxUsbDeviceIdentity) -> Result<Vec<String>, String> {
    partition_children_at(Path::new("/sys/class/block"), device)
}

fn partition_children_at(
    sys_block: &Path,
    device: &LinuxUsbDeviceIdentity,
) -> Result<Vec<String>, String> {
    let base = sys_block.join(&device.kernel_name);
    let entries = fs::read_dir(base).map_err(|e| format!("lettura partizioni fallita: {e}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("lettura entry partizione fallita: {e}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "nome partizione sysfs non UTF-8".to_owned())?;
        match fs::metadata(sys_block.join(&name).join("partition")) {
            Ok(_) => names.push(name),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("lettura tipo partizione {name} fallita: {error}")),
        }
    }
    names.sort();
    Ok(names)
}

fn validate_single_partition(children: &[String], partition_path: &str) -> Result<(), String> {
    let requested_name = partition_path.rsplit('/').next().unwrap_or_default();
    let expected_path = format!("{ROOT}/block_devices/{requested_name}");
    if children.len() == 1 && children[0] == requested_name && partition_path == expected_path {
        Ok(())
    } else {
        Err(format!(
            "readback GPT non valido: path={requested_name}, partizioni rilevate={}",
            children.len()
        ))
    }
}

fn mounted_device_numbers(data: &str) -> std::collections::HashSet<String> {
    data.lines()
        .filter_map(|line| line.split_whitespace().nth(2).map(str::to_owned))
        .collect()
}

fn mounted_device_numbers_all(
    proc_root: &Path,
) -> Result<std::collections::HashSet<String>, String> {
    let mut mounted = std::collections::HashSet::new();
    for data in process_mountinfos(proc_root)? {
        mounted.extend(mounted_device_numbers(&data));
    }
    Ok(mounted)
}

fn verify_identity(
    expected: &LinuxUsbDeviceIdentity,
    current: &[LinuxUsbDeviceIdentity],
) -> Result<(), String> {
    if current.iter().any(|item| item == expected) {
        Ok(())
    } else {
        Err("identità USB cambiata o device non più sicuro; operazione interrotta".into())
    }
}

fn validate_label(label: &str) -> Result<(), String> {
    if !label.is_empty()
        && label.len() <= 15
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        Ok(())
    } else {
        Err("nome exFAT non valido: usare 1–15 caratteri ASCII alfanumerici, _ o -".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn partition_geometry_rejects_partial_or_overflowing_layouts() {
        const MIB: u64 = 1024 * 1024;
        assert!(super::partition_fills_disk(1024 * MIB, MIB, 1022 * MIB));
        assert!(!super::partition_fills_disk(1024 * MIB, MIB, 500 * MIB));
        assert!(!super::partition_fills_disk(1024 * MIB, 0, 1023 * MIB));
        assert!(!super::partition_fills_disk(u64::MAX, 1, u64::MAX));
    }
    use super::*;
    use std::os::unix::fs::symlink;

    #[derive(Default)]
    struct MockBackend {
        events: Vec<String>,
        fail_at: Option<&'static str>,
        invalidate_at: Option<usize>,
    }
    /// Registra le fasi e consente di simulare un errore selezionato.
    impl MockBackend {
        fn step(&mut self, name: &'static str) -> Result<(), String> {
            self.events.push(name.into());
            if self.fail_at == Some(name) {
                Err(format!("mock {name} failure"))
            } else {
                Ok(())
            }
        }
    }
    /// Simula i controlli e le scritture senza accedere a dispositivi reali.
    impl FormatBackend for MockBackend {
        fn revalidate(&mut self, _: &LinuxUsbDeviceIdentity) -> Result<(), String> {
            let count = self
                .events
                .iter()
                .filter(|event| event.as_str() == "revalidate")
                .count()
                + 1;
            self.events.push("revalidate".into());
            if self.invalidate_at == Some(count) {
                Err("mock identity changed".into())
            } else {
                Ok(())
            }
        }
        fn mounted_blocks(&mut self, _: &LinuxUsbDeviceIdentity) -> Result<Vec<String>, String> {
            self.step("discover")?;
            Ok(vec!["sdb1".into()])
        }
        fn unmount(&mut self, _: &str) -> Result<(), String> {
            self.step("unmount")
        }
        fn ensure_clear(&mut self, _: &LinuxUsbDeviceIdentity) -> Result<(), String> {
            self.step("clear")
        }
        fn create_gpt(&mut self, _: &LinuxUsbDeviceIdentity) -> Result<(), String> {
            self.step("gpt")
        }
        fn create_partition(&mut self, _: &LinuxUsbDeviceIdentity) -> Result<String, String> {
            self.step("partition")?;
            Ok("/mock/partition".into())
        }
        fn validate_partition_target(
            &mut self,
            _: &LinuxUsbDeviceIdentity,
            _: &str,
        ) -> Result<(), String> {
            self.step("partition_target")
        }
        fn format_exfat(&mut self, _: &str, _: &str) -> Result<(), String> {
            self.step("exfat")
        }
        fn verify_exfat(
            &mut self,
            _: &LinuxUsbDeviceIdentity,
            _: &str,
            _: &str,
        ) -> Result<(), String> {
            self.step("readback")
        }
    }

    fn request() -> LinuxUsbFormatRequest {
        LinuxUsbFormatRequest {
            device: LinuxUsbDeviceIdentity {
                kernel_name: "sdb".into(),
                device_number: "8:16".into(),
                sysfs_path: "/sys/devices/usb1/sdb".into(),
                size_bytes: 4096,
                serial_number: "synthetic-serial".into(),
            },
            label: "SaniKey".into(),
        }
    }

    #[test]
    fn mock_backend_runs_full_format_and_readback_sequence() {
        let mut backend = MockBackend::default();
        let result = format_with_backend(&request(), &mut backend).unwrap();
        assert_eq!(
            result.completed,
            vec![
                LinuxUsbFormatStage::Unmounted,
                LinuxUsbFormatStage::GptCreated,
                LinuxUsbFormatStage::PartitionCreated,
                LinuxUsbFormatStage::ExfatCreated
            ]
        );
        assert_eq!(
            backend.events,
            [
                "revalidate",
                "discover",
                "revalidate",
                "unmount",
                "revalidate",
                "clear",
                "revalidate",
                "gpt",
                "revalidate",
                "partition",
                "revalidate",
                "partition_target",
                "revalidate",
                "exfat",
                "revalidate",
                "readback"
            ]
        );
    }

    #[test]
    fn mock_backend_stops_mutations_when_identity_changes_after_unmount() {
        let mut backend = MockBackend {
            invalidate_at: Some(3),
            ..Default::default()
        };
        assert!(
            format_with_backend(&request(), &mut backend)
                .unwrap_err()
                .contains("identity changed")
        );
        assert_eq!(
            backend.events,
            [
                "revalidate",
                "discover",
                "revalidate",
                "unmount",
                "revalidate"
            ]
        );
    }

    #[test]
    fn mock_backend_stops_at_each_failed_mutation_without_following_writes() {
        for (failure, tail) in [
            ("unmount", vec!["unmount"]),
            ("clear", vec!["clear"]),
            ("gpt", vec!["gpt"]),
            ("partition", vec!["partition"]),
            ("partition_target", vec!["partition_target"]),
            ("exfat", vec!["exfat"]),
            ("readback", vec!["readback"]),
        ] {
            let mut backend = MockBackend {
                fail_at: Some(failure),
                ..Default::default()
            };
            assert!(format_with_backend(&request(), &mut backend).is_err());
            assert_eq!(
                backend.events.last().map(String::as_str),
                tail.last().copied()
            );
            assert!(
                !backend
                    .events
                    .iter()
                    .skip_while(|event| event.as_str() != failure)
                    .skip(1)
                    .any(
                        |event| ["gpt", "partition", "exfat", "readback"].contains(&event.as_str())
                    )
            );
        }
    }

    fn temp_root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sanikey-usb-format-test-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn mountinfo_reads_all_processes_without_namespace_access() {
        let root = temp_root();
        fs::create_dir_all(root.join("100")).unwrap();
        fs::create_dir_all(root.join("200")).unwrap();
        fs::write(
            root.join("100/mountinfo"),
            "1 0 8:0 / / rw - ext4 /dev/sda rw\n",
        )
        .unwrap();
        fs::write(
            root.join("200/mountinfo"),
            "2 0 8:16 / /boot rw - vfat /dev/sdb rw\n",
        )
        .unwrap();
        let snapshots = process_mountinfos(&root).unwrap();
        assert_eq!(snapshots.len(), 2);
        let mounted = mounted_device_numbers_all(&root).unwrap();
        assert_eq!(mounted, ["8:0".into(), "8:16".into()].into_iter().collect());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mountinfo_unreadable_or_missing_fails_closed() {
        let root = temp_root();
        fs::create_dir_all(root.join("100")).unwrap();
        fs::write(
            root.join("100/mountinfo"),
            "1 0 8:0 / / rw - ext4 /dev/sda rw\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("200/mountinfo")).unwrap();
        assert!(process_mountinfos(&root).unwrap_err().contains("200"));
        fs::remove_dir(root.join("200/mountinfo")).unwrap();
        assert!(process_mountinfos(&root).unwrap_err().contains("200"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_mountinfo_with_namespace_fails_closed() {
        let root = temp_root();
        fs::create_dir_all(root.join("100/ns")).unwrap();
        fs::write(root.join("100/mountinfo"), "").unwrap();
        symlink("mnt:[123]", root.join("100/ns/mnt")).unwrap();
        fs::create_dir_all(root.join("200")).unwrap();
        fs::write(
            root.join("200/mountinfo"),
            "1 0 8:0 / / rw - ext4 /dev/sda rw\n",
        )
        .unwrap();
        assert!(process_mountinfos(&root).unwrap_err().contains("100"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn partition_readback_requires_exactly_one_expected_child_and_propagates_sysfs_errors() {
        let expected = "/org/freedesktop/UDisks2/block_devices/sdb1";
        assert!(validate_single_partition(&["sdb1".into()], expected).is_ok());
        assert!(validate_single_partition(&["sdb1".into(), "sdb2".into()], expected).is_err());
        assert!(validate_single_partition(&["sdb2".into()], expected).is_err());
        assert!(validate_single_partition(&["sdb1".into()], "/other/sdb1").is_err());
        let device = request().device;
        let root = temp_root();
        assert!(partition_children_at(&root, &device).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    static TEMP_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    #[test]
    fn protected_mount_resolution_follows_dm_slave_to_physical_usb() {
        let root = temp_root();
        let sys = root.join("sys");
        let phys = sys.join("devices/usb1/sda");
        let dm = sys.join("devices/virtual/block/dm-0");
        fs::create_dir_all(phys.join("slaves")).unwrap();
        fs::create_dir_all(dm.join("slaves")).unwrap();
        fs::write(phys.join("dev"), "8:0\n").unwrap();
        fs::write(dm.join("dev"), "253:0\n").unwrap();
        fs::create_dir_all(sys.join("dev/block")).unwrap();
        symlink(&phys, sys.join("dev/block/8:0")).unwrap();
        symlink(&dm, sys.join("dev/block/253:0")).unwrap();
        symlink(&phys, dm.join("slaves/sda")).unwrap();
        let mounts = root.join("mountinfo");
        fs::write(&mounts, "36 25 253:0 / / rw - ext4 /dev/dm-0 rw\n").unwrap();
        let protected = protected_sysfs_paths(&sys, &fs::read_to_string(&mounts).unwrap()).unwrap();
        assert!(protected.iter().any(|path| path == &phys));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn protected_mount_resolution_fails_closed_when_backing_is_unknown() {
        let root = temp_root();
        let sys = root.join("sys");
        fs::create_dir_all(&sys).unwrap();
        let mounts = root.join("mountinfo");
        fs::write(&mounts, "36 25 253:0 / / rw - ext4 /dev/dm-0 rw\n").unwrap();
        assert!(protected_sysfs_paths(&sys, &fs::read_to_string(&mounts).unwrap()).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn protected_mounts_use_mount_point_instead_of_filesystem_root() {
        let root = temp_root();
        let sys = root.join("sys");
        let disk = sys.join("devices/usb1/sda");
        fs::create_dir_all(&disk).unwrap();
        fs::create_dir_all(sys.join("dev/block")).unwrap();
        symlink(&disk, sys.join("dev/block/8:0")).unwrap();
        // The unprotected mount has root=/; the protected mount has root=/subdir.
        let data = "1 0 8:99 / /media/usb rw - ext4 /dev/other rw\n\
                    2 0 8:0 /subdir /boot/efi rw - vfat /dev/sda rw\n";
        assert_eq!(protected_sysfs_paths(&sys, data).unwrap(), [disk]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn usb_serial_is_found_on_physical_usb_ancestor_for_scsi_disks() {
        let root = temp_root();
        let usb = root.join("usb1/1-3");
        let block = usb.join("1-3:1.0/host6/target6/6:0:0:0/block/sdd");
        fs::create_dir_all(&block).unwrap();
        fs::write(usb.join("idVendor"), "1234").unwrap();
        fs::write(usb.join("idProduct"), "5678").unwrap();
        fs::write(usb.join("serial"), "synthetic-serial\n").unwrap();
        assert_eq!(
            usb_serial_number(&block, &block).as_deref(),
            Some("synthetic-serial")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discovery_excludes_usb_root_and_keeps_other_usb_device() {
        let root = temp_root();
        let sys = root.join("sys");
        let root_disk = sys.join("devices/platform/usb1/sda");
        let other_disk = sys.join("devices/platform/usb2/sdb");
        for (disk, dev) in [(&root_disk, "8:0"), (&other_disk, "8:16")] {
            fs::create_dir_all(disk.join("device")).unwrap();
            fs::write(disk.join("removable"), "1\n").unwrap();
            fs::write(disk.join("dev"), format!("{dev}\n")).unwrap();
            fs::write(disk.join("size"), "8\n").unwrap();
            fs::write(disk.join("device/serial"), format!("serial-{dev}\n")).unwrap();
        }
        fs::create_dir_all(sys.join("class/block")).unwrap();
        fs::create_dir_all(sys.join("dev/block")).unwrap();
        symlink(&root_disk, sys.join("class/block/sda")).unwrap();
        symlink(&other_disk, sys.join("class/block/sdb")).unwrap();
        symlink(&root_disk, sys.join("dev/block/8:0")).unwrap();
        let mounts = root.join("mountinfo");
        fs::write(
            &mounts,
            "36 25 8:0 / /boot/firmware rw - vfat /dev/sda rw\n",
        )
        .unwrap();
        let found = discover_with(&sys, &mounts).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|d| d.kernel_name.as_str())
                .collect::<Vec<_>>(),
            ["sdb"]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn labels_are_bounded_and_shell_independent() {
        assert!(validate_label("SaniKey-USB").is_ok());
        assert!(validate_label("15_chars_label").is_ok());
        assert!(validate_label("name with spaces").is_err());
        assert!(validate_label("$(touch x)").is_err());
        assert!(validate_label("sixteen_char_lbl").is_err());
        assert!(validate_label("").is_err());
    }
    #[test]
    fn identity_revalidation_rejects_replaced_or_changed_device() {
        let id = LinuxUsbDeviceIdentity {
            kernel_name: "sdb".into(),
            device_number: "8:16".into(),
            sysfs_path: "/sys/devices/usb1/sdb".into(),
            size_bytes: 4096,
            serial_number: "synthetic-serial".into(),
        };
        assert!(verify_identity(&id, std::slice::from_ref(&id)).is_ok());
        let mut changed = id.clone();
        changed.device_number = "8:32".into();
        assert!(verify_identity(&id, &[changed]).is_err());
    }
}
