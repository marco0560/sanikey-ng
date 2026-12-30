//! Raccolta di geometrie del testo per confrontare i renderer a diverse scale.

use epaint::{
    Color32, FontId,
    text::{FontData, FontDefinitions, FontFamily, Fonts, LayoutJob, TextOptions},
};
use std::{fmt::Write as _, sync::Arc};

/// Serializza righe, glifi e vertici per larghezze, allineamenti e scale fissati.
pub fn geometry_snapshot() -> String {
    let mut snapshot = String::new();
    for scale in [1.0, 2.0] {
        for width in [80.0, f32::INFINITY] {
            for halign in [
                epaint::emath::Align::LEFT,
                epaint::emath::Align::Center,
                epaint::emath::Align::RIGHT,
            ] {
                let mut definitions = FontDefinitions::empty();
                definitions.font_data.insert(
                    "test".into(),
                    Arc::new(FontData::from_static(include_bytes!(
                        "../../sanikey-desktop/assets/DejaVuSans-Bold.ttf"
                    ))),
                );
                definitions
                    .families
                    .insert(FontFamily::Proportional, vec!["test".into()]);
                let mut fonts = Fonts::new(TextOptions::default(), definitions);
                let mut job = LayoutJob::simple(
                    "AV fi e\u{301} 12\nwrap latin".to_owned(),
                    FontId::proportional(24.0),
                    Color32::WHITE,
                    width,
                );
                job.halign = halign;
                job.justify = true;
                let galley = fonts.with_pixels_per_point(scale).layout_job(job);
                writeln!(
                    snapshot,
                    "{scale} {width} {halign:?} {:?} {:?}",
                    galley.rect, galley.mesh_bounds
                )
                .unwrap();
                for row in &galley.rows {
                    writeln!(
                        snapshot,
                        "row {:?} {:?} {:?}",
                        row.pos, row.size, row.visuals.mesh_bounds
                    )
                    .unwrap();
                    for glyph in &row.glyphs {
                        writeln!(
                            snapshot,
                            "{:?} {:?} {:?} {:?} {:?}",
                            glyph.chr,
                            glyph.pos,
                            glyph.advance_width,
                            glyph.uv_rect.offset,
                            glyph.uv_rect.size
                        )
                        .unwrap();
                    }
                    for vertex in &row.visuals.mesh.vertices {
                        writeln!(snapshot, "v {:?}", vertex.pos).unwrap();
                    }
                }
            }
        }
    }
    snapshot
}
