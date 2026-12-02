use std::fs;
use std::path::Path;
use std::sync::Arc;

use egui::{
    Color32, ColorImage, Context, CornerRadius, FontData, FontDefinitions, FontFamily, IconData,
    Stroke, TextureHandle, TextureOptions, Visuals,
};

pub const ICON_PNG_BYTES: &[u8] = include_bytes!("../../../icon.png");

pub const ACCENT_GREEN: Color32 = Color32::from_rgb(0, 210, 130);
pub const ACCENT_GREEN_DARK: Color32 = Color32::from_rgb(0, 155, 100);
pub const TOAST_BG: Color32 = Color32::from_rgb(18, 18, 20);
pub const SURFACE_DARK: Color32 = Color32::from_rgb(20, 22, 26);
pub const SURFACE_CARD: Color32 = Color32::from_rgb(28, 31, 37);
pub const SURFACE_LOG: Color32 = Color32::from_rgb(15, 17, 21);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(48, 53, 62);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 243, 248);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(152, 162, 178);
pub const STATUS_OK_FG: Color32 = Color32::from_rgb(74, 226, 165);
pub const STATUS_OK_BG: Color32 = Color32::from_rgb(17, 46, 36);
pub const STATUS_WARN_FG: Color32 = Color32::from_rgb(250, 196, 85);
pub const STATUS_WARN_BG: Color32 = Color32::from_rgb(54, 42, 16);
pub const STATUS_ERR_FG: Color32 = Color32::from_rgb(252, 118, 118);
pub const STATUS_ERR_BG: Color32 = Color32::from_rgb(56, 22, 24);
pub const STATUS_INFO_BG: Color32 = Color32::from_rgb(28, 32, 40);

pub fn decode_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(ICON_PNG_BYTES).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

pub fn window_icon_data() -> Option<IconData> {
    let (rgba, width, height) = decode_icon_rgba()?;
    Some(IconData {
        rgba,
        width,
        height,
    })
}

pub fn load_logo_texture(ctx: &Context, disk_override: Option<&Path>) -> Option<TextureHandle> {
    let bytes = disk_override
        .and_then(|p| fs::read(p).ok())
        .unwrap_or_else(|| ICON_PNG_BYTES.to_vec());

    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("mailcopier_logo", color_image, TextureOptions::LINEAR))
}

pub fn install_windows_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }

    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    ctx.set_fonts(fonts);
}

pub fn configure_app_theme(ctx: &Context) {
    install_windows_fonts(ctx);

    let mut visuals = Visuals::dark();
    visuals.window_fill = SURFACE_DARK;
    visuals.panel_fill = SURFACE_DARK;
    visuals.extreme_bg_color = SURFACE_LOG;
    visuals.faint_bg_color = SURFACE_CARD;
    visuals.selection.bg_fill = ACCENT_GREEN_DARK;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_GREEN);
    visuals.override_text_color = Some(TEXT_PRIMARY);

    visuals.widgets.noninteractive.bg_fill = SURFACE_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 43, 52);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 43, 52);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 55, 66);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 55, 66);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_GREEN);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(28, 66, 52);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(28, 66, 52);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_GREEN);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);
}

pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .size(13.5)
            .strong()
            .color(Color32::from_rgb(10, 22, 16)),
    )
    .fill(ACCENT_GREEN)
    .stroke(Stroke::new(1.0, ACCENT_GREEN))
    .corner_radius(CornerRadius::same(8))
}

pub fn danger_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .size(13.5)
            .strong()
            .color(Color32::WHITE),
    )
    .fill(Color32::from_rgb(192, 54, 54))
    .stroke(Stroke::new(1.0, Color32::from_rgb(220, 74, 74)))
    .corner_radius(CornerRadius::same(8))
}

pub fn secondary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .size(13.5)
            .color(TEXT_PRIMARY),
    )
    .fill(Color32::from_rgb(38, 43, 52))
    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
    .corner_radius(CornerRadius::same(8))
}
