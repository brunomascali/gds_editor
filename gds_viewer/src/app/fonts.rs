use std::sync::Arc;

/// Name of the embedded bold font, used both as font-data key and family name.
const BOLD_FONT: &str = "DejaVuSans-Bold";

pub(super) fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(BOLD_FONT.into())
}

/// Adds a real bold font as the `bold_family()` font family (egui's default
/// fonts have no bold face). Call once at startup.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        BOLD_FONT.into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/fonts/DejaVuSans-Bold.ttf"
        ))),
    );
    // Glyphs DejaVu lacks (emoji, egui icons) fall back to the regular fonts.
    let mut family = vec![BOLD_FONT.to_string()];
    family.extend(fonts.families[&egui::FontFamily::Proportional].iter().cloned());
    fonts.families.insert(bold_family(), family);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use egui::Color32;

    use super::*;

    #[test]
    fn bold_font_family_is_installed() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut widths = (0.0, 0.0);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            // An unregistered family would panic here.
            let width = |family| {
                ui.painter()
                    .layout_no_wrap("inv.gds".into(), egui::FontId::new(14.5, family), Color32::WHITE)
                    .size()
                    .x
            };
            widths = (width(egui::FontFamily::Proportional), width(bold_family()));
        });
        output.textures_delta.clear(); // no renderer here to upload the font atlas to
        assert!(widths.1 > widths.0, "bold text is wider: {widths:?}");
    }
}
