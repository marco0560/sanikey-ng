//! Inserimenti sorgente per tabelle TOML implicite create da chiavi puntate.

use sanikey_core::logging::{Component, TraceField, TraceValue, trace_current};
use std::ops::Range;
use toml_edit::{Document, Item, Table, Value};

macro_rules! trace_guided_call {
    ($function:literal, fields [$($name:literal => $value:expr),* $(,)?], output $projection:expr, $body:expr) => {{
        let trace = trace_current(Component::Desktop, $function, || {
            Vec::from([$(TraceField::new($name, $value),)*])
        });
        let result = run_guided_body($body);
        if let Some(trace) = trace {
            let _ = trace.finish(($projection)(&result));
        }
        result
    }};
}

fn run_guided_body<T>(body: impl FnOnce() -> T) -> T {
    let trace = trace_current(
        Component::Desktop,
        "desktop::guided_dotted::run_guided_body",
        || vec![TraceField::new("body", TraceValue::data("closure"))],
    );
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::data("returned"));
    }
    result
}

/// Identifica la tabella fisica che contiene un inserimento puntato.
///
/// `header_span` è `None` per la radice; per una tabella esplicita o un record
/// di array-of-tables contiene lo span dell'intestazione TOML.
pub(crate) struct PhysicalTableScope<'a> {
    /// Tabella TOML fisica nella quale si deve inserire la nuova assegnazione.
    pub(crate) table: &'a Table,
    /// Span dell'intestazione che apre questa sezione fisica, se presente.
    pub(crate) header_span: Option<Range<usize>>,
}

/// Percorso della tabella implicita rispetto alla sua sezione fisica.
pub(crate) struct ImplicitTableScope<'a> {
    /// Tabella implicita alla quale appartiene la nuova chiave.
    pub(crate) table: &'a Table,
    /// Sezione esplicita o record array-of-tables che contiene il percorso.
    pub(crate) physical: PhysicalTableScope<'a>,
    /// Segmenti TOML semantici dal contesto fisico alla tabella implicita.
    pub(crate) key_segments: &'a [String],
}

/// Inserimento puntato da applicare senza riserializzare il documento TOML.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceInsertion {
    /// Offset byte nel testo originale.
    pub(crate) offset: usize,
    /// Testo da inserire all'offset.
    pub(crate) text: String,
}

/// Crea un'assegnazione puntata dentro una tabella implicita.
///
/// L'inserimento resta nella sezione fisica corrente: radice, tabella esplicita
/// o specifico record array-of-tables. I segmenti vengono codificati uno per
/// uno come chiavi TOML, così chiavi con punti o spazi non diventano ambigue.
/// I byte originali non vengono modificati; l'esito contiene solo un offset e
/// il testo da inserire.
pub(crate) fn insert_implicit_table_value(
    source: &str,
    scope: &ImplicitTableScope<'_>,
    key: &str,
    value: &Value,
) -> Result<SourceInsertion, String> {
    trace_guided_call!(
        "desktop::guided_dotted::insert_implicit_table_value",
        fields [
            "source_bytes" => TraceValue::data(source.len()),
            "key" => TraceValue::Secret,
            "value" => TraceValue::Secret,
            "prefix_segment_count" => TraceValue::data(scope.key_segments.len()),
            "physical_header_present" => TraceValue::data(scope.physical.header_span.is_some()),
        ],
        output |result: &Result<SourceInsertion, String>| TraceValue::data(if result.is_ok() { "ready" } else { "rejected" }),
        || {
    if key.trim().is_empty() {
        return Err("Inserire una chiave non vuota.".to_owned());
    }
    if scope.table.contains_key(key) {
        return Err("La chiave esiste già in questa sezione.".to_owned());
    }
    if !(scope.table.is_implicit() || scope.table.is_dotted()) {
        return Err("L'inserimento puntato richiede una tabella TOML implicita.".to_owned());
    }
    if scope.key_segments.is_empty() {
        return Err("Il percorso della tabella implicita è vuoto.".to_owned());
    }

    let document = Document::parse(source.to_owned())
        .map_err(|_| "Il TOML non consente di individuare la sezione fisica.".to_owned())?;
    let headers = collect_table_headers(source, document.as_table());
    let (body_start, boundary) = match &scope.physical.header_span {
        None => {
            let first_header = headers.iter().map(|(span, _)| span.start).min();
            (0, first_header.unwrap_or(source.len()))
        }
        Some(header) => {
            validate_header_span(source, header, &headers)?;
            let body_start = line_end(source, header.end);
            let next_header = headers
                .iter()
                .filter(|(candidate, _)| candidate.start >= header.end)
                .map(|(candidate, _)| candidate.start)
                .min();
            (body_start, next_header.unwrap_or(source.len()))
        }
    };
    if body_start > boundary || boundary > source.len() {
        return Err("I limiti della sezione fisica non sono validi.".to_owned());
    }

    let last_item_end = scope
        .physical
        .table
        .iter()
        .filter_map(|(_, item)| item.span())
        .filter(|span| span.start >= body_start && span.start < boundary && span.end <= boundary)
        .map(|span| span.end)
        .max();
    let offset = last_item_end.map_or(body_start, |end| line_end(source, end));
    if offset > boundary || !source.is_char_boundary(offset) {
        return Err("La posizione di inserimento TOML non è valida.".to_owned());
    }

    let mut segments = scope.key_segments.to_vec();
    segments.push(key.to_owned());
    let encoded_path = segments
        .iter()
        .map(|segment| toml_edit::Key::new(segment).to_string())
        .collect::<Vec<_>>()
        .join(".");
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let prefix = if offset > 0 && !source[..offset].ends_with('\n') {
        newline
    } else {
        ""
    };
    Ok(SourceInsertion {
        offset,
        text: format!("{prefix}{encoded_path} = {value}{newline}"),
    })
        }
    )
}

fn validate_header_span(
    source: &str,
    header: &Range<usize>,
    headers: &[(Range<usize>, String)],
) -> Result<(), String> {
    trace_guided_call!(
        "desktop::guided_dotted::validate_header_span",
        fields [
            "header_start" => TraceValue::data(header.start),
            "header_end" => TraceValue::data(header.end),
            "header_count" => TraceValue::data(headers.len()),
        ],
        output |result: &Result<(), String>| TraceValue::data(if result.is_ok() { "valid" } else { "invalid" }),
        || {
    if header.start >= header.end || header.end > source.len() {
        return Err("Lo span dell'intestazione fisica non è valido.".to_owned());
    }
    if !source.is_char_boundary(header.start) || !source.is_char_boundary(header.end) {
        return Err("Lo span dell'intestazione fisica non è valido.".to_owned());
    }
    if !headers.iter().any(|(span, _)| span == header) {
        return Err("L'intestazione fisica non appartiene al documento TOML.".to_owned());
    }
    Ok(())
        }
    )
}

fn collect_table_headers(source: &str, table: &Table) -> Vec<(Range<usize>, String)> {
    trace_guided_call!(
        "desktop::guided_dotted::collect_table_headers",
        fields [
            "source_bytes" => TraceValue::data(source.len()),
            "table_item_count" => TraceValue::data(table.iter().count()),
        ],
        output |result: &Vec<(Range<usize>, String)>| TraceValue::data(result.len()),
        || {
    let mut headers = Vec::new();
    for (_, item) in table.iter() {
        match item {
            Item::Table(table) => {
                collect_one_table_header(source, table, &mut headers);
                headers.extend(collect_table_headers(source, table));
            }
            Item::ArrayOfTables(tables) => {
                for table in tables.iter() {
                    collect_one_table_header(source, table, &mut headers);
                    headers.extend(collect_table_headers(source, table));
                }
            }
            Item::Value(_) | Item::None => {}
        }
    }
    headers
        }
    )
}

fn collect_one_table_header(
    source: &str,
    table: &Table,
    headers: &mut Vec<(Range<usize>, String)>,
) {
    trace_guided_call!(
        "desktop::guided_dotted::collect_one_table_header",
        fields [
            "header_present" => TraceValue::data(table.span().is_some()),
            "header_count_before" => TraceValue::data(headers.len()),
        ],
        output |_result: &()| TraceValue::data("checked"),
        || {
    if table.is_implicit() || table.is_dotted() {
        return;
    }
    let Some(span) = table.span() else {
        return;
    };
    let Some(text) = source.get(span.clone()) else {
        return;
    };
    let trimmed = text.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        headers.push((span, trimmed.to_owned()));
    }
        }
    )
}

fn line_end(source: &str, offset: usize) -> usize {
    trace_guided_call!(
        "desktop::guided_dotted::line_end",
        fields [
            "source_bytes" => TraceValue::data(source.len()),
            "offset" => TraceValue::data(offset),
        ],
        output |result: &usize| TraceValue::data(*result),
        || {
    if offset >= source.len() {
        return source.len();
    }
    source[offset..]
        .find('\n')
        .map_or(source.len(), |relative| offset + relative + 1)
        }
    )
}

#[cfg(test)]
mod tests {
    use super::{
        ImplicitTableScope, PhysicalTableScope, SourceInsertion, insert_implicit_table_value,
    };
    use toml_edit::{Document, Item, Table, Value};

    fn apply(source: &str, insertion: SourceInsertion) -> String {
        format!(
            "{}{}{}",
            &source[..insertion.offset],
            insertion.text,
            &source[insertion.offset..]
        )
    }

    fn remove_insertion(source: &str, updated: &str, insertion: &SourceInsertion) {
        let restored = format!(
            "{}{}",
            &updated[..insertion.offset],
            &updated[insertion.offset + insertion.text.len()..]
        );
        assert_eq!(restored, source);
    }

    fn nested_source(contact: &Table) -> Option<&str> {
        contact
            .get("link")
            .and_then(Item::as_table)
            .and_then(|table| table.get("meta"))
            .and_then(Item::as_table)
            .and_then(|table| table.get("source"))
            .and_then(Item::as_value)
            .and_then(Value::as_str)
    }

    #[test]
    fn root_implicit_table_insert_stays_before_next_header_and_preserves_comments() {
        let source = "a.b = 1 # inline\n# comment for the next table\n[x]\nvalue = 2\n";
        let document = Document::parse(source.to_owned()).expect("TOML sintetico");
        let root = document.as_table();
        let implicit = root
            .get("a")
            .and_then(Item::as_table)
            .expect("tabella implicita");
        let prefix = ["a".to_owned()];
        let insertion = insert_implicit_table_value(
            source,
            &ImplicitTableScope {
                table: implicit,
                physical: PhysicalTableScope {
                    table: root,
                    header_span: None,
                },
                key_segments: &prefix,
            },
            "c",
            &Value::from("ordinary"),
        )
        .expect("inserimento radice");
        let updated = apply(source, insertion.clone());
        assert!(updated.contains("a.c = \"ordinary\"\n# comment for the next table\n[x]"));
        let parsed = Document::parse(updated.clone()).expect("TOML aggiornato");
        assert_eq!(
            parsed
                .as_table()
                .get("a")
                .and_then(Item::as_table)
                .and_then(|table| table.get("c"))
                .and_then(Item::as_value)
                .and_then(Value::as_str),
            Some("ordinary")
        );
        remove_insertion(source, &updated, &insertion);
    }

    #[test]
    fn implicit_table_inside_explicit_header_inserts_before_nested_header_with_crlf() {
        let source = "[global.ui]\r\ntheme.dark = true # keep\r\n# next section\r\n[global.other]\r\nfont = \"sans\"\r\n";
        let document = Document::parse(source.to_owned()).expect("TOML CRLF sintetico");
        let root = document.as_table();
        let global = root
            .get("global")
            .and_then(Item::as_table)
            .expect("tabella global implicita");
        let ui = global
            .get("ui")
            .and_then(Item::as_table)
            .expect("tabella ui esplicita");
        let header = ui.span().expect("span intestazione global.ui");
        let prefix = ["theme".to_owned()];
        let insertion = insert_implicit_table_value(
            source,
            &ImplicitTableScope {
                table: ui
                    .get("theme")
                    .and_then(Item::as_table)
                    .expect("tabella tema implicita"),
                physical: PhysicalTableScope {
                    table: ui,
                    header_span: Some(header),
                },
                key_segments: &prefix,
            },
            "light",
            &Value::from("blue"),
        )
        .expect("inserimento in global.ui");
        assert!(insertion.text.contains("\r\n"));
        let updated = apply(source, insertion.clone());
        assert!(updated.contains("theme.light = \"blue\"\r\n# next section\r\n[global.other]"));
        let parsed = Document::parse(updated.clone()).expect("TOML aggiornato");
        let theme = parsed
            .as_table()
            .get("global")
            .and_then(Item::as_table)
            .and_then(|table| table.get("ui"))
            .and_then(Item::as_table)
            .and_then(|table| table.get("theme"))
            .and_then(Item::as_table)
            .expect("valore nello scope global.ui");
        assert_eq!(
            theme
                .get("light")
                .and_then(Item::as_value)
                .and_then(Value::as_str),
            Some("blue")
        );
        remove_insertion(source, &updated, &insertion);
    }

    #[test]
    fn quoted_dotted_key_segment_is_encoded_as_one_segment() {
        let source = "\"ui.theme\".dark = true\n";
        let document = Document::parse(source.to_owned()).expect("chiave quotata");
        let root = document.as_table();
        let implicit = root
            .get("ui.theme")
            .and_then(Item::as_table)
            .expect("chiave quotata con punto");
        let prefix = ["ui.theme".to_owned()];
        let insertion = insert_implicit_table_value(
            source,
            &ImplicitTableScope {
                table: implicit,
                physical: PhysicalTableScope {
                    table: root,
                    header_span: None,
                },
                key_segments: &prefix,
            },
            "accent color",
            &Value::from("blue"),
        )
        .expect("inserimento chiave quotata");
        let updated = apply(source, insertion.clone());
        assert!(updated.contains("\"ui.theme\".\"accent color\" = \"blue\""));
        let parsed = Document::parse(updated.clone()).expect("TOML aggiornato");
        assert!(
            parsed
                .as_table()
                .get("ui.theme")
                .and_then(Item::as_table)
                .is_some_and(|table| table.contains_key("accent color"))
        );
        remove_insertion(source, &updated, &insertion);
    }

    #[test]
    fn nested_array_of_tables_insert_targets_only_the_selected_record() {
        let source = concat!(
            "[[people]]\n",
            "id = \"one\"\n",
            "[[people.contacts]]\n",
            "kind = \"home\"\n",
            "link.meta.value = 1 # inline note retained\n",
            "# note for the next contact\n",
            "[[people.contacts]]\n",
            "kind = \"work\"\n",
            "link.meta.value = 2\n",
            "[[people]]\n",
            "id = \"two\"\n",
            "[[people.contacts]]\n",
            "kind = \"mobile\"\n",
            "link.meta.value = 3\n",
        );
        let document = Document::parse(source.to_owned()).expect("array-of-tables annidati");
        let root = document.as_table();
        let people = root
            .get("people")
            .and_then(Item::as_array_of_tables)
            .expect("array people");
        let first_person = people.iter().next().expect("prima persona");
        let contacts = first_person
            .get("contacts")
            .and_then(Item::as_array_of_tables)
            .expect("array contacts");
        let first_contact = contacts.iter().next().expect("primo contatto");
        let link = first_contact
            .get("link")
            .and_then(Item::as_table)
            .expect("link implicito");
        let meta = link
            .get("meta")
            .and_then(Item::as_table)
            .expect("meta implicito");
        let prefix = ["link".to_owned(), "meta".to_owned()];
        let insertion = insert_implicit_table_value(
            source,
            &ImplicitTableScope {
                table: meta,
                physical: PhysicalTableScope {
                    table: first_contact,
                    header_span: Some(first_contact.span().expect("intestazione contact")),
                },
                key_segments: &prefix,
            },
            "source",
            &Value::from("synthetic"),
        )
        .expect("inserimento nel primo contatto");
        let updated = apply(source, insertion.clone());
        let parsed = Document::parse(updated.clone()).expect("TOML aggiornato");
        let people = parsed
            .as_table()
            .get("people")
            .and_then(Item::as_array_of_tables)
            .expect("array people aggiornato");
        let contacts = people
            .iter()
            .next()
            .expect("prima persona aggiornata")
            .get("contacts")
            .and_then(Item::as_array_of_tables)
            .expect("contacts aggiornati");
        let mut contacts = contacts.iter();
        assert_eq!(
            nested_source(contacts.next().expect("primo contatto aggiornato")),
            Some("synthetic")
        );
        assert_eq!(
            nested_source(contacts.next().expect("secondo contatto aggiornato")),
            None
        );
        let second_person = people.iter().nth(1).expect("seconda persona");
        assert_eq!(
            nested_source(
                second_person
                    .get("contacts")
                    .and_then(Item::as_array_of_tables)
                    .expect("contatti seconda persona")
                    .iter()
                    .next()
                    .expect("primo contatto seconda persona")
            ),
            None
        );
        assert!(updated.contains(
            "link.meta.source = \"synthetic\"\n# note for the next contact\n[[people.contacts]]"
        ));
        assert!(updated.contains("link.meta.value = 1 # inline note retained"));
        remove_insertion(source, &updated, &insertion);
    }
}
