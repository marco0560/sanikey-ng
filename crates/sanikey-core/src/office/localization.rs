//! Presentation templates for structured Office diagnostics.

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
        "office.filesystem.create_conversion_directory" => [
            "cannot create conversion directory {path}: {cause}",
            "Konvertierungsverzeichnis {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el directorio de conversión {path}: {cause}",
            "无法创建转换目录 {path}：{cause}",
            "تعذر إنشاء مجلد التحويل {path}: {cause}",
        ],
        "office.filesystem.create_temporary_workspace" => [
            "cannot create temporary conversion workspace {path}: {cause}",
            "temporärer Konvertierungsarbeitsbereich {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el espacio temporal de conversión {path}: {cause}",
            "无法创建临时转换工作区 {path}：{cause}",
            "تعذر إنشاء مساحة عمل مؤقتة للتحويل {path}: {cause}",
        ],
        "office.filesystem.create_derived_directory" => [
            "cannot create Office derivatives directory {path}: {cause}",
            "Verzeichnis für abgeleitete Office-Dateien {path} kann nicht erstellt werden: {cause}",
            "no se puede crear el directorio de archivos derivados de Office {path}: {cause}",
            "无法创建 Office 派生文件目录 {path}：{cause}",
            "تعذر إنشاء مجلد ملفات Office المشتقة {path}: {cause}",
        ],
        "office.filesystem.save_derived_pdf" => [
            "cannot save derived PDF {path}: {cause}",
            "abgeleitete PDF-Datei {path} kann nicht gespeichert werden: {cause}",
            "no se puede guardar el PDF derivado {path}: {cause}",
            "无法保存派生 PDF {path}：{cause}",
            "تعذر حفظ ملف PDF المشتق {path}: {cause}",
        ],
        "office.filesystem.exhausted_temporary_workspace_names" => [
            "cannot reserve a temporary Office conversion workspace",
            "temporärer Arbeitsbereich für die Office-Konvertierung kann nicht reserviert werden",
            "no se puede reservar un espacio temporal de conversión de Office",
            "无法预留 Office 转换临时工作区",
            "تعذر حجز مساحة عمل مؤقتة لتحويل Office",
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
