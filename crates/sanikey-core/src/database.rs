//! Archivio SQLite per documenti e metadati clinici curati.

#[cfg(test)]
mod tests;

use crate::config::PersonConfig;
use crate::dicom::DicomStudy;
use crate::logging::{
    Component as LogComponent, TraceField, TraceOmission, TraceValue, trace_current,
    trace_sensitive_text,
};
use crate::metadata::{CuratedMetadata, DocumentRecord};
use crate::operation::{
    ErrorCode, LocalizedMessage, OperationError, OperationLocale, OperationMessageId,
};
use crate::pdf::ExtractedText;
use rusqlite::{Connection, Params, params};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static BUILD_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn translated_storage_message(id: &str, message: LocalizedMessage) -> LocalizedMessage {
    let [english, german, spanish, chinese, arabic] = match id {
        "database.sqlite.create_parent" => [
            "Cannot create SQLite directory {path}: {cause}",
            "SQLite-Verzeichnis {path} kann nicht erstellt werden: {cause}",
            "No se puede crear la carpeta SQLite {path}: {cause}",
            "无法创建 SQLite 目录 {path}：{cause}",
            "تعذر إنشاء مجلد SQLite {path}: {cause}",
        ],
        "database.sqlite.open_temporary" => [
            "Cannot open temporary SQLite database: {cause}",
            "Temporäre SQLite-Datenbank kann nicht geöffnet werden: {cause}",
            "No se puede abrir la base de datos SQLite temporal: {cause}",
            "无法打开临时 SQLite 数据库：{cause}",
            "تعذر فتح قاعدة بيانات SQLite المؤقتة: {cause}",
        ],
        "database.sqlite.enable_foreign_keys" => [
            "Cannot enable SQLite foreign keys: {cause}",
            "SQLite-Fremdschlüssel können nicht aktiviert werden: {cause}",
            "No se pueden activar las claves externas de SQLite: {cause}",
            "无法启用 SQLite 外键：{cause}",
            "تعذر تفعيل المفاتيح الخارجية في SQLite: {cause}",
        ],
        "database.sqlite.begin_transaction" => [
            "Cannot begin SQLite transaction: {cause}",
            "SQLite-Transaktion kann nicht begonnen werden: {cause}",
            "No se puede iniciar la transacción SQLite: {cause}",
            "无法开始 SQLite 事务：{cause}",
            "تعذر بدء معاملة SQLite: {cause}",
        ],
        "database.sqlite.create_schema" => [
            "Cannot create SQLite schema: {cause}",
            "SQLite-Schema kann nicht erstellt werden: {cause}",
            "No se puede crear el esquema SQLite: {cause}",
            "无法创建 SQLite 架构：{cause}",
            "تعذر إنشاء مخطط SQLite: {cause}",
        ],
        "database.sqlite.commit_transaction" => [
            "Cannot commit SQLite transaction: {cause}",
            "SQLite-Transaktion kann nicht bestätigt werden: {cause}",
            "No se puede confirmar la transacción SQLite: {cause}",
            "无法提交 SQLite 事务：{cause}",
            "تعذر تثبيت معاملة SQLite: {cause}",
        ],
        "database.sqlite.finalize" => [
            "Cannot finalize database {path}: {cause}",
            "Datenbank {path} kann nicht fertiggestellt werden: {cause}",
            "No se puede finalizar la base de datos {path}: {cause}",
            "无法完成数据库 {path}：{cause}",
            "تعذر إنهاء قاعدة البيانات {path}: {cause}",
        ],
        "database.sqlite.duplicate_document_id" => [
            "Duplicate SQLite document ID {id} between {previous} and {current}; conflict detected before insertion",
            "Doppelte SQLite-Dokument-ID {id} zwischen {previous} und {current}; Konflikt vor dem Einfügen erkannt",
            "ID de documento SQLite duplicado {id} entre {previous} y {current}; conflicto detectado antes de insertar",
            "{previous} 和 {current} 的 SQLite 文档 ID {id} 重复；在插入前检测到冲突",
            "معرّف مستند SQLite مكرر {id} بين {previous} و{current}؛ تم اكتشاف التعارض قبل الإدراج",
        ],
        "database.sqlite.insert_document" => [
            "Cannot insert SQLite document {location} (ID {id}): {cause}",
            "SQLite-Dokument {location} (ID {id}) kann nicht eingefügt werden: {cause}",
            "No se puede insertar el documento SQLite {location} (ID {id}): {cause}",
            "无法插入 SQLite 文档 {location}（ID {id}）：{cause}",
            "تعذر إدراج مستند SQLite {location} (المعرّف {id}): {cause}",
        ],
        "database.sqlite.insert_extracted_text" => [
            "Cannot insert extracted text in SQLite: {cause}",
            "Extrahierter Text kann nicht in SQLite eingefügt werden: {cause}",
            "No se puede insertar el texto extraído en SQLite: {cause}",
            "无法在 SQLite 中插入提取的文本：{cause}",
            "تعذر إدراج النص المستخرج في SQLite: {cause}",
        ],
        "database.sqlite.index_document_fts" => [
            "Cannot index FTS5 document: {cause}",
            "FTS5-Dokument kann nicht indiziert werden: {cause}",
            "No se puede indexar el documento FTS5: {cause}",
            "无法为 FTS5 文档建立索引：{cause}",
            "تعذرت فهرسة مستند FTS5: {cause}",
        ],
        "database.sqlite.insert_problem" => [
            "Cannot insert problem: {cause}",
            "Problem kann nicht eingefügt werden: {cause}",
            "No se puede insertar el problema: {cause}",
            "无法插入健康问题：{cause}",
            "تعذر إدراج المشكلة: {cause}",
        ],
        "database.sqlite.insert_medication" => [
            "Cannot insert medication: {cause}",
            "Medikament kann nicht eingefügt werden: {cause}",
            "No se puede insertar el medicamento: {cause}",
            "无法插入药物：{cause}",
            "تعذر إدراج الدواء: {cause}",
        ],
        "database.sqlite.insert_therapy" => [
            "Cannot insert therapy: {cause}",
            "Therapie kann nicht eingefügt werden: {cause}",
            "No se puede insertar la terapia: {cause}",
            "无法插入治疗：{cause}",
            "تعذر إدراج العلاج: {cause}",
        ],
        "database.sqlite.insert_procedure" => [
            "Cannot insert procedure: {cause}",
            "Verfahren kann nicht eingefügt werden: {cause}",
            "No se puede insertar el procedimiento: {cause}",
            "无法插入医疗操作：{cause}",
            "تعذر إدراج الإجراء: {cause}",
        ],
        "database.sqlite.insert_observation" => [
            "Cannot insert observation: {cause}",
            "Beobachtung kann nicht eingefügt werden: {cause}",
            "No se puede insertar la observación: {cause}",
            "无法插入观测记录：{cause}",
            "تعذر إدراج الملاحظة: {cause}",
        ],
        "database.sqlite.insert_observation_series" => [
            "Cannot insert observation series: {cause}",
            "Beobachtungsreihe kann nicht eingefügt werden: {cause}",
            "No se puede insertar la serie de observaciones: {cause}",
            "无法插入观测序列：{cause}",
            "تعذر إدراج سلسلة الملاحظات: {cause}",
        ],
        "database.sqlite.insert_observation_point" => [
            "Cannot insert observation point: {cause}",
            "Beobachtungspunkt kann nicht eingefügt werden: {cause}",
            "No se puede insertar el punto de observación: {cause}",
            "无法插入观测点：{cause}",
            "تعذر إدراج نقطة الملاحظة: {cause}",
        ],
        "database.sqlite.insert_timeline_event" => [
            "Cannot insert timeline event: {cause}",
            "Chronikereignis kann nicht eingefügt werden: {cause}",
            "No se puede insertar el evento cronológico: {cause}",
            "无法插入时间线事件：{cause}",
            "تعذر إدراج حدث التسلسل الزمني: {cause}",
        ],
        "database.dicom.viewer_count_out_of_range" => [
            "DICOM viewer count out of range: {cause}",
            "Anzahl der DICOM-Viewer außerhalb des gültigen Bereichs: {cause}",
            "Número de visores DICOM fuera de rango: {cause}",
            "DICOM 查看器数量超出范围：{cause}",
            "عدد عوارض DICOM خارج النطاق: {cause}",
        ],
        "database.dicom.warning_count_out_of_range" => [
            "DICOM warning count out of range: {cause}",
            "Anzahl der DICOM-Warnungen außerhalb des gültigen Bereichs: {cause}",
            "Número de avisos DICOM fuera de rango: {cause}",
            "DICOM 警告数量超出范围：{cause}",
            "عدد تحذيرات DICOM خارج النطاق: {cause}",
        ],
        "database.dicom.instance_count_out_of_range" => [
            "DICOM instance count out of range: {cause}",
            "Anzahl der DICOM-Instanzen außerhalb des gültigen Bereichs: {cause}",
            "Número de instancias DICOM fuera de rango: {cause}",
            "DICOM 实例数量超出范围：{cause}",
            "عدد مثيلات DICOM خارج النطاق: {cause}",
        ],
        "database.sqlite.insert_dicom_study" => [
            "Cannot insert DICOM study: {cause}",
            "DICOM-Studie kann nicht eingefügt werden: {cause}",
            "No se puede insertar el estudio DICOM: {cause}",
            "无法插入 DICOM 检查：{cause}",
            "تعذر إدراج دراسة DICOM: {cause}",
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

macro_rules! database_error {
    ($id:literal, $italian:literal, $french:literal $(, $name:ident = $value:expr)* $(,)?) => {{
        let localized = LocalizedMessage::new(OperationMessageId::new($id))
            .with_template(OperationLocale::ITALIAN, $italian)
            .with_template(OperationLocale::FRENCH, $french)
            $(.with_argument(stringify!($name), $value))*;
        let localized = translated_storage_message($id, localized);
        let message = localized.render_for(OperationLocale::ITALIAN)
            .expect("il template italiano è presente");
        trace_database_call!(
            "database::database_error",
            [TraceField::new("message", trace_sensitive_text(&message))],
            OperationError::new_with_localized_message(ErrorCode::Configuration, message, localized)
        )
    }};
}

macro_rules! trace_database_call {
    ($name:literal, [$($field:expr),* $(,)?], result $result_projection:expr, $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $name, || vec![$($field),*]);
        let result = run_database_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish(($result_projection)(&result));
        }
        result
    }};
    ($name:literal, [$($field:expr),* $(,)?], $body:expr) => {{
        let trace = trace_current(LogComponent::Core, $name, || vec![$($field),*]);
        let result = run_database_body(|| $body);
        if let Some(trace) = trace {
            let _ = trace.finish(result.trace_value());
        }
        result
    }};
}

/// Converte i risultati del database nella forma registrabile in Trace.
trait DatabaseTraceOutput {
    fn trace_value(&self) -> TraceValue;
}

/// Registra risultato o errore con redazione dei testi sensibili.
impl<T: std::fmt::Debug> DatabaseTraceOutput for Result<T, OperationError> {
    fn trace_value(&self) -> TraceValue {
        let trace = trace_current(
            LogComponent::Core,
            "database::DatabaseTraceOutput<Result>::trace_value",
            || {
                vec![match self {
                    Ok(_) => TraceField::new(
                        "result",
                        TraceValue::Omitted(TraceOmission::UnsupportedType),
                    ),
                    Err(error) => TraceField::new(
                        "result",
                        TraceValue::Data(json!({
                            "state":"error",
                            "code":error.code().as_str(),
                            "message":error.trace_message_projection().to_json(),
                        })),
                    ),
                }]
            },
        );
        let value = match self {
            Ok(value) => trace_sensitive_text(&format!("{value:#?}")),
            Err(error) => TraceValue::Data(json!({
                "state":"error",
                "code":error.code().as_str(),
                "message":error.trace_message_projection().to_json(),
            })),
        };
        if let Some(trace) = trace {
            let _ = trace.finish(value.clone());
        }
        value
    }
}

/// Registra un percorso usando la codifica nativa lossless.
impl DatabaseTraceOutput for PathBuf {
    fn trace_value(&self) -> TraceValue {
        let trace = trace_current(
            LogComponent::Core,
            "database::DatabaseTraceOutput<PathBuf>::trace_value",
            || vec![TraceField::new("path", TraceValue::path(self))],
        );
        let value = TraceValue::path(self);
        if let Some(trace) = trace {
            let _ = trace.finish(value.clone());
        }
        value
    }
}

/// Redige le assegnazioni note nel testo restituito.
impl DatabaseTraceOutput for String {
    fn trace_value(&self) -> TraceValue {
        let trace = trace_current(
            LogComponent::Core,
            "database::DatabaseTraceOutput<String>::trace_value",
            || vec![TraceField::new("text", trace_sensitive_text(self))],
        );
        let value = trace_sensitive_text(self);
        if let Some(trace) = trace {
            let _ = trace.finish(value.clone());
        }
        value
    }
}

/// Registra codice e messaggio redatto dell'errore.
impl DatabaseTraceOutput for OperationError {
    fn trace_value(&self) -> TraceValue {
        let trace = trace_current(
            LogComponent::Core,
            "database::DatabaseTraceOutput<OperationError>::trace_value",
            || {
                vec![TraceField::new(
                    "error",
                    TraceValue::Data(json!({
                        "code": self.code().as_str(),
                        "message": self.trace_message_projection().to_json(),
                    })),
                )]
            },
        );
        let value = TraceValue::Data(json!({
            "state":"error",
            "code":self.code().as_str(),
            "message":self.trace_message_projection().to_json(),
        }));
        if let Some(trace) = trace {
            let _ = trace.finish(value.clone());
        }
        value
    }
}

fn trace_database_build_result(result: &Result<DatabaseBuildResult, OperationError>) -> TraceValue {
    let trace = trace_current(
        LogComponent::Core,
        "database::trace_database_build_result",
        || {
            vec![match result {
                Ok(result) => TraceField::new(
                    "result",
                    TraceValue::record(&[
                        TraceField::new("state", TraceValue::data("succeeded")),
                        TraceField::new("database_path", TraceValue::path(&result.path)),
                        TraceField::new("documents", TraceValue::data(result.documents as u64)),
                        TraceField::new(
                            "timeline_events",
                            TraceValue::data(result.timeline_events as u64),
                        ),
                        TraceField::new(
                            "dicom_studies",
                            TraceValue::data(result.dicom_studies as u64),
                        ),
                    ]),
                ),
                Err(error) => TraceField::new(
                    "result",
                    TraceValue::Data(json!({
                        "state":"error",
                        "code":error.code().as_str(),
                        "message":error.trace_message_projection().to_json(),
                    })),
                ),
            }]
        },
    );
    let value = match result {
        Ok(result) => TraceValue::record(&[
            TraceField::new("state", TraceValue::data("succeeded")),
            TraceField::new("database_path", TraceValue::path(&result.path)),
            TraceField::new("documents", TraceValue::data(result.documents as u64)),
            TraceField::new(
                "timeline_events",
                TraceValue::data(result.timeline_events as u64),
            ),
            TraceField::new(
                "dicom_studies",
                TraceValue::data(result.dicom_studies as u64),
            ),
        ]),
        Err(error) => error.trace_value(),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn run_database_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(LogComponent::Core, "database::run_database_body", || {
        vec![TraceField::new(
            "body",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

fn run_traced_sqlite_call<T, E>(
    function: &'static str,
    arguments: impl FnOnce() -> Vec<TraceField>,
    call: impl FnOnce() -> Result<T, E>,
    result_projection: impl FnOnce(&Result<T, E>) -> TraceValue,
) -> Result<T, E> {
    let runner_trace = trace_current(
        LogComponent::Core,
        "database::run_traced_sqlite_call",
        || {
            vec![
                TraceField::new("function", TraceValue::data(function)),
                TraceField::new(
                    "arguments_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "call_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "result_projection",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
            ]
        },
    );
    let trace = trace_current(LogComponent::Core, function, arguments);
    let result = call();
    if let Some(trace) = trace {
        let projection = result_projection(&result);
        let _ = trace.finish(projection.clone());
        if let Some(trace) = runner_trace {
            let _ = trace.finish(projection);
        }
    } else if let Some(trace) = runner_trace {
        let _ = trace.finish(TraceValue::Omitted(TraceOmission::UnsupportedType));
    }
    result
}

fn trace_sqlite_result<T, E: std::fmt::Display>(result: &Result<T, E>) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "database::trace_sqlite_result", || {
        vec![TraceField::new(
            "result",
            TraceValue::Omitted(TraceOmission::UnsupportedType),
        )]
    });
    let value = match result {
        Ok(_) => TraceValue::Data(json!({
            "outcome": "succeeded",
            "sqlite_runtime": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
        })),
        Err(error) => TraceValue::Data(json!({
            "outcome": "failed",
            "error": trace_sensitive_text(&error.to_string()).to_json(),
            "sqlite_runtime": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
        })),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_sqlite_execute_result(result: &Result<usize, rusqlite::Error>) -> TraceValue {
    let trace = trace_current(
        LogComponent::Core,
        "database::trace_sqlite_execute_result",
        || {
            vec![match result {
                Ok(rows_affected) => TraceField::new(
                    "result",
                    TraceValue::record(&[
                        TraceField::new("outcome", TraceValue::data("succeeded")),
                        TraceField::new("rows_affected", TraceValue::data(*rows_affected as u64)),
                    ]),
                ),
                Err(error) => {
                    TraceField::new("result", trace_sensitive_text(&format!("{error:#?}")))
                }
            }]
        },
    );
    let value = match result {
        Ok(rows_affected) => TraceValue::Data(json!({
            "outcome": "succeeded",
            "rows_affected": rows_affected,
            "sqlite_runtime": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
        })),
        Err(_) => trace_sqlite_result(result),
    };
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn execute_document_insert(
    connection: &Connection,
    document: &DocumentRecord,
) -> Result<usize, rusqlite::Error> {
    let trace = trace_current(
        LogComponent::Core,
        "database::execute_document_insert",
        || {
            vec![
                TraceField::new("document", trace_document(document)),
                TraceField::new(
                    "sqlite_connection",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    const STATEMENT: &str = "INSERT INTO documents (
                    id, patient_id, path, title, category, kind, sha256,
                    document_date, series, origin, container_id, internal_path
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";

    let result = execute_traced_sqlite(
        "database::sqlite::insert_document",
        connection,
        STATEMENT,
        params![
            document.document_id,
            document.patient_id,
            document.path.to_string_lossy().as_ref(),
            document.title,
            document.category,
            document.kind,
            document.sha256,
            document.date,
            document.series,
            document.origin,
            document.container_id,
            document.internal_path,
        ],
        || {
            TraceValue::Data(serde_json::json!([
                trace_sensitive_text(&document.document_id).to_json(),
                trace_sensitive_text(&document.patient_id).to_json(),
                trace_sensitive_text(&document.path.to_string_lossy()).to_json(),
                trace_sensitive_text(&document.title).to_json(),
                trace_sensitive_text(&document.category).to_json(),
                trace_sensitive_text(&document.kind).to_json(),
                trace_sensitive_text(&document.sha256).to_json(),
                document
                    .date
                    .as_deref()
                    .map(trace_sensitive_text)
                    .map(|value| value.to_json()),
                document
                    .series
                    .as_deref()
                    .map(trace_sensitive_text)
                    .map(|value| value.to_json()),
                trace_sensitive_text(&document.origin).to_json(),
                document
                    .container_id
                    .as_deref()
                    .map(trace_sensitive_text)
                    .map(|value| value.to_json()),
                document
                    .internal_path
                    .as_deref()
                    .map(trace_sensitive_text)
                    .map(|value| value.to_json()),
            ]))
        },
    );
    if let Some(trace) = trace {
        let _ = trace.finish(trace_sqlite_result(&result));
    }
    result
}

fn execute_problem_insert(
    connection: &Connection,
    id: &str,
    title: &str,
    status: &str,
) -> Result<usize, rusqlite::Error> {
    let trace = trace_current(
        LogComponent::Core,
        "database::execute_problem_insert",
        || {
            vec![
                TraceField::new("id", trace_sensitive_text(id)),
                TraceField::new("title", trace_sensitive_text(title)),
                TraceField::new("status", trace_sensitive_text(status)),
                TraceField::new(
                    "sqlite_connection",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let result = execute_traced_sqlite(
        "database::sqlite::insert_problem",
        connection,
        "INSERT INTO problems(id, title, status) VALUES (?1, ?2, ?3)",
        params![id, title, status],
        || {
            TraceValue::Data(json!([
                trace_sqlite_text(id),
                trace_sqlite_text(title),
                trace_sqlite_text(status),
            ]))
        },
    );
    if let Some(trace) = trace {
        let _ = trace.finish(trace_sqlite_result(&result));
    }
    result
}

fn execute_traced_sqlite<P: Params>(
    function: &'static str,
    connection: &Connection,
    statement: &str,
    parameters: P,
    bindings: impl FnOnce() -> TraceValue,
) -> Result<usize, rusqlite::Error> {
    let trace = trace_current(
        LogComponent::Core,
        "database::execute_traced_sqlite",
        || {
            vec![
                TraceField::new("sql_operation", TraceValue::data(function)),
                TraceField::new("statement", trace_sensitive_text(statement)),
                TraceField::new(
                    "parameters",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "bindings_callback",
                    TraceValue::Omitted(TraceOmission::UnsupportedType),
                ),
                TraceField::new(
                    "sqlite_connection",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
    );
    let result = run_traced_sqlite_call(
        function,
        || {
            vec![
                TraceField::new("statement", TraceValue::data(statement)),
                TraceField::new("input", bindings()),
                TraceField::new(
                    "sqlite_connection",
                    TraceValue::Omitted(TraceOmission::ExternalComponent),
                ),
            ]
        },
        || connection.execute(statement, parameters),
        trace_sqlite_execute_result,
    );
    if let Some(trace) = trace {
        let _ = trace.finish(trace_sqlite_execute_result(&result));
    }
    result
}

fn trace_sqlite_text(value: &str) -> serde_json::Value {
    let trace = trace_current(LogComponent::Core, "database::trace_sqlite_text", || {
        vec![TraceField::new("text", trace_sensitive_text(value))]
    });
    let projected = trace_sensitive_text(value).to_json();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(projected.clone()));
    }
    projected
}

fn trace_sqlite_optional_text(value: Option<&str>) -> serde_json::Value {
    let trace = trace_current(
        LogComponent::Core,
        "database::trace_sqlite_optional_text",
        || {
            vec![TraceField::new(
                "text",
                value
                    .map(trace_sensitive_text)
                    .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
            )]
        },
    );
    let projected = value
        .map(trace_sqlite_text)
        .unwrap_or(serde_json::Value::Null);
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::Data(projected.clone()));
    }
    projected
}

fn trace_document(document: &DocumentRecord) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "database::trace_document", || {
        vec![TraceField::new(
            "document",
            TraceValue::record(&[
                TraceField::new("document_id", trace_sensitive_text(&document.document_id)),
                TraceField::new("patient_id", trace_sensitive_text(&document.patient_id)),
                TraceField::new("path", TraceValue::path(&document.path)),
                TraceField::new("title", trace_sensitive_text(&document.title)),
                TraceField::new("category", trace_sensitive_text(&document.category)),
                TraceField::new("kind", trace_sensitive_text(&document.kind)),
                TraceField::new("sha256", trace_sensitive_text(&document.sha256)),
                TraceField::new(
                    "date",
                    document
                        .date
                        .as_deref()
                        .map(trace_sensitive_text)
                        .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "series",
                    document
                        .series
                        .as_deref()
                        .map(trace_sensitive_text)
                        .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "tags",
                    TraceValue::Data(json!(
                        document
                            .tags
                            .iter()
                            .map(|value| trace_sensitive_text(value).to_json())
                            .collect::<Vec<_>>()
                    )),
                ),
                TraceField::new("origin", trace_sensitive_text(&document.origin)),
                TraceField::new(
                    "container_id",
                    document
                        .container_id
                        .as_deref()
                        .map(trace_sensitive_text)
                        .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
                ),
                TraceField::new(
                    "internal_path",
                    document
                        .internal_path
                        .as_deref()
                        .map(trace_sensitive_text)
                        .unwrap_or(TraceValue::Data(serde_json::Value::Null)),
                ),
            ]),
        )]
    });
    let value = TraceValue::Data(serde_json::json!({
        "document_id": trace_sensitive_text(&document.document_id).to_json(),
        "patient_id": trace_sensitive_text(&document.patient_id).to_json(),
        "path": TraceValue::path(&document.path).to_json(),
        "sqlite_path_text_lossy": trace_sensitive_text(&document.path.to_string_lossy()).to_json(),
        "sqlite_path_encoding": "lossy_utf8",
        "title": trace_sensitive_text(&document.title).to_json(),
        "category": trace_sensitive_text(&document.category).to_json(),
        "kind": trace_sensitive_text(&document.kind).to_json(),
        "sha256": trace_sensitive_text(&document.sha256).to_json(),
        "date": document.date.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "series": document.series.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "tags": document.tags.iter().map(|value| trace_sensitive_text(value).to_json()).collect::<Vec<_>>(),
        "origin": trace_sensitive_text(&document.origin).to_json(),
        "container_id": document.container_id.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
        "internal_path": document.internal_path.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
    }));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_documents(documents: &[DocumentRecord]) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "database::trace_documents", || {
        vec![TraceField::new(
            "documents",
            trace_sensitive_text(&format!("{documents:#?}")),
        )]
    });
    let value = TraceValue::Data(serde_json::Value::Array(
        documents
            .iter()
            .map(|document| trace_document(document).to_json())
            .collect(),
    ));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

fn trace_studies(studies: &[DicomStudy]) -> TraceValue {
    let trace = trace_current(LogComponent::Core, "database::trace_studies", || {
        vec![TraceField::new(
            "dicom_studies",
            trace_sensitive_text(&format!("{studies:#?}")),
        )]
    });
    let value = TraceValue::Data(serde_json::Value::Array(
        studies
            .iter()
            .map(|study| {
                serde_json::json!({
                    "study_id": trace_sensitive_text(&study.study_id).to_json(),
                    "patient_id": trace_sensitive_text(&study.patient_id).to_json(),
                    "support_path": TraceValue::path(&study.support_path).to_json(),
                    "sqlite_support_path_text_lossy": trace_sensitive_text(&study.support_path.to_string_lossy()).to_json(),
                    "support_kind": trace_sensitive_text(&study.support_kind).to_json(),
                    "extracted_path": study.extracted_path.as_deref().map(|path| TraceValue::path(path).to_json()),
                    "sqlite_extracted_path_text_lossy": study.extracted_path.as_deref().map(|path| trace_sensitive_text(&path.to_string_lossy()).to_json()),
                    "viewer_paths": study.viewer_paths.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                    "html_viewer_path": study.html_viewer_path.as_deref().map(|path| TraceValue::path(path).to_json()),
                    "warnings": study.warnings.iter().map(|value| trace_sensitive_text(value).to_json()).collect::<Vec<_>>(),
                    "study_instance_uid": study.study_instance_uid.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                    "study_date": study.study_date.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                    "study_description": study.study_description.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                    "instance_count": study.instance_count,
                    "support_paths": study.support_paths.iter().map(|path| TraceValue::path(path).to_json()).collect::<Vec<_>>(),
                })
            })
            .collect(),
    ));
    if let Some(trace) = trace {
        let _ = trace.finish(value.clone());
    }
    value
}

/// Riepilogo della generazione dell'archivio SQLite di una persona.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DatabaseBuildResult {
    /// Percorso del database creato.
    pub path: PathBuf,
    /// Numero di documenti inseriti.
    pub documents: usize,
    /// Numero di eventi della cronologia inseriti.
    pub timeline_events: usize,
    /// Numero di studi DICOM inseriti.
    pub dicom_studies: usize,
}

/// Restituisce il percorso dell'archivio generato per una persona.
#[must_use]
pub fn database_path(person: &PersonConfig) -> PathBuf {
    trace_database_call!(
        "database::database_path",
        [TraceField::new(
            "local_build",
            TraceValue::path(&person.local_build)
        )],
        person
            .local_build
            .join("database")
            .join("medical_archive.db")
    )
}

/// Costruisce un database nuovo e completo, sostituendo l'artefatto solo a commit riuscito.
pub fn build_database(
    person: &PersonConfig,
    documents: &[DocumentRecord],
    metadata: &CuratedMetadata,
    dicom_studies: &[DicomStudy],
    extracted_text: &[ExtractedText],
) -> Result<DatabaseBuildResult, OperationError> {
    trace_database_call!(
        "database::build_database",
        [
            TraceField::new("person_id", trace_sensitive_text(&person.id)),
            TraceField::new("database_path", TraceValue::path(&database_path(person))),
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "curated_metadata",
                trace_sensitive_text(&format!("{metadata:#?}"))
            ),
            TraceField::new("dicom_studies", trace_studies(dicom_studies)),
            TraceField::new(
                "extracted_text",
                trace_sensitive_text(&format!("{extracted_text:#?}"))
            ),
            TraceField::new("sqlite_schema", TraceValue::data(SCHEMA)),
            TraceField::new(
                "sqlite_runtime_state",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        result trace_database_build_result,
        build_database_impl(person, documents, metadata, dicom_studies, extracted_text)
    )
}

fn build_database_impl(
    person: &PersonConfig,
    documents: &[DocumentRecord],
    metadata: &CuratedMetadata,
    dicom_studies: &[DicomStudy],
    extracted_text: &[ExtractedText],
) -> Result<DatabaseBuildResult, OperationError> {
    trace_database_call!(
        "database::build_database_impl",
        [
            TraceField::new("person_id", trace_sensitive_text(&person.id)),
            TraceField::new("database_path", TraceValue::path(&database_path(person))),
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "curated_metadata",
                trace_sensitive_text(&format!("{metadata:#?}"))
            ),
            TraceField::new("dicom_studies", trace_studies(dicom_studies)),
            TraceField::new(
                "extracted_text",
                trace_sensitive_text(&format!("{extracted_text:#?}"))
            ),
            TraceField::new("sqlite_schema", TraceValue::data(SCHEMA)),
            TraceField::new(
                "sqlite_runtime_state",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        result trace_database_build_result,
        {
            let path = database_path(person);
            let parent = path
                .parent()
                .expect("il database ha una directory genitore");
            fs::create_dir_all(parent).map_err(|error| {
                database_error!(
                    "database.sqlite.create_parent",
                    "creazione directory SQLite {path}: {cause}",
                    "création du répertoire SQLite {path} : {cause}",
                    path = parent.display().to_string(),
                    cause = error.to_string(),
                )
            })?;
            let mut stage = DatabaseStage::new(&path);
            {
                let mut connection = run_traced_sqlite_call(
                    "database::sqlite::open",
                    || {
                        vec![
                            TraceField::new("path", TraceValue::path(&stage.path)),
                            TraceField::new(
                                "sqlite_runtime",
                                TraceValue::Omitted(TraceOmission::ExternalComponent),
                            ),
                        ]
                    },
                    || Connection::open(&stage.path),
                    trace_sqlite_result,
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.open_temporary",
                        "apertura database SQLite temporaneo: {cause}",
                        "ouverture de la base SQLite temporaire : {cause}",
                        cause = error.to_string(),
                    )
                })?;
                run_traced_sqlite_call(
                    "database::sqlite::pragma_update",
                    || {
                        vec![
                            TraceField::new("pragma", TraceValue::data("foreign_keys")),
                            TraceField::new("value", TraceValue::data("ON")),
                            TraceField::new(
                                "sqlite_connection",
                                TraceValue::Omitted(TraceOmission::ExternalComponent),
                            ),
                        ]
                    },
                    || connection.pragma_update(None, "foreign_keys", "ON"),
                    trace_sqlite_result,
                )
                    .map_err(|error| {
                        database_error!(
                            "database.sqlite.enable_foreign_keys",
                            "attivazione foreign key SQLite: {cause}",
                            "activation des clés étrangères SQLite : {cause}",
                            cause = error.to_string(),
                        )
                    })?;
                let transaction = run_traced_sqlite_call(
                    "database::sqlite::transaction_begin",
                    || {
                        vec![TraceField::new(
                            "sqlite_connection",
                            TraceValue::Omitted(TraceOmission::ExternalComponent),
                        )]
                    },
                    || connection.transaction(),
                    trace_sqlite_result,
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.begin_transaction",
                        "inizio transazione SQLite: {cause}",
                        "début de la transaction SQLite : {cause}",
                        cause = error.to_string(),
                    )
                })?;
                run_traced_sqlite_call(
                    "database::sqlite::execute_schema",
                    || {
                        vec![
                            TraceField::new("statement", TraceValue::data(SCHEMA)),
                            TraceField::new(
                                "sqlite_connection",
                                TraceValue::Omitted(TraceOmission::ExternalComponent),
                            ),
                        ]
                    },
                    || transaction.execute_batch(SCHEMA),
                    trace_sqlite_result,
                )
                    .map_err(|error| database_error!(
                        "database.sqlite.create_schema",
                        "creazione schema SQLite: {cause}",
                        "création du schéma SQLite : {cause}",
                        cause = error.to_string(),
                    ))?;
                insert_documents(&transaction, documents, extracted_text)?;
                insert_metadata(&transaction, metadata)?;
                insert_dicom(&transaction, dicom_studies)?;
                run_traced_sqlite_call(
                    "database::sqlite::transaction_commit",
                    || {
                        vec![TraceField::new(
                            "sqlite_connection",
                            TraceValue::Omitted(TraceOmission::ExternalComponent),
                        )]
                    },
                    || transaction.commit(),
                    trace_sqlite_result,
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.commit_transaction",
                        "commit transazione SQLite: {cause}",
                        "validation de la transaction SQLite : {cause}",
                        cause = error.to_string(),
                    )
                })?;
            }
            fs::rename(&stage.path, &path).map_err(|error| {
                database_error!(
                    "database.sqlite.finalize",
                    "finalizzazione database {path}: {cause}",
                    "finalisation de la base SQLite {path} : {cause}",
                    path = path.display().to_string(),
                    cause = error.to_string(),
                )
            })?;
            stage.committed = true;
            Ok(DatabaseBuildResult {
                path,
                documents: documents.len(),
                timeline_events: metadata.timeline_events.len(),
                dicom_studies: dicom_studies.len(),
            })
        }
    )
}

struct DatabaseStage {
    path: PathBuf,
    committed: bool,
}

/// Gestisce il file temporaneo usato per costruire il database.
impl DatabaseStage {
    fn new(database_path: &Path) -> Self {
        trace_database_call!(
            "database::DatabaseStage::new",
            [TraceField::new(
                "database_path",
                TraceValue::path(database_path)
            )],
            {
                let sequence = BUILD_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let file_name = database_path
                    .file_name()
                    .expect("il database ha un nome file")
                    .to_string_lossy();
                let path = database_path.with_file_name(format!(
                    ".{file_name}.building-{}-{sequence}",
                    std::process::id()
                ));
                Self {
                    path,
                    committed: false,
                }
            }
        )
    }
}

/// Serializza il percorso temporaneo e lo stato di commit.
impl DatabaseTraceOutput for DatabaseStage {
    fn trace_value(&self) -> TraceValue {
        let trace = trace_current(
            LogComponent::Core,
            "database::DatabaseTraceOutput<DatabaseStage>::trace_value",
            || {
                vec![TraceField::new(
                    "stage",
                    TraceValue::record(&[
                        TraceField::new("path", TraceValue::path(&self.path)),
                        TraceField::new("committed", TraceValue::data(self.committed)),
                    ]),
                )]
            },
        );
        let value = TraceValue::record(&[
            TraceField::new("path", TraceValue::path(&self.path)),
            TraceField::new("committed", TraceValue::data(self.committed)),
        ]);
        if let Some(trace) = trace {
            let _ = trace.finish(value.clone());
        }
        value
    }
}

/// Rimuove il file temporaneo se la build non è stata completata.
impl Drop for DatabaseStage {
    fn drop(&mut self) {
        let trace = trace_current(LogComponent::Core, "database::DatabaseStage::drop", || {
            vec![
                TraceField::new("path", TraceValue::path(&self.path)),
                TraceField::new("committed", TraceValue::data(self.committed)),
            ]
        });
        let cleanup_result = if !self.committed {
            Some(fs::remove_file(&self.path).is_ok())
        } else {
            None
        };
        if let Some(trace) = trace {
            let _ = trace.finish(TraceValue::record(&[
                TraceField::new(
                    "cleanup_attempted",
                    TraceValue::data(cleanup_result.is_some()),
                ),
                TraceField::new("cleanup_succeeded", TraceValue::data(cleanup_result)),
            ]));
        }
    }
}

fn insert_documents(
    connection: &Connection,
    documents: &[DocumentRecord],
    extracted_text: &[ExtractedText],
) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_documents",
        [
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "extracted_text",
                trace_sensitive_text(&format!("{extracted_text:#?}"))
            ),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        insert_documents_impl(connection, documents, extracted_text)
    )
}

fn insert_documents_impl(
    connection: &Connection,
    documents: &[DocumentRecord],
    extracted_text: &[ExtractedText],
) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_documents_impl",
        [
            TraceField::new("documents", trace_documents(documents)),
            TraceField::new(
                "extracted_text",
                trace_sensitive_text(&format!("{extracted_text:#?}"))
            ),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            let mut document_by_id = HashMap::with_capacity(documents.len());
            for document in documents {
                if let Some(previous) =
                    document_by_id.insert(document.document_id.as_str(), document)
                {
                    return Err(database_error!(
                        "database.sqlite.duplicate_document_id",
                        "ID documento SQLite duplicato {id} tra {previous} e {current}; conflitto rilevato prima dell'inserimento",
                        "identifiant de document SQLite {id} en double entre {previous} et {current} ; conflit détecté avant l'insertion",
                        id = document.document_id.clone(),
                        previous = document_location(previous),
                        current = document_location(document),
                    ));
                }
            }
            let text_by_document_id: HashMap<_, _> = extracted_text
                .iter()
                .filter(|item| !item.text.is_empty())
                .map(|item| (item.document_id.as_str(), item.text.as_str()))
                .collect();
            for document in documents {
                execute_document_insert(connection, document).map_err(|error| {
                    database_error!(
                        "database.sqlite.insert_document",
                        "inserimento documento SQLite {location} (id {id}): {cause}",
                        "insertion du document SQLite {location} (identifiant {id}) : {cause}",
                        location = document_location(document),
                        id = document.document_id.clone(),
                        cause = error.to_string(),
                    )
                })?;
                let row_id_trace = trace_current(
                    LogComponent::Core,
                    "database::sqlite::last_insert_rowid",
                    || {
                        vec![TraceField::new(
                            "sqlite_connection",
                            TraceValue::Omitted(TraceOmission::ExternalComponent),
                        )]
                    },
                );
                let row_id = connection.last_insert_rowid();
                if let Some(trace) = row_id_trace {
                    let _ = trace.finish(TraceValue::Data(json!({
                        "row_id": row_id,
                        "sqlite_runtime": TraceValue::Omitted(TraceOmission::ExternalComponent).to_json(),
                    })));
                }
                let text = text_by_document_id
                    .get(document.document_id.as_str())
                    .copied()
                    .unwrap_or_default();
                if !text.is_empty() {
                    execute_traced_sqlite(
                        "database::sqlite::insert_document_text",
                        connection,
                        "INSERT INTO document_text(document_id, text) VALUES (?1, ?2)",
                        params![document.document_id, text],
                        || {
                            TraceValue::Data(json!([
                                trace_sensitive_text(&document.document_id).to_json(),
                                trace_sensitive_text(text).to_json(),
                            ]))
                        },
                    )
                    .map_err(|error| {
                        database_error!(
                            "database.sqlite.insert_extracted_text",
                            "inserimento testo estratto SQLite: {cause}",
                            "insertion du texte extrait SQLite : {cause}",
                            cause = error.to_string(),
                        )
                    })?;
                }
                let tags = document.tags.join(" ");
                execute_traced_sqlite(
                    "database::sqlite::insert_document_fts",
                    connection,
                    "INSERT INTO document_fts(rowid, title, category, tags, text)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![row_id, document.title, document.category, tags, text,],
                    || {
                        TraceValue::Data(json!([
                            row_id,
                            trace_sensitive_text(&document.title).to_json(),
                            trace_sensitive_text(&document.category).to_json(),
                            trace_sensitive_text(&tags).to_json(),
                            trace_sensitive_text(text).to_json(),
                        ]))
                    },
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.index_document_fts",
                        "indicizzazione documento FTS5: {cause}",
                        "indexation du document FTS5 : {cause}",
                        cause = error.to_string(),
                    )
                })?;
            }
            Ok(())
        }
    )
}

fn document_location(document: &DocumentRecord) -> String {
    trace_database_call!(
        "database::document_location",
        [TraceField::new("document", trace_document(document))],
        match (&document.container_id, &document.internal_path) {
            (Some(container_id), Some(internal_path)) => format!(
                "{} (membro {internal_path} del contenitore {container_id})",
                document.path.display()
            ),
            _ => document.path.display().to_string(),
        }
    )
}

fn insert_metadata(
    connection: &Connection,
    metadata: &CuratedMetadata,
) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_metadata",
        [
            TraceField::new(
                "curated_metadata",
                trace_sensitive_text(&format!("{metadata:#?}"))
            ),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        insert_metadata_impl(connection, metadata)
    )
}

fn insert_metadata_impl(
    connection: &Connection,
    metadata: &CuratedMetadata,
) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_metadata_impl",
        [
            TraceField::new(
                "curated_metadata",
                trace_sensitive_text(&format!("{metadata:#?}"))
            ),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            for item in &metadata.problems {
                execute_problem_insert(connection, &item.id, &item.title, &item.status).map_err(
                    |error| {
                        database_error!(
                            "database.sqlite.insert_problem",
                            "inserimento problema: {cause}",
                            "insertion du problème : {cause}",
                            cause = error.to_string(),
                        )
                    },
                )?;
            }
            for item in &metadata.medications {
                execute_traced_sqlite(
                    "database::sqlite::insert_medication",
                    connection,
                    "INSERT INTO medications(id, name, active_ingredient, form, strength_per_unit)
             VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        item.id,
                        item.name,
                        item.active_ingredient,
                        item.form,
                        item.strength_per_unit
                    ],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.name),
                            trace_sqlite_optional_text(item.active_ingredient.as_deref()),
                            trace_sqlite_optional_text(item.form.as_deref()),
                            trace_sqlite_optional_text(item.strength_per_unit.as_deref()),
                        ]))
                    },
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.insert_medication",
                        "inserimento farmaco: {cause}",
                        "insertion du médicament : {cause}",
                        cause = error.to_string(),
                    )
                })?;
            }
            for item in &metadata.therapies {
                let schedule = item.schedule.join(",");
                execute_traced_sqlite(
                    "database::sqlite::insert_therapy",
                    connection,
                    "INSERT INTO therapies(id, medication_id, start_date, end_date, dosage, role, schedule, instructions)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![item.id, item.medication_id, item.start_date, item.end_date, item.dosage,
                        item.role, schedule, item.instructions],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.medication_id),
                            trace_sqlite_optional_text(item.start_date.as_deref()),
                            trace_sqlite_optional_text(item.end_date.as_deref()),
                            trace_sqlite_optional_text(item.dosage.as_deref()),
                            trace_sqlite_optional_text(item.role.as_deref()),
                            trace_sqlite_text(&schedule),
                            trace_sqlite_optional_text(item.instructions.as_deref()),
                        ]))
                    },
                )
                .map_err(|error| database_error!(
                    "database.sqlite.insert_therapy",
                    "inserimento terapia: {cause}",
                    "insertion du traitement : {cause}",
                    cause = error.to_string(),
                ))?;
            }
            for item in &metadata.procedures {
                execute_traced_sqlite(
                    "database::sqlite::insert_procedure",
                    connection,
                    "INSERT INTO procedures(id, title, procedure_date, status) VALUES (?1, ?2, ?3, ?4)",
                    params![item.id, item.title, item.date, item.status],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.title),
                            trace_sqlite_optional_text(item.date.as_deref()),
                            trace_sqlite_text(&item.status),
                        ]))
                    },
                )
                .map_err(|error| database_error!(
                    "database.sqlite.insert_procedure",
                    "inserimento procedura: {cause}",
                    "insertion de la procédure : {cause}",
                    cause = error.to_string(),
                ))?;
            }
            for item in &metadata.observations {
                execute_traced_sqlite(
                    "database::sqlite::insert_observation",
                    connection,
                    "INSERT INTO observations(id, kind, value, observation_date) VALUES (?1, ?2, ?3, ?4)",
                    params![item.id, item.kind, item.value, item.date],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.kind),
                            trace_sqlite_text(&item.value),
                            trace_sqlite_optional_text(item.date.as_deref()),
                        ]))
                    },
                )
                .map_err(|error| database_error!(
                    "database.sqlite.insert_observation",
                    "inserimento osservazione: {cause}",
                    "insertion de l'observation : {cause}",
                    cause = error.to_string(),
                ))?;
            }
            for item in &metadata.observation_series {
                let warn_duplicate_same_day = if item.warn_duplicate_same_day {
                    1_i64
                } else {
                    0_i64
                };
                let synonyms = item.synonyms.join(",");
                execute_traced_sqlite(
                    "database::sqlite::insert_observation_series",
                    connection,
                    "INSERT INTO observation_series(id, name, value_type, unit, description,
             warn_duplicate_same_day, synonyms, parameter_rule_id, parameter_rule_version,
             parameter_rule_digest, unit_variant) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![item.id, item.name, item.value_type, item.unit, item.description,
                        warn_duplicate_same_day, synonyms,
                        item.parameter_rule_id, item.parameter_rule_version,
                        item.parameter_rule_digest, item.unit_variant],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.name),
                            trace_sqlite_text(&item.value_type),
                            trace_sqlite_optional_text(item.unit.as_deref()),
                            trace_sqlite_optional_text(item.description.as_deref()),
                            warn_duplicate_same_day,
                            trace_sqlite_text(&synonyms),
                            trace_sqlite_optional_text(item.parameter_rule_id.as_deref()),
                            item.parameter_rule_version,
                            trace_sqlite_optional_text(item.parameter_rule_digest.as_deref()),
                            trace_sqlite_optional_text(item.unit_variant.as_deref()),
                        ]))
                    },
                )
                .map_err(|error| database_error!(
                    "database.sqlite.insert_observation_series",
                    "inserimento serie osservazioni: {cause}",
                    "insertion de la série d'observations : {cause}",
                    cause = error.to_string(),
                ))?;
            }
            for item in &metadata.observation_points {
                execute_traced_sqlite(
                    "database::sqlite::insert_observation_point",
                    connection,
                    "INSERT INTO observation_points(
                id, series_id, observation_date, source_type, source_reference,
                numeric_value, text_value, systolic, diastolic, pulse, note,
                source_kind, document_id, document_href, document_title,
                document_category, source_text_digest, original_line, line_number,
                page_number, character_start, character_end, matched_label, raw_value,
                parsed_value, raw_unit, normalized_unit, qualifier, rule_id,
                rule_version, rule_digest, reason_code, local_time, time_of_day
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34
             )",
                    params![
                        item.id,
                        item.series_id,
                        item.observation_date,
                        item.source_type,
                        item.source_reference,
                        item.numeric_value,
                        item.text_value,
                        item.systolic,
                        item.diastolic,
                        item.pulse,
                        item.note,
                        item.source_kind,
                        item.document_id,
                        item.document_href,
                        item.document_title,
                        item.document_category,
                        item.source_text_digest,
                        item.original_line,
                        item.line_number,
                        item.page_number,
                        item.character_start,
                        item.character_end,
                        item.matched_label,
                        item.raw_value,
                        item.parsed_value,
                        item.raw_unit,
                        item.normalized_unit,
                        item.qualifier,
                        item.rule_id,
                        item.rule_version,
                        item.rule_digest,
                        item.reason_code,
                        item.local_time,
                        item.time_of_day
                    ],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.series_id),
                            trace_sqlite_text(&item.observation_date),
                            trace_sqlite_text(&item.source_type),
                            trace_sqlite_text(&item.source_reference),
                            item.numeric_value,
                            trace_sqlite_optional_text(item.text_value.as_deref()),
                            item.systolic,
                            item.diastolic,
                            item.pulse,
                            trace_sqlite_optional_text(item.note.as_deref()),
                            trace_sqlite_text(&item.source_kind),
                            trace_sqlite_optional_text(item.document_id.as_deref()),
                            trace_sqlite_optional_text(item.document_href.as_deref()),
                            trace_sqlite_optional_text(item.document_title.as_deref()),
                            trace_sqlite_optional_text(item.document_category.as_deref()),
                            trace_sqlite_optional_text(item.source_text_digest.as_deref()),
                            trace_sqlite_optional_text(item.original_line.as_deref()),
                            item.line_number,
                            item.page_number,
                            item.character_start,
                            item.character_end,
                            trace_sqlite_optional_text(item.matched_label.as_deref()),
                            trace_sqlite_optional_text(item.raw_value.as_deref()),
                            item.parsed_value,
                            trace_sqlite_optional_text(item.raw_unit.as_deref()),
                            trace_sqlite_optional_text(item.normalized_unit.as_deref()),
                            trace_sqlite_optional_text(item.qualifier.as_deref()),
                            trace_sqlite_optional_text(item.rule_id.as_deref()),
                            item.rule_version,
                            trace_sqlite_optional_text(item.rule_digest.as_deref()),
                            trace_sqlite_optional_text(item.reason_code.as_deref()),
                        ]))
                    },
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.insert_observation_point",
                        "inserimento punto osservazioni: {cause}",
                        "insertion du point d'observation : {cause}",
                        cause = error.to_string(),
                    )
                })?;
            }
            for item in &metadata.timeline_events {
                let links = item.links.join(",");
                execute_traced_sqlite(
                    "database::sqlite::insert_timeline_event",
                    connection,
                    "INSERT INTO timeline_events(id, title, start_date, end_date, source, links)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        item.id,
                        item.title,
                        item.start_date,
                        item.end_date,
                        item.source,
                        links
                    ],
                    || {
                        TraceValue::Data(json!([
                            trace_sqlite_text(&item.id),
                            trace_sqlite_text(&item.title),
                            trace_sqlite_optional_text(item.start_date.as_deref()),
                            trace_sqlite_optional_text(item.end_date.as_deref()),
                            trace_sqlite_text(&item.source),
                            trace_sqlite_text(&links),
                        ]))
                    },
                )
                .map_err(|error| {
                    database_error!(
                        "database.sqlite.insert_timeline_event",
                        "inserimento evento cronologia: {cause}",
                        "insertion de l'événement chronologique : {cause}",
                        cause = error.to_string(),
                    )
                })?;
            }
            Ok(())
        }
    )
}

fn insert_dicom(connection: &Connection, studies: &[DicomStudy]) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_dicom",
        [
            TraceField::new("dicom_studies", trace_studies(studies)),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        insert_dicom_impl(connection, studies)
    )
}

fn insert_dicom_impl(
    connection: &Connection,
    studies: &[DicomStudy],
) -> Result<(), OperationError> {
    trace_database_call!(
        "database::insert_dicom_impl",
        [
            TraceField::new("dicom_studies", trace_studies(studies)),
            TraceField::new(
                "sqlite_connection",
                TraceValue::Omitted(TraceOmission::ExternalComponent)
            ),
        ],
        {
            for study in studies {
                let viewer_count = i64::try_from(study.viewer_paths.len()).map_err(|error| {
                    database_error!(
                        "database.dicom.viewer_count_out_of_range",
                        "conteggio viewer DICOM fuori intervallo: {cause}",
                        "nombre de visionneuses DICOM hors limites : {cause}",
                        cause = error.to_string(),
                    )
                })?;
                let warning_count = i64::try_from(study.warnings.len()).map_err(|error| {
                    database_error!(
                        "database.dicom.warning_count_out_of_range",
                        "conteggio avvisi DICOM fuori intervallo: {cause}",
                        "nombre d'avertissements DICOM hors limites : {cause}",
                        cause = error.to_string(),
                    )
                })?;
                let instance_count = i64::try_from(study.instance_count).map_err(|error| {
                    database_error!(
                        "database.dicom.instance_count_out_of_range",
                        "conteggio istanze DICOM fuori intervallo: {cause}",
                        "nombre d'instances DICOM hors limites : {cause}",
                        cause = error.to_string(),
                    )
                })?;
                let support_path = study.support_path.to_string_lossy().into_owned();
                let extracted_path = study
                    .extracted_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned());
                execute_traced_sqlite(
                    "database::sqlite::insert_dicom_study",
                    connection,
                    "INSERT INTO dicom_studies(id, patient_id, support_path, support_kind, extracted_path,
             viewer_count, warning_count, study_instance_uid, study_date, study_description, instance_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![study.study_id, study.patient_id, support_path, study.support_kind,
                        extracted_path, viewer_count, warning_count, study.study_instance_uid,
                        study.study_date, study.study_description, instance_count],
                    || {
                        TraceValue::Data(json!([
                            trace_sensitive_text(&study.study_id).to_json(),
                            trace_sensitive_text(&study.patient_id).to_json(),
                            trace_sensitive_text(&support_path).to_json(),
                            trace_sensitive_text(&study.support_kind).to_json(),
                            extracted_path.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                            viewer_count,
                            warning_count,
                            study.study_instance_uid.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                            study.study_date.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                            study.study_description.as_deref().map(trace_sensitive_text).map(|value| value.to_json()),
                            instance_count,
                        ]))
                    },
                )
                .map_err(|error| database_error!(
                    "database.sqlite.insert_dicom_study",
                    "inserimento studio DICOM: {cause}",
                    "insertion de l'étude DICOM : {cause}",
                    cause = error.to_string(),
                ))?;
            }
            Ok(())
        }
    )
}

const SCHEMA: &str = r#"
        CREATE TABLE documents (
            id TEXT PRIMARY KEY,
            patient_id TEXT NOT NULL,
            path TEXT NOT NULL,
            title TEXT NOT NULL,
            category TEXT NOT NULL,
            kind TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            document_date TEXT,
            series TEXT,
            origin TEXT NOT NULL,
            container_id TEXT,
            internal_path TEXT
        );

        CREATE VIRTUAL TABLE document_fts USING fts5(
            title,
            category,
            tags,
            text
        );

        CREATE TABLE document_text (
            document_id TEXT PRIMARY KEY,
            text TEXT NOT NULL,
            FOREIGN KEY (document_id) REFERENCES documents(id)
        );

        CREATE TABLE problems (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            status TEXT NOT NULL
        );

        CREATE TABLE medications (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            active_ingredient TEXT,
            form TEXT,
            strength_per_unit TEXT
        );

        CREATE TABLE therapies (
            id TEXT PRIMARY KEY,
            medication_id TEXT NOT NULL,
            start_date TEXT,
            end_date TEXT,
            dosage TEXT,
            role TEXT,
            schedule TEXT NOT NULL,
            instructions TEXT,
            FOREIGN KEY (medication_id) REFERENCES medications(id)
        );

        CREATE TABLE procedures (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            procedure_date TEXT,
            status TEXT NOT NULL
        );

        CREATE TABLE observations (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            value TEXT NOT NULL,
            observation_date TEXT
        );

        CREATE TABLE observation_series (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            value_type TEXT NOT NULL,
            unit TEXT,
            description TEXT,
            warn_duplicate_same_day INTEGER NOT NULL,
            synonyms TEXT NOT NULL,
            parameter_rule_id TEXT,
            parameter_rule_version INTEGER,
            parameter_rule_digest TEXT,
            unit_variant TEXT
        );

        CREATE TABLE observation_points (
            id TEXT PRIMARY KEY,
            series_id TEXT NOT NULL,
            observation_date TEXT NOT NULL,
            source_type TEXT NOT NULL,
            source_reference TEXT NOT NULL,
            numeric_value REAL,
            text_value TEXT,
            systolic REAL,
            diastolic REAL,
            pulse REAL,
            note TEXT,
            source_kind TEXT NOT NULL,
            document_id TEXT,
            document_href TEXT,
            document_title TEXT,
            document_category TEXT,
            source_text_digest TEXT,
            original_line TEXT,
            line_number INTEGER,
            page_number INTEGER,
            character_start INTEGER,
            character_end INTEGER,
            matched_label TEXT,
            raw_value TEXT,
            parsed_value REAL,
            raw_unit TEXT,
            normalized_unit TEXT,
            qualifier TEXT,
            rule_id TEXT,
            rule_version INTEGER,
            rule_digest TEXT,
            reason_code TEXT,
            local_time TEXT,
            time_of_day TEXT,
            FOREIGN KEY (series_id) REFERENCES observation_series(id)
        );

        CREATE TABLE timeline_events (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            start_date TEXT,
            end_date TEXT,
            source TEXT NOT NULL,
            links TEXT NOT NULL
        );

        CREATE TABLE dicom_studies (
            id TEXT PRIMARY KEY,
            patient_id TEXT NOT NULL,
            support_path TEXT NOT NULL,
            support_kind TEXT NOT NULL,
            extracted_path TEXT,
            viewer_count INTEGER NOT NULL,
            warning_count INTEGER NOT NULL,
            study_instance_uid TEXT,
            study_date TEXT,
            study_description TEXT,
            instance_count INTEGER NOT NULL
        );
"#;
