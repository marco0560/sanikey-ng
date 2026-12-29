//! Tests against the actual fork's shaped glyphs, geometry and editor painter.
#[cfg(test)]
mod bitmap_color_tests;
#[cfg(test)]
mod geometry;
#[cfg(test)]
mod tests {
    use epaint::{
        Color32, FontId,
        text::{
            CharIndex, FontData, FontDefinitions, FontFamily, Fonts, Galley, TextOptions,
            bidi::{BidiAffinity, BidiCaret},
            cursor::CCursor,
        },
    };
    use std::sync::Arc;

    fn definitions() -> FontDefinitions {
        let bytes = include_bytes!("../../sanikey-desktop/assets/DejaVuSans-Bold.ttf").to_vec();
        let mut definitions = FontDefinitions::empty();
        definitions
            .font_data
            .insert("test".into(), Arc::new(FontData::from_owned(bytes)));
        definitions
            .families
            .insert(FontFamily::Proportional, vec!["test".into()]);
        definitions
    }

    fn layout(text: &str, width: f32) -> Arc<Galley> {
        let mut fonts = Fonts::new(TextOptions::default(), definitions());
        fonts.with_pixels_per_point(1.0).layout(
            text.to_owned(),
            FontId::proportional(24.0),
            Color32::WHITE,
            width,
        )
    }

    #[test]
    fn rendered_rtl_is_visual_but_text_remains_logical() {
        let galley = layout("אבג", f32::INFINITY);
        let row = &galley.rows[0];
        assert_eq!(row.text(), "אבג");
        assert!(row.glyphs[0].pos.x > row.glyphs[1].pos.x);
        assert!(row.glyphs[1].pos.x > row.glyphs[2].pos.x);
        assert!(!row.visuals.mesh.vertices.is_empty());
        assert!(row.glyphs.iter().all(|glyph| !glyph.uv_rect.is_nothing()));
    }

    #[test]
    fn narrow_indented_arabic_row_does_not_repeat_without_progress() {
        let text = "سلام";
        let mut fonts = Fonts::new(TextOptions::default(), definitions());
        let mut job = epaint::text::LayoutJob::simple(
            text.to_owned(),
            FontId::proportional(24.0),
            Color32::WHITE,
            12.0,
        );
        job.sections[0].leading_space = 16.0;
        job.wrap.break_anywhere = false;
        let galley = fonts.with_pixels_per_point(1.0).layout_job(job);
        assert_eq!(galley.text(), text);
        assert!(galley.rows.len() <= text.chars().count() + 1);
    }

    #[test]
    fn pixel_hit_testing_preserves_both_boundary_associations() {
        let galley = layout("a אב c", f32::INFINITY);
        let row = &galley.rows[0];
        let upstream = row.x_offset_with_affinity(CharIndex(2), BidiAffinity::Upstream);
        let downstream = row.x_offset_with_affinity(CharIndex(2), BidiAffinity::Downstream);
        assert!((upstream - downstream).abs() > 5.0);
        // Click inside either neighbouring cluster, close to the same boundary.
        for (x, affinity) in [
            (upstream - 0.1, BidiAffinity::Upstream),
            (downstream - 0.1, BidiAffinity::Downstream),
        ] {
            let hit = galley.cursor_from_pos(epaint::vec2(x + row.pos.x, row.rect().center().y));
            assert_eq!(hit.index, CharIndex(2));
            assert_eq!(hit.bidi_affinity, affinity);
            assert!((galley.pos_from_cursor(hit).center().x - x - 0.1 - row.pos.x).abs() < 0.01);
        }
    }

    #[test]
    fn arrows_follow_visual_clusters_and_do_not_enter_arabic_ligatures() {
        for text in ["אבג", "a אב c", "بِسْمِ لا abc"] {
            let galley = layout(text, f32::INFINITY);
            let row = &galley.rows[0];
            let bidi = row.bidi.as_ref().unwrap();
            let mut cursor = galley.cursor_from_pos(epaint::vec2(-10.0, row.rect().center().y));
            let mut previous_x = galley.pos_from_cursor(cursor).center().x;
            for edge in 1..=bidi.cluster_bounds.len() {
                cursor = galley.cursor_right_one_character(&cursor);
                let x = galley.pos_from_cursor(cursor).center().x;
                assert!(x >= previous_x, "{text:?}: {edge}");
                assert_eq!(
                    bidi.map.visual_edge(BidiCaret {
                        index: cursor.index,
                        affinity: cursor.bidi_affinity
                    }),
                    Some(edge)
                );
                previous_x = x;
            }
            for edge in (0..bidi.cluster_bounds.len()).rev() {
                cursor = galley.cursor_left_one_character(&cursor);
                assert_eq!(
                    bidi.map.visual_edge(BidiCaret {
                        index: cursor.index,
                        affinity: cursor.bidi_affinity
                    }),
                    Some(edge)
                );
            }
        }
    }

    #[test]
    fn mixed_selection_paints_disjoint_rectangles_and_exact_glyph_vertices() {
        let mut galley = layout("a אב c", f32::INFINITY);
        let row = &galley.rows[0];
        let selection = CharIndex(1)..CharIndex(3);
        assert_eq!(row.selection_x_ranges(selection.clone()).len(), 2);
        let selected = row.selection_vertex_ranges(selection);
        let old_vertices = row.visuals.mesh.vertices.clone();
        let mut inserted = Vec::new();
        let visuals = egui::Visuals::dark();
        egui::text_selection::visuals::paint_text_selection(
            &mut galley,
            &visuals,
            &egui::text::CCursorRange::two(CCursor::new(1), CCursor::new(3)),
            Some(&mut inserted),
        );
        assert_eq!(inserted.len(), 2);
        for (index, old) in old_vertices.iter().enumerate() {
            let expected = if selected.iter().any(|range| range.contains(&index)) {
                visuals.selection.stroke.color
            } else {
                old.color
            };
            assert_eq!(galley.rows[0].visuals.mesh.vertices[index].color, expected);
        }
    }

    #[test]
    fn wrapped_rows_keep_source_clusters_and_line_maps() {
        let text = "a אב  גד e\u{301} لا xyz אבג";
        let galley = layout(text, 80.0);
        assert!(galley.rows.len() > 1);
        assert_eq!(
            galley.rows.iter().map(|row| row.text()).collect::<String>(),
            text
        );
        for row in &galley.rows {
            let bidi = row.bidi.as_ref().expect("every wrapped row mapped");
            assert_eq!(bidi.map.chars().end.0, row.glyphs.len());
            assert_eq!(bidi.cluster_bounds.len(), bidi.map.visual_clusters().len());
        }
    }

    #[test]
    fn home_end_and_control_arrows_follow_visual_word_order() {
        use egui::{Key, Modifiers, os::OperatingSystem, text::CCursorRange};
        let galley = layout("אבג דהו", f32::INFINITY);
        let mut range = CCursorRange::one(CCursor::new(1));
        range.on_key_press(OperatingSystem::Nix, &galley, &Modifiers::NONE, Key::Home);
        assert_eq!(range.primary.index, CharIndex(7));
        let home_x = galley.pos_from_cursor(range.primary).center().x;
        range.on_key_press(
            OperatingSystem::Nix,
            &galley,
            &Modifiers::CTRL,
            Key::ArrowRight,
        );
        assert_eq!(range.primary.index, CharIndex(4));
        assert!(galley.pos_from_cursor(range.primary).center().x > home_x);
        range.on_key_press(
            OperatingSystem::Nix,
            &galley,
            &Modifiers::CTRL,
            Key::ArrowRight,
        );
        assert_eq!(range.primary.index, CharIndex(0));
        range.on_key_press(OperatingSystem::Nix, &galley, &Modifiers::NONE, Key::End);
        assert_eq!(range.primary.index, CharIndex(0));
        range.on_key_press(
            OperatingSystem::Nix,
            &galley,
            &Modifiers::CTRL,
            Key::ArrowLeft,
        );
        assert_eq!(range.primary.index, CharIndex(3));
    }

    #[test]
    fn accesskit_directional_nodes_and_selection_actions_round_trip() {
        use egui::text::CCursorRange;
        let galley = layout("abc אבג 12", f32::INFINITY);
        let context = egui::Context::default();
        context.enable_accesskit();
        context.begin_pass(Default::default());
        let widget = egui::Id::unique("bidi-test");
        let selection = CCursorRange::two(CCursor::new(4), CCursor::new(7));
        egui::text_selection::accesskit_text::update_accesskit_for_text_widget(
            &context,
            widget,
            Some(selection),
            egui::emath::TSTransform::IDENTITY,
            &galley,
        );
        let mut output = context.end_pass();
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.unwrap();
        let nodes: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == accesskit::Role::TextRun)
            .collect();
        assert!(nodes.len() >= 3);
        assert_eq!(
            nodes
                .iter()
                .filter_map(|(_, node)| node.value())
                .collect::<String>(),
            galley.job.text
        );
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.text_direction()
                    == Some(accesskit::TextDirection::RightToLeft))
        );
        for (_, node) in &nodes {
            let positions = node.character_positions().unwrap();
            assert!(positions.windows(2).all(|pair| pair[0] <= pair[1]));
        }
        let text_selection = *update
            .nodes
            .iter()
            .find_map(|(_, node)| node.text_selection())
            .unwrap();
        let event = egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::SetTextSelection,
            target_node: widget.accesskit_id(),
            target_tree: accesskit::TreeId::ROOT,
            data: Some(accesskit::ActionData::SetTextSelection(text_selection)),
        });
        let mut restored = CCursorRange::default();
        assert!(restored.on_event(egui::os::OperatingSystem::Nix, &event, &galley, widget));
        assert_eq!(
            restored.as_sorted_char_range(),
            selection.as_sorted_char_range()
        );
    }

    #[test]
    fn arabic_lam_alef_is_one_shaped_cluster_and_ltr_is_unchanged() {
        let arabic = layout("لا", f32::INFINITY);
        let map = &arabic.rows[0].bidi.as_ref().unwrap().map;
        assert_eq!(map.visual_clusters().len(), 1);
        assert_eq!(map.visual_clusters()[0].chars, CharIndex(0)..CharIndex(2));
        let ltr = layout("ordinary latin 123", f32::INFINITY);
        assert!(ltr.rows[0].bidi.is_none());
        for index in 0..ltr.rows[0].glyphs.len() {
            let cursor = CCursor::new(index);
            assert_eq!(
                ltr.cursor_right_one_character(&cursor).index,
                CharIndex(index + 1)
            );
        }
    }

    #[test]
    fn wrapped_arabic_rows_are_reshaped_with_line_local_joining_context() {
        let text = "سسسسسسسسسسسسسسسس";
        let galley = layout(text, 60.0);
        assert!(galley.rows.len() > 1);
        assert_eq!(
            galley.rows.iter().map(|row| row.text()).collect::<String>(),
            text
        );
        for row in &galley.rows {
            let isolated = layout(&row.text(), f32::INFINITY);
            assert!(
                (row.size.x - isolated.rows[0].size.x).abs() < 0.1,
                "{:?}: {} != {}",
                row.text(),
                row.size.x,
                isolated.rows[0].size.x
            );
            if row.glyphs.len() > 1 {
                assert!(row.size.x <= 60.1, "reflow must honor the requested width");
            }
            let local = &isolated.rows[0];
            for (wrapped, isolated) in row.glyphs.iter().zip(&local.glyphs) {
                assert!((wrapped.advance_width - isolated.advance_width).abs() < 0.1);
                assert_eq!(wrapped.uv_rect.size, isolated.uv_rect.size);
            }
        }
    }

    #[test]
    fn ime_preedit_paints_disjoint_active_underlines_and_commit_stays_logical() {
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions());
        ctx.all_styles_mut(|style| {
            style.visuals.ime_composition.legacy_visuals = false;
            style.visuals.ime_composition.active_underline_stroke =
                epaint::Stroke::new(4.0, Color32::RED);
            style.visuals.ime_composition.inactive_underline_stroke =
                epaint::Stroke::new(3.0, Color32::GREEN);
        });
        let id = egui::Id::unique("ime-bidi");
        let mut text = String::new();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
            text: "a אב c".to_owned(),
            active_range_chars: Some(1..3),
        }));
        ctx.begin_pass(raw);
        ctx.memory_mut(|memory| memory.request_focus(id));
        let edited = ctx.root_ui(|ui| {
            egui::CentralPanel::default()
                .show(ui, |ui| {
                    egui::TextEdit::singleline(&mut text).id(id).show(ui)
                })
                .inner
        });
        assert_eq!(text, "a אב c");
        assert_eq!(edited.galley.rows[0].text(), text);
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        let active: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                epaint::Shape::LineSegment { points, stroke }
                    if stroke.color == Color32::RED && stroke.width == 4.0 =>
                {
                    Some(points)
                }
                _ => None,
            })
            .collect();
        assert_eq!(active.len(), 2);
        assert!(active.iter().all(|points| points[0].x < points[1].x));
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Ime(egui::ImeEvent::Commit(
            "مرحبا abc".to_owned(),
        )));
        ctx.begin_pass(raw);
        ctx.root_ui(|ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::TextEdit::singleline(&mut text).id(id).show(ui)
            })
        });
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert_eq!(text, "مرحبا abc");
    }

    #[test]
    fn controls_numbers_marks_and_paragraphs_keep_complete_cluster_maps() {
        for text in [
            "abc אבג 12",
            "مرحبا (42) abc",
            "a\u{2067}אב 12\u{2069} c",
            "a\u{202e}abc\u{202c} z",
            "באַ הַיי e\u{301}",
            "א\n\nabc\nبِسْمِ\n",
            "א👨‍👩‍👧‍👦ב",
        ] {
            let galley = layout(text, 85.0);
            let reconstructed = galley
                .rows
                .iter()
                .map(|row| {
                    format!(
                        "{}{}",
                        row.text(),
                        if row.ends_with_newline { "\n" } else { "" }
                    )
                })
                .collect::<String>();
            assert_eq!(reconstructed, text);
            for row in &galley.rows {
                let Some(bidi) = row.bidi.as_ref() else {
                    let source = row.text();
                    let analysis = epaint::text::bidi::BidiText::new(
                        &source,
                        epaint::text::bidi::BidiDirection::Auto,
                    );
                    assert!(
                        !analysis
                            .logical_runs(0)
                            .unwrap()
                            .iter()
                            .any(|run| run.is_rtl()),
                        "{text:?}"
                    );
                    continue;
                };
                assert_eq!(bidi.map.chars().end.0, row.glyphs.len(), "{text:?}");
                assert_eq!(
                    bidi.map.visual_to_logical().len(),
                    row.glyphs.len(),
                    "{text:?}"
                );
                assert!(
                    bidi.cluster_bounds
                        .windows(2)
                        .all(|pair| pair[0][1] <= pair[1][0])
                );
                assert!(
                    row.visuals
                        .mesh
                        .vertices
                        .iter()
                        .all(|vertex| vertex.pos.x.is_finite() && vertex.pos.y.is_finite())
                );
            }
        }
    }

    #[test]
    fn arrows_cross_cached_rtl_and_ltr_paragraphs_at_visual_edges() {
        let galley = layout("אבג\nabc\nדהו", f32::INFINITY);
        assert_eq!(galley.rows.len(), 3);
        let mut cursor =
            galley.cursor_from_pos(epaint::vec2(-10.0, galley.rows[0].rect().center().y));
        for expected in [2, 1, 0, 4, 5, 6, 7, 11, 10, 9, 8] {
            cursor = galley.cursor_right_one_character(&cursor);
            assert_eq!(cursor.index, CharIndex(expected));
        }
        for expected in [9, 10, 11, 7, 6, 5, 4, 0, 1, 2, 3] {
            cursor = galley.cursor_left_one_character(&cursor);
            assert_eq!(cursor.index, CharIndex(expected));
        }
    }

    #[test]
    fn physical_rows_may_contain_multiple_uax_paragraphs() {
        use epaint::text::LayoutJob;
        for text in ["אב\u{2029}גד abc", "אב\nגד abc", "אב\r\nגד abc"] {
            let mut fonts = Fonts::new(TextOptions::default(), definitions());
            let mut job = LayoutJob::simple(
                text.to_owned(),
                FontId::proportional(24.0),
                Color32::WHITE,
                f32::INFINITY,
            );
            job.break_on_newline = false;
            let galley = fonts.with_pixels_per_point(1.0).layout_job(job);
            assert_eq!(galley.rows.len(), 1);
            let row = &galley.rows[0];
            assert_eq!(row.text(), text);
            let bidi = row
                .bidi
                .as_ref()
                .expect("row spanning paragraphs must retain a bidi map");
            assert_eq!(bidi.map.visual_to_logical().len(), text.chars().count());
            assert!(row.glyphs[0].pos.x > row.glyphs[1].pos.x);
            let second_hebrew = text.chars().position(|chr| chr == 'ג').unwrap();
            assert!(row.glyphs[second_hebrew].pos.x > row.glyphs[second_hebrew + 1].pos.x);
            assert!(row.glyphs[second_hebrew].pos.x > row.glyphs[0].pos.x);
        }
        let galley = layout("אב\u{2029}גד abc", f32::INFINITY);
        assert!(galley.rows[0].bidi.is_some());
    }

    #[test]
    fn overflow_never_splits_clusters_or_leaves_unowned_mesh_glyphs() {
        use epaint::text::LayoutJob;
        for text in [
            "لالالالالالالالالالالا",
            "بِسْمِ بِسْمِ بِسْمِ بِسْمِ",
            "א\u{0344} א\u{0344} א\u{0344} abc",
            "אe\u{301} e\u{301} e\u{301} abc",
        ] {
            let full = layout(text, f32::INFINITY);
            let full_map = &full.rows[0].bidi.as_ref().unwrap().map;
            if text.contains('\u{0344}') {
                let ordinary = full.rows[0]
                    .glyphs
                    .iter()
                    .filter(|glyph| !glyph.uv_rect.is_nothing())
                    .count()
                    * 4;
                assert!(
                    full.rows[0].visuals.glyph_vertex_range.len() > ordinary,
                    "fixture must exercise extra shaped glyphs"
                );
            }
            for width in [1.0, 8.0, 24.0, 40.0, 70.0, 100.0] {
                for overflow in [Some('…'), Some('!'), Some('↪'), None] {
                    for halign in [egui::Align::LEFT, egui::Align::Center, egui::Align::RIGHT] {
                        let mut fonts = Fonts::new(TextOptions::default(), definitions());
                        let mut job = LayoutJob::simple(
                            text.to_owned(),
                            FontId::proportional(24.0),
                            Color32::WHITE,
                            width,
                        );
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        job.wrap.overflow_character = overflow;
                        job.halign = halign;
                        job.justify = true;
                        let galley = fonts.with_pixels_per_point(1.0).layout_job(job);
                        assert!(galley.elided, "{text:?}, {width}, {overflow:?}");
                        assert_eq!(galley.rows.len(), 1);
                        let row = &galley.rows[0];
                        let retained = row.glyphs.len() - usize::from(overflow.is_some());
                        assert!(
                            retained == 0
                                || full_map.visual_clusters().iter().any(|cluster| cluster
                                    .chars
                                    .end
                                    .0
                                    == retained),
                            "retained partial cluster: {text:?}, {width}, {overflow:?}"
                        );
                        if let Some(overflow) = overflow {
                            assert_eq!(row.glyphs.last().unwrap().chr, overflow);
                        }
                        let ranges =
                            row.selection_vertex_ranges(CharIndex(0)..CharIndex(row.glyphs.len()));
                        let selected_count: usize = ranges.iter().map(|range| range.len()).sum();
                        assert_eq!(
                            selected_count,
                            row.visuals.glyph_vertex_range.len(),
                            "orphaned glyph: {text:?}, {width}, {overflow:?}"
                        );
                        let bidi = row.bidi.as_ref().expect("truncated RTL row needs a map");
                        assert_eq!(bidi.map.visual_to_logical().len(), row.glyphs.len());
                        for cluster in bidi.map.visual_clusters() {
                            assert!(cluster.chars.end.0 <= row.glyphs.len());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn ltr_glyph_geometry_matches_unmodified_epaint_at_two_scales() {
        assert_eq!(
            super::geometry::geometry_snapshot(),
            include_str!("ltr-upstream-geometry.txt")
        );
    }

    #[test]
    fn selection_coverage_matches_cluster_oracle_for_every_small_range() {
        for text in ["abc אבג 12", "لا abc", "אe\u{301}ב"] {
            let galley = layout(text, f32::INFINITY);
            let row = &galley.rows[0];
            let map = &row.bidi.as_ref().unwrap().map;
            for start in 0..=row.glyphs.len() {
                for end in start..=row.glyphs.len() {
                    let selection = CharIndex(start)..CharIndex(end);
                    let actual = row.selection_vertex_ranges(selection.clone());
                    let expected: Vec<_> = row
                        .glyphs
                        .iter()
                        .enumerate()
                        .filter(|(index, glyph)| {
                            !glyph.uv_rect.is_nothing()
                                && start < end
                                && map.visual_clusters().iter().any(|cluster| {
                                    cluster.chars.contains(&CharIndex(*index))
                                        && cluster.chars.start < selection.end
                                        && selection.start < cluster.chars.end
                                })
                        })
                        .map(|(_, glyph)| {
                            glyph.first_vertex as usize..glyph.first_vertex as usize + 4
                        })
                        .collect();
                    assert_eq!(actual, expected, "{text:?}: {selection:?}");
                }
            }
        }
    }

    #[test]
    fn ltr_zero_width_selection_collapse_keeps_logical_endpoints() {
        use egui::{Key, Modifiers, os::OperatingSystem, text::CCursorRange};
        for (text, start, end) in [("\u{200b}\u{200b}", 0, 2), ("🇮🇹", 1, 2)] {
            let galley = layout(text, f32::INFINITY);
            assert!(galley.rows[0].bidi.is_none());
            let mut range = CCursorRange::two(CCursor::new(start), CCursor::new(end));
            range.on_key_press(
                OperatingSystem::Nix,
                &galley,
                &Modifiers::NONE,
                Key::ArrowLeft,
            );
            assert_eq!(range.primary.index, CharIndex(start));
            let mut range = CCursorRange::two(CCursor::new(start), CCursor::new(end));
            range.on_key_press(
                OperatingSystem::Nix,
                &galley,
                &Modifiers::NONE,
                Key::ArrowRight,
            );
            assert_eq!(range.primary.index, CharIndex(end));
        }
    }
}
