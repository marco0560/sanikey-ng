//! Ruoli visivi condivisi dalla GUI desktop.

use eframe::egui::{self, Color32, RichText};

/// Classi visive dei controlli, tutte derivate da una base comune.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ControlClass {
    Button,
    Input,
    Choice,
    Indicator,
}

/// Convenzioni geometriche di base del sistema di destinazione.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DesktopPlatform {
    Windows,
    MacOs,
    Linux,
    Other,
}

/// Identifica la piattaforma corrente per applicare le convenzioni geometriche.
impl DesktopPlatform {
    fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Self::Windows,
            "macos" => Self::MacOs,
            "linux" => Self::Linux,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ControlTokens {
    minimum_height: f32,
    minimum_width: f32,
    horizontal_padding: f32,
    vertical_padding: f32,
    rounding: u8,
    stroke_width: f32,
}

/// Deriva dimensioni e spaziature dei controlli dalla classe e dal font.
impl ControlTokens {
    fn for_class(class: ControlClass, font_size: f32) -> Self {
        let inherited = Self {
            minimum_height: (font_size + 12.0).max(36.0),
            minimum_width: (font_size * 7.0).max(112.0),
            horizontal_padding: 10.0,
            vertical_padding: 6.0,
            rounding: 4,
            stroke_width: 1.0,
        };
        match class {
            ControlClass::Button => Self {
                minimum_width: (font_size * 7.5).max(132.0),
                horizontal_padding: inherited.horizontal_padding + 2.0,
                vertical_padding: inherited.vertical_padding + 1.0,
                ..inherited
            },
            ControlClass::Input => Self {
                minimum_height: inherited.minimum_height.max(font_size + 14.0),
                minimum_width: (font_size * 9.0).max(180.0),
                horizontal_padding: inherited.horizontal_padding,
                vertical_padding: inherited.vertical_padding,
                ..inherited
            },
            ControlClass::Choice => Self {
                minimum_height: inherited.minimum_height,
                minimum_width: (font_size * 8.0).max(144.0),
                horizontal_padding: inherited.horizontal_padding,
                vertical_padding: inherited.vertical_padding,
                ..inherited
            },
            ControlClass::Indicator => Self {
                minimum_height: inherited.minimum_height,
                minimum_width: 0.0,
                horizontal_padding: 0.0,
                vertical_padding: 0.0,
                rounding: 2,
                stroke_width: inherited.stroke_width,
            },
        }
    }
}

/// Restituisce la dimensione minima derivata dalla classe semantica.
pub(crate) fn minimum_size(class: ControlClass, font_size: f32) -> egui::Vec2 {
    let tokens = ControlTokens::for_class(class, font_size);
    egui::vec2(tokens.minimum_width, tokens.minimum_height)
}

/// Crea un indicatore con geometria derivata dal catalogo condiviso.
pub(crate) fn progress_bar(progress: f32, font_size: f32) -> egui::ProgressBar {
    let tokens = ControlTokens::for_class(ControlClass::Indicator, font_size);
    egui::ProgressBar::new(progress)
        .desired_height(tokens.minimum_height)
        .corner_radius(egui::CornerRadius::same(tokens.rounding))
}

/// Classi semantiche del testo; ogni classe eredita il colore di base salvo
/// quelle che rappresentano esplicitamente un avviso o un errore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextRole {
    Body,
    Explanation,
    Heading,
    NavigationGroup,
    Result,
    Warning,
    Error,
}

/// Applica un ruolo a testo già localizzato mantenendo la dimensione scelta.
pub(crate) fn text(
    value: impl Into<String>,
    role: TextRole,
    size: f32,
    foreground: Color32,
    warning: Color32,
    error: Color32,
) -> RichText {
    let base = RichText::new(value).size(size).color(foreground);
    match role {
        TextRole::Body => base,
        TextRole::Explanation => base.italics(),
        TextRole::Heading => base.size(size + 6.0).strong(),
        TextRole::NavigationGroup => base.size(size + 2.0).strong(),
        TextRole::Result => base.strong(),
        TextRole::Warning => base.color(warning),
        TextRole::Error => base.size(size + 2.0).color(error).strong(),
    }
}

/// Collega i ruoli dei controlli alla tipografia comune di egui.
pub(crate) fn configure_text_styles(style: &mut egui::Style, ui_size: f32, editor_size: f32) {
    let button = ControlTokens::for_class(ControlClass::Button, ui_size);
    let input = ControlTokens::for_class(ControlClass::Input, ui_size);
    let choice = ControlTokens::for_class(ControlClass::Choice, ui_size);
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(button.horizontal_padding, button.vertical_padding);
    style.spacing.interact_size = egui::vec2(40.0, button.minimum_height);
    style.spacing.slider_width = 160.0;
    style.spacing.combo_width = choice.minimum_width.max(180.0);
    style.spacing.text_edit_width = input.minimum_width.max(240.0);
    configure_widget_shapes(style, ui_size);
    configure_platform_geometry(style, DesktopPlatform::current());
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(ui_size));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(ui_size));
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::proportional((ui_size - 1.0).max(8.0)),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::proportional(ui_size + 6.0),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::monospace(editor_size),
    );
}

/// I controlli ereditano il raggio comune; popup e finestre possono avere
/// convenzioni proprie senza alterare i colori configurati dall'utente.
fn configure_platform_geometry(style: &mut egui::Style, platform: DesktopPlatform) {
    let container_radius = match platform {
        DesktopPlatform::Windows => 8,
        DesktopPlatform::MacOs | DesktopPlatform::Linux | DesktopPlatform::Other => 6,
    };
    style.visuals.window_corner_radius = egui::CornerRadius::same(container_radius);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(container_radius);
}

/// Uniforma geometria e gerarchia di controlli mantenendo colori e contrasto del tema.
fn configure_widget_shapes(style: &mut egui::Style, font_size: f32) {
    let classes = [
        ControlClass::Button,
        ControlClass::Input,
        ControlClass::Choice,
        ControlClass::Indicator,
    ];
    let tokens = classes.map(|class| ControlTokens::for_class(class, font_size));
    let rounding = tokens.iter().map(|token| token.rounding).max().unwrap_or(0);
    let stroke_width = tokens
        .iter()
        .map(|token| token.stroke_width)
        .fold(0.0_f32, f32::max);
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(rounding);
        widget.bg_stroke.width = stroke_width;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ControlClass, ControlTokens, DesktopPlatform, configure_platform_geometry,
        configure_text_styles,
    };
    use eframe::egui::{self, Color32};

    #[test]
    fn controls_inherit_shared_tokens_and_scale_with_font_size() {
        let compact = ControlTokens::for_class(ControlClass::Button, 14.0);
        let large = ControlTokens::for_class(ControlClass::Button, 30.0);
        let input = ControlTokens::for_class(ControlClass::Input, 14.0);
        let indicator = ControlTokens::for_class(ControlClass::Indicator, 14.0);
        assert!(large.minimum_height > compact.minimum_height);
        assert_eq!(compact.rounding, input.rounding);
        assert!(
            ControlTokens::for_class(ControlClass::Input, 14.0).minimum_width
                > ControlTokens::for_class(ControlClass::Choice, 14.0).minimum_width
        );
        assert!(compact.horizontal_padding > input.horizontal_padding);
        assert_eq!(indicator.rounding, 2);
    }

    #[test]
    fn shared_control_geometry_preserves_user_visual_colors() {
        let mut style = egui::Style::default();
        style.visuals.override_text_color = Some(Color32::from_rgb(0, 51, 204));
        style.visuals.panel_fill = Color32::from_rgb(255, 248, 214);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(239, 220, 150);
        let original = style.visuals.clone();
        configure_text_styles(&mut style, 22.0, 20.0);
        assert_eq!(
            style.visuals.override_text_color,
            original.override_text_color
        );
        assert_eq!(style.visuals.panel_fill, original.panel_fill);
        assert_eq!(
            style.visuals.widgets.inactive.bg_fill,
            original.widgets.inactive.bg_fill
        );
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            egui::CornerRadius::same(4)
        );
        assert_eq!(style.spacing.interact_size.y, 36.0);
    }

    #[test]
    fn default_input_and_choice_widths_follow_large_font_sizes() {
        let mut style = egui::Style::default();
        configure_text_styles(&mut style, 40.0, 20.0);
        assert_eq!(style.spacing.combo_width, 320.0);
        assert_eq!(style.spacing.text_edit_width, 360.0);
    }

    #[test]
    fn progress_indicator_uses_its_catalog_geometry() {
        let context = egui::Context::default();
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.add(super::progress_bar(0.5, 40.0));
        });
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::epaint::Shape::Rect(rect)
                if rect.rect.height() == 52.0 && rect.corner_radius == egui::CornerRadius::same(2)
        )));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn platform_geometry_preserves_palette_and_uses_windows_container_radius() {
        for (platform, radius) in [
            (DesktopPlatform::Windows, 8),
            (DesktopPlatform::MacOs, 6),
            (DesktopPlatform::Linux, 6),
            (DesktopPlatform::Other, 6),
        ] {
            let mut style = egui::Style::default();
            style.visuals.panel_fill = Color32::from_rgb(255, 248, 214);
            configure_text_styles(&mut style, 18.0, 18.0);
            configure_platform_geometry(&mut style, platform);
            assert_eq!(
                style.visuals.window_corner_radius,
                egui::CornerRadius::same(radius)
            );
            assert_eq!(
                style.visuals.menu_corner_radius,
                egui::CornerRadius::same(radius)
            );
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                egui::CornerRadius::same(4)
            );
            assert_eq!(style.visuals.panel_fill, Color32::from_rgb(255, 248, 214));
        }
    }

    #[test]
    fn standard_widget_text_inherits_catalog_typography_and_foreground() {
        let context = egui::Context::default();
        context.set_theme(egui::Theme::Light);
        let foreground = Color32::from_rgb(0, 51, 153);
        context.style_mut_of(egui::Theme::Light, |style| {
            style.visuals.override_text_color = Some(foreground);
            configure_text_styles(style, 22.0, 19.0);
        });
        let mut input = "input".to_owned();
        let mut selected = false;
        let output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.label("body");
            ui.heading("heading");
            let _ = ui.button("button");
            let _ = ui.checkbox(&mut selected, "choice");
            let _ = ui.text_edit_singleline(&mut input);
            egui::ComboBox::from_id_salt("catalog-test")
                .selected_text("combo")
                .show_ui(ui, |_| {});
        });
        let rendered = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => {
                    text.galley.job.sections.first().map(|section| {
                        let color = text.override_text_color.unwrap_or_else(|| {
                            if section.format.color == Color32::PLACEHOLDER {
                                text.fallback_color
                            } else {
                                section.format.color
                            }
                        });
                        (
                            text.galley.text().to_owned(),
                            section.format.font_id.size,
                            color,
                        )
                    })
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        output.drop_without_applying_deltas();
        for (label, size) in [
            ("body", 22.0),
            ("heading", 28.0),
            ("button", 22.0),
            ("choice", 22.0),
            ("input", 22.0),
            ("combo", 22.0),
        ] {
            let (_, actual_size, actual_color) = rendered
                .iter()
                .find(|(text, _, _)| text == label)
                .unwrap_or_else(|| panic!("widget text not rendered: {label}"));
            assert_eq!(*actual_size, size, "{label}");
            assert_eq!(*actual_color, foreground, "{label}");
        }
    }

    #[test]
    fn class_sizes_keep_minimum_dimensions_and_scale_with_typography() {
        let button = super::minimum_size(ControlClass::Button, 14.0);
        let large_input = super::minimum_size(ControlClass::Input, 24.0);
        let choice = super::minimum_size(ControlClass::Choice, 14.0);
        let indicator = super::minimum_size(ControlClass::Indicator, 14.0);
        assert!(button.x >= 132.0 && button.y >= 36.0);
        assert!(large_input.x > choice.x && large_input.y > button.y);
        assert_eq!(indicator.x, 0.0);
    }
}
