use core::ops::Range;

use emath::TSTransform;
use epaint::text::{CharIndex, PlacedRow, bidi::BidiAffinity};

use crate::{Context, Galley, Id};

use super::{CCursorRange, text_cursor_state::is_word_char};

/// AccessKit's `word_starts` uses `u8` indices.
pub(crate) const MAX_CHARS_PER_TEXT_RUN: usize = 255;

/// Logical ranges must agree between emitted nodes and selection conversion.
/// Each node has a single resolved direction, including for mixed rows.
pub(crate) fn text_run_ranges(row: &PlacedRow) -> Vec<Range<usize>> {
    let mut levels = vec![0; row.char_count_including_newline().0];
    if let Some(bidi) = &row.bidi {
        for cluster in bidi.map.visual_clusters() {
            levels[cluster.chars.start.0..cluster.chars.end.0].fill(cluster.level);
        }
        if row.ends_with_newline && row.glyphs.len() > 0 {
            levels[row.glyphs.len()] = levels[row.glyphs.len() - 1];
        }
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (index, &level) in levels.iter().enumerate() {
        if let Some(last) = ranges.last_mut()
            && last.end - last.start < MAX_CHARS_PER_TEXT_RUN
            && levels[last.start] == level
        {
            last.end += 1;
        } else {
            ranges.push(index..index + 1);
        }
    }
    if ranges.is_empty() {
        ranges.push(0..0);
    }
    ranges
}

fn text_run_position(
    parent_id: Id,
    galley: &Galley,
    cursor: epaint::text::cursor::CCursor,
) -> accesskit::TextPosition {
    let cursor = galley.layout_from_cursor(cursor);
    let ranges = text_run_ranges(&galley.rows[cursor.row]);
    let run = ranges
        .iter()
        .position(|range| {
            range.start <= cursor.column.0
                && cursor.column.0 <= range.end
                && (cursor.column.0 != range.end || cursor.bidi_affinity == BidiAffinity::Upstream)
        })
        .unwrap_or_else(|| ranges.len() - 1);
    accesskit::TextPosition {
        node: parent_id.with(cursor.row).with(run).accesskit_id(),
        character_index: cursor
            .column
            .0
            .saturating_sub(ranges[run].start)
            .min(ranges[run].len()),
    }
}

/// Publish logical text in directional runs, with geometry measured from each
/// run's leading edge. Node indices retain logical order for selection/copy.
pub fn update_accesskit_for_text_widget(
    ctx: &Context,
    widget_id: Id,
    cursor_range: Option<CCursorRange>,
    global_from_galley: TSTransform,
    galley: &Galley,
) {
    let parent_id = ctx.accesskit_node_builder(widget_id, |builder| {
        if let Some(cursor_range) = &cursor_range {
            builder.set_text_selection(accesskit::TextSelection {
                anchor: text_run_position(widget_id, galley, cursor_range.secondary),
                focus: text_run_position(widget_id, galley, cursor_range.primary),
            });
        }
        widget_id
    });
    let Some(parent_id) = parent_id else {
        return;
    };
    let mut prev_row_ended_with_newline = true;
    for (row_index, row) in galley.rows.iter().enumerate() {
        let ranges = text_run_ranges(row);
        let chars: Vec<_> = row
            .glyphs
            .iter()
            .map(|glyph| glyph.chr)
            .chain(row.ends_with_newline.then_some('\n'))
            .collect();
        let mut was_at_word_end = !prev_row_ended_with_newline;
        let mut word_starts = Vec::new();
        for (index, &chr) in chars.iter().enumerate() {
            let is_word = is_word_char(chr);
            if is_word && was_at_word_end {
                word_starts.push(index);
            }
            was_at_word_end = !is_word;
        }
        for (run_index, range) in ranges.iter().enumerate() {
            let rtl = row.bidi.as_ref().is_some_and(|bidi| {
                bidi.map.visual_clusters().iter().any(|cluster| {
                    cluster.chars.contains(&CharIndex(range.start)) && cluster.is_rtl()
                }) || (range.start == row.glyphs.len()
                    && bidi
                        .map
                        .visual_clusters()
                        .iter()
                        .any(|cluster| cluster.chars.end.0 == range.start && cluster.is_rtl()))
            });
            let spans = row.selection_x_ranges(
                CharIndex(range.start)..CharIndex(range.end.min(row.glyphs.len())),
            );
            let left = spans
                .iter()
                .map(|span| span.start)
                .reduce(f32::min)
                .unwrap_or(0.0);
            let right = spans
                .iter()
                .map(|span| span.end)
                .reduce(f32::max)
                .unwrap_or(left);
            let mut positions = Vec::new();
            let mut widths = Vec::new();
            for index in range.clone() {
                let (x, width) = row.glyphs.get(index).map_or_else(
                    || {
                        (
                            row.x_offset_with_affinity(
                                CharIndex(row.glyphs.len()),
                                BidiAffinity::Upstream,
                            ),
                            0.0,
                        )
                    },
                    |glyph| (glyph.pos.x, glyph.advance_width),
                );
                positions.push(if rtl { right - x - width } else { x - left });
                widths.push(width);
            }
            let run_id = parent_id.with(row_index).with(run_index);
            ctx.register_accesskit_parent(run_id, parent_id);
            ctx.accesskit_node_builder(run_id, |builder| {
                builder.set_role(accesskit::Role::TextRun);
                builder.set_text_direction(if rtl {
                    accesskit::TextDirection::RightToLeft
                } else {
                    accesskit::TextDirection::LeftToRight
                });
                if run_index > 0 {
                    builder.set_previous_on_line(
                        parent_id.with(row_index).with(run_index - 1).accesskit_id(),
                    );
                }
                if run_index + 1 < ranges.len() {
                    builder.set_next_on_line(
                        parent_id.with(row_index).with(run_index + 1).accesskit_id(),
                    );
                }
                let row_rect = row.rect_without_leading_space();
                let rect = global_from_galley
                    * emath::Rect::from_min_max(
                        emath::pos2(row.pos.x + left, row_rect.min.y),
                        emath::pos2(row.pos.x + right, row_rect.max.y),
                    );
                builder.set_bounds(accesskit::Rect {
                    x0: rect.min.x.into(),
                    y0: rect.min.y.into(),
                    x1: rect.max.x.into(),
                    y1: rect.max.y.into(),
                });
                builder.set_value(chars[range.clone()].iter().collect::<String>());
                builder.set_character_lengths(
                    chars[range.clone()]
                        .iter()
                        .map(|chr| chr.len_utf8() as u8)
                        .collect::<Vec<_>>(),
                );
                builder.set_character_positions(positions);
                builder.set_character_widths(widths);
                builder.set_word_starts(
                    word_starts
                        .iter()
                        .copied()
                        .filter(|index| range.contains(index))
                        .map(|index| (index - range.start) as u8)
                        .collect::<Vec<_>>(),
                );
            });
        }
        prev_row_ended_with_newline = row.ends_with_newline;
    }
}
