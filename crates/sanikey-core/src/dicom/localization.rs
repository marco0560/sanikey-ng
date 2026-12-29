//! Presentation templates for structured DICOM diagnostics.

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
        "dicom.output.unsupported_kind" => [
            "unsupported output type: {path}",
            "nicht unterstützter Ausgabetyp: {path}",
            "tipo de salida no compatible: {path}",
            "不支持的输出类型：{path}",
            "نوع الإخراج غير مدعوم: {path}",
        ],
        "dicom.filesystem.create_media" => [
            "cannot create DICOM media: {path}: {cause}",
            "DICOM-Medium kann nicht erstellt werden: {path}: {cause}",
            "no se puede crear el medio DICOM: {path}: {cause}",
            "无法创建 DICOM 介质：{path}：{cause}",
            "تعذر إنشاء وسيط DICOM: {path}: {cause}",
        ],
        "dicom.filesystem.create_previews" => [
            "cannot create DICOM previews: {path}: {cause}",
            "DICOM-Vorschauen können nicht erstellt werden: {path}: {cause}",
            "no se pueden crear las vistas previas DICOM: {path}: {cause}",
            "无法创建 DICOM 预览：{path}：{cause}",
            "تعذر إنشاء معاينات DICOM: {path}: {cause}",
        ],
        "dicom.filesystem.write_preview_page" => [
            "cannot write previews page: {path}: {cause}",
            "Vorschauseite kann nicht geschrieben werden: {path}: {cause}",
            "no se puede escribir la página de vistas previas: {path}: {cause}",
            "无法写入预览页面：{path}：{cause}",
            "تعذرت كتابة صفحة المعاينات: {path}: {cause}",
        ],
        "dicom.filesystem.remove_previous_output" => [
            "cannot remove previous output: {path}: {cause}",
            "vorherige Ausgabe kann nicht entfernt werden: {path}: {cause}",
            "no se puede eliminar la salida anterior: {path}: {cause}",
            "无法删除先前的输出：{path}：{cause}",
            "تعذرت إزالة المخرجات السابقة: {path}: {cause}",
        ],
        "dicom.filesystem.replace_previous_output" => [
            "cannot replace previous output: {path}: {cause}",
            "vorherige Ausgabe kann nicht ersetzt werden: {path}: {cause}",
            "no se puede sustituir la salida anterior: {path}: {cause}",
            "无法替换先前的输出：{path}：{cause}",
            "تعذر استبدال المخرجات السابقة: {path}: {cause}",
        ],
        "dicom.filesystem.inspect_output_path" => [
            "cannot inspect output path: {path}: {cause}",
            "Ausgabepfad kann nicht geprüft werden: {path}: {cause}",
            "no se puede examinar la ruta de salida: {path}: {cause}",
            "无法检查输出路径：{path}：{cause}",
            "تعذر فحص مسار الإخراج: {path}: {cause}",
        ],
        "dicom.filesystem.create_output_directory" => [
            "cannot create output directory: {path}: {cause}",
            "Ausgabeverzeichnis kann nicht erstellt werden: {path}: {cause}",
            "no se puede crear el directorio de salida: {path}: {cause}",
            "无法创建输出目录：{path}：{cause}",
            "تعذر إنشاء مجلد الإخراج: {path}: {cause}",
        ],
        "dicom.filesystem.create_manifest_directory" => [
            "cannot create manifests directory: {path}: {cause}",
            "Manifestverzeichnis kann nicht erstellt werden: {path}: {cause}",
            "no se puede crear el directorio de manifiestos: {path}: {cause}",
            "无法创建清单目录：{path}：{cause}",
            "تعذر إنشاء مجلد ملفات البيان: {path}: {cause}",
        ],
        "dicom.filesystem.write_manifest" => [
            "cannot write manifest: {path}: {cause}",
            "Manifest kann nicht geschrieben werden: {path}: {cause}",
            "no se puede escribir el manifiesto: {path}: {cause}",
            "无法写入清单：{path}：{cause}",
            "تعذرت كتابة ملف البيان: {path}: {cause}",
        ],
        "dicom.manifest.serialize" => [
            "DICOM manifest cannot be serialized: {cause}",
            "DICOM-Manifest kann nicht serialisiert werden: {cause}",
            "no se puede serializar el manifiesto DICOM: {cause}",
            "无法序列化 DICOM 清单：{cause}",
            "تعذر تسلسل ملف بيان DICOM: {cause}",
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
