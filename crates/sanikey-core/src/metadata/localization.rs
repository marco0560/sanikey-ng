//! Specific translations for metadata loading and cross-reference diagnostics.

use crate::operation::{LocalizedMessage, OperationLocale};

pub(super) fn translate_message(id: &str, message: LocalizedMessage) -> LocalizedMessage {
    let [english, german, spanish, chinese, arabic] = match id {
        "metadata.io.read_failed" => [
            "Cannot read metadata {path}: {cause}",
            "Metadaten {path} können nicht gelesen werden: {cause}",
            "No se pueden leer los metadatos {path}: {cause}",
            "无法读取元数据 {path}：{cause}",
            "تعذرت قراءة البيانات الوصفية {path}: {cause}",
        ],
        "metadata.io.invalid_toml" => [
            "Invalid TOML in {path}: {cause}",
            "Ungültiges TOML in {path}: {cause}",
            "TOML no válido en {path}: {cause}",
            "{path} 中的 TOML 无效：{cause}",
            "TOML غير صالح في {path}: {cause}",
        ],
        "metadata.io.root_table_required" => [
            "Metadata file must contain a table: {path}",
            "Die Metadatendatei muss eine Tabelle enthalten: {path}",
            "El archivo de metadatos debe contener una tabla: {path}",
            "元数据文件必须包含表：{path}",
            "يجب أن يحتوي ملف البيانات الوصفية على جدول: {path}",
        ],
        "metadata.io.record_list_required" => [
            "{path}: {key} must be an array of tables",
            "{path}: {key} muss ein Array von Tabellen sein",
            "{path}: {key} debe ser una matriz de tablas",
            "{path}：{key} 必须是表数组",
            "{path}: يجب أن تكون {key} مصفوفة جداول",
        ],
        "metadata.validation.observation_point_unknown_series" => [
            "{path}: observation point {point_id} references unknown series_id {series_id}",
            "{path}: Beobachtungspunkt {point_id} verweist auf unbekannte series_id {series_id}",
            "{path}: el punto de observación {point_id} hace referencia a series_id desconocido {series_id}",
            "{path}：观测点 {point_id} 引用了未知的 series_id {series_id}",
            "{path}: تشير نقطة الملاحظة {point_id} إلى series_id غير معروف {series_id}",
        ],
        "metadata.validation.therapy_unknown_medication" => [
            "{path}: therapy {therapy_id} references unknown medication_id {medication_id}",
            "{path}: Therapie {therapy_id} verweist auf unbekannte medication_id {medication_id}",
            "{path}: la terapia {therapy_id} hace referencia a medication_id desconocido {medication_id}",
            "{path}：治疗 {therapy_id} 引用了未知的 medication_id {medication_id}",
            "{path}: يشير العلاج {therapy_id} إلى medication_id غير معروف {medication_id}",
        ],
        "metadata.validation.aifa_reference_exclusion_overlap" => [
            "{path}: medication_id has both an AIFA reference and non_aifa status: {medication_id}",
            "{path}: medication_id hat sowohl einen AIFA-Verweis als auch den Status non_aifa: {medication_id}",
            "{path}: medication_id tiene una referencia AIFA y estado non_aifa: {medication_id}",
            "{path}：medication_id 同时具有 AIFA 引用和 non_aifa 状态：{medication_id}",
            "{path}: يحتوي medication_id على مرجع AIFA وحالة non_aifa معًا: {medication_id}",
        ],
        "metadata.validation.aifa_reference_unknown_medication" => [
            "{path}: AIFA reference for unknown medication_id {medication_id}",
            "{path}: AIFA-Verweis für unbekannte medication_id {medication_id}",
            "{path}: referencia AIFA para medication_id desconocido {medication_id}",
            "{path}：AIFA 引用对应的 medication_id {medication_id} 未知",
            "{path}: مرجع AIFA لـ medication_id غير معروف {medication_id}",
        ],
        "metadata.validation.aifa_exclusion_unknown_medication" => [
            "{path}: non_aifa status for unknown medication_id {medication_id}",
            "{path}: Status non_aifa für unbekannte medication_id {medication_id}",
            "{path}: estado non_aifa para medication_id desconocido {medication_id}",
            "{path}：non_aifa 状态对应的 medication_id {medication_id} 未知",
            "{path}: حالة non_aifa لـ medication_id غير معروف {medication_id}",
        ],
        "metadata.validation.duplicate_id" => [
            "{path}: duplicate {label} ID: {item_id}",
            "{path}: doppelte {label}-ID: {item_id}",
            "{path}: ID de {label} duplicado: {item_id}",
            "{path}：{label} ID 重复：{item_id}",
            "{path}: معرّف {label} مكرر: {item_id}",
        ],
        "metadata.load.path_not_directory" => [
            "Metadata path is not a directory: {path}",
            "Der Metadatenpfad ist kein Verzeichnis: {path}",
            "La ruta de metadatos no es una carpeta: {path}",
            "元数据路径不是目录：{path}",
            "مسار البيانات الوصفية ليس مجلدًا: {path}",
        ],
        "metadata.load.directory_unavailable" => [
            "Metadata directory unavailable",
            "Metadatenverzeichnis nicht verfügbar",
            "Carpeta de metadatos no disponible",
            "元数据目录不可用",
            "مجلد البيانات الوصفية غير متاح",
        ],
        "metadata.candidate.invalid_medications_path" => [
            "Invalid medications path",
            "Ungültiger Medikamentenpfad",
            "Ruta de medicamentos no válida",
            "药物路径无效",
            "مسار الأدوية غير صالح",
        ],
        "metadata.candidate.imported_requires_isolated_layout" => [
            "Imported Rust files can only be edited with an active isolated Rust layout",
            "Importierte Rust-Dateien können nur mit einem aktiven isolierten Rust-Layout bearbeitet werden",
            "Los archivos importados de Rust solo se pueden editar con una estructura Rust aislada activa",
            "只能在隔离的 Rust 布局启用时编辑 Rust 导入文件",
            "لا يمكن تعديل ملفات Rust المستوردة إلا مع تخطيط Rust معزول نشط",
        ],
        "metadata.candidate.must_be_file" => [
            "The metadata candidate must be a file",
            "Der Metadatenkandidat muss eine Datei sein",
            "El candidato de metadatos debe ser un archivo",
            "元数据候选项必须是文件",
            "يجب أن يكون مرشح البيانات الوصفية ملفًا",
        ],
        "metadata.candidate.parent_unavailable" => [
            "Metadata candidate directory unavailable",
            "Verzeichnis des Metadatenkandidaten nicht verfügbar",
            "Carpeta del candidato de metadatos no disponible",
            "元数据候选项的目录不可用",
            "مجلد مرشح البيانات الوصفية غير متاح",
        ],
        "metadata.candidate.outside_person_directory" => [
            "The metadata candidate must belong to the person's directory",
            "Der Metadatenkandidat muss zum Verzeichnis der Person gehören",
            "El candidato de metadatos debe pertenecer a la carpeta de la persona",
            "元数据候选项必须属于该人员的目录",
            "يجب أن ينتمي مرشح البيانات الوصفية إلى مجلد الشخص",
        ],
        "metadata.candidate.symlink_forbidden" => [
            "The metadata candidate cannot be a symbolic link",
            "Der Metadatenkandidat darf kein symbolischer Link sein",
            "El candidato de metadatos no puede ser un enlace simbólico",
            "元数据候选项不能是符号链接",
            "لا يمكن أن يكون مرشح البيانات الوصفية رابطًا رمزيًا",
        ],
        "metadata.candidate.file_type_not_editable" => [
            "This metadata file type cannot be edited in the curated editor",
            "Dieser Metadatendateityp kann im Editor für kuratierte Daten nicht bearbeitet werden",
            "Este tipo de archivo de metadatos no se puede modificar en el editor de datos revisados",
            "此元数据文件类型无法在人工维护数据编辑器中编辑",
            "لا يمكن تعديل هذا النوع من ملفات البيانات الوصفية في محرر البيانات المنقحة",
        ],
        "metadata.observations.directory_not_directory" => [
            "Invalid observations directory: {path}",
            "Ungültiges Beobachtungsverzeichnis: {path}",
            "Carpeta de observaciones no válida: {path}",
            "观测目录无效：{path}",
            "مجلد الملاحظات غير صالح: {path}",
        ],
        "metadata.observations.directory_read_failed" => [
            "Cannot read observations directory {path}: {cause}",
            "Beobachtungsverzeichnis {path} kann nicht gelesen werden: {cause}",
            "No se puede leer la carpeta de observaciones {path}: {cause}",
            "无法读取观测目录 {path}：{cause}",
            "تعذرت قراءة مجلد الملاحظات {path}: {cause}",
        ],
        "metadata.observations.directory_entry_failed" => [
            "Observations directory entry is unreadable: {cause}",
            "Eintrag im Beobachtungsverzeichnis kann nicht gelesen werden: {cause}",
            "No se puede leer una entrada de la carpeta de observaciones: {cause}",
            "无法读取观测目录中的条目：{cause}",
            "تعذرت قراءة إدخال في مجلد الملاحظات: {cause}",
        ],
        "metadata.parse.exclusion_reason_unsupported" => [
            "{path}: item {index} has unsupported reason: {reason}",
            "{path}: Element {index} hat einen nicht unterstützten reason: {reason}",
            "{path}: el elemento {index} tiene un reason no admitido: {reason}",
            "{path}：项目 {index} 的 reason 不受支持：{reason}",
            "{path}: يحتوي العنصر {index} على reason غير مدعوم: {reason}",
        ],
        "metadata.parse.document_tags_table_required" => [
            "{path}: tags must be a table",
            "{path}: tags muss eine Tabelle sein",
            "{path}: tags debe ser una tabla",
            "{path}：tags 必须是表",
            "{path}: يجب أن تكون tags جدولًا",
        ],
        "metadata.parse.summary_string_required" => [
            "{path}: summary must be a string",
            "{path}: summary muss eine Zeichenfolge sein",
            "{path}: summary debe ser una cadena",
            "{path}：summary 必须是字符串",
            "{path}: يجب أن تكون summary سلسلة نصية",
        ],
        "observations.curated_series_import_conflict" => [
            "{path}: curated series {series_id} is incompatible with the import",
            "{path}: die bearbeitete Reihe {series_id} ist mit dem Import nicht kompatibel",
            "{path}: la serie revisada {series_id} es incompatible con la importación",
            "{path}：已整理的序列 {series_id} 与导入不兼容",
            "{path}: السلسلة المنقحة {series_id} غير متوافقة مع الاستيراد",
        ],
        "observations.exclusion.stale" => [
            "The selection of observations to exclude is no longer valid; review the conflicts again.",
            "Die Auswahl der auszuschließenden Beobachtungen ist nicht mehr gültig; prüfen Sie die Konflikte erneut.",
            "La selección de observaciones para excluir ya no es válida; revise los conflictos de nuevo.",
            "所选要排除的观察记录已失效；请重新检查冲突。",
            "لم يعد اختيار الملاحظات المراد استبعادها صالحًا؛ راجع التعارضات مجددًا.",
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::OperationMessageId;

    #[test]
    fn metadata_translations_preserve_every_message_placeholder() {
        fn placeholders(text: &str) -> Vec<&str> {
            let mut names: Vec<_> = text
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}').map(|(name, _)| name))
                .collect();
            names.sort_unstable();
            names
        }
        let templates = [
            (
                "metadata.load.path_not_directory",
                "il percorso dei metadati non è una directory: {path}",
            ),
            (
                "metadata.load.directory_unavailable",
                "directory dei metadati non disponibile",
            ),
            (
                "metadata.candidate.invalid_medications_path",
                "percorso farmaci non valido",
            ),
            (
                "metadata.candidate.imported_requires_isolated_layout",
                "i file importati Rust si modificano solo con un layout Rust isolato attivo",
            ),
            (
                "metadata.candidate.must_be_file",
                "il candidato metadata deve essere un file",
            ),
            (
                "metadata.candidate.parent_unavailable",
                "directory del candidato metadata non disponibile",
            ),
            (
                "metadata.candidate.outside_person_directory",
                "il candidato metadata deve appartenere alla directory della persona",
            ),
            (
                "metadata.candidate.symlink_forbidden",
                "il candidato metadata non può essere un collegamento simbolico",
            ),
            (
                "metadata.candidate.file_type_not_editable",
                "tipo di file metadata non modificabile dall'editor curato",
            ),
            (
                "metadata.observations.directory_not_directory",
                "directory osservazioni non valida: {path}",
            ),
            (
                "metadata.observations.directory_read_failed",
                "impossibile leggere directory osservazioni {path}: {cause}",
            ),
            (
                "metadata.observations.directory_entry_failed",
                "directory osservazioni non leggibile: {cause}",
            ),
            (
                "metadata.io.read_failed",
                "impossibile leggere metadati {path}: {cause}",
            ),
            (
                "metadata.io.invalid_toml",
                "TOML non valido in {path}: {cause}",
            ),
            (
                "metadata.io.root_table_required",
                "file metadati deve contenere una tabella: {path}",
            ),
            (
                "metadata.io.record_list_required",
                "{path}: {key} deve essere un array di tabelle",
            ),
            (
                "metadata.validation.observation_point_unknown_series",
                "{path}: observation point {point_id} referenzia series_id sconosciuto {series_id}",
            ),
            (
                "metadata.validation.therapy_unknown_medication",
                "{path}: therapy {therapy_id} referenzia medication_id sconosciuto {medication_id}",
            ),
            (
                "metadata.validation.aifa_reference_exclusion_overlap",
                "{path}: medication_id con riferimento AIFA e stato non_aifa: {medication_id}",
            ),
            (
                "metadata.validation.aifa_reference_unknown_medication",
                "{path}: riferimento AIFA per medication_id sconosciuto {medication_id}",
            ),
            (
                "metadata.validation.aifa_exclusion_unknown_medication",
                "{path}: stato non_aifa per medication_id sconosciuto {medication_id}",
            ),
            (
                "metadata.validation.duplicate_id",
                "{path}: id {label} duplicato: {item_id}",
            ),
            (
                "metadata.parse.exclusion_reason_unsupported",
                "{path}: elemento {index} reason non supportato: {reason}",
            ),
            (
                "metadata.parse.document_tags_table_required",
                "{path}: tags deve essere una tabella",
            ),
            (
                "metadata.parse.summary_string_required",
                "{path}: summary deve essere una stringa",
            ),
            (
                "observations.curated_series_import_conflict",
                "{path}: serie curata {series_id} incompatibile con l'importazione",
            ),
            (
                "observations.exclusion.stale",
                "La selezione delle osservazioni da escludere non è più valida; riesaminare i conflitti.",
            ),
        ];
        for (id, italian) in templates {
            let message = translate_message(id, LocalizedMessage::new(OperationMessageId::new(id)));
            for locale in [
                OperationLocale::ENGLISH,
                OperationLocale::GERMAN,
                OperationLocale::SPANISH,
                OperationLocale::CHINESE,
                OperationLocale::ARABIC,
            ] {
                let rendered = message
                    .render_for(locale)
                    .expect("translated metadata diagnostic");
                assert_eq!(
                    placeholders(&rendered),
                    placeholders(italian),
                    "{id} {locale:?}"
                );
                assert_ne!(rendered, italian);
            }
        }
    }

    #[test]
    fn stale_observation_exclusion_keeps_raw_message_and_translates_all_supported_locales() {
        let error = crate::metadata::load::stale_observation_exclusion();
        assert_eq!(
            error.localized_message_id().map(|id| id.as_str()),
            Some("observations.exclusion.stale")
        );
        assert_eq!(
            error.localized_message(OperationLocale::ITALIAN).as_deref(),
            Some(error.message())
        );
        for locale in [
            OperationLocale::ENGLISH,
            OperationLocale::GERMAN,
            OperationLocale::SPANISH,
            OperationLocale::CHINESE,
            OperationLocale::ARABIC,
        ] {
            let rendered = error
                .localized_message(locale)
                .expect("translated stale exclusion");
            assert_ne!(rendered, error.message());
        }
    }
}
