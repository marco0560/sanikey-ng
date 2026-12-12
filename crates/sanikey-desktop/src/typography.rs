//! Carattere grassetto incorporato per distinguere nomi e termini definiti.

use eframe::egui;
use std::sync::Arc;

const BOLD_FONT: &str = "sanikey-dejavu-sans-bold";
const BOLD_FAMILY: &str = "sanikey-bold";

/// Restituisce la licenza del font incorporato anche nel binario autonomo.
pub(crate) fn license() -> &'static str {
    include_str!("../assets/DejaVuSans-LICENSE.txt")
}

/// Registra una famiglia grassetta disponibile anche senza font di sistema.
pub(crate) fn register_bold_font(fonts: &mut egui::FontDefinitions) {
    fonts.font_data.insert(
        BOLD_FONT.into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/DejaVuSans-Bold.ttf"
        ))),
    );
    let mut fallback = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fallback.insert(0, BOLD_FONT.into());
    fonts
        .families
        .insert(egui::FontFamily::Name(BOLD_FAMILY.into()), fallback);
}

/// Usa una faccia realmente grassetta senza cambiare la dimensione del testo.
pub(crate) fn bold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(egui::FontFamily::Name(BOLD_FAMILY.into()))
}
