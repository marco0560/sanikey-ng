//! Presentation templates for structured container diagnostics.

use crate::operation::{LocalizedMessage, OperationLocale, OperationMessageId};

pub(super) fn message(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
) -> LocalizedMessage {
    let message = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let templates = match id {
        "containers.filesystem.create_build_directory" => [
            "cannot create build directory {path}: {cause}",
            "Build-Verzeichnis {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el directorio de generación {path}: {cause}",
            "无法创建构建目录 {path}：{cause}",
            "تعذر إنشاء مجلد الإنشاء {path}: {cause}",
        ],
        "containers.filesystem.open_lock" => [
            "cannot open lock {path}: {cause}",
            "Sperrdatei {path} kann nicht geöffnet werden: {cause}",
            "no se puede abrir el archivo de bloqueo {path}: {cause}",
            "无法打开锁文件 {path}：{cause}",
            "تعذر فتح ملف القفل {path}: {cause}",
        ],
        "containers.filesystem.acquire_lock" => [
            "cannot acquire lock {path}: {cause}",
            "Sperre {path} kann nicht angefordert werden: {cause}",
            "no se puede obtener el bloqueo {path}: {cause}",
            "无法获取锁 {path}：{cause}",
            "تعذر الحصول على القفل {path}: {cause}",
        ],
        "containers.filesystem.replace_staging" => [
            "cannot replace containers staging directory {path}: {cause}",
            "Bereitstellungsverzeichnis für Container {path} kann nicht ersetzt werden: {cause}",
            "no se puede sustituir el directorio de preparación de contenedores {path}: {cause}",
            "无法替换容器暂存目录 {path}：{cause}",
            "تعذر استبدال مجلد تجهيز الحاويات {path}: {cause}",
        ],
        "containers.filesystem.create_staging" => [
            "cannot create containers staging directory {path}: {cause}",
            "Bereitstellungsverzeichnis für Container {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el directorio de preparación de contenedores {path}: {cause}",
            "无法创建容器暂存目录 {path}：{cause}",
            "تعذر إنشاء مجلد تجهيز الحاويات {path}: {cause}",
        ],
        "containers.filesystem.create_container_staging" => [
            "cannot create container staging directory {path}: {cause}",
            "Bereitstellungsverzeichnis für den Container {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el directorio de preparación del contenedor {path}: {cause}",
            "无法创建该容器的暂存目录 {path}：{cause}",
            "تعذر إنشاء مجلد تجهيز الحاوية {path}: {cause}",
        ],
        "containers.filesystem.read_container_staging" => [
            "cannot read container staging directory {path}: {cause}",
            "Bereitstellungsverzeichnis des Containers {path} kann nicht gelesen werden: {cause}",
            "no se puede leer el directorio de preparación del contenedor {path}: {cause}",
            "无法读取该容器的暂存目录 {path}：{cause}",
            "تعذرت قراءة مجلد تجهيز الحاوية {path}: {cause}",
        ],
        "containers.filesystem.read_member_metadata" => [
            "cannot read member metadata {path}: {cause}",
            "Metadaten des Eintrags {path} können nicht gelesen werden: {cause}",
            "no se pueden leer los metadatos del miembro {path}: {cause}",
            "无法读取成员元数据 {path}：{cause}",
            "تعذرت قراءة بيانات العضو الوصفية {path}: {cause}",
        ],
        "containers.filesystem.create_manifests" => [
            "cannot create manifests {path}: {cause}",
            "Manifeste {path} können nicht erstellt werden: {cause}",
            "no se pueden crear los manifiestos {path}: {cause}",
            "无法创建清单 {path}：{cause}",
            "تعذر إنشاء ملفات البيان {path}: {cause}",
        ],
        "containers.filesystem.write_manifest" => [
            "cannot write containers manifest {path}: {cause}",
            "Container-Manifest {path} kann nicht geschrieben werden: {cause}",
            "no se puede escribir el manifiesto de contenedores {path}: {cause}",
            "无法写入容器清单 {path}：{cause}",
            "تعذرت كتابة ملف بيان الحاويات {path}: {cause}",
        ],
        "containers.manifest.serialize" => [
            "invalid containers manifest: {cause}",
            "ungültiges Container-Manifest: {cause}",
            "manifiesto de contenedores no válido: {cause}",
            "容器清单无效：{cause}",
            "ملف بيان الحاويات غير صالح: {cause}",
        ],
        _ => return message,
    };
    [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ]
    .into_iter()
    .zip(templates)
    .fold(message, |message, (locale, template)| {
        message.with_template(locale, template)
    })
}
