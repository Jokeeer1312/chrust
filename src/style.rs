//! Aspecto: paleta, fuentes, iconos, estilo de egui e icono de la ventana.

use crate::settings::UiFont;
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Paleta y tipografías de la interfaz
// ---------------------------------------------------------------------------
/// Colores de la interfaz. Claro y oscuro salen de los dos logos.
pub(crate) struct Palette {
    /// Fondo de las páginas propias.
    pub(crate) bg: Color32,
    /// Fila de pestañas.
    pub(crate) bar: Color32,
    /// Barra de herramientas y pestaña activa.
    pub(crate) top: Color32,
    /// Campos y botones al pasar por encima.
    pub(crate) field: Color32,
    /// Tarjetas de las páginas propias.
    pub(crate) card: Color32,
    pub(crate) hover: Color32,
    pub(crate) border: Color32,
    pub(crate) text: Color32,
    pub(crate) muted: Color32,
    pub(crate) accent: Color32,
}

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(251, 250, 247),
    bar: Color32::from_rgb(238, 235, 228),
    top: Color32::from_rgb(251, 250, 247),
    field: Color32::from_rgb(241, 238, 231),
    card: Color32::from_rgb(255, 255, 255),
    hover: Color32::from_rgb(230, 226, 217),
    border: Color32::from_rgb(227, 223, 214),
    text: Color32::from_rgb(34, 32, 29),
    muted: Color32::from_rgb(122, 117, 108),
    accent: Color32::from_rgb(196, 82, 45),
};

const DARK: Palette = Palette {
    bg: Color32::from_rgb(28, 27, 25),
    bar: Color32::from_rgb(21, 20, 19),
    top: Color32::from_rgb(33, 32, 29),
    field: Color32::from_rgb(44, 42, 38),
    card: Color32::from_rgb(36, 35, 32),
    hover: Color32::from_rgb(55, 52, 47),
    border: Color32::from_rgb(55, 52, 47),
    text: Color32::from_rgb(244, 241, 234),
    muted: Color32::from_rgb(154, 148, 138),
    accent: Color32::from_rgb(224, 116, 76),
};

static DARK_MODE: AtomicBool = AtomicBool::new(true);

pub(crate) fn pal() -> &'static Palette {
    if is_dark() {
        &DARK
    } else {
        &LIGHT
    }
}

pub(crate) fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

/// Toma el tema que egui está usando (el elegido o el de Windows). Devuelve
/// `true` si ha cambiado.
pub(crate) fn follow_theme(ctx: &egui::Context) -> bool {
    let dark = ctx.theme() == egui::Theme::Dark;
    DARK_MODE.swap(dark, Ordering::Relaxed) != dark
}

pub(crate) static ICON_FONT_OK: AtomicBool = AtomicBool::new(false);

// Glifos de Segoe MDL2 Assets (iconos nativos de Windows 10/11)
pub(crate) const ICON_BACK: &str = "\u{E72B}";
pub(crate) const ICON_FORWARD: &str = "\u{E72A}";
pub(crate) const ICON_REFRESH: &str = "\u{E72C}";
pub(crate) const ICON_LOCK: &str = "\u{E72E}";
pub(crate) const ICON_DOWNLOAD: &str = "\u{E896}";
pub(crate) const FALLBACK_DOWNLOAD: &str = "↓";
pub(crate) const ICON_MORE: &str = "\u{E712}";
pub(crate) const ICON_STOP: &str = "\u{E711}";
pub(crate) const ICON_ADD: &str = "\u{E710}";
pub(crate) const ICON_CHECK: &str = "\u{E73E}";
pub(crate) const ICON_SEARCH: &str = "\u{E721}";
pub(crate) const ICON_GLOBE: &str = "\u{E774}";
pub(crate) const ICON_WARNING: &str = "\u{E7BA}";
pub(crate) const ICON_INFO: &str = "\u{E946}";
pub(crate) const ICON_HOME: &str = "\u{E80F}";
pub(crate) const ICON_HISTORY: &str = "\u{E81C}";
pub(crate) const ICON_BOOKMARKS: &str = "\u{E728}";
pub(crate) const ICON_SETTINGS: &str = "\u{E713}";
pub(crate) const ICON_STAR: &str = "\u{E734}";
pub(crate) const ICON_STAR_FULL: &str = "\u{E735}";
pub(crate) const ICON_DELETE: &str = "\u{E74D}";
pub(crate) const ICON_EDIT: &str = "\u{E70F}";
pub(crate) const ICON_FOLDER: &str = "\u{F12B}";
pub(crate) const ICON_FILE: &str = "\u{E8A5}";
pub(crate) const ICON_COLOR: &str = "\u{E790}";
pub(crate) const ICON_KEY: &str = "\u{E8D7}";
pub(crate) const ICON_UNDO: &str = "\u{E7A7}";
pub(crate) const ICON_COPY: &str = "\u{E8C8}";
pub(crate) const ICON_NEW_TAB: &str = "\u{E8A7}";
pub(crate) const ICON_BAR: &str = "\u{E8A4}";
/// Lo que se ve en lugar de un icono si faltan las fuentes de Windows.
pub(crate) const FALLBACK_ICON: &str = "•";
pub(crate) const FALLBACK_MORE: &str = "…";
pub(crate) const FALLBACK_BACK: &str = "‹";
pub(crate) const FALLBACK_FORWARD: &str = "›";
pub(crate) const FALLBACK_REFRESH: &str = "↻";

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

pub(crate) fn configure_fonts(ctx: &egui::Context, ui_font: UiFont) {
    let mut fonts = FontDefinitions::default();
    let win_fonts = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    let read = |name: &str| fs::read(win_fonts.join(name)).ok();
    let (regular_file, semibold_file, bold_file) = ui_font.files();

    // Fuente principal: la elegida; si no está instalada, se usa Segoe UI.
    if let Some(bytes) = read(regular_file).or_else(|| read("segoeui.ttf")) {
        fonts
            .font_data
            .insert("chrust_ui".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "chrust_ui".to_owned());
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

    // La variante más gruesa de la fuente elegida para títulos y contadores.
    let mut semibold_chain = Vec::new();
    if let Some(bytes) = read(semibold_file)
        .or_else(|| read(bold_file))
        .or_else(|| read("seguisb.ttf"))
        .or_else(|| read("segoeuib.ttf"))
    {
        fonts
            .font_data
            .insert("chrust_semibold".to_owned(), FontData::from_owned(bytes));
        semibold_chain.push("chrust_semibold".to_owned());
    }
    semibold_chain.extend(proportional_chain.iter().cloned());
    fonts
        .families
        .insert(font_family("semibold"), semibold_chain.clone());

    // Negrita para la marca y los títulos grandes.
    let mut bold_chain = Vec::new();
    if let Some(bytes) = read(bold_file).or_else(|| read("segoeuib.ttf")) {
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

fn visuals(palette: &Palette, mut visuals: egui::Visuals) -> egui::Visuals {
    let text = Stroke::new(1.0_f32, palette.text);
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.bg;
    visuals.extreme_bg_color = palette.field;
    visuals.override_text_color = Some(palette.text);
    visuals.hyperlink_color = palette.accent;
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.noninteractive.bg_fill = palette.field;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.noninteractive.fg_stroke = text;
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.open,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.bg_fill = palette.hover;
        widget.weak_bg_fill = palette.field;
        widget.fg_stroke = text;
    }
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.active.weak_bg_fill = palette.hover;
    visuals
}

pub(crate) fn configure_style(ctx: &egui::Context, ui_font: UiFont) {
    configure_fonts(ctx, ui_font);
    ctx.set_visuals_of(egui::Theme::Dark, visuals(&DARK, egui::Visuals::dark()));
    ctx.set_visuals_of(egui::Theme::Light, visuals(&LIGHT, egui::Visuals::light()));
    ctx.all_styles_mut(|style| {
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
    });
}

/// El monograma, en la versión del tema.
pub(crate) fn app_icon() -> egui::IconData {
    let png: &[u8] = if is_dark() {
        include_bytes!("../assets/oscuro-256.png")
    } else {
        include_bytes!("../assets/claro-256.png")
    };
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}
