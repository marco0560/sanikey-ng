//! Byte-preserving removal edits for guided TOML forms.
//!
//! The helpers use `toml_edit` spans to identify syntax tokens and retain
//! comments outside the selected item. Returned ranges always address the
//! original source, so callers should apply all ranges as one edit batch.

use sanikey_core::logging::{Component, TraceField, TraceValue, trace_current};
use std::ops::Range;
use toml_edit::{Array, Document, Item, Table};

macro_rules! trace_removal_call {
    ($name:literal, [$($field:expr),* $(,)?], $body:expr $(,)?) => {{
        let trace = trace_current(Component::Desktop, $name, || vec![$($field),*]);
        let result = run_removal_body($name, $body);
        if let Some(trace) = trace {
            let _ = trace.finish(result.trace_projection());
        }
        result
    }};
}

/// Riduce l'esito di una rimozione ai soli dati sicuri da registrare in Trace.
trait TraceProjection {
    fn trace_projection(&self) -> TraceValue;
}

/// Registra soltanto se l'operazione è riuscita, senza serializzare il contenuto.
impl<T, E> TraceProjection for Result<T, E> {
    fn trace_projection(&self) -> TraceValue {
        let trace = trace_current(
            Component::Desktop,
            "desktop::guided_removal::TraceProjection::Result",
            || vec![TraceField::new("valid", TraceValue::data(self.is_ok()))],
        );
        let projection = TraceValue::data(if self.is_ok() { "ready" } else { "rejected" });
        if let Some(trace) = trace {
            let _ = trace.finish(projection.clone());
        }
        projection
    }
}

/// Registra il numero di elementi senza esporre i valori della lista.
impl<T> TraceProjection for Vec<T> {
    fn trace_projection(&self) -> TraceValue {
        let projection = TraceValue::data(serde_json::json!({"count": self.len()}));
        let trace = trace_current(
            Component::Desktop,
            "desktop::guided_removal::TraceProjection::Vec",
            || vec![TraceField::new("count", TraceValue::data(self.len()))],
        );
        if let Some(trace) = trace {
            let _ = trace.finish(projection.clone());
        }
        projection
    }
}

/// Rappresenta in Trace il completamento di un'operazione senza valore.
impl TraceProjection for () {
    fn trace_projection(&self) -> TraceValue {
        let trace = trace_current(
            Component::Desktop,
            "desktop::guided_removal::TraceProjection::Unit",
            || vec![TraceField::new("completed", TraceValue::data(true))],
        );
        let projection = TraceValue::data("completed");
        if let Some(trace) = trace {
            let _ = trace.finish(projection.clone());
        }
        projection
    }
}

fn run_removal_body<T: TraceProjection>(
    parent_function: &'static str,
    body: impl FnOnce() -> T,
) -> T {
    let trace = trace_current(
        Component::Desktop,
        "desktop::guided_removal::run_removal_body",
        || {
            vec![
                TraceField::new("parent_function", TraceValue::data(parent_function)),
                TraceField::new("body", TraceValue::data("closure")),
            ]
        },
    );
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(result.trace_projection());
    }
    result
}

/// Returns byte ranges that remove one array element without consuming
/// comments or formatting around its separator.
pub fn array_element_removal(
    source: &str,
    array: &Array,
    index: usize,
) -> Result<Vec<Range<usize>>, String> {
    trace_removal_call!(
        "desktop::guided_removal::array_element_removal",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("array_length", TraceValue::data(array.len())),
            TraceField::new("index", TraceValue::data(index)),
        ],
        || {
            let selected = array
                .get(index)
                .and_then(|value| value.span())
                .ok_or_else(|| {
                    "L'elemento TOML selezionato non esiste o non ha una posizione valida."
                        .to_owned()
                })?;
            validate_range(source, &selected)?;
            if array.len() == 1 {
                let span = array
                    .span()
                    .ok_or_else(|| "La posizione dell'array TOML non è disponibile.".to_owned())?;
                validate_range(source, &span)?;
                let close = span
                    .end
                    .checked_sub(1)
                    .ok_or_else(|| "La posizione dell'array TOML non è valida.".to_owned())?;
                if source.as_bytes().get(close) != Some(&b']') {
                    return Err("La posizione dell'array TOML non è valida.".to_owned());
                }
                let commas = commas_outside_comments(source, selected.end..close);
                if commas.len() > 1 {
                    return Err("L'array contiene separatori non riconoscibili; usare l'editor TOML avanzato.".to_owned());
                }
                let mut ranges = vec![selected];
                if let Some(comma) = commas.first() {
                    ranges.push(*comma..*comma + 1);
                }
                return Ok(ranges);
            }

            let delimiter_range = if index + 1 < array.len() {
                let next = array
                    .get(index + 1)
                    .and_then(|value| value.span())
                    .ok_or_else(|| {
                        "La posizione dell'elemento TOML successivo non è disponibile.".to_owned()
                    })?;
                validate_range(source, &next)?;
                selected.end..next.start
            } else {
                let previous = array
                    .get(index - 1)
                    .and_then(|value| value.span())
                    .ok_or_else(|| {
                        "La posizione dell'elemento TOML precedente non è disponibile.".to_owned()
                    })?;
                validate_range(source, &previous)?;
                previous.end..selected.start
            };
            validate_range(source, &delimiter_range)?;
            let commas = commas_outside_comments(source, delimiter_range);
            if commas.len() != 1 {
                return Err(
                    "Non è possibile individuare in sicurezza la virgola dell'elemento.".to_owned(),
                );
            }
            Ok(vec![selected, commas[0]..commas[0] + 1])
        },
    )
}

/// Returns ranges that remove a scalar or value entry from a TOML table.
/// Standalone and trailing comments stay in the document as comments.
pub fn table_entry_removal(
    source: &str,
    table: &Table,
    key: &str,
) -> Result<Vec<Range<usize>>, String> {
    trace_removal_call!(
        "desktop::guided_removal::table_entry_removal",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("key", TraceValue::Secret),
            TraceField::new("field_count", TraceValue::data(table.iter().count())),
        ],
        || {
            let item = table
                .get(key)
                .ok_or_else(|| "La voce TOML selezionata non esiste.".to_owned())?;
            if matches!(item, Item::Table(_) | Item::ArrayOfTables(_)) {
                return Err(
                    "La voce è una sezione o un record; usare la rimozione della sezione."
                        .to_owned(),
                );
            }
            let key_span = table
                .key(key)
                .and_then(|key| key.span())
                .ok_or_else(|| "La posizione della chiave TOML non è disponibile.".to_owned())?;
            let value_span = item
                .span()
                .ok_or_else(|| "La posizione del valore TOML non è disponibile.".to_owned())?;
            validate_range(source, &key_span)?;
            validate_range(source, &value_span)?;
            if value_span.start < key_span.end {
                return Err(
                    "Le posizioni della chiave e del valore TOML non sono coerenti.".to_owned(),
                );
            }
            // Start at the statement's physical line. For dotted keys this
            // removes the complete assignment prefix, not only its final key.
            let line_start = source[..key_span.start]
                .rfind('\n')
                .map_or(0, |newline| newline + 1);
            Ok(std::iter::once(line_start..value_span.end).collect())
        },
    )
}

/// Returns ranges that remove a table section and its nested sections while
/// retaining every TOML comment token in the original byte stream.
pub fn table_section_removal(source: &str, table: &Table) -> Result<Vec<Range<usize>>, String> {
    trace_removal_call!(
        "desktop::guided_removal::table_section_removal",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("document_fields", TraceValue::data("reparsed")),
        ],
        || {
            let current_document = Document::parse(source.to_owned()).map_err(|_| {
                "Il TOML corrente non consente di individuare la sezione.".to_owned()
            })?;
            let header = table
                .span()
                .ok_or_else(|| "La posizione della sezione TOML non è disponibile.".to_owned())?;
            validate_range(source, &header)?;
            let mut headers = Vec::new();
            // Use spans from a fresh parse of the exact source being edited;
            // the caller's document can be stale after an in-memory edit.
            collect_headers(source, current_document.as_table(), &mut headers);
            headers.sort_by_key(|(span, _)| span.start);
            if table.is_dotted() || table.is_implicit() {
                let mut current_table = None;
                find_table_by_span(current_document.as_table(), &header, &mut current_table);
                let current_table = current_table
                    .filter(|candidate| candidate.is_dotted() || candidate.is_implicit())
                    .ok_or_else(|| {
                        "La tabella implicita selezionata non appartiene al testo corrente."
                            .to_owned()
                    })?;
                let mut removals = Vec::new();
                collect_implicit_subtree_removals(source, current_table, &mut removals)?;
                removals.sort_by_key(|range| (range.start, range.end));
                let mut previous_end = 0;
                for range in &removals {
                    validate_range(source, range)?;
                    if range.start < previous_end {
                        return Err(
                            "Le voci della tabella puntata non sono separabili in sicurezza."
                                .to_owned(),
                        );
                    }
                    previous_end = range.end;
                }
                return Ok(removals);
            }
            let name = headers
                .iter()
                .find(|(span, _)| span == &header)
                .map(|(_, name)| name.clone())
                .ok_or_else(|| {
                    "La sezione selezionata non appartiene al testo corrente.".to_owned()
                })?;
            let next_header = headers
                .into_iter()
                .filter(|(span, _)| span.start >= header.end)
                .find(|(_, candidate)| candidate == &name || !candidate.starts_with(&name));
            let start = source[..header.start]
                .rfind('\n')
                .map_or(0, |newline| newline + 1);
            let end = next_header.map_or(source.len(), |(span, _)| {
                source[..span.start]
                    .rfind('\n')
                    .map_or(0, |newline| newline + 1)
            });
            if start > end {
                return Err("I limiti della sezione TOML non sono coerenti.".to_owned());
            }
            deletion_ranges_preserving_comments(source, start..end)
        },
    )
}

fn find_table_by_span<'a>(table: &'a Table, target: &Range<usize>, found: &mut Option<&'a Table>) {
    trace_removal_call!(
        "desktop::guided_removal::find_table_by_span",
        [
            TraceField::new("target_start", TraceValue::data(target.start)),
            TraceField::new("field_count", TraceValue::data(table.iter().count())),
        ],
        || {
            if table.span().as_ref() == Some(target) {
                *found = Some(table);
                return;
            }
            for (_, item) in table.iter() {
                match item {
                    Item::Table(child) => find_table_by_span(child, target, found),
                    Item::ArrayOfTables(rows) => {
                        for row in rows.iter() {
                            find_table_by_span(row, target, found);
                        }
                    }
                    Item::Value(_) | Item::None => {}
                }
                if found.is_some() {
                    return;
                }
            }
        },
    )
}

fn collect_implicit_subtree_removals(
    source: &str,
    table: &Table,
    removals: &mut Vec<Range<usize>>,
) -> Result<(), String> {
    trace_removal_call!(
        "desktop::guided_removal::collect_implicit_subtree_removals",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("field_count", TraceValue::data(table.iter().count())),
        ],
        || {
            for (key, item) in table.iter() {
                match item {
                    Item::Value(_) => {
                        let key_span =
                            table.key(key).and_then(|key| key.span()).ok_or_else(|| {
                                "La posizione della chiave puntata non è disponibile.".to_owned()
                            })?;
                        let value_span = item.span().ok_or_else(|| {
                            "La posizione del valore puntato non è disponibile.".to_owned()
                        })?;
                        validate_range(source, &key_span)?;
                        validate_range(source, &value_span)?;
                        let line_start = source[..key_span.start]
                            .rfind('\n')
                            .map_or(0, |newline| newline + 1);
                        removals.push(line_start..value_span.end);
                    }
                    Item::Table(child) if child.is_dotted() || child.is_implicit() => {
                        collect_implicit_subtree_removals(source, child, removals)?;
                    }
                    Item::Table(child) => {
                        removals.extend(table_section_removal(source, child)?);
                    }
                    Item::ArrayOfTables(rows) => {
                        for row in rows.iter() {
                            removals.extend(table_row_removal(source, row)?);
                        }
                    }
                    Item::None => {}
                }
            }
            Ok(())
        },
    )
}

/// Returns ranges that remove one array-of-tables row, including child tables.
pub fn table_row_removal(source: &str, row: &Table) -> Result<Vec<Range<usize>>, String> {
    trace_removal_call!(
        "desktop::guided_removal::table_row_removal",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("row_fields", TraceValue::data(row.iter().count())),
        ],
        || table_section_removal(source, row),
    )
}

/// Returns the insertion offset immediately before the next sibling or
/// unrelated section, after the selected array-of-tables row and its children.
pub fn table_row_insertion_boundary(source: &str, row: &Table) -> Result<usize, String> {
    trace_removal_call!(
        "desktop::guided_removal::table_row_insertion_boundary",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("row_fields", TraceValue::data(row.iter().count())),
        ],
        || {
            let header = row
                .span()
                .ok_or_else(|| "La posizione del record TOML non è disponibile.".to_owned())?;
            validate_range(source, &header)?;
            let header_text = source
                .get(header.clone())
                .ok_or_else(|| "La posizione del record TOML non è valida.".to_owned())?;
            if !header_text.trim_start().starts_with("[[") {
                return Err("La sezione selezionata non è un record di array-of-tables.".to_owned());
            }
            let document = Document::parse(source.to_owned()).map_err(|_| {
                "Il TOML corrente non consente di individuare il record.".to_owned()
            })?;
            let mut headers = Vec::new();
            collect_headers(source, document.as_table(), &mut headers);
            headers.sort_by_key(|(span, _)| span.start);
            let name = headers
                .iter()
                .find(|(span, _)| span == &header)
                .map(|(_, name)| name.clone())
                .ok_or_else(|| {
                    "Il record selezionato non appartiene al testo corrente.".to_owned()
                })?;
            let next_header = headers
                .into_iter()
                .filter(|(span, _)| span.start >= header.end)
                .find(|(_, candidate)| candidate == &name || !candidate.starts_with(&name));
            Ok(next_header.map_or(source.len(), |(span, _)| {
                source[..span.start]
                    .rfind('\n')
                    .map_or(0, |newline| newline + 1)
            }))
        },
    )
}

/// Applies original-source deletion ranges after checking bounds and overlap.
#[cfg(test)]
pub fn apply_removal_ranges(source: &str, ranges: &[Range<usize>]) -> Result<String, String> {
    trace_removal_call!(
        "desktop::guided_removal::apply_removal_ranges",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("range_count", TraceValue::data(ranges.len())),
        ],
        || {
            let mut ordered = ranges.to_vec();
            ordered.sort_by_key(|range| (range.start, range.end));
            let mut previous_end = 0;
            for range in &ordered {
                validate_range(source, range)?;
                if range.start < previous_end {
                    return Err("Gli intervalli di rimozione si sovrappongono.".to_owned());
                }
                previous_end = range.end;
            }
            let mut output = String::with_capacity(source.len());
            let mut cursor = 0;
            for range in ordered {
                output.push_str(&source[cursor..range.start]);
                cursor = range.end;
            }
            output.push_str(&source[cursor..]);
            Ok(output)
        },
    )
}

fn validate_range(source: &str, range: &Range<usize>) -> Result<(), String> {
    trace_removal_call!(
        "desktop::guided_removal::validate_range",
        [
            TraceField::new("source_bytes", TraceValue::data(source.len())),
            TraceField::new("start", TraceValue::data(range.start)),
            TraceField::new("end", TraceValue::data(range.end)),
        ],
        || {
            if range.start <= range.end
                && range.end <= source.len()
                && source.is_char_boundary(range.start)
                && source.is_char_boundary(range.end)
            {
                Ok(())
            } else {
                Err("La posizione TOML non corrisponde al testo corrente.".to_owned())
            }
        },
    )
}

fn commas_outside_comments(source: &str, range: Range<usize>) -> Vec<usize> {
    trace_removal_call!(
        "desktop::guided_removal::commas_outside_comments",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("start", TraceValue::data(range.start)),
            TraceField::new("end", TraceValue::data(range.end)),
        ],
        || {
            let comments = comment_ranges(source);
            (range.start..range.end)
                .filter(|offset| {
                    source.as_bytes().get(*offset) == Some(&b',')
                        && !comments.iter().any(|comment| comment.contains(offset))
                })
                .collect::<Vec<_>>()
        },
    )
}

fn deletion_ranges_preserving_comments(
    source: &str,
    range: Range<usize>,
) -> Result<Vec<Range<usize>>, String> {
    trace_removal_call!(
        "desktop::guided_removal::deletion_ranges_preserving_comments",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("start", TraceValue::data(range.start)),
            TraceField::new("end", TraceValue::data(range.end)),
        ],
        || {
            validate_range(source, &range)?;
            let comments = comment_ranges(source)
                .into_iter()
                .filter(|comment| comment.start >= range.start && comment.end <= range.end)
                .collect::<Vec<_>>();
            let mut output = Vec::new();
            let mut cursor = range.start;
            for comment in comments {
                if cursor < comment.start {
                    output.push(cursor..comment.start);
                }
                cursor = comment.end;
            }
            if cursor < range.end {
                output.push(cursor..range.end);
            }
            Ok(output)
        },
    )
}

fn comment_ranges(source: &str) -> Vec<Range<usize>> {
    trace_removal_call!(
        "desktop::guided_removal::comment_ranges",
        [TraceField::new("source", TraceValue::Secret)],
        || {
            #[derive(Clone, Copy)]
            enum StringMode {
                Basic,
                Literal,
                MultiBasic,
                MultiLiteral,
            }

            let bytes = source.as_bytes();
            let mut comments = Vec::new();
            let mut mode = None;
            let mut index = 0;
            while index < bytes.len() {
                match mode {
                    None => match bytes[index] {
                        b'#' => {
                            let start = index;
                            while index < bytes.len() && bytes[index] != b'\n' {
                                index += 1;
                            }
                            if index < bytes.len() {
                                index += 1;
                            }
                            comments.push(start..index);
                        }
                        b'"' => {
                            if bytes.get(index..index + 3) == Some(b"\"\"\"") {
                                mode = Some(StringMode::MultiBasic);
                                index += 3;
                            } else {
                                mode = Some(StringMode::Basic);
                                index += 1;
                            }
                        }
                        b'\'' => {
                            if bytes.get(index..index + 3) == Some(b"'''") {
                                mode = Some(StringMode::MultiLiteral);
                                index += 3;
                            } else {
                                mode = Some(StringMode::Literal);
                                index += 1;
                            }
                        }
                        _ => index += 1,
                    },
                    Some(StringMode::Basic) => match bytes[index] {
                        b'\\' => index = (index + 2).min(bytes.len()),
                        b'"' => {
                            mode = None;
                            index += 1;
                        }
                        _ => index += 1,
                    },
                    Some(StringMode::Literal) => {
                        if bytes[index] == b'\'' {
                            mode = None;
                        }
                        index += 1;
                    }
                    Some(StringMode::MultiBasic) => {
                        if bytes[index] == b'\\' {
                            index = (index + 2).min(bytes.len());
                        } else if bytes.get(index..index + 3) == Some(b"\"\"\"") {
                            mode = None;
                            index += 3;
                        } else {
                            index += 1;
                        }
                    }
                    Some(StringMode::MultiLiteral) => {
                        if bytes.get(index..index + 3) == Some(b"'''") {
                            mode = None;
                            index += 3;
                        } else {
                            index += 1;
                        }
                    }
                }
            }
            comments
        },
    )
}

fn collect_headers(source: &str, table: &Table, headers: &mut Vec<(Range<usize>, Vec<String>)>) {
    trace_removal_call!(
        "desktop::guided_removal::collect_headers",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("header_count", TraceValue::data(headers.len())),
        ],
        || {
            for (_, item) in table.iter() {
                match item {
                    Item::Table(child) => {
                        add_header(source, child, headers);
                        collect_headers(source, child, headers);
                    }
                    Item::ArrayOfTables(rows) => {
                        for row in rows.iter() {
                            add_header(source, row, headers);
                            collect_headers(source, row, headers);
                        }
                    }
                    Item::Value(_) | Item::None => {}
                }
            }
        }
    )
}

fn add_header(source: &str, table: &Table, headers: &mut Vec<(Range<usize>, Vec<String>)>) {
    trace_removal_call!(
        "desktop::guided_removal::add_header",
        [TraceField::new("source", TraceValue::Secret)],
        || {
            if let Some(span) = table.span()
                && let Ok(name) = parse_header_name(source, &span)
            {
                headers.push((span, name));
            }
        },
    )
}

fn parse_header_name(source: &str, span: &Range<usize>) -> Result<Vec<String>, String> {
    trace_removal_call!(
        "desktop::guided_removal::parse_header_name",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("span_start", TraceValue::data(span.start)),
        ],
        || {
            validate_range(source, span)?;
            let header = source
                .get(span.clone())
                .ok_or_else(|| "La posizione dell'intestazione TOML non è valida.".to_owned())?
                .trim();
            let name = header
                .strip_prefix("[[")
                .and_then(|value| value.strip_suffix("]]"))
                .or_else(|| {
                    header
                        .strip_prefix('[')
                        .and_then(|value| value.strip_suffix(']'))
                })
                .ok_or_else(|| {
                    "L'intestazione della sezione TOML non è riconoscibile.".to_owned()
                })?;
            let keys = toml_edit::Key::parse(name)
                .map_err(|_| "Il percorso della sezione TOML non è valido.".to_owned())?;
            Ok(keys.into_iter().map(|key| key.get().to_owned()).collect())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{
        apply_removal_ranges, array_element_removal, table_entry_removal,
        table_row_insertion_boundary, table_row_removal, table_section_removal,
    };
    use toml_edit::{Document, Item, Value};

    #[test]
    fn array_removal_preserves_multiline_comments_and_handles_trailing_comma() {
        let source = "items = [\r\n  \"first\", # keep first note\r\n  \"second\", # keep second note\r\n]\r\n";
        let document = Document::parse(source.to_owned()).expect("array TOML valido");
        let array = document
            .as_table()
            .get("items")
            .and_then(Item::as_value)
            .and_then(Value::as_array)
            .expect("array");
        let ranges = array_element_removal(source, array, 0).expect("rimozione primo elemento");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(updated.contains("# keep first note"));
        assert!(updated.contains("# keep second note"));
        assert!(updated.contains("\r\n"));
        Document::parse(updated).expect("array residuo valido");

        let one = "items = [\"one\", # keep note\n]\n";
        let document = Document::parse(one.to_owned()).expect("array singolo valido");
        let array = document
            .as_table()
            .get("items")
            .and_then(Item::as_value)
            .and_then(Value::as_array)
            .expect("array singolo");
        let updated = apply_removal_ranges(
            one,
            &array_element_removal(one, array, 0).expect("intervalli"),
        )
        .expect("applicazione");
        assert!(updated.contains("items = [ # keep note\n]"));
        Document::parse(updated).expect("array vuoto valido");
    }

    #[test]
    fn hashes_inside_strings_are_not_comments_during_section_removal() {
        let source = "[first]\ntext = \"# inside string\"\n# retain section note\nvalue = 1\n[second]\nvalue = 2\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let first = document
            .as_table()
            .get("first")
            .and_then(Item::as_table)
            .expect("prima sezione");
        let ranges = table_section_removal(source, first).expect("intervalli sezione");
        let updated = apply_removal_ranges(source, &ranges).expect("rimozione sezione");
        assert!(!updated.contains("# inside string"));
        assert!(updated.contains("# retain section note"));
        assert!(updated.contains("[second]"));
        Document::parse(updated).expect("sezione rimossa valida");
    }

    #[test]
    fn entry_removal_keeps_prior_and_inline_comments() {
        let source = "# standalone stays\n[settings]\n# key note\nname = \"value # data\" # inline stays\nother = true\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let settings = document
            .as_table()
            .get("settings")
            .and_then(Item::as_table)
            .expect("settings");
        let ranges = table_entry_removal(source, settings, "name").expect("rimozione voce");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(updated.contains("# standalone stays"));
        assert!(updated.contains("# key note"));
        assert!(updated.contains("# inline stays"));
        assert!(updated.contains("other = true"));
        Document::parse(updated).expect("TOML residuo valido");
    }

    #[test]
    fn dotted_entry_removal_uses_the_whole_original_assignment_line() {
        let source = "global.ui.density = 3 # keep this note\nother = 1\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let ui = document
            .as_table()
            .get("global")
            .and_then(Item::as_table)
            .and_then(|global| global.get("ui"))
            .and_then(Item::as_table)
            .expect("tabella puntata implicita");
        let ranges = table_entry_removal(source, ui, "density").expect("rimozione chiave puntata");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(
            updated
                .trim_start()
                .starts_with("# keep this note\nother = 1")
        );
        Document::parse(updated).expect("TOML residuo valido");
    }

    #[test]
    fn dotted_implicit_table_removal_keeps_sibling_values_and_comments() {
        let source = "[global]\n# note for ui density\nui.density = 3 # inline note\nui.accent = \"blu # valore\"\n# unrelated note\nother = true\n[person]\nid = \"synthetic\"\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let ui = document
            .as_table()
            .get("global")
            .and_then(Item::as_table)
            .and_then(|global| global.get("ui"))
            .and_then(Item::as_table)
            .expect("tabella puntata implicita");
        assert!(ui.is_dotted());
        let ranges = table_section_removal(source, ui).expect("rimozione tabella puntata");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(!updated.contains("ui.density"));
        assert!(!updated.contains("ui.accent"));
        assert!(updated.contains("# note for ui density"));
        assert!(updated.contains("# inline note"));
        assert!(!updated.contains("blu # valore"));
        assert!(updated.contains("# unrelated note"));
        assert!(updated.contains("other = true"));
        assert!(updated.contains("[person]"));
        Document::parse(updated).expect("TOML residuo valido");
    }

    #[test]
    fn implicit_ancestor_removal_covers_explicit_sibling_sections_only() {
        let source = "[a.b]\nleft = 1\n# note for c\n[a.c]\nright = 2\n[z]\nkeep = true\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let implicit_a = document
            .as_table()
            .get("a")
            .and_then(Item::as_table)
            .expect("antenato implicito");
        assert!(implicit_a.is_implicit());
        let ranges = table_section_removal(source, implicit_a).expect("rimozione antenato");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(!updated.contains("[a.b]"));
        assert!(!updated.contains("[a.c]"));
        assert!(updated.contains("# note for c"));
        assert!(updated.contains("[z]\nkeep = true"));
        let parsed = Document::parse(updated).expect("TOML residuo valido");
        assert!(parsed.as_table().get("a").is_none());
        assert!(parsed.as_table().get("z").is_some());
    }

    #[test]
    fn implicit_ancestor_removal_targets_the_selected_sibling() {
        let source = "[a.b]\nx = 1\n[c.d]\ny = 2\n[z]\nv = 3\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let selected = document
            .as_table()
            .get("c")
            .and_then(Item::as_table)
            .expect("sezione c");
        let ranges = table_section_removal(source, selected).expect("rimozione sezione c");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        let parsed = Document::parse(updated).expect("TOML risultante valido");
        assert!(parsed.as_table().contains_key("a"));
        assert!(!parsed.as_table().contains_key("c"));
        assert!(parsed.as_table().contains_key("z"));
    }

    #[test]
    fn section_removal_understands_equivalent_quoted_header_paths() {
        let source = "[a]\nx=1\n[\"a\".child]\ny=2\n[z]\nv=3\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let table = document
            .as_table()
            .get("a")
            .and_then(Item::as_table)
            .expect("sezione a");
        let ranges = table_section_removal(source, table).expect("rimozione sezione");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        let parsed = Document::parse(updated).expect("TOML risultante valido");
        assert!(!parsed.as_table().contains_key("a"));
        assert!(parsed.as_table().contains_key("z"));
    }

    #[test]
    fn implicit_ancestor_removal_handles_nested_array_of_tables_rows() {
        let source = "[[archive.entries]]\nid = \"first\"\n[archive.entries.data]\nvalue = 1\n[[archive.entries]]\nid = \"second\"\n[archive.entries.data]\nvalue = 2\n[archive.meta]\nactive = true\n[other]\nkeep = 1\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let archive = document
            .as_table()
            .get("archive")
            .and_then(Item::as_table)
            .expect("antenato archivio implicito");
        assert!(archive.is_implicit());
        let ranges = table_section_removal(source, archive).expect("rimozione archivio");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(!updated.contains("archive.entries"));
        assert!(!updated.contains("archive.meta"));
        assert!(updated.contains("[other]\nkeep = 1"));
        let parsed = Document::parse(updated).expect("TOML residuo valido");
        assert!(parsed.as_table().get("archive").is_none());
        assert!(parsed.as_table().get("other").is_some());
    }

    #[test]
    fn array_of_tables_row_removal_preserves_comments_and_nested_rows() {
        let source = "[[people]]\nid = \"a\"\n# note for nested section\n[people.meta]\nflag = true\n[[people]]\nid = \"b\"\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let first = document
            .as_table()
            .get("people")
            .and_then(Item::as_array_of_tables)
            .and_then(|rows| rows.get(0))
            .expect("primo record");
        let ranges = table_row_removal(source, first).expect("rimozione record");
        let updated = apply_removal_ranges(source, &ranges).expect("applicazione");
        assert!(updated.contains("# note for nested section"));
        assert!(updated.contains("id = \"b\""));
        assert!(!updated.contains("id = \"a\""));
        let updated_document = Document::parse(updated).expect("TOML residuo valido");
        let remaining_rows = updated_document
            .as_table()
            .get("people")
            .and_then(Item::as_array_of_tables)
            .expect("array di record residuo");
        assert_eq!(remaining_rows.len(), 1);
        assert_eq!(
            remaining_rows
                .get(0)
                .expect("record superstite")
                .get("id")
                .and_then(Item::as_value)
                .and_then(Value::as_str),
            Some("b")
        );
    }

    #[test]
    fn similarly_named_sections_are_not_treated_as_nested_rows_or_sections() {
        let source = "[a]\nvalue = 1\n[a.child]\nchild = true\n[ab]\nkeep = 2\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let a = document
            .as_table()
            .get("a")
            .and_then(Item::as_table)
            .expect("sezione a");
        let updated = apply_removal_ranges(
            source,
            &table_section_removal(source, a).expect("rimozione a"),
        )
        .expect("applicazione");
        assert!(updated.contains("[ab]\nkeep = 2"));
        assert!(!updated.contains("[a.child]"));
        Document::parse(updated).expect("sezione omonima valida");

        let row_source = "[[people]]\nid = \"selected\"\n[people.meta]\nflag = true\n[people_archive]\nkeep = true\n";
        let document = Document::parse(row_source.to_owned()).expect("TOML record");
        let row = document
            .as_table()
            .get("people")
            .and_then(Item::as_array_of_tables)
            .and_then(|rows| rows.get(0))
            .expect("record people");
        let boundary = table_row_insertion_boundary(row_source, row).expect("limite record");
        let next_section = row_source
            .find("[people_archive]")
            .expect("sezione sorella");
        assert_eq!(boundary, next_section);
        let updated = apply_removal_ranges(
            row_source,
            &table_row_removal(row_source, row).expect("rimozione record"),
        )
        .expect("applicazione");
        assert!(updated.contains("[people_archive]\nkeep = true"));
        Document::parse(updated).expect("sezione simile valida");
    }

    #[test]
    fn row_insertion_boundary_follows_nested_section_and_precedes_sibling() {
        let source = "[[catalog.\"people.list\"]]\nid = \"first\"\n[catalog.\"people.list\".meta]\nflag = true\n# note for next row\n[[catalog.\"people.list\"]]\nid = \"second\"\n[other]\nkeep = 1\n";
        let document = Document::parse(source.to_owned()).expect("TOML valido");
        let rows = document
            .as_table()
            .get("catalog")
            .and_then(Item::as_table)
            .and_then(|catalog| catalog.get("people.list"))
            .and_then(Item::as_array_of_tables)
            .expect("record catalogo");
        let first = rows.get(0).expect("primo record");
        let boundary = table_row_insertion_boundary(source, first).expect("punto di inserimento");
        let nested_end = source
            .find("[catalog.\"people.list\".meta]")
            .expect("sezione annidata");
        let second_header = source
            .match_indices("[[catalog.\"people.list\"]]")
            .nth(1)
            .map(|(offset, _)| offset)
            .expect("secondo record");
        let expected = source[..second_header]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        assert!(boundary > nested_end);
        assert_eq!(boundary, expected);

        let mut inserted = source.to_owned();
        inserted.insert_str(boundary, "[[catalog.\"people.list\"]]\nid = \"inserted\"\n");
        let parsed = Document::parse(inserted.clone())
            .expect("inserimento prima del record fratello valido");
        let rows = parsed
            .as_table()
            .get("catalog")
            .and_then(Item::as_table)
            .and_then(|catalog| catalog.get("people.list"))
            .and_then(Item::as_array_of_tables)
            .expect("record aggiornati");
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows.get(1)
                .and_then(|row| row.get("id"))
                .and_then(Item::as_value)
                .and_then(Value::as_str),
            Some("inserted")
        );
        assert!(inserted.contains("# note for next row"));
    }
}
