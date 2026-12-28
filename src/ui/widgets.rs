//! Botones, escudo, spinner y demás piezas reutilizables.

use super::Actions;
use crate::app::ChrustApp;
use crate::style::*;
use crate::START_URL;
use eframe::egui::{self, Align2, Color32, CursorIcon, Rounding, Sense, Stroke};
use std::f32::consts::TAU;

/// Botón circular de navegación con icono vectorial (fuente de iconos MDL2).
pub(crate) fn nav_button(
    ui: &mut egui::Ui,
    icon: &'static str,
    fallback: &'static str,
    tooltip: &str,
    enabled: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(34.0, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();

    if pressed {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), pal().hover);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), pal().field);
    }

    let color = if !enabled {
        pal().muted.gamma_multiply(0.4)
    } else if hovered {
        pal().text
    } else {
        pal().text
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon_or(icon, fallback),
        icon_font_or(17.0),
        color,
    );

    if !enabled {
        return false;
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

/// Estrella de marcador, dentro de la barra de direcciones.
pub(crate) fn star_button(ui: &mut egui::Ui, marked: bool, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
    if !enabled {
        return false;
    }
    let color = if marked {
        pal().accent
    } else if response.hovered() {
        Color32::WHITE
    } else {
        pal().muted
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        if marked { "★" } else { "☆" },
        egui::FontId::proportional(17.0),
        color,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if marked {
            "Quitar marcador (Ctrl+D)"
        } else {
            "Añadir marcador (Ctrl+D)"
        })
        .clicked()
}

/// El escudo junto a la dirección, con lo bloqueado hasta ahora.
pub(crate) fn shield_button(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let excepted = app.site_excepted();
    let enabled = app.shield_enabled && !excepted;
    let count = match app.blocked_count {
        0 => String::new(),
        n if n > 999 => "999+".to_string(),
        n => n.to_string(),
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 34.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), pal().field);
    }
    let color = if enabled { pal().accent } else { pal().muted };
    paint_shield(
        ui.painter(),
        egui::pos2(rect.left() + 13.0, rect.center().y),
        15.0,
        color,
        enabled,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        if enabled { count } else { "off".to_string() },
        semibold_font(11.0),
        color,
    );
    let action = match (app.shield_enabled, app.current_site(), excepted) {
        (false, ..) => "activar la protección",
        (true, Some(_), false) => "desactivarlo en este sitio",
        (true, Some(_), true) => "volver a activarlo en este sitio",
        (true, None, _) => "desactivar la protección en todos los sitios",
    };
    let hover = format!(
        "{} bloqueados · {} cookies rechazadas\nClic para {action}.",
        app.blocked_count, app.cookies_rejected
    );
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hover)
        .clicked()
    {
        actions.toggle_shield = true;
    }
}

/// Escudo vectorial (con marca de verificación si `check` es true).
pub(crate) fn paint_shield(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    check: bool,
) {
    let s = size * 0.5;
    let points = vec![
        egui::pos2(center.x - s * 0.86, center.y - s * 0.92),
        egui::pos2(center.x + s * 0.86, center.y - s * 0.92),
        egui::pos2(center.x + s * 0.86, center.y - s * 0.08),
        egui::pos2(center.x + s * 0.70, center.y + s * 0.48),
        egui::pos2(center.x + s * 0.30, center.y + s * 0.86),
        egui::pos2(center.x, center.y + s * 1.04),
        egui::pos2(center.x - s * 0.30, center.y + s * 0.86),
        egui::pos2(center.x - s * 0.70, center.y + s * 0.48),
        egui::pos2(center.x - s * 0.86, center.y - s * 0.08),
    ];
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));

    if check {
        let stroke = Stroke::new((size * 0.15).max(1.4), pal().top);
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.42, center.y + s * 0.02),
                egui::pos2(center.x - s * 0.08, center.y + s * 0.36),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.08, center.y + s * 0.36),
                egui::pos2(center.x + s * 0.50, center.y - s * 0.30),
            ],
            stroke,
        );
    } else {
        // Escudo desactivado: una diagonal lo tacha.
        let slash = Stroke::new((size * 0.14).max(1.3), pal().top);
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.62, center.y + s * 0.62),
                egui::pos2(center.x + s * 0.62, center.y - s * 0.62),
            ],
            slash,
        );
    }
}

pub(crate) fn paint_spinner(
    ui: &egui::Ui,
    center: egui::Pos2,
    radius: f32,
    color: Color32,
    time: f64,
) {
    let start = (time * 4.2) as f32 % TAU;
    let sweep = 2.3f32;
    let pts: Vec<egui::Pos2> = (0..=18)
        .map(|i| {
            let a = start + sweep * (i as f32 / 18.0);
            egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(1.9_f32, color)));
}

pub(crate) fn favicon_tile(url: &str) -> (String, Color32) {
    // Tonos apagados: que acompañen en claro y en oscuro.
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(166, 104, 84),
        Color32::from_rgb(112, 124, 150),
        Color32::from_rgb(104, 138, 122),
        Color32::from_rgb(150, 120, 80),
        Color32::from_rgb(134, 108, 140),
        Color32::from_rgb(120, 116, 108),
    ];
    let host = if url == START_URL || url.starts_with("chrust://") {
        "chrust".to_string()
    } else {
        url.split("://")
            .nth(1)
            .unwrap_or("")
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_string()
    };
    if host == "chrust" {
        return ("c".to_string(), pal().accent);
    }
    let letter = host
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .unwrap_or('W')
        .to_ascii_uppercase()
        .to_string();
    let mut hash: u32 = 0;
    for b in host.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as u32);
    }
    (letter, COLORS[(hash as usize) % COLORS.len()])
}

pub(crate) fn truncate_title(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
