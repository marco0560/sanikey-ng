//! Fixture sintetiche per la copia verificata delle immagini USB.

#[test]
fn usb_error_projection_keeps_explicit_secret_classification() {
    use crate::operation::{ErrorCode, OperationError};
    let secret = "SYNTHETIC-CLASSIFIED-USB-SECRET";
    let error = OperationError::new_secret(ErrorCode::Usb, secret);
    let encoded = super::trace_error(&error).to_json().to_string();
    assert!(!encoded.contains(secret));
    assert!(encoded.contains("secret_omitted"));
}

#[cfg(target_os = "linux")]
use super::{mirror_validated_txt_image_on_linux_volume, source_directory_bytes};

use super::{
    CopyMode, UsbCopyStrategy, absolute_path, empty_result, ensure_target_disjoint_from_config,
    localized_usb_error, mirror_directory, mirror_directory_with_strategy,
    mirror_validated_txt_image, normalize, paths_overlap, reject_symlink_image_root, resolve_path,
    rsync_executable, trace_error, trace_usb_copy_value, usb_error, wrapped_validation_error,
};
use crate::config::{
    AccountsConfig, IngestionConfig, PersonConfig, SearchConfig, UiConfig, UsbConfig,
};
use crate::operation::{
    CancellationToken, ErrorCode, LocalizedMessage, OperationError, OperationEvent,
    OperationLocale, OperationMessageId, OperationOutcome, OperationPhase, OperationRun,
    run_operation_with_trace_result,
};
use crate::simulated_export::{export_txt_simulation, validate_txt_simulation};
use serde_json::{Value, json};
use sha2::Digest;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

#[test]
fn wrapped_usb_validation_preserves_nested_localization_and_raw_message() {
    let cases = [
        (
            "immagine USB sorgente non valida: ",
            "immagine USB sorgente non valida: errore di validazione sintetico",
            "image USB source invalide : erreur de validation synthétique",
            "usb.copy.source_image_invalid",
        ),
        (
            "copia USB non valida: ",
            "copia USB non valida: errore di validazione sintetico",
            "copie USB invalide : erreur de validation synthétique",
            "usb.copy.result_invalid",
        ),
        (
            "preflight volume Linux fallito: ",
            "preflight volume Linux fallito: errore di validazione sintetico",
            "échec du contrôle préalable du volume Linux : erreur de validation synthétique",
            "usb.copy.linux_preflight_failed",
        ),
        (
            "verifica finale volume Linux fallita: ",
            "verifica finale volume Linux fallita: errore di validazione sintetico",
            "échec de la vérification finale du volume Linux : erreur de validation synthétique",
            "usb.copy.linux_final_check_failed",
        ),
    ];
    for (prefix, italian, french, id) in cases {
        let child = OperationError::new_with_localized_message(
            ErrorCode::Configuration,
            "errore di validazione sintetico",
            LocalizedMessage::new(OperationMessageId::new("test.validation.failure"))
                .with_template(OperationLocale::ITALIAN, "errore di validazione sintetico")
                .with_template(OperationLocale::FRENCH, "erreur de validation synthétique")
                .with_template(OperationLocale::ENGLISH, "synthetic validation error")
                .with_template(OperationLocale::GERMAN, "synthetischer Validierungsfehler")
                .with_template(OperationLocale::SPANISH, "error de validación sintético")
                .with_template(OperationLocale::CHINESE, "合成验证错误")
                .with_template(OperationLocale::ARABIC, "خطأ تحقق اصطناعي"),
        );
        let wrapped = wrapped_validation_error(prefix, child);

        assert_eq!(wrapped.message(), italian);
        assert_eq!(wrapped.to_string(), wrapped.message());
        assert_eq!(
            wrapped
                .localized_message(OperationLocale::ITALIAN)
                .as_deref(),
            Some(italian)
        );
        assert_eq!(
            wrapped
                .localized_message(OperationLocale::FRENCH)
                .as_deref(),
            Some(french)
        );
        for (locale, translated_cause) in translated_usb_locales().into_iter().zip([
            "synthetic validation error",
            "synthetischer Validierungsfehler",
            "error de validación sintético",
            "合成验证错误",
            "خطأ تحقق اصطناعي",
        ]) {
            let rendered = wrapped
                .localized_message(locale)
                .expect("translated wrapper template");
            assert!(rendered.ends_with(translated_cause));
            assert!(!rendered.contains("errore di validazione sintetico"));
            assert!(!rendered.starts_with(prefix));
        }
        assert_eq!(
            wrapped
                .nested_error("cause")
                .unwrap()
                .localized_message_id()
                .map(OperationMessageId::as_str),
            Some("test.validation.failure")
        );
        assert_eq!(
            super::trace_error(&wrapped).to_json(),
            super::trace_error(&usb_error(italian)).to_json()
        );
        assert_eq!(
            wrapped
                .localized_message_id()
                .map(OperationMessageId::as_str),
            Some(id)
        );
    }
}

#[test]
fn usb_filesystem_error_localizes_context_and_keeps_raw_detail() {
    let path = Path::new("/synthetic/image");
    let error = super::filesystem_error(
        "immagine sorgente non leggibile",
        path,
        std::io::Error::other("synthetic I/O failure"),
    );

    assert_eq!(
        error.message(),
        "immagine sorgente non leggibile /synthetic/image: synthetic I/O failure"
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some("image source illisible /synthetic/image : synthetic I/O failure")
    );
}

#[test]
fn usb_copy_error_arguments_are_opaque() {
    let path_value = "usb.copy.destination_is_symlink";
    let error = localized_usb_error(
        format!("la destinazione è un link simbolico: {path_value}"),
        "usb.copy.destination_is_symlink",
        "la destinazione è un link simbolico: {path}",
        "la destination est un lien symbolique : {path}",
        &[("path", path_value.to_owned())],
    );

    assert_eq!(
        error.message(),
        "la destinazione è un link simbolico: usb.copy.destination_is_symlink"
    );
    assert_eq!(
        error.localized_message(OperationLocale::FRENCH).as_deref(),
        Some("la destination est un lien symbolique : usb.copy.destination_is_symlink")
    );
}

#[test]
fn all_usb_copy_filesystem_contexts_have_localized_descriptors() {
    let contexts = [
        (
            "immagine sorgente non leggibile",
            "usb.copy.fs.source_image_unreadable",
        ),
        (
            "file immagine non leggibile",
            "usb.copy.fs.image_file_unreadable",
        ),
        (
            "impossibile creare la destinazione",
            "usb.copy.fs.destination_create_failed",
        ),
        (
            "impossibile creare una directory immagine",
            "usb.copy.fs.image_directory_create_failed",
        ),
        (
            "impossibile creare una directory destinazione",
            "usb.copy.fs.destination_directory_create_failed",
        ),
        (
            "impossibile creare il file temporaneo di copia",
            "usb.copy.fs.temporary_copy_file_create_failed",
        ),
        (
            "impossibile sostituire il file destinazione",
            "usb.copy.fs.destination_file_replace_failed",
        ),
        (
            "impossibile finalizzare il file copiato",
            "usb.copy.fs.copied_file_finalize_failed",
        ),
        (
            "impossibile rimuovere un file obsoleto",
            "usb.copy.fs.stale_file_remove_failed",
        ),
        (
            "impossibile rimuovere una directory obsoleta",
            "usb.copy.fs.stale_directory_remove_failed",
        ),
        (
            "avvio di rsync non riuscito",
            "usb.copy.fs.rsync_start_failed",
        ),
        (
            "attesa di rsync non riuscita",
            "usb.copy.fs.rsync_wait_failed",
        ),
        (
            "elemento sorgente non leggibile",
            "usb.copy.fs.source_entry_unreadable",
        ),
        (
            "tipo elemento sorgente non leggibile",
            "usb.copy.fs.source_entry_type_unreadable",
        ),
        (
            "destinazione non leggibile",
            "usb.copy.fs.destination_unreadable",
        ),
        (
            "elemento destinazione non leggibile",
            "usb.copy.fs.destination_entry_unreadable",
        ),
        (
            "tipo elemento destinazione non leggibile",
            "usb.copy.fs.destination_entry_type_unreadable",
        ),
        (
            "file sorgente non leggibile",
            "usb.copy.fs.source_file_unreadable",
        ),
        ("copia file non riuscita", "usb.copy.fs.file_copy_failed"),
        (
            "scrittura file temporaneo non riuscita",
            "usb.copy.fs.temporary_file_write_failed",
        ),
        (
            "file non leggibile per il checksum",
            "usb.copy.fs.checksum_file_unreadable",
        ),
        (
            "lettura checksum non riuscita",
            "usb.copy.fs.checksum_read_failed",
        ),
        (
            "destinazione non risolvibile",
            "usb.copy.fs.destination_resolve_failed",
        ),
        (
            "directory corrente non leggibile",
            "usb.copy.fs.current_directory_unreadable",
        ),
        (
            "artefatto USB root dichiarato nel manifest non leggibile",
            "usb.copy.fs.root_artifact_unreadable",
        ),
        (
            "directory USB non sicura o non leggibile",
            "usb.copy.fs.unsafe_directory_unreadable",
        ),
        (
            "file temporaneo non leggibile",
            "usb.copy.fs.temporary_file_unreadable",
        ),
        (
            "file temporaneo non rileggibile",
            "usb.copy.fs.temporary_file_reopen_failed",
        ),
        (
            "file temporaneo non scrivibile",
            "usb.copy.fs.temporary_file_unwritable",
        ),
        (
            "impossibile creare una directory USB",
            "usb.copy.fs.usb_directory_create_failed",
        ),
        (
            "impossibile rimuovere journal USB completato",
            "usb.copy.fs.completed_journal_remove_failed",
        ),
        (
            "impossibile rimuovere la vecchia immagine SaniKey",
            "usb.copy.fs.previous_image_remove_failed",
        ),
        (
            "impossibile rimuovere un artefatto USB obsoleto",
            "usb.copy.fs.stale_artifact_remove_failed",
        ),
        (
            "journal USB root non leggibile",
            "usb.copy.fs.root_journal_unreadable",
        ),
        (
            "manifest USB root non leggibile",
            "usb.copy.fs.root_manifest_unreadable",
        ),
        (
            "percorso USB dichiarato nel manifest non leggibile",
            "usb.copy.fs.manifest_path_unreadable",
        ),
        (
            "scrittura journal USB root fallita",
            "usb.copy.fs.root_journal_write_failed",
        ),
        (
            "serializzazione journal USB root fallita",
            "usb.copy.fs.root_journal_serialization_failed",
        ),
        ("volume USB non leggibile", "usb.copy.fs.volume_unreadable"),
    ];
    let path = "/synthetic/{cause}/usb.copy.destination_is_symlink";
    let detail = "synthetic failure {path}";
    for (context, id) in contexts {
        let error =
            super::filesystem_error(context, Path::new(path), std::io::Error::other(detail));
        let raw = format!("{context} {path}: {detail}");
        assert_eq!(error.message(), raw);
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some(id)
        );
        let templates = super::localization::filesystem_templates(id)
            .expect("each structured filesystem context has all five translations");
        for (locale, template) in translated_usb_locales().into_iter().zip(templates) {
            assert_eq!(
                usb_template_placeholders(template),
                ["cause", "path"].into_iter().collect()
            );
            let rendered = error
                .localized_message(locale)
                .expect("translated filesystem error");
            assert!(
                rendered.ends_with(&format!(" {path}: {detail}")),
                "{id}: {rendered}"
            );
            assert!(
                !rendered.starts_with(context),
                "untranslated context for {id}"
            );
        }
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN),
            Some(raw.clone())
        );
        assert!(
            error
                .localized_message(OperationLocale::FRENCH)
                .unwrap()
                .ends_with(&format!(" {path} : {detail}"))
        );
        assert_eq!(
            super::trace_error(&error).to_json(),
            super::trace_error(&usb_error(raw)).to_json()
        );
    }
}

fn translated_usb_locales() -> [OperationLocale; 5] {
    [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ]
}

fn usb_template_placeholders(template: &str) -> std::collections::BTreeSet<&str> {
    template
        .split('{')
        .skip(1)
        .map(|part| part.split_once('}').expect("closed placeholder").0)
        .collect()
}

#[test]
fn every_usb_copy_descriptor_variant_preserves_arguments_and_diagnostics() {
    let cases = [
        (
            "usb.copy.linux_volume_identity_changed",
            "mount o identità del volume Linux cambiati durante la copia USB",
            "le point de montage ou l’identité du volume Linux a changé pendant la copie USB",
        ),
        (
            "usb.copy.source_destination_overlap",
            "sorgente e volume USB si sovrappongono",
            "la source et le volume USB se chevauchent",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root in collisione o non sicuro",
            "manifest USB racine en collision ou non sûr",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root non verificabile; nessun file sarà rimosso",
            "manifest USB racine invérifiable ; aucun fichier ne sera supprimé",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root contiene una persona non valida",
            "le manifest USB racine contient une personne invalide",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root contiene un path non sicuro",
            "le manifest USB racine contient un chemin non sûr",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root contiene un percorso non attribuibile a SaniKey",
            "le manifest USB racine contient un chemin non attribuable à SaniKey",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "un artefatto USB root dichiarato nel manifest è alterato e non esiste nella nuova immagine",
            "un artefact USB racine déclaré dans le manifest est modifié et absent de la nouvelle image",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "journal USB root non corrispondente alla nuova immagine",
            "journal USB racine non correspondant à la nouvelle image",
        ),
        (
            "usb.copy.root_entry_collision",
            "collisione con un elemento estraneo al manifest USB",
            "collision avec un élément étranger au manifest USB",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "journal USB root non sicuro",
            "journal USB racine non sûr",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "journal USB root non verificabile",
            "journal USB racine invérifiable",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "journal USB root contiene un path non sicuro",
            "journal USB racine contient un chemin non sûr",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "link simbolico in un percorso USB dichiarato dal manifest",
            "lien symbolique dans un chemin USB déclaré par le manifest",
        ),
        (
            "usb.copy.root_manifest_unverified",
            "un componente del percorso USB non è una directory",
            "un composant du chemin USB n’est pas un répertoire",
        ),
        (
            "usb.copy.root_post_copy_verification_failed",
            "la copia USB alla radice non supera la verifica SHA-256",
            "la copie USB à la racine échoue à la vérification SHA-256",
        ),
        (
            "usb.copy.source_root_must_be_real_directory",
            "la radice dell'immagine sorgente deve essere una directory reale",
            "la racine de l’image source doit être un vrai répertoire",
        ),
        (
            "usb.copy.image_size_out_of_range",
            "dimensione immagine USB fuori intervallo",
            "taille de l’image USB hors limites",
        ),
        (
            "usb.copy.source_image_not_directory",
            "l'immagine sorgente non è una directory: {path}",
            "l’image source n’est pas un répertoire : {path}",
        ),
        (
            "usb.copy.destination_is_symlink",
            "la destinazione è un link simbolico: {path}",
            "la destination est un lien symbolique : {path}",
        ),
        (
            "usb.copy.source_destination_overlap",
            "sorgente e destinazione si sovrappongono: {source_path} e {target_path}",
            "la source et la destination se chevauchent : {source_path} et {target_path}",
        ),
        (
            "usb.copy.destination_not_safe_directory",
            "la destinazione esiste e non è una directory sicura: {path}",
            "la destination existe et n’est pas un répertoire sûr : {path}",
        ),
        (
            "usb.copy.rsync_failed",
            "rsync non è riuscito (codice {code})",
            "échec de rsync (code {code})",
        ),
        (
            "usb.copy.rsync_tree_mismatch",
            "rsync ha completato la copia ma l'albero USB non corrisponde alla sorgente",
            "rsync a terminé la copie, mais l’arborescence USB ne correspond pas à la source",
        ),
        (
            "usb.copy.post_copy_checksum_failed",
            "verifica SHA-256 post-copia non riuscita: {path}",
            "échec de la vérification SHA-256 après copie : {path}",
        ),
        (
            "usb.copy.image_symlink_rejected",
            "link simbolico non ammesso nell'immagine: {path_text}",
            "lien symbolique interdit dans l’image : {path_text}",
        ),
        (
            "usb.copy.image_file_type_unsupported",
            "tipo file non supportato nell'immagine: {path_text}",
            "type de fichier non pris en charge dans l’image : {path_text}",
        ),
        (
            "usb.copy.destination_symlink_rejected",
            "link simbolico non ammesso nella destinazione: {path_text}",
            "lien symbolique interdit dans la destination : {path_text}",
        ),
        (
            "usb.copy.destination_file_type_unsupported",
            "tipo file non supportato nella destinazione: {path_text}",
            "type de fichier non pris en charge dans la destination : {path_text}",
        ),
        (
            "usb.copy.file_directory_collision",
            "file in conflitto con directory sorgente: {path}",
            "un fichier entre en conflit avec un répertoire source : {path}",
        ),
        (
            "usb.copy.directory_file_collision",
            "directory in conflitto con file sorgente: {path}",
            "un répertoire entre en conflit avec un fichier source : {path}",
        ),
        (
            "usb.copy.root_entry_collision",
            "percorso file USB non valido",
            "chemin de fichier USB invalide",
        ),
        (
            "usb.copy.checksum_differs_after_copy",
            "checksum diverso dopo la copia del file USB",
            "somme de contrôle différente après copie du fichier USB",
        ),
        (
            "usb.copy.checksum_differs_after_copy",
            "checksum diverso dopo la copia di {path}",
            "la somme de contrôle diffère après la copie de {path}",
        ),
        (
            "usb.copy.destination_overlaps_protected_path",
            "destinazione USB sovrapposta a un percorso protetto: {path_text}",
            "la destination USB chevauche un chemin protégé : {path_text}",
        ),
        (
            "usb.copy.destination_overlaps_source_image",
            "destinazione USB sovrapposta all'immagine sorgente",
            "la destination USB chevauche l’image source",
        ),
    ];
    // Every production call must be represented, including variants sharing an ID.
    let mut source_variants = std::collections::BTreeSet::new();
    for call in include_str!("../usb_copy.rs")
        .split("localized_usb_error(")
        .skip(1)
    {
        if call.trim_start().starts_with("message:") {
            continue;
        }
        let (_, descriptor) = call
            .split_once("\"usb.copy.")
            .expect("production USB descriptor ID");
        let (id_suffix, remainder) = descriptor.split_once('"').expect("closed descriptor ID");
        let id = format!("usb.copy.{id_suffix}");
        let template_source = remainder
            .trim_start()
            .strip_prefix(',')
            .expect("template after ID")
            .trim_start();
        let &(id, italian, _) = cases
            .iter()
            .find(|(candidate, italian, _)| {
                *candidate == id
                    && template_source.starts_with(&serde_json::to_string(italian).unwrap())
            })
            .unwrap_or_else(|| panic!("production USB variant lacks exhaustive coverage: {id}"));
        source_variants.insert((id, italian));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut rendered_variants = std::collections::BTreeSet::new();
    for (id, italian, french) in cases {
        assert!(seen.insert((id, italian)), "duplicate descriptor fixture");
        let placeholders = usb_template_placeholders(italian);
        assert_eq!(usb_template_placeholders(french), placeholders);
        let arguments: Vec<_> = placeholders
            .iter()
            .map(|name| (*name, format!("opaque-{name}-{{path}}")))
            .collect();
        let raw = format!("synthetic raw diagnostic for {id}: {italian}");
        let error = localized_usb_error(raw.clone(), id, italian, french, &arguments);
        assert_eq!(error.message(), raw);
        assert_eq!(error.code(), ErrorCode::Usb);
        assert_eq!(
            error.localized_message_id().map(OperationMessageId::as_str),
            Some(id)
        );
        let templates = super::localization::copy_templates(id, italian)
            .expect("every production variant is translated");
        for (locale, template) in translated_usb_locales().into_iter().zip(templates) {
            assert_eq!(
                usb_template_placeholders(template),
                placeholders,
                "placeholder mismatch for {id}"
            );
            let rendered = error
                .localized_message(locale)
                .expect("exact locale has a template");
            assert_ne!(rendered, italian, "untranslated variant: {id}");
            for (_, argument) in &arguments {
                assert!(
                    rendered.contains(argument),
                    "argument changed in {id}: {rendered}"
                );
            }
            assert!(
                rendered_variants.insert((id, locale.as_str(), rendered)),
                "different variants lost their specific detail: {id}"
            );
        }
        assert_eq!(error.localized_message(OperationLocale::new("pt")), None);
        assert_eq!(
            super::trace_error(&error).to_json(),
            super::trace_error(&usb_error(raw)).to_json()
        );
    }
    assert_eq!(
        seen, source_variants,
        "fixtures match every production variant"
    );
    assert_eq!(seen.len(), 36);
}

fn run_mirror_with_mode(
    source: &Path,
    target: &Path,
    mode: CopyMode,
    rsync: Option<PathBuf>,
) -> OperationRun<super::UsbCopyResult> {
    run_mirror_with_mode_and_cancellation(
        source,
        target,
        mode,
        rsync,
        &CancellationToken::default(),
    )
}

fn run_mirror_with_mode_and_cancellation(
    source: &Path,
    target: &Path,
    mode: CopyMode,
    rsync: Option<PathBuf>,
    cancellation: &CancellationToken,
) -> OperationRun<super::UsbCopyResult> {
    run_operation_with_trace_result(
        "usb.copy",
        cancellation,
        |context| super::mirror_directory_inner(source, target, context, mode, rsync),
        trace_usb_copy_value,
    )
}

struct TestDirectory(PathBuf);

/// Gestisce directory sorgente e destinazione temporanee dei test USB.
impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sanikey-usb-copy-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).expect("directory temporanea sintetica");
        Self(path)
    }
}

/// Pulisce le directory temporanee create dalle fixture.
impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn person(root: &Path) -> PersonConfig {
    PersonConfig {
        id: "synthetic-a".to_owned(),
        display_name: "Persona sintetica".to_owned(),
        source_documents: root.join("patients/synthetic-a/documents"),
        metadata_directory: root.join("patients/synthetic-a/metadata"),
        local_build: root.join("generated/synthetic-a"),
        usb_uuid: "SYNTHETIC-UUID".to_owned(),
        enabled: true,
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
    }
}

#[cfg(target_os = "linux")]
fn accounts_config(person: &PersonConfig) -> AccountsConfig {
    AccountsConfig {
        config_version: 1,
        people: vec![person.clone()],
        path: PathBuf::new(),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig {
            usb_uuid: None,
            require_exfat: false,
            min_free_space_mb: 1,
            copy_strategy: "portable".to_owned(),
        },
    }
}

fn read_tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).expect("directory sintetica leggibile") {
            let entry = entry.expect("elemento sintetico leggibile");
            let path = entry.path();
            if entry
                .file_type()
                .expect("tipo sintetico leggibile")
                .is_dir()
            {
                pending.push(path);
            } else {
                files.push((
                    path.strip_prefix(root)
                        .expect("percorso figlio della radice")
                        .to_path_buf(),
                    fs::read(path).expect("byte sintetici leggibili"),
                ));
            }
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn trace_path(path: &Path) -> Value {
    if let Some(text) = path.to_str() {
        return json!({
            "kind": "data",
            "value": {"encoding": "utf8", "value": text},
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        json!({
            "kind": "data",
            "value": {
                "encoding": "unix_bytes",
                "value": path.as_os_str().as_bytes(),
            },
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        json!({
            "kind": "data",
            "value": {
                "encoding": "windows_utf16",
                "value": path.as_os_str().encode_wide().collect::<Vec<_>>(),
            },
        })
    }
}

fn trace_argument(name: &str, content: Value) -> Value {
    json!({"name": name, "content": content})
}

fn assert_usb_trace(records: &[Value], function: &str, arguments: Value, result: Value) {
    let entries: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(entries.len(), 1, "una sola entrata per {function}");
    assert_eq!(
        entries[0]["arguments"], arguments,
        "argomenti di {function}"
    );
    let call_id = entries[0]["call_id"].as_u64().expect("call_id numerico");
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
    assert_eq!(exits[0]["result"], result, "risultato di {function}");
    assert!(
        exits[0]["duration_ms"].as_u64().is_some(),
        "durata mancante per {function}#{call_id}"
    );
}

fn logical_parent(records: &[Value], mut parent: Option<u64>) -> Option<u64> {
    while let Some(id) = parent {
        let Some(entry) = records.iter().find(|record| {
            record["type"] == "function_enter" && record["call_id"].as_u64() == Some(id)
        }) else {
            break;
        };
        if entry["function"] != "usb_copy::run_usb_body" {
            break;
        }
        parent = entry["parent_call_id"].as_u64();
    }
    parent
}

fn correlated_span<'a>(
    records: &'a [Value],
    function: &str,
    parent_call_id: Option<u64>,
) -> (u64, &'a Value, &'a Value) {
    let entries: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "function_enter" && record["function"] == function)
        .collect();
    assert_eq!(entries.len(), 1, "una entry per {function}");
    let entry = entries[0];
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    assert_eq!(
        logical_parent(records, entry["parent_call_id"].as_u64()),
        parent_call_id
    );
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == function
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "una exit correlata per {function}");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    (call_id, entry, exit)
}

#[test]
fn synthetic_trace_checks_usb_normalization_empty_result_and_secret_error() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let normalize_input = temp.0.join("source/../target");
    let normalized = temp.0.join("target");
    let empty_root = temp.0.join("empty-image");
    let secret_message = "password = synthetic-usb-secret; dettaglio sintetico";
    let (normalized_result, empty, error) = session.scoped(|| {
        (
            normalize(&normalize_input),
            empty_result(empty_root.clone()),
            usb_error(secret_message),
        )
    });
    assert_eq!(normalized_result, normalized);
    assert_eq!(empty.root, empty_root);
    assert_eq!(empty.copied_files, 0);
    assert_eq!(empty.reused_files, 0);
    assert_eq!(empty.removed_files, 0);
    assert_eq!(empty.bytes_copied, 0);
    assert_eq!(error.code(), ErrorCode::Usb);
    assert_eq!(error.message(), secret_message);
    drop(session);

    let records: Vec<Value> = fs::read_to_string(&log_path)
        .expect("log USB sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    assert_usb_trace(
        &records,
        "usb_copy::normalize",
        json!([trace_argument("path", trace_path(&normalize_input))]),
        json!({"kind": "data", "value": {"output": trace_path(&normalized)}}),
    );
    assert_usb_trace(
        &records,
        "usb_copy::empty_result",
        json!([trace_argument("root", trace_path(&empty_root))]),
        json!({
            "kind": "data",
            "value": {
                "output": {
                    "kind": "data",
                    "value": {
                        "root": trace_path(&empty_root),
                        "copied_files": 0,
                        "reused_files": 0,
                        "removed_files": 0,
                        "bytes_copied": 0,
                    },
                },
            },
        }),
    );
    let redacted_message = "password = [secret_omitted]; dettaglio sintetico";
    let trace_message = json!({
        "kind": "data",
        "value": {
            "format": "text_redacted_known_secret_assignments",
            "value": redacted_message,
        },
    });
    let traced_error = json!({
        "kind": "data",
        "value": {
            "state": "error",
            "code": "usb",
            "message": trace_message,
        },
    });
    assert_usb_trace(
        &records,
        "usb_copy::usb_error",
        json!([trace_argument("message", trace_message)]),
        json!({"kind": "data", "value": {"output": traced_error}}),
    );
    let serialized = serde_json::to_string(&records).expect("serializzazione record");
    assert!(serialized.contains("secret_omitted"));
    assert!(!serialized.contains("synthetic-usb-secret"));
}

#[cfg(not(target_os = "linux"))]
#[test]
fn unsupported_rsync_fallback_traces_call_and_platform_reason() {
    use crate::logging::{Component, Level, Session, TraceValue};

    let temp = TestDirectory::new();
    let executable = temp.0.join("synthetic-rsync");
    let source = temp.0.join("synthetic-source");
    let target = temp.0.join("synthetic-target");
    let cancellation = CancellationToken::default();
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione trace sintetica");
    let run = session.scoped(|| {
        run_operation_with_trace_result(
            "usb.copy.synthetic",
            &cancellation,
            |context| {
                super::run_rsync_mirror(
                    &executable,
                    &source,
                    &target,
                    &super::SourceTree::default(),
                    &super::TargetTree::default(),
                    context,
                )
            },
            |result| TraceValue::Data(json!(result.is_some())),
        )
    });
    assert!(matches!(run.outcome, OperationOutcome::Succeeded(None)));
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log trace sintetico")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "usb_copy::run_rsync_mirror"
        })
        .expect("ingresso rsync fallback");
    let exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::run_rsync_mirror"
                && record["call_id"] == entry["call_id"]
        })
        .expect("uscita rsync fallback correlata");
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].is_number());
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["state"],
        "fallback_to_portable_copy"
    );
    assert_eq!(
        exit["result"]["value"]["output"]["value"]["reason"],
        "unsupported_platform"
    );
    let arguments = entry["arguments"].as_array().expect("argomenti registrati");
    assert_eq!(arguments.len(), 6);
    assert_eq!(arguments[0]["name"], "executable");
    assert_eq!(arguments[1]["name"], "source");
    assert_eq!(arguments[2]["name"], "target");
}

#[test]
fn mirrors_a_manifest_verified_image_and_reuses_unchanged_files() {
    let temp = TestDirectory::new();
    let person = person(&temp.0);
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    let original = person.source_documents.join("2026-01-02 report.txt");
    fs::write(&original, "Referto sintetico uno").expect("originale sintetico");
    let first_image = temp.0.join("image-first");
    export_txt_simulation(&person, &first_image).expect("prima immagine sintetica");
    let target = temp.0.join("target");
    let cancellation = CancellationToken::default();

    let first = mirror_validated_txt_image(&first_image, &target, &cancellation);
    let OperationOutcome::Succeeded(first_result) = first.outcome else {
        panic!("prima copia riuscita: {:?}", first.outcome);
    };
    assert!(first_result.copied_files > 0);
    assert_eq!(first_result.reused_files, 0);
    assert!(first.events.contains(&OperationEvent::Progress {
        phase: OperationPhase::Finalizing,
        completed: 1,
        total: Some(1),
    }));
    assert_eq!(read_tree(&first_image), read_tree(&target));
    validate_txt_simulation(&target).expect("manifest e checksum dopo la copia");
    let database = target.join("patients/synthetic-a/medical_archive.db");
    assert!(database.is_file());

    let second = mirror_validated_txt_image(&first_image, &target, &cancellation);
    let OperationOutcome::Succeeded(second_result) = second.outcome else {
        panic!("seconda copia riuscita: {:?}", second.outcome);
    };
    assert_eq!(second_result.copied_files, 0);
    assert_eq!(second_result.reused_files, first_result.copied_files);
    assert!(database.is_file());
    validate_txt_simulation(&target).expect("manifest stabile dopo il riuso");

    fs::write(target.join("obsolete.txt"), "file obsoleto sintetico")
        .expect("file obsoleto nel target");
    let cleaned = mirror_validated_txt_image(&first_image, &target, &cancellation);
    let OperationOutcome::Succeeded(cleaned_result) = cleaned.outcome else {
        panic!("rimozione file obsoleto riuscita: {:?}", cleaned.outcome);
    };
    assert_eq!(cleaned_result.removed_files, 1);
    validate_txt_simulation(&target).expect("manifest senza file obsoleto");

    fs::remove_file(&original).expect("rimozione del vecchio sorgente sintetico");
    fs::write(
        person.source_documents.join("2026-01-03 report.txt"),
        "Referto sintetico due",
    )
    .expect("nuovo originale sintetico");
    let second_image = temp.0.join("image-second");
    export_txt_simulation(&person, &second_image).expect("seconda immagine sintetica");
    let updated = mirror_validated_txt_image(&second_image, &target, &cancellation);
    let OperationOutcome::Succeeded(updated_result) = updated.outcome else {
        panic!("aggiornamento riuscito: {:?}", updated.outcome);
    };
    assert!(updated_result.copied_files > 0);
    assert_eq!(read_tree(&second_image), read_tree(&target));
    validate_txt_simulation(&target).expect("manifest e checksum aggiornati");
    assert_eq!(
        fs::read(person.source_documents.join("2026-01-03 report.txt")).unwrap(),
        b"Referto sintetico due"
    );
}

#[test]
fn validated_copy_repairs_target_tampering_and_rejects_invalid_source_without_changes() {
    let temp = TestDirectory::new();
    let person = person(&temp.0);
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("2026-01-02 report.txt"),
        "referto sintetico",
    )
    .expect("originale sintetico");
    let image = temp.0.join("image");
    export_txt_simulation(&person, &image).expect("immagine valida");
    let target = temp.0.join("target");
    let cancellation = CancellationToken::default();

    let copied = mirror_validated_txt_image(&image, &target, &cancellation);
    assert!(matches!(copied.outcome, OperationOutcome::Succeeded(_)));
    validate_txt_simulation(&target).expect("target validato dopo la copia");

    let document = target.join("patients/synthetic-a/documents/2026-01-02 report.txt");
    fs::write(&document, "contenuto alterato").expect("mutazione target sintetica");
    let repaired = mirror_validated_txt_image(&image, &target, &cancellation);
    assert!(matches!(repaired.outcome, OperationOutcome::Succeeded(_)));
    validate_txt_simulation(&target).expect("target riparato e validato");

    fs::write(
        image.join("patients/synthetic-a/documents/2026-01-02 report.txt"),
        "immagine sorgente alterata",
    )
    .expect("mutazione immagine sorgente sintetica");
    let target_before = read_tree(&target);
    let rejected = mirror_validated_txt_image(&image, &target, &cancellation);
    assert!(matches!(rejected.outcome, OperationOutcome::Failed(_)));
    assert_eq!(read_tree(&target), target_before);
}

#[test]
fn validated_copy_reports_cancellation_without_success_or_target_creation() {
    let temp = TestDirectory::new();
    let person = person(&temp.0);
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("2026-01-02 report.txt"),
        "referto sintetico",
    )
    .expect("originale sintetico");
    let image = temp.0.join("image");
    export_txt_simulation(&person, &image).expect("immagine valida");
    let target = temp.0.join("target");
    let cancellation = CancellationToken::default();
    cancellation.cancel();

    let cancelled = mirror_validated_txt_image(&image, &target, &cancellation);
    assert_eq!(cancelled.outcome, OperationOutcome::Cancelled);
    assert_eq!(cancelled.events.last(), Some(&OperationEvent::Cancelled));
    assert!(!target.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn linux_volume_copy_validates_existing_mount_before_and_after_transfer() {
    let temp = TestDirectory::new();
    let person = person(&temp.0);
    fs::create_dir_all(&person.source_documents).expect("directory documenti");
    fs::write(
        person.source_documents.join("2026-01-02 report.txt"),
        "referto sintetico",
    )
    .expect("originale sintetico");
    let image = temp.0.join("image");
    export_txt_simulation(&person, &image).expect("immagine valida");
    let config = accounts_config(&person);
    let target = temp.0.join("target");
    let rejected = mirror_validated_txt_image_on_linux_volume(
        &config,
        &image,
        &target,
        &CancellationToken::default(),
    );
    assert!(matches!(rejected.outcome, OperationOutcome::Failed(_)));
    assert!(!target.exists());

    fs::create_dir(&target).expect("directory volume sintetica esistente");
    let copied = mirror_validated_txt_image_on_linux_volume(
        &config,
        &image,
        &target,
        &CancellationToken::default(),
    );
    assert!(matches!(copied.outcome, OperationOutcome::Succeeded(_)));
    validate_txt_simulation(&target).expect("manifest e link verificati sul volume");
}

#[cfg(target_os = "linux")]
#[test]
fn missing_linux_volume_source_traces_wrapper_and_correlated_failure() {
    use crate::logging::{Component, Level, Session, trace_sensitive_text};

    let temp = TestDirectory::new();
    let configured_person = person(&temp.0);
    let config = accounts_config(&configured_person);
    let source = temp.0.join("missing-source");
    let target = temp.0.join("missing-target");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let result = session.scoped(|| {
        mirror_validated_txt_image_on_linux_volume(
            &config,
            &source,
            &target,
            &CancellationToken::default(),
        )
    });
    let error = match &result.outcome {
        OperationOutcome::Failed(error) => error,
        outcome => panic!("fallimento sorgente atteso, ottenuto {outcome:?}"),
    };
    assert_eq!(error.code(), ErrorCode::Usb);
    assert!(error.message().contains("immagine sorgente non leggibile"));
    assert!(!target.exists());
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "usb_copy::mirror_validated_txt_image_on_linux_volume"
        })
        .expect("entry wrapper Linux");
    let wrapper_id = entry["call_id"].as_u64().expect("call_id wrapper numerico");
    assert_eq!(entry["parent_call_id"], Value::Null);
    assert_eq!(
        entry["arguments"],
        json!([
            trace_argument(
                "config",
                trace_sensitive_text(&format!("{config:#?}")).to_json(),
            ),
            trace_argument("config_paths", super::trace_config_paths(&config).to_json()),
            trace_argument("source", trace_path(&source)),
            trace_argument("target", trace_path(&target)),
            trace_argument(
                "cancellation_requested",
                json!({"kind":"data", "value":false})
            ),
        ])
    );
    let wrapper_exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::mirror_validated_txt_image_on_linux_volume"
                && record["call_id"].as_u64() == Some(wrapper_id)
        })
        .collect();
    assert_eq!(wrapper_exits.len(), 1);
    let wrapper_exit = wrapper_exits[0];
    assert_eq!(wrapper_exit["outcome"], "returned");
    assert!(wrapper_exit["duration_ms"].as_u64().is_some());
    let wrapper_result = &wrapper_exit["result"]["value"]["output"]["value"];
    assert_eq!(wrapper_result["outcome"]["state"], "failed");
    assert_eq!(wrapper_result["outcome"]["error"]["value"]["code"], "usb");
    assert!(
        wrapper_result["outcome"]["error"]["value"]["message"]["value"]["value"]
            .as_str()
            .is_some_and(|message| message.contains("immagine sorgente non leggibile"))
    );
    assert_eq!(wrapper_result["successful_paths"], Value::Null);
    assert_eq!(
        wrapper_result["events"].as_array().unwrap().last().unwrap()["state"],
        "failed"
    );

    let operation_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "operation::run_operation_with_trace_result"
                && record["arguments"][0]["content"]["value"] == "usb.copy.validate_linux_volume"
        })
        .expect("entry operazione USB");
    let operation_id = operation_entry["call_id"]
        .as_u64()
        .expect("call_id operazione numerico");
    assert_eq!(
        logical_parent(&records, operation_entry["parent_call_id"].as_u64()),
        Some(wrapper_id)
    );
    let operation_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "operation::run_operation_with_trace_result"
                && record["call_id"].as_u64() == Some(operation_id)
        })
        .expect("exit operazione correlata");
    assert_eq!(operation_exit["outcome"], "returned");
    assert!(operation_exit["duration_ms"].as_u64().is_some());
    assert_eq!(operation_exit["result"]["value"]["outcome"], "failed");
    assert_eq!(operation_exit["result"]["value"]["code"], "usb");

    let reject_entry = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter"
                && record["function"] == "usb_copy::reject_symlink_image_root"
        })
        .expect("entry controllo radice sorgente");
    let reject_id = reject_entry["call_id"]
        .as_u64()
        .expect("call_id controllo radice numerico");
    assert_eq!(
        logical_parent(&records, reject_entry["parent_call_id"].as_u64()),
        Some(operation_id)
    );
    let reject_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::reject_symlink_image_root"
                && record["call_id"].as_u64() == Some(reject_id)
        })
        .expect("exit controllo radice correlata");
    assert_eq!(reject_exit["outcome"], "returned");
    assert!(reject_exit["duration_ms"].as_u64().is_some());
    assert_eq!(
        reject_exit["result"]["value"]["output"]["value"]["state"],
        "error"
    );
    assert_eq!(
        reject_exit["result"]["value"]["output"]["value"]["code"],
        "usb"
    );

    let filesystem_error = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "usb_copy::filesystem_error"
        })
        .expect("entry errore filesystem");
    let filesystem_error_id = filesystem_error["call_id"]
        .as_u64()
        .expect("call_id errore filesystem numerico");
    assert_eq!(
        logical_parent(&records, filesystem_error["parent_call_id"].as_u64()),
        Some(reject_id)
    );
    let filesystem_error_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::filesystem_error"
                && record["call_id"].as_u64() == Some(filesystem_error_id)
        })
        .expect("exit errore filesystem correlata");
    assert_eq!(filesystem_error_exit["outcome"], "returned");
    assert!(filesystem_error_exit["duration_ms"].as_u64().is_some());

    let usb_error = records
        .iter()
        .find(|record| {
            record["type"] == "function_enter" && record["function"] == "usb_copy::usb_error"
        })
        .expect("entry errore USB");
    let usb_error_id = usb_error["call_id"]
        .as_u64()
        .expect("call_id errore USB numerico");
    assert_eq!(
        logical_parent(&records, usb_error["parent_call_id"].as_u64()),
        Some(filesystem_error_id)
    );
    let usb_error_exit = records
        .iter()
        .find(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::usb_error"
                && record["call_id"].as_u64() == Some(usb_error_id)
        })
        .expect("exit errore USB correlata");
    assert_eq!(usb_error_exit["outcome"], "returned");
    assert!(usb_error_exit["duration_ms"].as_u64().is_some());

    assert!(
        !records
            .iter()
            .any(|record| { record["function"] == "linux_volume::inspect_linux_volume" })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn missing_linux_usb_image_source_traces_wrapper_and_correlated_failure() {
    use crate::logging::{Component, Level, Session, trace_sensitive_text};

    let temp = TestDirectory::new();
    let configured_person = person(&temp.0);
    let config = accounts_config(&configured_person);
    let source = temp.0.join("missing-usb-image");
    let target = temp.0.join("missing-volume");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let result = session.scoped(|| {
        super::mirror_validated_usb_image_on_linux_volume(
            &config,
            &source,
            &target,
            &CancellationToken::default(),
        )
    });
    let error = match &result.outcome {
        OperationOutcome::Failed(error) => error,
        outcome => panic!("fallimento sorgente atteso, ottenuto {outcome:?}"),
    };
    assert_eq!(error.code(), ErrorCode::Usb);
    assert!(error.message().contains("immagine sorgente non leggibile"));
    assert!(!target.exists());
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let (wrapper_id, wrapper_entry, wrapper_exit) = correlated_span(
        &records,
        "usb_copy::mirror_validated_usb_image_on_linux_volume",
        None,
    );
    assert_eq!(
        wrapper_entry["arguments"],
        json!([
            trace_argument(
                "config",
                trace_sensitive_text(&format!("{config:#?}")).to_json(),
            ),
            trace_argument("config_paths", super::trace_config_paths(&config).to_json()),
            trace_argument("source", trace_path(&source)),
            trace_argument("target", trace_path(&target)),
            trace_argument(
                "cancellation_requested",
                json!({"kind":"data", "value":false})
            ),
        ])
    );
    let wrapper_result = &wrapper_exit["result"]["value"]["output"]["value"];
    assert_eq!(wrapper_result["outcome"]["state"], "failed");
    assert_eq!(wrapper_result["outcome"]["error"]["value"]["code"], "usb");
    assert!(
        wrapper_result["outcome"]["error"]["value"]["message"]["value"]["value"]
            .as_str()
            .is_some_and(|message| message.contains("immagine sorgente non leggibile"))
    );
    assert_eq!(wrapper_result["successful_paths"], Value::Null);
    assert_eq!(
        wrapper_result["events"].as_array().unwrap().last().unwrap()["state"],
        "failed"
    );

    let (operation_id, operation_entry, operation_exit) = correlated_span(
        &records,
        "operation::run_operation_with_trace_result",
        Some(wrapper_id),
    );
    assert_eq!(
        operation_entry["arguments"][0]["content"]["value"],
        "usb.copy.validate_image_linux_volume"
    );
    assert_eq!(operation_exit["result"]["value"]["outcome"], "failed");
    assert_eq!(operation_exit["result"]["value"]["code"], "usb");

    let (reject_id, reject_entry, reject_exit) = correlated_span(
        &records,
        "usb_copy::reject_symlink_image_root",
        Some(operation_id),
    );
    assert_eq!(
        reject_entry["arguments"],
        json!([trace_argument("source", trace_path(&source))])
    );
    assert_eq!(
        reject_exit["result"]["value"]["output"]["value"]["state"],
        "error"
    );
    assert_eq!(
        reject_exit["result"]["value"]["output"]["value"]["code"],
        "usb"
    );

    let (filesystem_error_id, filesystem_entry, filesystem_exit) =
        correlated_span(&records, "usb_copy::filesystem_error", Some(reject_id));
    assert_eq!(
        filesystem_entry["arguments"][0]["content"]["value"],
        "immagine sorgente non leggibile"
    );
    assert_eq!(
        filesystem_entry["arguments"][1]["content"],
        trace_path(&source)
    );
    assert_eq!(
        filesystem_exit["result"]["value"]["output"]["value"]["code"],
        "usb"
    );

    let (_, usb_error_entry, usb_error_exit) =
        correlated_span(&records, "usb_copy::usb_error", Some(filesystem_error_id));
    assert!(
        usb_error_entry["arguments"][0]["content"]["value"]["value"]
            .as_str()
            .is_some_and(|message| message.contains("immagine sorgente non leggibile"))
    );
    assert_eq!(
        usb_error_exit["result"]["value"]["output"]["value"]["code"],
        "usb"
    );
    assert!(
        !records
            .iter()
            .any(|record| { record["function"] == "linux_volume::inspect_linux_volume" })
    );
}

#[test]
fn rejects_unsafe_targets_before_modifying_them_and_recovers_after_correction() {
    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    fs::create_dir_all(source.join("nested")).expect("directory sorgente");
    fs::write(source.join("nested/file.txt"), "byte sorgente sintetici")
        .expect("file sorgente sintetico");
    let target = temp.0.join("target");
    fs::create_dir(&target).expect("directory destinazione");
    fs::write(target.join("nested"), "preservare prima della validazione")
        .expect("conflitto sintetico");
    let source_before = read_tree(&source);
    let target_before = fs::read(target.join("nested")).expect("destinazione prima del tentativo");

    let failed = mirror_directory(&source, &target, &CancellationToken::default());
    assert!(matches!(failed.outcome, OperationOutcome::Failed(_)));
    assert_eq!(read_tree(&source), source_before);
    assert_eq!(fs::read(target.join("nested")).unwrap(), target_before);

    fs::remove_file(target.join("nested")).expect("rimozione del conflitto sintetico");
    fs::create_dir(target.join("nested")).expect("directory destinazione corretta");
    let resumed = mirror_directory(&source, &target, &CancellationToken::default());
    assert!(matches!(resumed.outcome, OperationOutcome::Succeeded(_)));
    assert_eq!(read_tree(&source), read_tree(&target));
    assert_eq!(read_tree(&source), source_before);
}

#[test]
fn reports_progress_and_honors_cancellation_before_copying() {
    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    fs::create_dir(&source).expect("directory sorgente");
    fs::write(source.join("one.txt"), "contenuto sintetico").expect("file sorgente");
    let target = temp.0.join("target");
    let run = mirror_directory(&source, &target, &CancellationToken::default());
    assert!(matches!(run.outcome, OperationOutcome::Succeeded(_)));
    assert!(run.events.contains(&OperationEvent::Progress {
        phase: OperationPhase::Processing,
        completed: 1,
        total: Some(1),
    }));

    let cancellation = CancellationToken::default();
    cancellation.cancel();
    let cancelled_target = temp.0.join("cancelled-target");
    let cancelled = mirror_directory(&source, &cancelled_target, &cancellation);
    assert_eq!(cancelled.outcome, OperationOutcome::Cancelled);
    assert!(!cancelled_target.exists());
}

#[cfg(unix)]
#[test]
fn reject_symlink_image_root_traces_real_directory_and_symlink() {
    use crate::logging::{Component, Level, Session};
    use std::os::unix::fs::symlink;

    let temp = TestDirectory::new();
    let real_source = temp.0.join("real-image");
    fs::create_dir(&real_source).expect("directory immagine sintetica");
    let linked_source = temp.0.join("linked-image");
    symlink(&real_source, &linked_source).expect("symlink sintetico alla directory");

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let real_result = session.scoped(|| reject_symlink_image_root(&real_source));
    assert!(
        real_result.is_ok(),
        "directory reale ammessa: {real_result:?}"
    );
    let linked_result = session.scoped(|| reject_symlink_image_root(&linked_source));
    let error = linked_result.expect_err("symlink rifiutato");
    assert_eq!(error.code(), ErrorCode::Usb);
    assert!(error.message().contains("directory reale"));
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter"
                && record["function"] == "usb_copy::reject_symlink_image_root"
        })
        .collect();
    assert_eq!(entries.len(), 2, "entry per directory reale e symlink");

    let mut call_ids = Vec::new();
    for (entry, source, expected) in [
        (entries[0], &real_source, "()"),
        (
            entries[1],
            &linked_source,
            "OperationError { code: Usb, message: \"la radice dell'immagine sorgente deve essere una directory reale\" }",
        ),
    ] {
        assert_eq!(
            entry["arguments"],
            json!([trace_argument("source", trace_path(source))])
        );
        assert_eq!(entry.get("parent_call_id"), Some(&Value::Null));
        let call_id = entry["call_id"].as_u64().expect("call_id numerico");
        call_ids.push(call_id);
        let exits: Vec<_> = records
            .iter()
            .filter(|record| {
                record["type"] == "function_exit"
                    && record["function"] == "usb_copy::reject_symlink_image_root"
                    && record["call_id"].as_u64() == Some(call_id)
            })
            .collect();
        assert_eq!(exits.len(), 1, "exit correlata #{call_id}");
        let exit = exits[0];
        assert_eq!(exit["outcome"], "returned");
        assert!(exit["duration_ms"].as_u64().is_some());
        let result = &exit["result"]["value"]["output"]["value"];
        if expected == "()" {
            assert_eq!(
                result,
                &json!({
                    "format": "text_redacted_known_secret_assignments",
                    "value": expected,
                })
            );
        } else {
            assert_eq!(result["state"], "error");
            assert_eq!(result["code"], "usb");
            assert!(
                result["message"]["value"]["value"]
                    .as_str()
                    .is_some_and(|message| message.contains("directory reale"))
            );
        }
    }
    assert_ne!(call_ids[0], call_ids[1]);
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_in_source_and_destination() {
    use std::os::unix::fs::symlink;

    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    fs::create_dir(&source).expect("directory immagine");
    let outside = temp.0.join("outside.txt");
    fs::write(&outside, "sorgente esterna").expect("file fuori immagine");
    symlink(&outside, source.join("link.txt")).expect("link sorgente sintetico");
    let target = temp.0.join("target");
    let result = mirror_directory(&source, &target, &CancellationToken::default());
    assert!(matches!(result.outcome, OperationOutcome::Failed(_)));
    assert!(!target.exists());

    fs::remove_file(source.join("link.txt")).expect("rimozione link sorgente");
    fs::create_dir(&target).expect("directory destinazione");
    let external_directory = temp.0.join("outside");
    fs::create_dir(&external_directory).expect("directory esterna");
    let target_link = temp.0.join("target-link");
    symlink(&external_directory, &target_link).expect("link destinazione sintetico");
    let result = mirror_directory(&source, &target_link, &CancellationToken::default());
    assert!(matches!(result.outcome, OperationOutcome::Failed(_)));
    assert!(read_tree(&external_directory).is_empty());
}

#[test]
fn absolute_path_trace_records_absolute_input_and_normalized_result() {
    use crate::logging::{Component, Level, Session};

    let temp_root = fs::canonicalize(std::env::temp_dir())
        .expect("radice temporanea assoluta prima della fixture");
    let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
    let temp =
        TestDirectory(temp_root.join(format!("sanikey-usb-copy-test-{}-{id}", std::process::id())));
    fs::create_dir_all(&temp.0).expect("fixture temporanea sintetica");
    assert!(
        temp.0.is_absolute(),
        "radice fixture assoluta anche con TMPDIR relativa"
    );
    let input = temp.0.join("synthetic/../usb-target");
    let expected = temp.0.join("usb-target");
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");

    let resolved = session
        .scoped(|| absolute_path(&input))
        .expect("path assoluto normalizzato");
    assert_eq!(resolved, expected);
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    let entries: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_enter" && record["function"] == "usb_copy::absolute_path"
        })
        .collect();
    assert_eq!(entries.len(), 1, "una entry absolute_path");
    let entry = entries[0];
    assert_eq!(
        entry["arguments"],
        json!([trace_argument("path", trace_path(&input))])
    );
    assert_eq!(entry.get("parent_call_id"), Some(&Value::Null));
    let call_id = entry["call_id"].as_u64().expect("call_id numerico");
    let exits: Vec<_> = records
        .iter()
        .filter(|record| {
            record["type"] == "function_exit"
                && record["function"] == "usb_copy::absolute_path"
                && record["call_id"].as_u64() == Some(call_id)
        })
        .collect();
    assert_eq!(exits.len(), 1, "una exit correlata absolute_path");
    let exit = exits[0];
    assert_eq!(exit["outcome"], "returned");
    assert!(exit["duration_ms"].as_u64().is_some());
    assert_eq!(
        exit["result"],
        json!({
            "kind":"data",
            "value":{
                "output":{
                    "kind":"data",
                    "value":{
                        "path":trace_path(&expected),
                        "result":{
                            "kind":"data",
                            "value":{
                                "format":"text_redacted_known_secret_assignments",
                                "value":format!("{expected:#?}"),
                            },
                        },
                    },
                },
            },
        })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn source_directory_bytes_trace_records_synthetic_total() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    fs::create_dir_all(source.join("nested")).expect("directory immagine sintetica");
    fs::write(source.join("root.bin"), b"abc").expect("file sintetico radice");
    fs::write(source.join("nested/child.bin"), b"de").expect("file sintetico annidato");

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let bytes = session
        .scoped(|| source_directory_bytes(&source))
        .expect("dimensione sintetica calcolata");
    assert_eq!(bytes, 5);
    session
        .finish(Component::Core)
        .expect("chiusura sessione Trace");
    drop(session);

    let records: Vec<Value> = fs::read_to_string(log_path)
        .expect("log Trace leggibile")
        .lines()
        .map(|line| serde_json::from_str(line).expect("record JSON valido"))
        .collect();
    assert_usb_trace(
        &records,
        "usb_copy::source_directory_bytes",
        json!([trace_argument("source", trace_path(&source))]),
        json!({
            "kind":"data",
            "value":{
                "output":{
                    "kind":"data",
                    "value":{
                        "format":"text_redacted_known_secret_assignments",
                        "value":"5",
                    },
                },
            },
        }),
    );
}

#[test]
fn rejects_source_target_overlap() {
    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    fs::create_dir_all(source.join("nested")).expect("directory sorgente");
    let target_inside = source.join("target");
    let inside = mirror_directory(&source, &target_inside, &CancellationToken::default());
    let OperationOutcome::Failed(error) = inside.outcome else {
        panic!("overlapping paths must fail");
    };
    let resolved_source = resolve_path(&source)
        .expect("sorgente risolta")
        .display()
        .to_string();
    let resolved_target = resolve_path(&target_inside)
        .expect("destinazione risolta")
        .display()
        .to_string();
    for locale in [OperationLocale::ITALIAN, OperationLocale::FRENCH]
        .into_iter()
        .chain(translated_usb_locales())
    {
        let rendered = error
            .localized_message(locale)
            .expect("overlap translation");
        assert!(rendered.contains(&resolved_source));
        assert!(rendered.contains(&resolved_target));
        assert!(
            !rendered.contains('{'),
            "unresolved placeholder in {rendered}"
        );
    }
    assert!(!target_inside.exists());

    let target_parent = resolve_path(&source)
        .expect("sorgente risolta")
        .parent()
        .unwrap()
        .to_path_buf();
    let parent = mirror_directory(&source, &target_parent, &CancellationToken::default());
    assert!(matches!(parent.outcome, OperationOutcome::Failed(_)));
}

#[test]
fn portable_strategy_rewrites_matching_files_instead_of_reusing_them() {
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    fs::create_dir_all(&source).expect("sorgente sintetica");
    fs::create_dir_all(&target).expect("destinazione sintetica");
    fs::write(source.join("report.txt"), b"same synthetic bytes").unwrap();
    fs::write(target.join("report.txt"), b"same synthetic bytes").unwrap();
    fs::write(target.join("obsolete.txt"), b"obsolete synthetic bytes").unwrap();

    let run = mirror_directory_with_strategy(
        &source,
        &target,
        &CancellationToken::default(),
        UsbCopyStrategy::Portable,
    );

    let OperationOutcome::Succeeded(result) = run.outcome else {
        panic!("la strategia portabile deve copiare la fixture");
    };
    assert_eq!(result.copied_files, 1);
    assert_eq!(result.reused_files, 0);
    assert_eq!(result.removed_files, 1);
    assert_eq!(result.bytes_copied, b"same synthetic bytes".len() as u64);
    assert!(!target.join("obsolete.txt").exists());
    assert_eq!(
        fs::read(target.join("report.txt")).unwrap(),
        b"same synthetic bytes"
    );
}

#[cfg(unix)]
#[test]
fn portable_strategy_rejects_symlink_source_without_clearing_existing_target() {
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("regular.txt"), b"regular synthetic file").unwrap();
    std::os::unix::fs::symlink(source.join("missing.txt"), source.join("linked.txt")).unwrap();
    fs::write(target.join("old.txt"), b"previous target sentinel").unwrap();

    let run = mirror_directory_with_strategy(
        &source,
        &target,
        &CancellationToken::default(),
        UsbCopyStrategy::Portable,
    );

    assert!(matches!(run.outcome, OperationOutcome::Failed(_)));
    assert_eq!(
        fs::read(target.join("old.txt")).unwrap(),
        b"previous target sentinel"
    );
    assert!(!target.join("regular.txt").exists());
}

#[test]
fn portable_strategy_cancellation_preserves_the_existing_target_before_copying() {
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("new.txt"), b"new synthetic file").unwrap();
    fs::write(target.join("old.txt"), b"previous target sentinel").unwrap();
    let cancellation = CancellationToken::default();
    cancellation.cancel();

    let run =
        mirror_directory_with_strategy(&source, &target, &cancellation, UsbCopyStrategy::Portable);

    assert!(matches!(run.outcome, OperationOutcome::Cancelled));
    assert_eq!(
        fs::read(target.join("old.txt")).unwrap(),
        b"previous target sentinel"
    );
    assert!(!target.join("new.txt").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn rsync_strategy_passes_delete_and_verifies_the_mirrored_tree() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    let fake_rsync = temp.0.join("fake-rsync");
    fs::create_dir_all(source.join("nested")).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("nested/current.txt"), b"current").unwrap();
    fs::write(target.join("obsolete.txt"), b"obsolete").unwrap();
    fs::write(
        &fake_rsync,
        "#!/bin/sh\n[ \"$2\" = \"--delete\" ] || exit 91\nsource=$5\ntarget=$6\nfind \"$target\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + || exit 92\ncp -a \"$source/.\" \"$target/\" || exit 93\n",
    )
    .unwrap();
    let mut permissions = fs::metadata(&fake_rsync).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake_rsync, permissions).unwrap();

    let run = run_mirror_with_mode(&source, &target, CopyMode::RsyncPreferred, Some(fake_rsync));

    let OperationOutcome::Succeeded(result) = run.outcome else {
        panic!("rsync sintetico deve completare la copia");
    };
    assert_eq!(result.copied_files, 1);
    assert_eq!(result.removed_files, 1);
    assert!(!target.join("obsolete.txt").exists());
    assert_eq!(
        fs::read(target.join("nested/current.txt")).unwrap(),
        b"current"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn synthetic_rsync_boundary_trace_correlates_result_and_keeps_events_private() {
    use crate::logging::{Component, Level, Session};
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use std::time::Duration;

    let temp = TestDirectory::new();
    let source = temp.0.join("synthetic-source");
    fs::create_dir_all(source.join("nested")).expect("sorgente sintetica");
    fs::write(source.join("nested/private-report.txt"), b"secret payload")
        .expect("documento sintetico");

    for scenario in ["success", "error", "cancel"] {
        for (level_name, level) in [("events", Level::Events), ("trace", Level::Trace)] {
            let suffix = format!("{scenario}-{level_name}");
            let target = temp.0.join(format!("target-{suffix}"));
            fs::create_dir_all(&target).expect("target sintetico");
            fs::write(target.join("obsolete.txt"), b"obsolete payload")
                .expect("file obsoleto sintetico");
            let fake_rsync = temp.0.join(format!("fake-rsync-{suffix}"));
            let script = match scenario {
                "success" => {
                    "#!/bin/sh\n[ \"$2\" = \"--delete\" ] || exit 91\nsource=$5\ntarget=$6\nfind \"$target\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + || exit 92\ncp -a \"$source/.\" \"$target/\" || exit 93\n"
                }
                "error" => "#!/bin/sh\nexit 23\n",
                "cancel" => "#!/bin/sh\nexec sleep 5\n",
                _ => unreachable!(),
            };
            fs::write(&fake_rsync, script).expect("eseguibile rsync sintetico");
            let mut permissions = fs::metadata(&fake_rsync)
                .expect("metadati eseguibile sintetico")
                .permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&fake_rsync, permissions).expect("permessi sintetici");

            let (session, log_path) = Session::create_in_directory_with_level(
                &temp.0.join(format!("logs-{suffix}")),
                Component::Core,
                level,
            )
            .expect("sessione di log sintetica");
            let cancellation = CancellationToken::default();
            let cancellation_thread = if scenario == "cancel" {
                let cancellation = cancellation.clone();
                Some(thread::spawn(move || {
                    thread::sleep(Duration::from_millis(150));
                    cancellation.cancel();
                }))
            } else {
                None
            };
            let run = session.scoped(|| {
                run_mirror_with_mode_and_cancellation(
                    &source,
                    &target,
                    CopyMode::RsyncPreferred,
                    Some(fake_rsync.clone()),
                    &cancellation,
                )
            });
            if let Some(cancellation_thread) = cancellation_thread {
                cancellation_thread
                    .join()
                    .expect("richiesta di annullamento");
            }
            match (scenario, run.outcome) {
                ("success", OperationOutcome::Succeeded(copy)) => {
                    assert_eq!(copy.copied_files, 1);
                    assert_eq!(copy.removed_files, 1);
                    assert_eq!(copy.bytes_copied, b"secret payload".len() as u64);
                    assert_eq!(read_tree(&source), read_tree(&target));
                }
                ("error", OperationOutcome::Failed(_)) => {
                    assert!(target.join("obsolete.txt").is_file());
                    assert!(!target.join("nested/private-report.txt").exists());
                }
                ("cancel", OperationOutcome::Cancelled) => {
                    assert!(target.join("obsolete.txt").is_file());
                    assert!(!target.join("nested/private-report.txt").exists());
                }
                (_, outcome) => panic!("esito inatteso per {scenario}: {outcome:?}"),
            }
            drop(session);

            let records: Vec<Value> = fs::read_to_string(log_path)
                .expect("log sintetico leggibile")
                .lines()
                .map(|line| serde_json::from_str(line).expect("record JSON valido"))
                .collect();
            let serialized = serde_json::to_string(&records).expect("log serializzabile");
            if level == Level::Trace {
                let (operation_id, _, _) =
                    correlated_span(&records, "operation::run_operation_with_trace_result", None);
                let (inner_id, _, _) = correlated_span(
                    &records,
                    "usb_copy::mirror_directory_inner",
                    Some(operation_id),
                );
                let (rsync_id, entry, exit) =
                    correlated_span(&records, "usb_copy::run_rsync_mirror", Some(inner_id));
                assert_eq!(entry["arguments"][0]["name"], "executable");
                assert_eq!(entry["arguments"][0]["content"], trace_path(&fake_rsync));
                assert_eq!(entry["arguments"][1]["name"], "source");
                assert_eq!(entry["arguments"][1]["content"], trace_path(&source));
                assert_eq!(entry["arguments"][2]["name"], "target");
                assert_eq!(entry["arguments"][2]["content"], trace_path(&target));
                assert_eq!(entry["arguments"][5]["name"], "operation_context_callbacks");
                assert_eq!(entry["arguments"][5]["content"]["kind"], "omitted");
                assert_eq!(exit["call_id"], rsync_id);
                assert_eq!(exit["result"]["kind"], "data");
                assert_eq!(exit["result"]["value"]["output"]["kind"], "data");
                let (process_id, process_entry, process_exit) =
                    correlated_span(&records, "usb_copy::rsync_process", Some(rsync_id));
                assert_eq!(process_entry["arguments"][0]["name"], "executable");
                assert_eq!(
                    process_entry["arguments"][0]["content"],
                    trace_path(&fake_rsync)
                );
                assert_eq!(process_entry["arguments"][1]["name"], "argv");
                assert_eq!(
                    process_entry["arguments"][1]["content"]["value"],
                    json!([
                        trace_path(Path::new("-a")),
                        trace_path(Path::new("--delete")),
                        trace_path(Path::new("--checksum")),
                        trace_path(Path::new("--")),
                        trace_path(Path::new(format!("{}/", source.display()).as_str())),
                        trace_path(Path::new(format!("{}/", target.display()).as_str())),
                    ])
                );
                for stream in ["stdin", "stdout", "stderr"] {
                    let stream_field = process_entry["arguments"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|argument| argument["name"] == stream)
                        .expect("stream rediretto tracciato");
                    assert_eq!(stream_field["content"]["value"]["destination"], "null");
                    assert_eq!(
                        stream_field["content"]["value"]["stream"]["kind"],
                        "omitted"
                    );
                    assert_eq!(
                        stream_field["content"]["value"]["stream"]["reason"],
                        "external_component"
                    );
                }
                let process_internals = process_entry["arguments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|argument| argument["name"] == "process_internals")
                    .expect("interni esterni marcati come omissione");
                assert_eq!(process_internals["content"]["kind"], "omitted");
                assert_eq!(process_internals["content"]["reason"], "external_component");
                assert_eq!(process_exit["call_id"], process_id);
                match scenario {
                    "success" | "error" => {
                        assert_eq!(process_exit["result"]["value"]["state"], "exited");
                        assert_eq!(
                            process_exit["result"]["value"]["status"]["success"],
                            scenario == "success"
                        );
                        assert_eq!(
                            process_exit["result"]["value"]["status"]["code"],
                            if scenario == "success" {
                                json!(0)
                            } else {
                                json!(23)
                            }
                        );
                        assert!(process_exit["result"]["value"]["status"]["signal"].is_null());
                    }
                    "cancel" => {
                        assert_eq!(process_exit["result"]["value"]["state"], "cancelled");
                        assert_eq!(process_exit["result"]["value"]["kill_succeeded"], true);
                        assert_eq!(
                            process_exit["result"]["value"]["wait_status"]["success"],
                            false
                        );
                        assert_eq!(
                            process_exit["result"]["value"]["wait_status"]["code"],
                            Value::Null
                        );
                        assert!(
                            process_exit["result"]["value"]["wait_status"]["signal"].is_number()
                        );
                    }
                    _ => unreachable!(),
                }
                assert_eq!(
                    exit["result"]["value"]["output"]["value"]["state"],
                    if scenario == "success" {
                        "succeeded"
                    } else if scenario == "error" {
                        "failed"
                    } else {
                        "cancelled"
                    }
                );
                if scenario == "success" {
                    assert_eq!(
                        exit["result"]["value"]["output"]["value"]["copied_files"],
                        1
                    );
                    assert_eq!(
                        exit["result"]["value"]["output"]["value"]["removed_files"],
                        1
                    );
                }
                assert!(serialized.contains("private-report.txt"));
                assert!(serialized.contains("unsupported_type"));
                assert!(!serialized.contains("secret payload"));
            } else {
                assert!(!serialized.contains("function_enter"));
                assert!(!serialized.contains("run_rsync_mirror"));
                assert!(!serialized.contains("private-report.txt"));
                assert!(!serialized.contains("secret payload"));
            }
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn rsync_preferred_uses_portable_fallback_when_executable_is_absent() {
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("current.txt"), b"current").unwrap();
    fs::write(target.join("obsolete.txt"), b"obsolete").unwrap();

    let run = run_mirror_with_mode(&source, &target, CopyMode::RsyncPreferred, None);

    let OperationOutcome::Succeeded(result) = run.outcome else {
        panic!("il fallback deve completare la copia sintetica");
    };
    assert_eq!(result.copied_files, 1);
    assert_eq!(result.removed_files, 1);
    assert_eq!(result.reused_files, 0);
    assert!(!target.join("obsolete.txt").exists());
    assert_eq!(fs::read(target.join("current.txt")).unwrap(), b"current");
}

#[cfg(target_os = "linux")]
#[ignore = "richiede rsync installato; eseguire esplicitamente con --ignored"]
#[test]
fn rsync_preferred_mirrors_a_synthetic_tree_with_the_installed_rsync() {
    assert!(
        super::rsync_executable().is_some(),
        "rsync deve essere installato"
    );
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    fs::create_dir_all(source.join("nested")).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(
        source.join("nested/current.txt"),
        b"current synthetic payload",
    )
    .unwrap();
    fs::write(target.join("obsolete.txt"), b"obsolete synthetic payload").unwrap();

    let run = mirror_directory_with_strategy(
        &source,
        &target,
        &CancellationToken::default(),
        UsbCopyStrategy::RsyncPreferred,
    );

    let OperationOutcome::Succeeded(result) = run.outcome else {
        panic!("rsync installato deve sincronizzare l'albero sintetico");
    };
    assert_eq!(result.copied_files, 1);
    assert_eq!(result.removed_files, 1);
    assert!(!target.join("obsolete.txt").exists());
    assert_eq!(
        fs::read(target.join("nested/current.txt")).unwrap(),
        b"current synthetic payload"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn installed_rsync_failure_does_not_fall_back_to_copying() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let target = temp.0.join("target");
    let fake_rsync = temp.0.join("fake-rsync");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("new.txt"), b"source data").unwrap();
    fs::write(target.join("keep.txt"), b"target data").unwrap();
    fs::write(&fake_rsync, "#!/bin/sh\nexit 23\n").unwrap();
    let mut permissions = fs::metadata(&fake_rsync).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake_rsync, permissions).unwrap();

    let run = run_mirror_with_mode(&source, &target, CopyMode::RsyncPreferred, Some(fake_rsync));

    assert!(matches!(run.outcome, OperationOutcome::Failed(_)));
    assert_eq!(fs::read(target.join("keep.txt")).unwrap(), b"target data");
    assert!(!target.join("new.txt").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn config_protected_target_and_symlink_alias_are_rejected_without_writes() {
    let temp = TestDirectory::new();
    let source = temp.0.join("image");
    let metadata = temp.0.join("patient/metadata");
    let alias = temp.0.join("metadata-alias");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&metadata).unwrap();
    fs::write(source.join("source.txt"), b"source sentinel").unwrap();
    fs::write(metadata.join("curated.toml"), b"curated sentinel").unwrap();
    std::os::unix::fs::symlink(&metadata, &alias).unwrap();
    let mut person = person(&temp.0);
    person.metadata_directory = metadata.clone();
    let config = AccountsConfig {
        config_version: 1,
        people: vec![person],
        path: temp.0.join("config/accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    };

    assert!(ensure_target_disjoint_from_config(&config, &source, &metadata).is_err());
    assert!(ensure_target_disjoint_from_config(&config, &source, &alias).is_err());
    assert_eq!(
        fs::read(metadata.join("curated.toml")).unwrap(),
        b"curated sentinel"
    );
    assert_eq!(
        fs::read(source.join("source.txt")).unwrap(),
        b"source sentinel"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn synthetic_trace_records_rsync_discovery_and_private_target_checks() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let source = temp.0.join("private-source-image");
    fs::create_dir_all(&source).expect("sorgente sintetica");
    let mut patient = person(&temp.0);
    patient.id = "SYNTHETIC-PRIVATE-PERSON-ID".to_owned();
    patient.display_name = "api_key=synthetic-usb-config-secret".to_owned();
    fs::create_dir_all(&patient.metadata_directory).expect("metadati sintetici");
    let mut config = accounts_config(&patient);
    config.path = temp.0.join("private-config/accounts.toml");
    let safe_target = temp.0.join("usb-target");

    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("trace-private-target-checks"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione Trace sintetica");
    let (rsync, overlap, safe, protected) = session.scoped(|| {
        assert_eq!(
            CopyMode::from(UsbCopyStrategy::Portable),
            CopyMode::AlwaysCopy
        );
        assert_eq!(
            CopyMode::from(UsbCopyStrategy::RsyncPreferred),
            CopyMode::RsyncPreferred
        );
        (
            rsync_executable(),
            paths_overlap(&safe_target, &patient.metadata_directory),
            ensure_target_disjoint_from_config(&config, &source, &safe_target),
            ensure_target_disjoint_from_config(&config, &source, &patient.metadata_directory),
        )
    });
    assert!(rsync.is_none_or(|path| path.is_absolute()));
    assert!(!overlap);
    assert!(safe.is_ok());
    assert!(protected.is_err());
    drop(session);

    let log = fs::read_to_string(log_path).expect("log Trace sintetico");
    assert!(log.contains("usb_copy::rsync_executable"));
    assert!(log.contains("usb_copy::paths_overlap"));
    assert!(log.contains("usb_copy::ensure_target_disjoint_from_config"));
    let records: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for (strategy, expected) in [
        ("Portable", "AlwaysCopy"),
        ("RsyncPreferred", "RsyncPreferred"),
    ] {
        let entry = records
            .iter()
            .find(|record| {
                record["type"] == "function_enter"
                    && record["function"] == "usb_copy::CopyMode::from"
                    && record["arguments"].to_string().contains(strategy)
            })
            .expect("strategy entry");
        let exit = records
            .iter()
            .find(|record| {
                record["type"] == "function_exit" && record["call_id"] == entry["call_id"]
            })
            .expect("correlated exit");
        assert_eq!(exit["result"]["value"]["output"]["value"], expected);
        assert!(exit["duration_ms"].is_number());
    }
    assert!(log.contains("SYNTHETIC-PRIVATE-PERSON-ID"));
    assert!(log.contains("private-source-image"));
    assert!(log.contains("secret_omitted"));
    assert!(!log.contains("synthetic-usb-config-secret"));
}

#[cfg(target_os = "linux")]
#[test]
fn linux_usb_api_rejects_metadata_target_before_mount_preflight_or_writes() {
    use super::mirror_validated_usb_image_on_linux_volume_with_strategy;
    use crate::build::{BuildOptions, build_patient};
    use crate::usb_image::assemble_usb_image;

    let temp = TestDirectory::new();
    let patient = person(&temp.0);
    fs::create_dir_all(&patient.source_documents).unwrap();
    fs::create_dir_all(&patient.metadata_directory).unwrap();
    fs::write(
        patient.source_documents.join("report.txt"),
        b"synthetic report",
    )
    .unwrap();
    let protected = patient.metadata_directory.join("curated.toml");
    fs::write(&protected, b"curated sentinel").unwrap();
    let config_directory = temp.0.join("config");
    fs::create_dir_all(&config_directory).unwrap();
    let config = AccountsConfig {
        config_version: 1,
        people: vec![patient.clone()],
        path: config_directory.join("accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    };
    let build = build_patient(&patient, BuildOptions::default()).expect("build sintetica");
    let image = temp.0.join("image");
    assemble_usb_image(&config, &[build], &image).expect("immagine USB sintetica valida");

    let run = mirror_validated_usb_image_on_linux_volume_with_strategy(
        &config,
        &image,
        &patient.metadata_directory,
        &CancellationToken::default(),
        UsbCopyStrategy::Portable,
    );

    let OperationOutcome::Failed(error) = run.outcome else {
        panic!("la directory metadata protetta deve essere rifiutata");
    };
    assert!(error.message().contains("percorso protetto"));
    assert_eq!(fs::read(&protected).unwrap(), b"curated sentinel");
    assert!(image.join("SANIKEY-MANIFEST.json").is_file());
}

#[test]
fn root_usb_mirror_preserves_extras_and_rejects_unproven_collisions() {
    use crate::build::{BuildOptions, build_patient};
    use crate::usb_image::assemble_usb_image;

    let temp = TestDirectory::new();
    let patient = person(&temp.0);
    fs::create_dir_all(&patient.source_documents).unwrap();
    fs::create_dir_all(&patient.metadata_directory).unwrap();
    fs::write(
        patient.source_documents.join("report.txt"),
        b"synthetic report",
    )
    .unwrap();
    let config = AccountsConfig {
        config_version: 1,
        people: vec![patient.clone()],
        path: temp.0.join("accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    };
    let build = build_patient(&patient, BuildOptions::default()).expect("build sintetica");
    let image = temp.0.join("image");
    assemble_usb_image(&config, &[build], &image).expect("immagine USB sintetica valida");

    let volume = temp.0.join("volume");
    fs::create_dir_all(&volume).unwrap();
    fs::write(volume.join("keep.txt"), b"unrelated sentinel").unwrap();
    let copied = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(copied.outcome, OperationOutcome::Succeeded(_)));
    assert_eq!(
        fs::read(volume.join("keep.txt")).unwrap(),
        b"unrelated sentinel"
    );
    assert_eq!(
        fs::read(volume.join("SANIKEY-MANIFEST.json")).unwrap(),
        fs::read(image.join("SANIKEY-MANIFEST.json")).unwrap()
    );
    let updated = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    let OperationOutcome::Succeeded(updated_copy) = updated.outcome else {
        panic!("manifest USB root sintetico verificabile atteso");
    };
    assert!(
        updated_copy.copied_files > 0,
        "i file SaniKey vengono riscritti"
    );
    assert_eq!(
        fs::read(volume.join("keep.txt")).unwrap(),
        b"unrelated sentinel"
    );
    let tracked = volume
        .join("patients")
        .join(&patient.id)
        .join("medical_archive.db");
    fs::write(&tracked, b"synthetic interrupted write").unwrap();
    let recovered = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(recovered.outcome, OperationOutcome::Succeeded(_)));
    assert_eq!(
        fs::read(volume.join("keep.txt")).unwrap(),
        b"unrelated sentinel"
    );
    let manifest_path = volume.join("SANIKEY-MANIFEST.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    let stale = b"synthetic obsolete owned payload";
    let stale_path = volume.join("assets/obsolete-synthetic.txt");
    fs::write(&stale_path, stale).unwrap();
    let digest = format!("{:x}", sha2::Sha256::digest(stale));
    manifest["checksums"]["assets/obsolete-synthetic.txt"] = json!(digest);
    fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    fs::remove_file(&stale_path).unwrap(); // interruzione simulata dopo il cleanup, prima del nuovo manifest
    let cleanup_recovery = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(
        cleanup_recovery.outcome,
        OperationOutcome::Succeeded(_)
    ));
    assert!(!stale_path.exists());

    let mut manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest["checksums"]["keep.txt"] =
        json!(format!("{:x}", sha2::Sha256::digest(b"unrelated sentinel")));
    fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let foreign_claim = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(foreign_claim.outcome, OperationOutcome::Failed(_)));
    assert_eq!(
        fs::read(volume.join("keep.txt")).unwrap(),
        b"unrelated sentinel"
    );
    fs::copy(image.join("SANIKEY-MANIFEST.json"), &manifest_path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let outside = temp.0.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let sentinel = outside.join("sentinel.txt");
        fs::write(&sentinel, b"outside sentinel").unwrap();
        symlink(&outside, volume.join("assets/redirect")).unwrap();
        let mut manifest: Value =
            serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
        let digest = format!("{:x}", sha2::Sha256::digest(b"outside sentinel"));
        manifest["checksums"]["assets/redirect/sentinel.txt"] = json!(digest);
        fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let escaped = run_operation_with_trace_result(
            "test.usb.root",
            &CancellationToken::default(),
            |context| {
                super::mirror_usb_image_at_volume_root(
                    &image,
                    &volume,
                    context,
                    CopyMode::AlwaysCopy,
                    None,
                )
            },
            trace_usb_copy_value,
        );
        assert!(matches!(escaped.outcome, OperationOutcome::Failed(_)));
        assert_eq!(fs::read(sentinel).unwrap(), b"outside sentinel");
    }

    let collision_volume = temp.0.join("collision-volume");
    fs::create_dir_all(&collision_volume).unwrap();
    fs::write(collision_volume.join("assets"), b"foreign collision").unwrap();
    let collision = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &collision_volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(collision.outcome, OperationOutcome::Failed(_)));
    assert_eq!(
        fs::read(collision_volume.join("assets")).unwrap(),
        b"foreign collision"
    );

    let old_folder_volume = temp.0.join("old-folder-volume");
    fs::create_dir_all(&old_folder_volume).unwrap();
    let old = mirror_directory(
        &image,
        old_folder_volume.join("SaniKey"),
        &CancellationToken::default(),
    );
    assert!(matches!(old.outcome, OperationOutcome::Succeeded(_)));
    let replaced = run_operation_with_trace_result(
        "test.usb.root",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &old_folder_volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(replaced.outcome, OperationOutcome::Succeeded(_)));
    // L'immagine valida contiene directory vuote senza ownership dimostrabile;
    // la copia root le preserva invece di cancellare ricorsivamente la cartella.
    assert!(old_folder_volume.join("SaniKey").is_dir());
}

#[test]
fn root_usb_mirror_adopts_only_complete_unmanifested_files_after_interruption() {
    use crate::build::{BuildOptions, build_patient};
    use crate::usb_image::assemble_usb_image;

    let temp = TestDirectory::new();
    let patient = person(&temp.0);
    fs::create_dir_all(&patient.source_documents).unwrap();
    fs::create_dir_all(&patient.metadata_directory).unwrap();
    fs::write(
        patient.source_documents.join("report.txt"),
        b"synthetic report",
    )
    .unwrap();
    let config = AccountsConfig {
        config_version: 1,
        people: vec![patient.clone()],
        path: temp.0.join("accounts.toml"),
        ui: UiConfig::default(),
        search: SearchConfig::default(),
        ingestion: IngestionConfig::default(),
        usb: UsbConfig::default(),
    };
    let build = build_patient(&patient, BuildOptions::default()).expect("build sintetica");
    let image = temp.0.join("image");
    assemble_usb_image(&config, &[build], &image).expect("immagine USB sintetica valida");

    let volume = temp.0.join("volume");
    fs::create_dir_all(&volume).unwrap();
    // Simula un file copiato atomicamente prima del crash, ma non ancora
    // registrato nel manifest root.
    fs::copy(image.join("index.html"), volume.join("index.html")).unwrap();
    let expected = super::sha256_file(&image.join("index.html")).unwrap();
    super::write_root_copy_journal(
        &volume.join(".SANIKEY-COPY-JOURNAL.json"),
        &[(PathBuf::from("index.html"), expected)]
            .into_iter()
            .collect(),
    )
    .unwrap();
    let adopted = run_operation_with_trace_result(
        "test.usb.root.recovery",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(adopted.outcome, OperationOutcome::Succeeded(_)));
    assert_eq!(
        fs::read(volume.join("index.html")).unwrap(),
        fs::read(image.join("index.html")).unwrap()
    );

    let unjournaled_volume = temp.0.join("unjournaled-volume");
    fs::create_dir_all(&unjournaled_volume).unwrap();
    fs::copy(
        image.join("index.html"),
        unjournaled_volume.join("index.html"),
    )
    .unwrap();
    let unjournaled = run_operation_with_trace_result(
        "test.usb.root.recovery",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &unjournaled_volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(unjournaled.outcome, OperationOutcome::Failed(_)));

    let foreign_volume = temp.0.join("foreign-volume");
    fs::create_dir_all(&foreign_volume).unwrap();
    fs::write(foreign_volume.join("index.html"), b"foreign sentinel").unwrap();
    let rejected = run_operation_with_trace_result(
        "test.usb.root.recovery",
        &CancellationToken::default(),
        |context| {
            super::mirror_usb_image_at_volume_root(
                &image,
                &foreign_volume,
                context,
                CopyMode::AlwaysCopy,
                None,
            )
        },
        trace_usb_copy_value,
    );
    assert!(matches!(rejected.outcome, OperationOutcome::Failed(_)));
    assert_eq!(
        fs::read(foreign_volume.join("index.html")).unwrap(),
        b"foreign sentinel"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn root_usb_atomic_copy_refuses_symlinked_parent_directories() {
    use std::os::unix::fs::symlink;

    let temp = TestDirectory::new();
    let volume = temp.0.join("volume");
    let outside = temp.0.join("outside");
    fs::create_dir_all(&volume).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let sentinel = outside.join("payload.bin");
    fs::write(&sentinel, b"foreign sentinel").unwrap();
    symlink(&outside, volume.join("patients")).unwrap();
    let source = temp.0.join("source.bin");
    fs::write(&source, b"sanikey payload").unwrap();
    let digest = super::sha256_file(&source).unwrap();

    let result = super::copy_file_atomically_at_root(
        &source,
        &volume,
        Path::new("patients/synthetic/payload.bin"),
        &digest,
        None,
    );

    assert!(result.is_err());
    assert_eq!(fs::read(&sentinel).unwrap(), b"foreign sentinel");
    assert!(!outside.join("synthetic/payload.bin").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn root_usb_rsync_stages_single_files_and_falls_back_atomically() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TestDirectory::new();
    let volume = temp.0.join("volume");
    fs::create_dir_all(&volume).unwrap();
    let source = temp.0.join("source.bin");
    fs::write(&source, b"synthetic rsync payload").unwrap();
    fs::write(volume.join("keep.txt"), b"foreign sentinel").unwrap();

    let fake_rsync = temp.0.join("fake-rsync-copy");
    fs::write(
        &fake_rsync,
        "#!/bin/sh\n[ \"$1\" = \"--archive\" ] || exit 31\n[ \"$2\" = \"--ignore-times\" ] || exit 32\n[ \"$3\" = \"--\" ] || exit 33\ncp \"$4\" \"$5\"\n",
    )
    .unwrap();
    let mut permissions = fs::metadata(&fake_rsync).unwrap().permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&fake_rsync, permissions).unwrap();
    let digest = super::sha256_file(&source).unwrap();
    let bytes = super::copy_file_atomically_at_root(
        &source,
        &volume,
        Path::new("payload.bin"),
        &digest,
        Some(&fake_rsync),
    )
    .expect("rsync sintetico verificato");
    assert_eq!(bytes, b"synthetic rsync payload".len() as u64);
    assert_eq!(
        fs::read(volume.join("payload.bin")).unwrap(),
        b"synthetic rsync payload"
    );

    let failed_rsync = temp.0.join("fake-rsync-fail");
    fs::write(&failed_rsync, "#!/bin/sh\nrm -f \"$5\"\nexit 23\n").unwrap();
    let mut permissions = fs::metadata(&failed_rsync).unwrap().permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&failed_rsync, permissions).unwrap();
    fs::write(&source, b"synthetic fallback payload").unwrap();
    let digest = super::sha256_file(&source).unwrap();
    super::copy_file_atomically_at_root(
        &source,
        &volume,
        Path::new("payload.bin"),
        &digest,
        Some(&failed_rsync),
    )
    .expect("fallback portabile atomico");
    assert_eq!(
        fs::read(volume.join("payload.bin")).unwrap(),
        b"synthetic fallback payload"
    );
    assert_eq!(
        fs::read(volume.join("keep.txt")).unwrap(),
        b"foreign sentinel"
    );
}

#[test]
fn synthetic_trace_records_copy_boundaries_and_events_omit_file_data() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let source = temp.0.join("synthetic-source");
    fs::create_dir_all(source.join("nested")).expect("albero sintetico");
    fs::write(
        source.join("nested/private-synthetic.txt"),
        b"synthetic private payload",
    )
    .expect("contenuto sintetico");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        fs::write(
            source.join(std::ffi::OsString::from_vec(
                b"non-unicode-\xff.bin".to_vec(),
            )),
            [3_u8, 5, 8],
        )
        .expect("file con nome non Unicode");
    }

    for (suffix, level) in [("events", Level::Events), ("trace", Level::Trace)] {
        let logs = temp.0.join(format!("logs-{suffix}"));
        let (session, log_path) =
            Session::create_in_directory_with_level(&logs, Component::Core, level)
                .expect("sessione sintetica");
        let target = temp.0.join(format!("target-{suffix}"));
        let result =
            session.scoped(|| mirror_directory(&source, &target, &CancellationToken::default()));
        assert!(matches!(result.outcome, OperationOutcome::Succeeded(_)));
        assert_eq!(read_tree(&source), read_tree(&target));
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico");
        if level == Level::Trace {
            assert!(log.contains("usb_copy::mirror_directory"));
            assert!(log.contains("usb_copy::mirror_directory_inner"));
            assert!(log.contains("usb_copy::collect_source_tree"));
            assert!(log.contains("usb_copy::copy_file_atomically"));
            assert!(log.contains("usb_copy::sha256_file"));
            assert!(log.contains("private-synthetic.txt"));
            assert!(log.contains("expected_sha256"));
            assert!(log.contains("bytes_copied"));
            assert!(log.contains("file_contents_read"));
            assert!(log.contains("transferred_contents"));
            assert!(log.contains("external_component"));
            let payload_bytes = b"synthetic private payload"
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(",");
            assert!(log.contains(&format!("[{payload_bytes}]")));
            assert!(!log.contains("synthetic private payload"));
            #[cfg(unix)]
            {
                assert!(log.contains("unix_bytes"));
                assert!(log.contains("255"));
            }
        } else {
            assert!(!log.contains("function_enter"));
            assert!(!log.contains("private-synthetic.txt"));
            assert!(!log.contains("synthetic private payload"));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn validated_copy_trace_redacts_secret_assignments_in_config_debug() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let mut configured_person = person(&temp.0);
    configured_person.local_build = temp.0.join("generated/api_key=synthetic-usb-config-secret");
    let config = accounts_config(&configured_person);
    let (session, log_path) = Session::create_in_directory_with_level(
        &temp.0.join("logs"),
        Component::Core,
        Level::Trace,
    )
    .expect("sessione log sintetica");

    let result = session.scoped(|| {
        mirror_validated_txt_image_on_linux_volume(
            &config,
            temp.0.join("missing-source"),
            temp.0.join("missing-target"),
            &CancellationToken::default(),
        )
    });
    assert!(matches!(result.outcome, OperationOutcome::Failed(_)));
    drop(session);

    let contents = fs::read_to_string(log_path).expect("log sintetico");
    assert!(contents.contains("Persona sintetica"));
    assert!(contents.contains("secret_omitted"));
    assert!(!contents.contains("synthetic-usb-config-secret"));
}

#[cfg(target_os = "linux")]
#[test]
fn validated_copy_trace_redacts_secret_assignments_in_person_ids() {
    use crate::logging::{Component, Level, Session};

    let temp = TestDirectory::new();
    let secret = "SYNTHETIC-USB-PERSON-ID-SECRET";
    let mut secret_person = person(&temp.0);
    secret_person.id = format!("api_key={secret}; persona sintetica");
    let mut config = accounts_config(&secret_person);
    let mut ordinary_person = person(&temp.0);
    ordinary_person.id = "ordinary-synthetic-person".to_owned();
    config.people.push(ordinary_person);

    for (level, name) in [(Level::Trace, "trace"), (Level::Events, "events")] {
        let (session, log_path) = Session::create_in_directory_with_level(
            &temp.0.join(format!("logs-{name}")),
            Component::Core,
            level,
        )
        .expect("sessione sintetica");
        let result = session.scoped(|| {
            mirror_validated_txt_image_on_linux_volume(
                &config,
                temp.0.join("missing-source"),
                temp.0.join("missing-target"),
                &CancellationToken::default(),
            )
        });
        assert!(matches!(result.outcome, OperationOutcome::Failed(_)));
        assert_eq!(
            config.people[0].id,
            format!("api_key={secret}; persona sintetica")
        );
        session.finish(Component::Core).expect("chiusura sessione");
        drop(session);

        let log = fs::read_to_string(log_path).expect("log sintetico leggibile");
        assert!(!log.contains(secret), "segreto presente a livello {name}");
        if level == Level::Trace {
            assert!(log.contains("secret_omitted"));
            assert!(log.contains("persona sintetica"));
            assert!(log.contains("ordinary-synthetic-person"));
        } else {
            assert!(!log.contains("function_enter"));
        }
    }
}

#[test]
fn error_trace_redacts_known_assignments_and_keeps_other_private_message_text() {
    let original = "password = synthetic-usb-secret\npercorso privato sintetico";
    let error = OperationError::new(ErrorCode::Usb, original);
    let projection = trace_error(&error).to_json().to_string();

    assert!(!projection.contains("synthetic-usb-secret"));
    assert!(projection.contains("secret_omitted"));
    assert!(projection.contains("percorso privato sintetico"));
    assert_eq!(error.message(), original);
}
