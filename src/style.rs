//! Aspecto: paleta, fuentes, iconos, estilo de egui e icono de la ventana.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Paleta y tipografías de la interfaz
// ---------------------------------------------------------------------------
pub(crate) const BG: Color32 = Color32::from_rgb(9, 11, 18);
pub(crate) const TAB_BAR: Color32 = Color32::from_rgb(10, 12, 19);
pub(crate) const PANEL_BG: Color32 = Color32::from_rgb(16, 19, 29);
pub(crate) const SURFACE: Color32 = Color32::from_rgb(24, 28, 42);
pub(crate) const SURFACE_HOVER: Color32 = Color32::from_rgb(34, 40, 60);
pub(crate) const BORDER: Color32 = Color32::from_rgb(38, 43, 62);
pub(crate) const ADDRESS_BG: Color32 = Color32::from_rgb(11, 13, 21);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(255, 96, 128);
pub(crate) const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 122, 150);
pub(crate) const ACCENT_PRESSED: Color32 = Color32::from_rgb(230, 76, 106);
pub(crate) const ACCENT_SOFT: Color32 = Color32::from_rgb(255, 158, 182);
pub(crate) const TEXT: Color32 = Color32::from_rgb(236, 239, 247);
pub(crate) const MUTED: Color32 = Color32::from_rgb(140, 146, 170);
pub(crate) const GREEN: Color32 = Color32::from_rgb(116, 228, 168);
pub(crate) const SHIELD_ON_BG: Color32 = Color32::from_rgb(18, 44, 34);
pub(crate) const SHIELD_ON_BG_HOVER: Color32 = Color32::from_rgb(24, 60, 46);
pub(crate) const SHIELD_ON_FG: Color32 = Color32::from_rgb(152, 238, 190);
pub(crate) const SHIELD_ON_BORDER: Color32 = Color32::from_rgb(40, 104, 74);
pub(crate) const SHIELD_ON_BORDER_HOVER: Color32 = Color32::from_rgb(58, 132, 98);
pub(crate) const GREEN_DIM: Color32 = Color32::from_rgb(92, 190, 138);

pub(crate) static ICON_FONT_OK: AtomicBool = AtomicBool::new(false);

// Glifos de Segoe MDL2 Assets (iconos nativos de Windows 10/11)
pub(crate) const ICON_BACK: &str = "\u{E72B}";
pub(crate) const ICON_FORWARD: &str = "\u{E72A}";
pub(crate) const ICON_REFRESH: &str = "\u{E72C}";
pub(crate) const ICON_HOME: &str = "\u{E80F}";
pub(crate) const ICON_LOCK: &str = "\u{E72E}";
pub(crate) const ICON_SETTINGS: &str = "\u{E713}";
pub(crate) const ICON_BOOKMARKS: &str = "\u{E8A4}";
pub(crate) const ICON_HISTORY: &str = "\u{E81C}";
pub(crate) const ICON_DOWNLOAD: &str = "\u{E896}";
pub(crate) const FALLBACK_BOOKMARKS: &str = "M";
pub(crate) const FALLBACK_HISTORY: &str = "H";
pub(crate) const FALLBACK_DOWNLOAD: &str = "↓";
pub(crate) const FALLBACK_BACK: &str = "‹";
pub(crate) const FALLBACK_FORWARD: &str = "›";
pub(crate) const FALLBACK_REFRESH: &str = "↻";
pub(crate) const FALLBACK_HOME: &str = "⌂";
pub(crate) const FALLBACK_LOCK: &str = "•";
pub(crate) const FALLBACK_SETTINGS: &str = "⚙";

pub(crate) fn font_family(name: &'static str) -> FontFamily {
    FontFamily::Name(name.into())
}

pub(crate) fn semibold_font(size: f32) -> FontId {
    FontId::new(size, font_family("semibold"))
}

pub(crate) fn bold_font(size: f32) -> FontId {
    FontId::new(size, font_family("bold"))
}

pub(crate) fn icon_font(size: f32) -> FontId {
    FontId::new(size, font_family("icons"))
}

pub(crate) fn icon_font_or(size: f32) -> FontId {
    if ICON_FONT_OK.load(Ordering::Relaxed) {
        icon_font(size)
    } else {
        FontId::proportional(size)
    }
}

pub(crate) fn icon_or(icon: &'static str, fallback: &'static str) -> &'static str {
    if ICON_FONT_OK.load(Ordering::Relaxed) {
        icon
    } else {
        fallback
    }
}

pub(crate) fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let win_fonts = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    let read = |name: &str| fs::read(win_fonts.join(name)).ok();

    // Texto principal: Segoe UI (si existe); si no, se mantiene la fuente por defecto.
    if let Some(bytes) = read("segoeui.ttf") {
        fonts
            .font_data
            .insert("chrust_sans".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "chrust_sans".to_owned());
    }
    // Monoespaciada: Consolas.
    if let Some(bytes) = read("consola.ttf") {
        fonts
            .font_data
            .insert("chrust_mono".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "chrust_mono".to_owned());
    }

    let proportional_chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Seminegrita (Segoe UI Semibold) para títulos, pestaña y contadores.
    let mut semibold_chain = Vec::new();
    if let Some(bytes) = read("seguisb.ttf").or_else(|| read("segoeuib.ttf")) {
        fonts
            .font_data
            .insert("chrust_semibold".to_owned(), FontData::from_owned(bytes));
        semibold_chain.push("chrust_semibold".to_owned());
    }
    semibold_chain.extend(proportional_chain.iter().cloned());
    fonts
        .families
        .insert(font_family("semibold"), semibold_chain.clone());

    // Negrita (Segoe UI Bold) para la marca y los títulos grandes.
    let mut bold_chain = Vec::new();
    if let Some(bytes) = read("segoeuib.ttf") {
        fonts
            .font_data
            .insert("chrust_bold".to_owned(), FontData::from_owned(bytes));
        bold_chain.push("chrust_bold".to_owned());
    } else {
        bold_chain.extend(semibold_chain.iter().cloned());
    }
    bold_chain.extend(proportional_chain.iter().cloned());
    fonts.families.insert(font_family("bold"), bold_chain);

    // Iconos: Segoe MDL2 Assets (Windows 10/11).
    let mut icon_chain = Vec::new();
    if let Some(bytes) = read("segmdl2.ttf").or_else(|| read("SegoeIcons.ttf")) {
        fonts
            .font_data
            .insert("chrust_icons".to_owned(), FontData::from_owned(bytes));
        icon_chain.push("chrust_icons".to_owned());
        ICON_FONT_OK.store(true, Ordering::Relaxed);
    }
    if icon_chain.is_empty() {
        icon_chain = proportional_chain;
        ICON_FONT_OK.store(false, Ordering::Relaxed);
    }
    fonts.families.insert(font_family("icons"), icon_chain);

    ctx.set_fonts(fonts);
}

pub(crate) fn configure_style(ctx: &egui::Context) {
    configure_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = ADDRESS_BG;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT_SOFT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 96, 128, 110);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.bg_fill = SURFACE_HOVER;
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.interaction.selectable_labels = false;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.5));
    ctx.set_style(style);
}

/// Icono de la aplicación (escudo blanco con marca oscura sobre degradado rosa).
pub(crate) fn app_icon() -> egui::IconData {
    fn inside_polygon(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
    fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let len2 = (vx * vx + vy * vy).max(1e-6);
        let t = ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0);
        let dx = px - (ax + vx * t);
        let dy = py - (ay + vy * t);
        (dx * dx + dy * dy).sqrt()
    }

    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let shield: [(f32, f32); 7] = [
        (18.0, 14.0),
        (46.0, 14.0),
        (46.0, 31.0),
        (42.0, 40.0),
        (32.0, 50.0),
        (22.0, 40.0),
        (18.0, 31.0),
    ];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            // Cuadrado redondeado (SDF) de 64x64 con radio 15.
            let half = 32.0f32;
            let r = 15.0f32;
            let qx = (fx - half).abs() - (half - r);
            let qy = (fy - half).abs() - (half - r);
            let outside =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
            let alpha = ((1.0 - outside).clamp(0.0, 1.0) * 255.0) as u8;
            if alpha == 0 {
                continue;
            }

            // Degradado rosa -> melocotón.
            let t = ((fx / 64.0) * 0.62 + (fy / 64.0) * 0.38).clamp(0.0, 1.0);
            let (c1, c2) = ((255.0f32, 96.0f32, 128.0f32), (255.0, 170.0, 120.0));
            let mut rr = c1.0 + (c2.0 - c1.0) * t;
            let mut gg = c1.1 + (c2.1 - c1.1) * t;
            let mut bb = c1.2 + (c2.2 - c1.2) * t;

            if inside_polygon(fx, fy, &shield) {
                rr = 255.0;
                gg = 255.0;
                bb = 255.0;
                let d1 = dist_to_segment(fx, fy, 26.0, 31.5, 30.5, 36.0);
                let d2 = dist_to_segment(fx, fy, 30.5, 36.0, 38.5, 26.5);
                if d1.min(d2) < 2.3 {
                    rr = 34.0;
                    gg = 22.0;
                    bb = 38.0;
                }
            }

            let i = (y * size + x) * 4;
            rgba[i] = rr.round() as u8;
            rgba[i + 1] = gg.round() as u8;
            rgba[i + 2] = bb.round() as u8;
            rgba[i + 3] = alpha;
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
