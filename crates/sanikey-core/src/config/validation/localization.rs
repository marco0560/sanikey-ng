//! Stable catalog identifiers for static configuration diagnostics.

use crate::operation::{LocalizedMessage, OperationLocale, OperationMessageId};

pub(in crate::config) fn static_message(message: &str) -> Option<LocalizedMessage> {
    let (id, italian, french) = match message {
        "[global].config_version e' obbligatorio" => (
            "config.global.version.required",
            "[global].config_version e' obbligatorio",
            "[global].config_version est obligatoire",
        ),
        "[global].config_version deve essere un intero" => (
            "config.global.version.integer",
            "[global].config_version deve essere un intero",
            "[global].config_version doit être un entier",
        ),
        "e' richiesta almeno una voce [[person]]" => (
            "config.person.required",
            "e' richiesta almeno una voce [[person]]",
            "au moins une entrée [[person]] est requise",
        ),
        "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid" => (
            "config.usb.enabled_uuid_mismatch",
            "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid",
            "les personnes activées déclarent des usb_uuid différents sans [global.usb].usb_uuid",
        ),
        "il dizionario modificato non è referenziato dagli account" => (
            "config.dictionary.unreferenced",
            "il dizionario modificato non è referenziato dagli account",
            "le dictionnaire modifié n'est référencé par aucun compte",
        ),
        "persona selezionata non usa il percorso di regole modificato" => (
            "config.rules.selected_person_not_consumer",
            "persona selezionata non usa il percorso di regole modificato",
            "la personne sélectionnée n'utilise pas le chemin de règles modifié",
        ),
        "dizionario candidato non analizzato" => (
            "config.dictionary.candidate_not_parsed",
            "dizionario candidato non analizzato",
            "le dictionnaire candidat n'a pas été analysé",
        ),
        _ => return None,
    };
    Some(
        LocalizedMessage::new(OperationMessageId::new(id))
            .with_template(OperationLocale::ITALIAN, italian)
            .with_template(OperationLocale::FRENCH, french)
            .with_template(OperationLocale::ENGLISH, match id {
                "config.global.version.required" => "[global].config_version is required",
                "config.global.version.integer" => "[global].config_version must be an integer",
                "config.person.required" => "at least one [[person]] entry is required",
                "config.usb.enabled_uuid_mismatch" => "enabled people declare different usb_uuid values without [global.usb].usb_uuid",
                "config.dictionary.unreferenced" => "the edited dictionary is not referenced by any account",
                "config.rules.selected_person_not_consumer" => "the selected person does not use the edited rules path",
                "config.dictionary.candidate_not_parsed" => "candidate dictionary was not parsed",
                _ => unreachable!("static message ID is covered by its match"),
            })
            .with_template(OperationLocale::GERMAN, match id {
                "config.global.version.required" => "[global].config_version ist erforderlich",
                "config.global.version.integer" => "[global].config_version muss eine Ganzzahl sein",
                "config.person.required" => "mindestens ein [[person]]-Eintrag ist erforderlich",
                "config.usb.enabled_uuid_mismatch" => "aktivierte Personen geben unterschiedliche usb_uuid-Werte ohne [global.usb].usb_uuid an",
                "config.dictionary.unreferenced" => "das bearbeitete Wörterbuch wird von keinem Konto referenziert",
                "config.rules.selected_person_not_consumer" => "die ausgewählte Person verwendet den bearbeiteten Regelpfad nicht",
                "config.dictionary.candidate_not_parsed" => "das Wörterbuch wurde nicht analysiert",
                _ => unreachable!("static message ID is covered by its match"),
            })
            .with_template(OperationLocale::SPANISH, match id {
                "config.global.version.required" => "se requiere [global].config_version",
                "config.global.version.integer" => "[global].config_version debe ser un entero",
                "config.person.required" => "se requiere al menos una entrada [[person]]",
                "config.usb.enabled_uuid_mismatch" => "las personas habilitadas declaran valores usb_uuid distintos sin [global.usb].usb_uuid",
                "config.dictionary.unreferenced" => "ninguna cuenta hace referencia al diccionario editado",
                "config.rules.selected_person_not_consumer" => "la persona seleccionada no usa la ruta de reglas editada",
                "config.dictionary.candidate_not_parsed" => "el diccionario candidato no se analizó",
                _ => unreachable!("static message ID is covered by its match"),
            })
            .with_template(OperationLocale::CHINESE, match id {
                "config.global.version.required" => "必须设置 [global].config_version",
                "config.global.version.integer" => "[global].config_version 必须是整数",
                "config.person.required" => "至少需要一个 [[person]] 条目",
                "config.usb.enabled_uuid_mismatch" => "已启用的人员声明了不同的 usb_uuid，但未设置 [global.usb].usb_uuid",
                "config.dictionary.unreferenced" => "没有账户引用已编辑的词典",
                "config.rules.selected_person_not_consumer" => "所选人员未使用已编辑的规则路径",
                "config.dictionary.candidate_not_parsed" => "候选词典尚未解析",
                _ => unreachable!("static message ID is covered by its match"),
            })
            .with_template(OperationLocale::ARABIC, match id {
                "config.global.version.required" => "الحقل [global].config_version مطلوب",
                "config.global.version.integer" => "يجب أن يكون [global].config_version عددًا صحيحًا",
                "config.person.required" => "يلزم إدخال واحد على الأقل من [[person]]",
                "config.usb.enabled_uuid_mismatch" => "تعلن الأشخاص المفعّلون عن قيم usb_uuid مختلفة دون [global.usb].usb_uuid",
                "config.dictionary.unreferenced" => "لا يشير أي حساب إلى القاموس المعدّل",
                "config.rules.selected_person_not_consumer" => "لا تستخدم الشخصية المحددة مسار القواعد المعدّل",
                "config.dictionary.candidate_not_parsed" => "لم يتم تحليل القاموس المرشح",
                _ => unreachable!("static message ID is covered by its match"),
            }),
    )
}

pub(in crate::config) fn template<const N: usize>(
    id: &'static str,
    italian: &'static str,
    french: &'static str,
    arguments: [(&'static str, String); N],
) -> LocalizedMessage {
    let message = LocalizedMessage::new(OperationMessageId::new(id))
        .with_template(OperationLocale::ITALIAN, italian)
        .with_template(OperationLocale::FRENCH, french);
    let message = match id {
        "config.value.table" => with_locales(
            message,
            "{context} must be a table",
            "{context} muss eine Tabelle sein",
            "{context} debe ser una tabla",
            "{context} 必须是表",
            "يجب أن يكون {context} جدولًا",
        ),
        "config.fields.unknown" => with_locales(
            message,
            "{context} has unknown fields: {fields}",
            "{context} enthält unbekannte Felder: {fields}",
            "{context} contiene campos desconocidos: {fields}",
            "{context} 含有未知字段：{fields}",
            "يحتوي {context} على حقول غير معروفة: {fields}",
        ),
        "config.field.string_required" => with_locales(
            message,
            "{context} field {field} must be a nonempty string",
            "das Feld {context}.{field} muss eine nichtleere Zeichenfolge sein",
            "el campo {context}.{field} debe ser una cadena no vacía",
            "{context} 字段 {field} 必须是非空字符串",
            "يجب أن يكون الحقل {field} في {context} نصًا غير فارغ",
        ),
        "config.person.table" => with_locales(
            message,
            "[[person]] entry {index} must be a table",
            "[[person]]-Eintrag {index} muss eine Tabelle sein",
            "La entrada [[person]] {index} debe ser una tabla",
            "[[person]] 条目 {index} 必须是表",
            "يجب أن يكون إدخال [[person]] {index} جدولًا",
        ),
        "config.person.fields.unknown" => with_locales(
            message,
            "[[person]] entry {index} has unknown fields: {fields}",
            "[[person]]-Eintrag {index} enthält unbekannte Felder: {fields}",
            "La entrada [[person]] {index} contiene campos desconocidos: {fields}",
            "[[person]] 条目 {index} 包含未知字段：{fields}",
            "يحتوي إدخال [[person]] {index} على حقول غير معروفة: {fields}",
        ),
        "config.person.fields_missing" => with_locales(
            message,
            "[[person]] entry {index} has missing fields: {fields}",
            "In [[person]]-Eintrag {index} fehlen Felder: {fields}",
            "Faltan campos en la entrada [[person]] {index}: {fields}",
            "[[person]] 条目 {index} 缺少字段：{fields}",
            "توجد حقول مفقودة في إدخال [[person]] {index}: {fields}",
        ),
        "config.person.id.invalid" => with_locales(
            message,
            "[[person]] entry {index} has invalid ID {id}; use lowercase letters, digits and hyphens",
            "[[person]]-Eintrag {index} hat ungültige ID {id}; verwenden Sie Kleinbuchstaben, Ziffern und Bindestriche",
            "La entrada [[person]] {index} tiene un ID no válido {id}; use minúsculas, dígitos y guiones",
            "[[person]] 条目 {index} 的 ID {id} 无效；请使用小写字母、数字和连字符",
            "يحتوي إدخال [[person]] {index} على معرّف غير صالح {id}؛ استخدم أحرفًا صغيرة وأرقامًا وشرطات",
        ),
        "config.person.field.boolean" => with_locales(
            message,
            "[[person]] entry {index} field enabled must be a boolean",
            "Feld enabled in [[person]]-Eintrag {index} muss ein boolescher Wert sein",
            "El campo enabled de la entrada [[person]] {index} debe ser booleano",
            "[[person]] 条目 {index} 的 enabled 字段必须是布尔值",
            "يجب أن يكون الحقل enabled في إدخال [[person]] {index} قيمة منطقية",
        ),
        "config.person.field.string_or_null_required" => with_locales(
            message,
            "[[person]] entry {index} field usb_uuid must be a nonempty string or null",
            "Feld usb_uuid in [[person]]-Eintrag {index} muss eine nicht leere Zeichenfolge oder null sein",
            "El campo usb_uuid de la entrada [[person]] {index} debe ser una cadena no vacía o nulo",
            "[[person]] 条目 {index} 的 usb_uuid 字段必须是非空字符串或空值",
            "يجب أن يكون الحقل usb_uuid في إدخال [[person]] {index} سلسلة نصية غير فارغة أو قيمة null",
        ),
        "config.person.usb_uuid.required" => with_locales(
            message,
            "[[person]] entry {index} requires usb_uuid or [global.usb].usb_uuid",
            "[[person]]-Eintrag {index} erfordert usb_uuid oder [global.usb].usb_uuid",
            "La entrada [[person]] {index} requiere usb_uuid o [global.usb].usb_uuid",
            "[[person]] 条目 {index} 需要 usb_uuid 或 [global.usb].usb_uuid",
            "يتطلب إدخال [[person]] {index} قيمة usb_uuid أو [global.usb].usb_uuid",
        ),
        "config.person.id.duplicate" => with_locales(
            message,
            "Duplicate patient ID: {id}",
            "Doppelte Patienten-ID: {id}",
            "ID de paciente duplicado: {id}",
            "患者 ID 重复：{id}",
            "معرّف مريض مكرر: {id}",
        ),
        "config.usb.enabled_uuid_conflict" => with_locales(
            message,
            "[global.usb].usb_uuid conflicts with usb_uuid values of enabled patients: {values}",
            "[global.usb].usb_uuid steht im Konflikt mit usb_uuid-Werten aktivierter Patienten: {values}",
            "[global.usb].usb_uuid entra en conflicto con los valores usb_uuid de los pacientes habilitados: {values}",
            "[global.usb].usb_uuid 与已启用患者的 usb_uuid 值冲突：{values}",
            "تتعارض [global.usb].usb_uuid مع قيم usb_uuid للمرضى المفعّلين: {values}",
        ),
        "config.person.field.string_required" => with_locales(
            message,
            "[[person]] entry {index} field {field} must be a nonempty string",
            "Feld {field} in [[person]]-Eintrag {index} muss eine nicht leere Zeichenfolge sein",
            "El campo {field} de la entrada [[person]] {index} debe ser una cadena no vacía",
            "[[person]] 条目 {index} 的 {field} 字段必须是非空字符串",
            "يجب أن يكون الحقل {field} في إدخال [[person]] {index} سلسلة نصية غير فارغة",
        ),
        "config.person.selected.missing" => with_locales(
            message,
            "Selected person is missing: {person_id}",
            "Ausgewählte Person fehlt: {person_id}",
            "Falta la persona seleccionada: {person_id}",
            "所选人员不存在：{person_id}",
            "الشخص المحدد غير موجود: {person_id}",
        ),
        "config.parameter_rules.common.missing" => with_locales(
            message,
            "Common parameter rules are missing: {path}",
            "Gemeinsame Parameterregeln fehlen: {path}",
            "Faltan las reglas de parámetros comunes: {path}",
            "缺少公共参数规则：{path}",
            "قواعد المعلمات المشتركة مفقودة: {path}",
        ),
        "config.path.unresolvable" => with_locales(
            message,
            "Cannot resolve path {path}: {cause}",
            "Pfad {path} kann nicht aufgelöst werden: {cause}",
            "No se puede resolver la ruta {path}: {cause}",
            "无法解析路径 {path}：{cause}",
            "تعذر تحديد المسار {path}: {cause}",
        ),
        "config.toml.invalid" => with_locales(
            message,
            "Invalid TOML in {path}: {cause}",
            "Ungültiges TOML in {path}: {cause}",
            "TOML no válido en {path}: {cause}",
            "{path} 中的 TOML 无效：{cause}",
            "TOML غير صالح في {path}: {cause}",
        ),
        "config.cwd.unavailable" => with_locales(
            message,
            "Current directory unavailable: {cause}",
            "Aktuelles Verzeichnis nicht verfügbar: {cause}",
            "Carpeta actual no disponible: {cause}",
            "当前目录不可用：{cause}",
            "المجلد الحالي غير متاح: {cause}",
        ),
        "config.accounts.not_found" => with_locales(
            message,
            "Account configuration not found: {path}",
            "Kontenkonfiguration nicht gefunden: {path}",
            "No se encontró la configuración de cuentas: {path}",
            "找不到账户配置：{path}",
            "لم يتم العثور على إعدادات الحسابات: {path}",
        ),
        "config.accounts.read_failed" => with_locales(
            message,
            "Cannot read account configuration {path}: {cause}",
            "Kontenkonfiguration {path} kann nicht gelesen werden: {cause}",
            "No se puede leer la configuración de cuentas {path}: {cause}",
            "无法读取账户配置 {path}：{cause}",
            "تعذرت قراءة إعدادات الحسابات {path}: {cause}",
        ),
        "config.dictionary.read_failed" => with_locales(
            message,
            "Cannot read dictionary {context} in {path}: {cause}",
            "Wörterbuch {context} in {path} kann nicht gelesen werden: {cause}",
            "No se puede leer el diccionario {context} en {path}: {cause}",
            "无法读取 {path} 中的词典 {context}：{cause}",
            "تعذرت قراءة القاموس {context} في {path}: {cause}",
        ),
        "config.dictionary.table" => with_locales(
            message,
            "{context} dictionary must be a table",
            "{context} Wörterbuch muss eine Tabelle sein",
            "{context} el diccionario debe ser una tabla",
            "{context} 词典必须是表",
            "{context} يجب أن يكون القاموس جدولًا",
        ),
        "config.dictionary.sections_unknown" => with_locales(
            message,
            "{context} dictionary has unknown sections: {sections}",
            "{context} Wörterbuch enthält unbekannte Abschnitte: {sections}",
            "{context} el diccionario contiene secciones desconocidas: {sections}",
            "{context} 词典包含未知节：{sections}",
            "{context} يحتوي القاموس على أقسام غير معروفة: {sections}",
        ),
        "config.dictionary.keys.nonempty_strings" => with_locales(
            message,
            "{context} keys must be nonempty strings",
            "{context} Schlüssel müssen nicht leere Zeichenfolgen sein",
            "{context} las claves deben ser cadenas no vacías",
            "{context} 键必须是非空字符串",
            "{context} يجب أن تكون المفاتيح سلاسل نصية غير فارغة",
        ),
        "config.dictionary.values.nonempty_string_list" => with_locales(
            message,
            "{key_context} must be a nonempty list of strings",
            "{key_context} muss eine nicht leere Liste von Zeichenfolgen sein",
            "{key_context} debe ser una lista no vacía de cadenas",
            "{key_context} 必须是非空字符串列表",
            "{key_context} يجب أن يكون قائمة غير فارغة من السلاسل النصية",
        ),
        "config.dictionary.values.nonempty_strings" => with_locales(
            message,
            "{key_context} must contain only nonempty strings",
            "{key_context} darf nur nicht leere Zeichenfolgen enthalten",
            "{key_context} debe contener solo cadenas no vacías",
            "{key_context} 只能包含非空字符串",
            "{key_context} يجب ألا يحتوي إلا على سلاسل نصية غير فارغة",
        ),
        "config.path.not_found" => with_locales(
            message,
            "{context} field {field} path does not exist: {path}",
            "{context} Feld {field}: Pfad existiert nicht: {path}",
            "{context} el campo {field} contiene una ruta inexistente: {path}",
            "{context} 字段 {field} 的路径不存在：{path}",
            "{context} مسار الحقل {field} غير موجود: {path}",
        ),
        "config.field.string_or_null_required" => with_locales(
            message,
            "{context} field {field} must be a nonempty string or null",
            "{context} Feld {field} muss eine nicht leere Zeichenfolge oder null sein",
            "{context} el campo {field} debe ser una cadena no vacía o nulo",
            "{context} 字段 {field} 必须是非空字符串或空值",
            "{context} يجب أن يكون الحقل {field} سلسلة نصية غير فارغة أو قيمة null",
        ),
        "config.value.boolean" => with_locales(
            message,
            "{context} field {field} must be a boolean",
            "{context} Feld {field} muss ein boolescher Wert sein",
            "{context} el campo {field} debe ser booleano",
            "{context} 字段 {field} 必须是布尔值",
            "{context} يجب أن يكون الحقل {field} قيمة منطقية",
        ),
        "config.value.positive_integer" => with_locales(
            message,
            "{context} field {field} must be a positive integer",
            "{context} Feld {field} muss eine positive ganze Zahl sein",
            "{context} el campo {field} debe ser un entero positivo",
            "{context} 字段 {field} 必须是正整数",
            "{context} يجب أن يكون الحقل {field} عددًا صحيحًا موجبًا",
        ),
        "config.value.choice" => with_locales(
            message,
            "{context} field {field} must be one of: {choices}",
            "{context} Feld {field} muss einer der folgenden Werte sein: {choices}",
            "{context} el campo {field} debe ser uno de: {choices}",
            "{context} 字段 {field} 必须为以下值之一：{choices}",
            "{context} يجب أن يكون الحقل {field} إحدى القيم التالية: {choices}",
        ),
        "config.value.color" => with_locales(
            message,
            "{context} field {field} must be a #rrggbb color",
            "{context} Feld {field} muss eine Farbe im Format #rrggbb sein",
            "{context} el campo {field} debe ser un color #rrggbb",
            "{context} 字段 {field} 必须是 #rrggbb 颜色",
            "{context} يجب أن يكون الحقل {field} لونًا بالصيغة #rrggbb",
        ),
        "config.value.string" => with_locales(
            message,
            "{context} field {field} must be a string",
            "{context} Feld {field} muss eine Zeichenfolge sein",
            "{context} el campo {field} debe ser una cadena",
            "{context} 字段 {field} 必须是字符串",
            "{context} يجب أن يكون الحقل {field} سلسلة نصية",
        ),
        "config.value.max_length" => with_locales(
            message,
            "{context} field {field} must be at most 120 characters",
            "{context} Feld {field} darf höchstens 120 Zeichen enthalten",
            "{context} el campo {field} debe tener como máximo 120 caracteres",
            "{context} 字段 {field} 最多为 120 个字符",
            "{context} يجب ألا يتجاوز الحقل {field} عدد 120 حرفًا",
        ),
        "config.value.number" => with_locales(
            message,
            "{context} field {field} must be a number",
            "{context} Feld {field} muss eine Zahl sein",
            "{context} el campo {field} debe ser un número",
            "{context} 字段 {field} 必须是数字",
            "{context} يجب أن يكون الحقل {field} عددًا",
        ),
        "config.value.number_range" => with_locales(
            message,
            "{context} field {field} must be between {minimum} and {maximum}",
            "{context} Feld {field} muss zwischen {minimum} und {maximum} liegen",
            "{context} el campo {field} debe estar entre {minimum} y {maximum}",
            "{context} 字段 {field} 必须介于 {minimum} 和 {maximum} 之间",
            "{context} يجب أن يكون الحقل {field} بين {minimum} و{maximum}",
        ),
        "config.value.string_list" => with_locales(
            message,
            "{context} field {field} must be a list of strings",
            "{context} Feld {field} muss eine Liste von Zeichenfolgen sein",
            "{context} el campo {field} debe ser una lista de cadenas",
            "{context} 字段 {field} 必须是字符串列表",
            "{context} يجب أن يكون الحقل {field} قائمة سلاسل نصية",
        ),
        "config.value.nonempty_string_list" => with_locales(
            message,
            "{context} field {field} must contain only nonempty strings",
            "{context} Feld {field} darf nur nicht leere Zeichenfolgen enthalten",
            "{context} el campo {field} debe contener solo cadenas no vacías",
            "{context} 字段 {field} 只能包含非空字符串",
            "{context} يجب ألا يحتوي الحقل {field} إلا على سلاسل نصية غير فارغة",
        ),
        _ => message,
    };
    arguments
        .into_iter()
        .fold(message, |message, (name, value)| {
            message.with_argument(name, value)
        })
}

fn with_locales(
    message: LocalizedMessage,
    english: &'static str,
    german: &'static str,
    spanish: &'static str,
    chinese: &'static str,
    arabic: &'static str,
) -> LocalizedMessage {
    message
        .with_template(OperationLocale::ENGLISH, english)
        .with_template(OperationLocale::GERMAN, german)
        .with_template(OperationLocale::SPANISH, spanish)
        .with_template(OperationLocale::CHINESE, chinese)
        .with_template(OperationLocale::ARABIC, arabic)
}

#[cfg(test)]
mod tests {
    use super::{static_message, template};
    use crate::operation::OperationLocale;

    const LOCALES: [OperationLocale; 5] = [
        OperationLocale::ENGLISH,
        OperationLocale::GERMAN,
        OperationLocale::SPANISH,
        OperationLocale::CHINESE,
        OperationLocale::ARABIC,
    ];

    #[test]
    fn selected_configuration_messages_cover_all_desktop_locales() {
        for source in [
            "[global].config_version e' obbligatorio",
            "[global].config_version deve essere un intero",
            "e' richiesta almeno una voce [[person]]",
            "i pazienti abilitati dichiarano usb_uuid differenti senza [global.usb].usb_uuid",
            "il dizionario modificato non è referenziato dagli account",
            "persona selezionata non usa il percorso di regole modificato",
            "dizionario candidato non analizzato",
        ] {
            let message = static_message(source).expect("known static configuration message");
            for locale in LOCALES {
                assert!(message.render_for(locale).is_some(), "{}", locale.as_str());
            }
        }

        for (id, italian, french, expected) in [
            (
                "config.value.table",
                "{context} deve essere una tabella",
                "{context} doit être une table",
                "account",
            ),
            (
                "config.fields.unknown",
                "{context} campi sconosciuti: {fields}",
                "{context} champs inconnus : {fields}",
                "x",
            ),
        ] {
            let message = template(
                id,
                italian,
                french,
                [
                    ("context", "account".to_owned()),
                    ("fields", "x".to_owned()),
                ],
            );
            for locale in LOCALES {
                let rendered = message.render_for(locale).expect("translated template");
                assert!(rendered.contains(expected), "{rendered}");
                assert!(!rendered.contains("{context}"), "{rendered}");
                assert!(!rendered.contains("{fields}"), "{rendered}");
            }
        }
    }
}

#[cfg(test)]
mod template_coverage_tests {
    use super::*;

    #[test]
    fn structured_configuration_translations_preserve_renderable_arguments() {
        let templates = [
            (
                "config.person.table",
                "voce [[person]] {index} deve essere una tabella",
            ),
            (
                "config.person.fields.unknown",
                "voce [[person]] {index} campi sconosciuti: {fields}",
            ),
            (
                "config.person.field.boolean",
                "voce [[person]] {index} campo enabled deve essere booleano",
            ),
            (
                "config.person.field.string_or_null_required",
                "voce [[person]] {index} campo usb_uuid deve essere una stringa non vuota o nullo",
            ),
            (
                "config.person.usb_uuid.required",
                "voce [[person]] {index} campi mancanti: usb_uuid or [global.usb].usb_uuid",
            ),
            (
                "config.person.selected.missing",
                "persona selezionata assente: {person_id}",
            ),
            (
                "config.parameter_rules.common.missing",
                "regole parametri comuni assenti: {path}",
            ),
            (
                "config.path.unresolvable",
                "percorso non risolvibile {path}: {cause}",
            ),
            ("config.toml.invalid", "TOML non valido in {path}: {cause}"),
            (
                "config.cwd.unavailable",
                "directory corrente non disponibile: {cause}",
            ),
            (
                "config.accounts.not_found",
                "configurazione account non trovata: {path}",
            ),
            (
                "config.accounts.read_failed",
                "impossibile leggere configurazione account {path}: {cause}",
            ),
            (
                "config.person.fields_missing",
                "voce [[person]] {index} campi mancanti: {fields}",
            ),
            (
                "config.person.id.invalid",
                "voce [[person]] {index} ha id non valido {id}; usare lettere minuscole, cifre e trattini",
            ),
            ("config.person.id.duplicate", "id paziente duplicato: {id}"),
            (
                "config.usb.enabled_uuid_conflict",
                "[global.usb].usb_uuid e' in conflitto con i valori usb_uuid dei pazienti abilitati: {values}",
            ),
            (
                "config.person.field.string_required",
                "voce [[person]] {index} campo {field} deve essere una stringa non vuota",
            ),
            (
                "config.dictionary.read_failed",
                "impossibile leggere dizionario {context} in {path}: {cause}",
            ),
            (
                "config.dictionary.table",
                "{context} dizionario deve essere una tabella",
            ),
            (
                "config.dictionary.sections_unknown",
                "{context} dizionario sezioni sconosciute: {sections}",
            ),
            ("config.value.table", "{context} deve essere una tabella"),
            (
                "config.dictionary.keys.nonempty_strings",
                "{context} chiavi devono essere stringhe non vuote",
            ),
            (
                "config.dictionary.values.nonempty_string_list",
                "{key_context} deve essere una lista non vuota di stringhe",
            ),
            (
                "config.dictionary.values.nonempty_strings",
                "{key_context} deve contenere solo stringhe non vuote",
            ),
            (
                "config.field.string_required",
                "{context} campo {field} deve essere una stringa non vuota",
            ),
            (
                "config.path.not_found",
                "{context} campo {field} percorso inesistente: {path}",
            ),
            (
                "config.fields.unknown",
                "{context} campi sconosciuti: {fields}",
            ),
            (
                "config.field.string_or_null_required",
                "{context} campo {field} deve essere una stringa non vuota o nullo",
            ),
            (
                "config.value.boolean",
                "{context} campo {field} deve essere booleano",
            ),
            (
                "config.value.positive_integer",
                "{context} campo {field} deve essere un intero positivo",
            ),
            (
                "config.value.choice",
                "{context} campo {field} deve essere uno tra: {choices}",
            ),
            (
                "config.value.color",
                "{context} campo {field} deve essere un colore #rrggbb",
            ),
            (
                "config.value.string",
                "{context} campo {field} deve essere una stringa",
            ),
            (
                "config.value.max_length",
                "{context} campo {field} deve essere al massimo 120 caratteri",
            ),
            (
                "config.value.number",
                "{context} campo {field} deve essere un numero",
            ),
            (
                "config.value.number_range",
                "{context} campo {field} deve essere tra {minimum} e {maximum}",
            ),
            (
                "config.value.string_list",
                "{context} campo {field} deve essere una lista di stringhe",
            ),
            (
                "config.value.nonempty_string_list",
                "{context} campo {field} deve contenere solo stringhe non vuote",
            ),
        ];
        for (id, italian) in templates {
            let message = template(
                id,
                italian,
                "fr",
                [
                    ("context", "[synthetic]".to_owned()),
                    ("fields", "x, y".to_owned()),
                    ("field", "synthetic_field".to_owned()),
                    ("path", "/synthetic/{file}".to_owned()),
                    ("cause", "synthetic {cause}".to_owned()),
                    ("person_id", "person-a".to_owned()),
                    ("index", "3".to_owned()),
                    ("id", "person-a".to_owned()),
                    ("values", "usb-a, usb-b".to_owned()),
                    ("sections", "x".to_owned()),
                    ("key_context", "dictionary.term".to_owned()),
                    ("choices", "a, b".to_owned()),
                    ("minimum", "0".to_owned()),
                    ("maximum", "1".to_owned()),
                ],
            );
            for locale in [
                OperationLocale::ENGLISH,
                OperationLocale::GERMAN,
                OperationLocale::SPANISH,
                OperationLocale::CHINESE,
                OperationLocale::ARABIC,
            ] {
                let rendered = message
                    .render_for(locale)
                    .expect("translated configuration diagnostic");
                for name in [
                    "context",
                    "fields",
                    "field",
                    "path",
                    "person_id",
                    "index",
                    "id",
                    "values",
                    "sections",
                    "key_context",
                    "choices",
                    "minimum",
                    "maximum",
                ] {
                    assert!(
                        !rendered.contains(&format!("{{{name}}}")),
                        "{id} {locale:?}: {rendered}"
                    );
                }
                if italian.contains("{path}") {
                    assert!(rendered.contains("/synthetic/{file}"));
                }
                if italian.contains("{cause}") {
                    assert!(rendered.contains("synthetic {cause}"));
                }
                if id == "config.person.field.string_required" {
                    assert!(rendered.contains("synthetic_field"), "{rendered}");
                }
            }
        }
    }
}
