//! Integration of directional shaping clusters with the logical glyph array.

use super::*;
use crate::text::{BidiRow, CharIndex};

pub(super) fn is_neutral_script(script: harfrust::Script) -> bool {
    matches!(
        script,
        harfrust::script::COMMON | harfrust::script::INHERITED | harfrust::script::UNKNOWN
    )
}

/// Emit clusters in logical order while preserving the glyph order and offsets
/// returned by the shaper inside each indivisible cluster. In RTL buffers the
/// cluster byte offsets decrease, so sorting groups is essential here.
pub(super) fn layout_shaped_run(
    fonts: &mut FontsImpl,
    run: &TextRun,
    run_text: &str,
    buffer: &harfrust::GlyphBuffer,
    metrics: &StyledMetrics,
    ctx: &mut ShapingContext,
    paragraph: &mut Paragraph,
) {
    let infos = buffer.glyph_infos();
    let positions = buffer.glyph_positions();
    let mut groups: Vec<(usize, Range<usize>)> = Vec::new();
    for (index, info) in infos.iter().enumerate() {
        if let Some((cluster, indices)) = groups.last_mut()
            && *cluster == info.cluster as usize
        {
            indices.end = index + 1;
        } else {
            groups.push((info.cluster as usize, index..index + 1));
        }
    }
    groups.sort_by_key(|(cluster, _)| *cluster);
    if groups.first().is_none_or(|(cluster, _)| *cluster != 0) {
        groups.insert(0, (0, 0..0));
    }

    for (group_index, (start, indices)) in groups.iter().enumerate() {
        let end = groups
            .get(group_index + 1)
            .map_or(run_text.len(), |(start, _)| *start);
        let cluster_text = &run_text[*start..end];
        if cluster_text.is_empty() {
            continue;
        }
        if !ctx.is_first_glyph_in_section {
            paragraph.cursor_x_px += ctx.extra_letter_spacing * ctx.pixels_per_point;
        }
        ctx.is_first_glyph_in_section = false;
        let cluster_start_px = paragraph.cursor_x_px;
        let first_char = cluster_text.chars().next().unwrap();
        let mut shaped = Vec::new();
        for glyph_index in indices.clone() {
            let info = infos[glyph_index];
            let pos = positions[glyph_index];
            let glyph_id = skrifa::GlyphId::new(info.glyph_id);
            let mut advance_px = pos.x_advance as f32 * metrics.px_scale_factor;
            if matches!(first_char, '\t' | '\u{2009}' | '\u{202F}') {
                let tweak = fonts.face(run.font_key).map(|face| face.tweak());
                let factor = if first_char == '\t' {
                    tweak.map_or(4.0, |t| t.tab_size)
                } else {
                    tweak.map_or(0.5, |t| t.thin_space_width)
                };
                let (_, space) = fonts.glyph_info(ctx.family, ' ', metrics);
                advance_px = factor * space.advance_width_unscaled.0 * metrics.px_scale_factor;
            }
            let glyph = if glyph_id == skrifa::GlyphId::NOTDEF {
                if glyph_index != indices.start || is_combining_mark(first_char) {
                    continue;
                }
                if let Some(raster) = fonts.rasterize_cluster(
                    FontPriority::Lowest,
                    ctx.family,
                    cluster_text,
                    ctx.pixels_per_point,
                    ctx.font_size,
                ) {
                    raster_glyph(ctx, paragraph, first_char, &raster, metrics)
                } else {
                    let fallback = fonts.resolve_face(ctx.family, first_char);
                    let fallback_metrics = fonts
                        .face(fallback)
                        .map(|face| {
                            face.styled_metrics(
                                ctx.pixels_per_point,
                                ctx.font_size,
                                &Default::default(),
                            )
                        })
                        .unwrap_or_default();
                    let (_, glyph_info) =
                        fonts.glyph_info(ctx.family, first_char, &fallback_metrics);
                    if glyph_info.id == Some(skrifa::GlyphId::NOTDEF) {
                        fonts.on_missing_glyph(ctx.family, cluster_text);
                    }
                    let width =
                        glyph_info.advance_width_unscaled.0 * fallback_metrics.px_scale_factor;
                    let OutlineGlyph { allocation, x_px } = allocate_glyph_info(
                        fonts,
                        fallback,
                        &fallback_metrics,
                        glyph_info,
                        paragraph.cursor_x_px,
                        first_char,
                    );
                    paragraph.cursor_x_px += width;
                    ctx.glyph(first_char, x_px, width, &fallback_metrics, allocation)
                }
            } else {
                let OutlineGlyph {
                    mut allocation,
                    x_px,
                } = fonts.allocate_glyph(
                    run.font_key,
                    metrics,
                    &ShapedGlyph {
                        glyph_id,
                        h_pos: paragraph.cursor_x_px
                            + pos.x_offset as f32 * metrics.px_scale_factor,
                        is_cjk: is_cjk(first_char),
                    },
                );
                allocation.uv_rect.offset.y -=
                    pos.y_offset as f32 * metrics.px_scale_factor / ctx.pixels_per_point;
                paragraph.cursor_x_px += advance_px;
                ctx.glyph(first_char, x_px, advance_px, metrics, allocation)
            };
            shaped.push(glyph);
        }
        let cluster_end_px = paragraph.cursor_x_px;
        let width_px = cluster_end_px - cluster_start_px;
        let chars: Vec<_> = cluster_text.chars().collect();
        let logical_start = paragraph.glyphs.len();
        for (index, &chr) in chars.iter().enumerate() {
            let physical_x = if index == 0 {
                cluster_start_px
            } else {
                cluster_end_px
            }
            .round() as i32;
            let mut glyph = ctx.glyph(
                chr,
                physical_x,
                if index == 0 { width_px } else { 0.0 },
                metrics,
                GlyphAllocation::default(),
            );
            if let Some(rendered) = shaped.get(index) {
                glyph.uv_rect = rendered.uv_rect;
                glyph.uv_rect.offset.x += rendered.pos.x - glyph.pos.x;
                glyph.is_color = rendered.is_color;
            }
            glyph.cluster_len = if index == 0 { chars.len() } else { 0 };
            paragraph.glyphs.push(glyph);
        }
        for mut glyph in shaped.into_iter().skip(chars.len()) {
            let old_x = glyph.pos.x;
            glyph.pos.x = cluster_end_px.round() / ctx.pixels_per_point;
            glyph.uv_rect.offset.x += old_x - glyph.pos.x;
            glyph.advance_width = 0.0;
            paragraph.extra_glyphs.push((logical_start, glyph));
        }
    }
}

pub(super) fn slice_extra_glyphs(
    paragraph: &Paragraph,
    indices: Range<usize>,
    translate_x: f32,
) -> Vec<(usize, Glyph)> {
    paragraph
        .extra_glyphs
        .iter()
        .filter(|(index, _)| indices.contains(index))
        .map(|(index, glyph)| {
            let mut glyph = *glyph;
            glyph.pos.x -= translate_x;
            (index - indices.start, glyph)
        })
        .collect()
}

/// Shape each chosen line again with its own joining context. Arabic boundary
/// forms can change advance widths, so reflow a widened line before accepting
/// it. Every reflow strictly reduces the pending logical line's length.
pub(super) fn reshape_rows(
    fonts: &mut FontsImpl,
    pixels_per_point: f32,
    job: &LayoutJob,
    bidi: &BidiText<'_>,
    rows: Vec<PlacedRow>,
    elided: &mut bool,
) -> Vec<PlacedRow> {
    let mut pending: alloc::collections::VecDeque<_> = rows.into();
    let mut output = Vec::new();
    let mut char_start = 0;
    let mut buffer = fonts.take_shape_buffer();
    while let Some(mut placed) = pending.pop_front() {
        if output.len() >= job.wrap.max_rows {
            *elided = true;
            break;
        }
        let char_end = char_start + placed.glyphs.len();
        let bytes = bidi.byte_from_char(CharIndex(char_start)).unwrap()
            ..bidi.byte_from_char(CharIndex(char_end)).unwrap();
        if !bytes.is_empty() {
            let mut paragraphs = vec![Paragraph::from_section_index(
                placed.row.section_index_at_start,
            )];
            for (section_index, section) in job.sections.iter().enumerate() {
                let start = section.byte_range.start.max(bytes.start);
                let end = section.byte_range.end.min(bytes.end);
                if start >= end {
                    continue;
                }
                let mut section = section.clone();
                if start != section.byte_range.start {
                    section.leading_space = 0.0;
                }
                section.byte_range = start..end;
                buffer = layout_section(
                    fonts,
                    buffer,
                    pixels_per_point,
                    job,
                    section_index as u32,
                    &section,
                    &mut paragraphs,
                    Some(bidi),
                    Some(bytes.clone()),
                );
            }
            let paragraph = paragraphs.pop().unwrap();
            debug_assert!(paragraphs.is_empty());
            if paragraph.cursor_x_px / pixels_per_point > job.effective_wrap_width() {
                let mut split = Vec::new();
                let mut split_elided = false;
                line_break(&paragraph, job, &mut split, &mut split_elided);
                // An indentation-only row can be followed by the unchanged
                // input row. Requeueing that split would never make progress.
                if split.len() > 1
                    && split
                        .iter()
                        .all(|row| row.glyphs.len() < placed.glyphs.len())
                {
                    *elided |= split_elided;
                    split.last_mut().unwrap().ends_with_newline = placed.ends_with_newline;
                    for row in split.into_iter().rev() {
                        pending.push_front(row);
                    }
                    continue;
                }
            }
            let row = Arc::make_mut(&mut placed.row);
            row.size.x = paragraph.cursor_x_px / pixels_per_point;
            row.glyphs = paragraph.glyphs;
            row.extra_glyphs = paragraph.extra_glyphs;
            placed.pos.x = 0.0;
        }
        char_start = char_end + usize::from(placed.ends_with_newline);
        output.push(placed);
    }
    fonts.return_shape_buffer(buffer);
    output
}

/// Apply L1/L2 after wrapping and alignment. Keep glyphs in source order so
/// text extraction, editing, copy/paste and paragraph caching remain logical.
pub(super) fn reorder_rows(text: &BidiText<'_>, rows: &mut [PlacedRow]) {
    let mut char_start = 0;
    for placed in rows {
        let row = Arc::make_mut(&mut placed.row);
        let char_end = char_start + row.glyphs.len();
        let bytes = text.byte_from_char(CharIndex(char_start)).unwrap()
            ..text.byte_from_char(CharIndex(char_end)).unwrap();
        let mut clusters = Vec::new();
        let mut index = 0;
        while index < row.glyphs.len() {
            let count = row.glyphs[index]
                .cluster_len
                .max(1)
                .min(row.glyphs.len() - index);
            clusters.push(
                text.byte_from_char(CharIndex(char_start + index)).unwrap()
                    ..text
                        .byte_from_char(CharIndex(char_start + index + count))
                        .unwrap(),
            );
            index += count;
        }
        if let Ok(mut map) = text.row_with_clusters(bytes, &clusters) {
            map.make_relative();
            let old_starts: Vec<_> = map
                .visual_clusters()
                .iter()
                .map(|cluster| {
                    let start = cluster.chars.start.0;
                    let end = cluster.chars.end.0;
                    let x = row.glyphs[start].pos.x;
                    let right = row.glyphs.get(end).map_or_else(
                        || row.glyphs.last().map_or(row.size.x, Glyph::max_x),
                        |glyph| glyph.pos.x,
                    );
                    (x, (right - x).max(0.0))
                })
                .collect();
            let mut x = row.glyphs.first().map_or(0.0, |glyph| glyph.pos.x);
            let mut bounds = Vec::with_capacity(old_starts.len());
            for (cluster, (old_x, width)) in map.visual_clusters().iter().zip(old_starts) {
                let indices = cluster.chars.start.0..cluster.chars.end.0;
                let translate = x - old_x;
                for glyph in &mut row.glyphs[indices.clone()] {
                    glyph.pos.x += translate;
                }
                for (owner, glyph) in &mut row.extra_glyphs {
                    if indices.contains(owner) {
                        glyph.pos.x += translate;
                    }
                }
                bounds.push([x, x + width]);
                x += width;
            }
            row.bidi = Some(BidiRow {
                map,
                cluster_bounds: bounds,
            });
        }
        char_start = char_end + usize::from(placed.ends_with_newline);
    }
}
