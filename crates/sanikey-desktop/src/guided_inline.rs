//! Source-span edits for guided inline-table fields.
//!
//! Existing inline-table tokens are never serialized back through `toml_edit`.
//! Only the selected key, assignment punctuation, value, and required comma
//! are edited; all other source bytes remain untouched.

use sanikey_core::logging::{Component, TraceField, TraceValue, trace_current};
use std::ops::Range;
use toml_edit::{InlineTable, Value};

macro_rules! trace_inline_call {
    ($name:literal, [$($field:expr),* $(,)?], $projection:expr, $body:expr $(,)?) => {{
        let trace = trace_current(Component::Desktop, $name, || vec![$($field),*]);
        let result = run_inline_body($name, $body);
        if let Some(trace) = trace {
            let _ = trace.finish(($projection)(&result));
        }
        result
    }};
}

fn run_inline_body<T>(parent_function: &'static str, body: impl FnOnce() -> T) -> T {
    let trace = trace_current(
        Component::Desktop,
        "desktop::guided_inline::run_inline_body",
        || {
            vec![
                TraceField::new("parent_function", TraceValue::data(parent_function)),
                TraceField::new("body", TraceValue::data("closure")),
            ]
        },
    );
    let result = body();
    if let Some(trace) = trace {
        let _ = trace.finish(TraceValue::data("returned"));
    }
    result
}

/// A replacement of one original-source byte range.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InlineEdit {
    /// Range in the original document. An empty range represents insertion.
    pub range: Range<usize>,
    /// Replacement bytes as UTF-8 text.
    pub replacement: String,
}

/// Builds an insertion edit that adds a typed key/value without serializing
/// or normalizing existing inline-table fields.
pub fn inline_table_add_edit(
    source: &str,
    table: &InlineTable,
    key: &str,
    value: &Value,
) -> Result<InlineEdit, String> {
    trace_inline_call!(
        "desktop::guided_inline::inline_table_add_edit",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("key", TraceValue::Secret),
            TraceField::new("field_count", TraceValue::data(table.iter().count())),
            TraceField::new("value", TraceValue::Secret),
        ],
        |result: &Result<InlineEdit, String>| result_status(result),
        || {
            if key.trim().is_empty() {
                return Err("Inserire una chiave non vuota.".to_owned());
            }
            if table.contains_key(key) {
                return Err("Il campo esiste già nella tabella inline.".to_owned());
            }
            let span = table
                .span()
                .ok_or_else(|| "La posizione della tabella inline non è disponibile.".to_owned())?;
            validate_source_range(source, &span)?;
            if source.as_bytes().get(span.start) != Some(&b'{')
                || source.as_bytes().get(span.end.saturating_sub(1)) != Some(&b'}')
            {
                return Err("La posizione della tabella inline non è valida.".to_owned());
            }
            let close = span.end - 1;
            let entry_text = format!("{} = {}", toml_edit::Key::new(key), value);
            let position = if let Some((_, last_value)) = table.iter().last() {
                let last = last_value
                    .span()
                    .ok_or_else(|| "La posizione del campo finale non è disponibile.".to_owned())?;
                validate_source_range(source, &last)?;
                if last.end > close {
                    return Err(
                        "La posizione del campo finale non è coerente con la tabella.".to_owned(),
                    );
                }
                let commas = punctuation_outside_comments(source, last.end..close, b',')?;
                if commas.len() > 1 {
                    return Err(
                        "La virgola finale della tabella inline non è riconoscibile.".to_owned(),
                    );
                }
                commas.first().copied().unwrap_or(last.end)
            } else {
                close
            };
            Ok(InlineEdit {
                range: position..position,
                replacement: if table.is_empty() {
                    entry_text
                } else {
                    format!(", {entry_text}")
                },
            })
        },
    )
}

/// Builds token-level deletion edits for one inline-table field.
///
/// Comments and whitespace between tokens are retained. The value token itself
/// is removed as a unit, so `#` and commas inside strings are never treated as
/// comments or separators.
pub fn inline_table_remove_edits(
    source: &str,
    table: &InlineTable,
    key: &str,
) -> Result<Vec<InlineEdit>, String> {
    trace_inline_call!(
        "desktop::guided_inline::inline_table_remove_edits",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("key", TraceValue::Secret),
            TraceField::new("field_count", TraceValue::data(table.iter().count())),
        ],
        |result: &Result<Vec<InlineEdit>, String>| result_status(result),
        || {
            let span = table
                .span()
                .ok_or_else(|| "La posizione della tabella inline non è disponibile.".to_owned())?;
            validate_source_range(source, &span)?;
            if source.as_bytes().get(span.start) != Some(&b'{')
                || source.as_bytes().get(span.end.saturating_sub(1)) != Some(&b'}')
            {
                return Err("La posizione della tabella inline non è valida.".to_owned());
            }
            let entries = table.iter().collect::<Vec<_>>();
            let index = entries
                .iter()
                .position(|(candidate, _)| *candidate == key)
                .ok_or_else(|| {
                    "Il campo selezionato non esiste nella tabella inline.".to_owned()
                })?;
            let (selected_key, selected_value) = entries[index];
            let key_span = table
                .key(selected_key)
                .and_then(|key| key.span())
                .ok_or_else(|| "La posizione della chiave inline non è disponibile.".to_owned())?;
            let value_span = selected_value
                .span()
                .ok_or_else(|| "La posizione del valore inline non è disponibile.".to_owned())?;
            validate_source_range(source, &key_span)?;
            validate_source_range(source, &value_span)?;
            if key_span.start < span.start || value_span.end > span.end - 1 {
                return Err(
                    "Le posizioni del campo non appartengono alla tabella inline.".to_owned(),
                );
            }
            let equals =
                punctuation_outside_comments(source, key_span.end..value_span.start, b'=')?;
            if equals.len() != 1 {
                return Err(
                    "Non è possibile individuare in sicurezza il segno uguale del campo."
                        .to_owned(),
                );
            }
            let mut edits = vec![
                InlineEdit {
                    range: key_span.clone(),
                    replacement: String::new(),
                },
                InlineEdit {
                    range: equals[0]..equals[0] + 1,
                    replacement: String::new(),
                },
                InlineEdit {
                    range: value_span.clone(),
                    replacement: String::new(),
                },
            ];
            if index + 1 < entries.len() {
                let next_key = entries[index + 1].0;
                let next_key = table
                    .key(next_key)
                    .and_then(|key| key.span())
                    .ok_or_else(|| {
                        "La posizione del campo inline successivo non è disponibile.".to_owned()
                    })?;
                validate_source_range(source, &next_key)?;
                let commas =
                    punctuation_outside_comments(source, value_span.end..next_key.start, b',')?;
                if commas.len() != 1 {
                    return Err(
                        "Non è possibile individuare in sicurezza la virgola dopo il campo."
                            .to_owned(),
                    );
                }
                edits.push(InlineEdit {
                    range: commas[0]..commas[0] + 1,
                    replacement: String::new(),
                });
            } else if index > 0 {
                let previous_value = entries[index - 1].1.span().ok_or_else(|| {
                    "La posizione del campo inline precedente non è disponibile.".to_owned()
                })?;
                validate_source_range(source, &previous_value)?;
                let commas =
                    punctuation_outside_comments(source, previous_value.end..key_span.start, b',')?;
                if commas.len() != 1 {
                    return Err(
                        "Non è possibile individuare in sicurezza la virgola prima del campo."
                            .to_owned(),
                    );
                }
                edits.push(InlineEdit {
                    range: commas[0]..commas[0] + 1,
                    replacement: String::new(),
                });
            } else {
                let commas =
                    punctuation_outside_comments(source, value_span.end..span.end - 1, b',')?;
                if commas.len() > 1 {
                    return Err(
                        "Le virgole finali della tabella inline non sono riconoscibili.".to_owned(),
                    );
                }
                if let Some(comma) = commas.first() {
                    edits.push(InlineEdit {
                        range: *comma..*comma + 1,
                        replacement: String::new(),
                    });
                }
            }
            edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
            validate_inline_edits(source, &edits)?;
            Ok(edits)
        },
    )
}

/// Applies a batch of original-source inline edits, rejecting stale or
/// overlapping spans before changing any bytes.
#[cfg(test)]
pub fn apply_inline_edits(source: &str, edits: &[InlineEdit]) -> Result<String, String> {
    trace_inline_call!(
        "desktop::guided_inline::apply_inline_edits",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("edit_count", TraceValue::data(edits.len())),
        ],
        |result: &Result<String, String>| result_status(result),
        || {
            validate_inline_edits(source, edits)?;
            let mut ordered = edits.to_vec();
            ordered.sort_by_key(|edit| (edit.range.start, edit.range.end));
            let mut output = String::with_capacity(source.len());
            let mut cursor = 0;
            for edit in ordered {
                output.push_str(&source[cursor..edit.range.start]);
                output.push_str(&edit.replacement);
                cursor = edit.range.end;
            }
            output.push_str(&source[cursor..]);
            Ok(output)
        },
    )
}

fn validate_inline_edits(source: &str, edits: &[InlineEdit]) -> Result<(), String> {
    trace_inline_call!(
        "desktop::guided_inline::validate_inline_edits",
        [
            TraceField::new("source_bytes", TraceValue::data(source.len())),
            TraceField::new("edit_count", TraceValue::data(edits.len())),
        ],
        |result: &Result<(), String>| result_status(result),
        || {
            let mut ordered = edits.iter().collect::<Vec<_>>();
            ordered.sort_by_key(|edit| (edit.range.start, edit.range.end));
            let mut previous_end = 0;
            let mut previous_was_insert = false;
            for edit in ordered {
                validate_source_range(source, &edit.range)?;
                let insertion = edit.range.is_empty();
                if edit.range.start < previous_end
                    || (insertion && previous_was_insert && edit.range.start == previous_end)
                {
                    return Err(
                        "Gli intervalli TOML si sovrappongono o hanno inserimenti ambigui."
                            .to_owned(),
                    );
                }
                previous_end = edit.range.end;
                previous_was_insert = insertion;
            }
            Ok(())
        },
    )
}

fn validate_source_range(source: &str, range: &Range<usize>) -> Result<(), String> {
    trace_inline_call!(
        "desktop::guided_inline::validate_source_range",
        [
            TraceField::new("source_bytes", TraceValue::data(source.len())),
            TraceField::new("start", TraceValue::data(range.start)),
            TraceField::new("end", TraceValue::data(range.end)),
        ],
        |result: &Result<(), String>| result_status(result),
        || {
            if range.start <= range.end
                && range.end <= source.len()
                && source.is_char_boundary(range.start)
                && source.is_char_boundary(range.end)
            {
                Ok(())
            } else {
                Err("La posizione non corrisponde al testo TOML corrente.".to_owned())
            }
        },
    )
}

fn punctuation_outside_comments(
    source: &str,
    range: Range<usize>,
    punctuation: u8,
) -> Result<Vec<usize>, String> {
    trace_inline_call!(
        "desktop::guided_inline::punctuation_outside_comments",
        [
            TraceField::new("source", TraceValue::Secret),
            TraceField::new("start", TraceValue::data(range.start)),
            TraceField::new("end", TraceValue::data(range.end)),
            TraceField::new("punctuation", TraceValue::data(punctuation)),
        ],
        |result: &Result<Vec<usize>, String>| result_status(result),
        || {
            validate_source_range(source, &range)?;
            let bytes = source.as_bytes();
            let mut positions = Vec::new();
            let mut in_comment = false;
            for (offset, byte) in bytes.iter().enumerate().take(range.end).skip(range.start) {
                if *byte == b'\n' {
                    in_comment = false;
                } else if in_comment {
                    continue;
                } else if *byte == b'#' {
                    in_comment = true;
                } else if *byte == punctuation {
                    positions.push(offset);
                }
            }
            Ok(positions)
        },
    )
}

fn result_status<T>(result: &Result<T, String>) -> TraceValue {
    let trace = trace_current(
        Component::Desktop,
        "desktop::guided_inline::result_status",
        || vec![TraceField::new("valid", TraceValue::data(result.is_ok()))],
    );
    let projection = TraceValue::data(if result.is_ok() { "ready" } else { "rejected" });
    if let Some(trace) = trace {
        let _ = trace.finish(projection.clone());
    }
    projection
}

#[cfg(test)]
mod tests {
    use super::{InlineEdit, apply_inline_edits, inline_table_add_edit, inline_table_remove_edits};
    use toml_edit::{Document, Item, Value};

    #[test]
    fn add_and_remove_keep_quoted_values_comments_and_crlf_bytes() {
        let source = "options = { \"key,#\" = \"value #, stays\", keep= 2, } # outside\r\n";
        let document = Document::parse(source.to_owned()).expect("TOML inline valido");
        let table = document
            .as_table()
            .get("options")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("tabella inline");
        let addition = inline_table_add_edit(source, table, "new key", &Value::from("x,#"))
            .expect("aggiunta campo");
        let added = apply_inline_edits(source, std::slice::from_ref(&addition))
            .expect("applicazione aggiunta");
        assert_eq!(
            &added[..addition.range.start],
            &source[..addition.range.start]
        );
        assert_eq!(
            &added[addition.range.start + addition.replacement.len()..],
            &source[addition.range.end..]
        );
        assert!(added.contains("\"key,#\" = \"value #, stays\""));
        assert!(added.ends_with("# outside\r\n"));
        let parsed = Document::parse(added.clone()).expect("TOML aggiunto valido");
        let table = parsed
            .as_table()
            .get("options")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("inline dopo aggiunta");
        assert_eq!(table.get("new key").and_then(Value::as_str), Some("x,#"));

        let removal = inline_table_remove_edits(&added, table, "keep").expect("rimozione campo");
        let removed = apply_inline_edits(&added, &removal).expect("applicazione rimozione");
        assert!(removed.contains("\"key,#\" = \"value #, stays\""));
        assert!(removed.ends_with("# outside\r\n"));
        Document::parse(removed).expect("TOML rimosso valido");
    }

    #[test]
    fn multiline_comments_and_quotes_survive_field_mutations() {
        let source = "options = {\r\n  # note before the first field\r\n  'odd,key' = '''text #, retained''', # note between fields\r\n  keep = 2,\r\n}\r\n";
        let document =
            Document::parse(source.to_owned()).expect("inline multiline TOML 1.1 valido");
        let table = document
            .as_table()
            .get("options")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("inline table");
        let removal = inline_table_remove_edits(source, table, "keep").expect("rimozione");
        let removed = apply_inline_edits(source, &removal).expect("applicazione");
        assert!(removed.contains("# note before the first field"));
        assert!(removed.contains("# note between fields"));
        assert!(removed.contains("'odd,key' = '''text #, retained'''"));
        assert!(removed.contains("\r\n"));
        Document::parse(removed).expect("inline residua valida");

        let parsed = Document::parse(source.to_owned()).expect("TOML originale");
        let table = parsed
            .as_table()
            .get("options")
            .and_then(Item::as_value)
            .and_then(Value::as_inline_table)
            .expect("inline table");
        let add =
            inline_table_add_edit(source, table, "added", &Value::from(true)).expect("aggiunta");
        let added = apply_inline_edits(source, &[add]).expect("applicazione aggiunta");
        assert!(added.contains("# note between fields"));
        Document::parse(added).expect("inline estesa valida");
    }

    #[test]
    fn invalid_overlap_is_rejected_without_changing_the_source() {
        let source = "settings = { alpha = 1, beta = 2 }\n";
        let edits = [
            InlineEdit {
                range: 13..23,
                replacement: String::new(),
            },
            InlineEdit {
                range: 20..25,
                replacement: String::new(),
            },
        ];
        assert!(apply_inline_edits(source, &edits).is_err());
        assert_eq!(source, "settings = { alpha = 1, beta = 2 }\n");
    }
}
