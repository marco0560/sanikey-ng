//! Regressions for monochrome bitmap strikes and genuine color glyphs.

use std::sync::Arc;

use egui::{Color32, Context, FontId, RichText};
use epaint::text::{FallbackRequest, FontData, FontInsert, FontPriority, InsertFontFamily};

#[test]
fn chinese_monochrome_bitmap_uses_text_color_while_emoji_keeps_color() {
    let context = Context::default();
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "synthetic-color-cbdt".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fixtures/synthetic-color-cbdt.ttf"
        ))),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "synthetic-color-cbdt".to_owned());
    context.set_fonts(fonts);
    context.add_font_provider(Arc::new(|request: &FallbackRequest<'_>| {
        (request.cluster == "中").then(|| FontInsert {
            name: "synthetic-han-ebdt".to_owned(),
            data: FontData::from_static(include_bytes!("../fixtures/synthetic-han-ebdt.ttf")),
            families: vec![InsertFontFamily {
                family: request.family.clone(),
                priority: FontPriority::Lowest,
            }],
        })
    }));
    for (frame, selected_color) in [
        Color32::from_rgb(15, 24, 175),
        Color32::from_rgb(160, 32, 48),
    ]
    .into_iter()
    .enumerate()
    {
        let output = context.run_ui(Default::default(), |ui| {
            ui.label(
                RichText::new("中🧪")
                    .font(FontId::proportional(16.0))
                    .color(selected_color),
            );
        });
        let (glyph_info, vertices) = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                epaint::Shape::Text(text) if text.galley.text() == "中🧪" => {
                    let glyphs = &text.galley.rows[0].glyphs;
                    Some((
                        glyphs
                            .iter()
                            .map(|glyph| {
                                (
                                    glyph.chr,
                                    glyph.is_color,
                                    !glyph.uv_rect.is_nothing(),
                                    glyph.first_vertex as usize,
                                )
                            })
                            .collect::<Vec<_>>(),
                        text.galley.rows[0].visuals.mesh.vertices.len(),
                    ))
                }
                _ => None,
            })
            .expect("rendered text");
        let primitives = context.tessellate(output.shapes.clone(), output.pixels_per_point);
        let mesh = primitives
            .iter()
            .find_map(|clipped| match &clipped.primitive {
                epaint::Primitive::Mesh(mesh) if mesh.vertices.len() >= vertices => Some(mesh),
                _ => None,
            })
            .expect("tessellated text");
        let actual = glyph_info
            .iter()
            .map(|(character, is_color, has_bitmap, first_vertex)| {
                (
                    *character,
                    *is_color,
                    *has_bitmap,
                    mesh.vertices[*first_vertex].color,
                )
            })
            .collect::<Vec<_>>();
        let has_red_atlas_pixel = output.textures_delta.set.iter().any(|(_, deltas)| {
            deltas.iter().any(|delta| {
                let epaint::ImageData::Color(image) = &delta.image;
                image.pixels.contains(&Color32::RED)
            })
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            actual,
            [
                ('中', false, true, selected_color),
                ('🧪', true, true, Color32::WHITE)
            ]
        );
        if frame == 0 {
            assert!(
                has_red_atlas_pixel,
                "the color glyph must retain its red pixels"
            );
        }
    }
}
