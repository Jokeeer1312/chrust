//! Botones, escudo, spinner y demás piezas reutilizables.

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
            .rect_filled(rect, Rounding::same(10.0), SURFACE_HOVER);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), SURFACE);
    }

    let color = if !enabled {
        MUTED.gamma_multiply(0.4)
    } else if hovered {
        Color32::WHITE
    } else {
        TEXT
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
        ACCENT
    } else if response.hovered() {
        Color32::WHITE
    } else {
        MUTED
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

/// Botón pequeño de acento ("Ir") dentro de la barra de direcciones.
pub(crate) fn small_accent_button(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        ACCENT_PRESSED
    } else if hovered {
        ACCENT_HOVER
    } else {
        ACCENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(8.0), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold_font(12.0),
        Color32::WHITE,
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Píldora de estado de Chrust Shield (escudo vectorial + contadores).
pub(crate) fn shield_pill(
    ui: &mut egui::Ui,
    enabled: bool,
    blocked: u64,
    cookies: u64,
    hover_text: &str,
) -> bool {
    let label = if enabled {
        if cookies > 0 {
            format!("{blocked} bloqueados · {cookies} cookies rechazados")
        } else if blocked > 0 {
            format!("{blocked} bloqueados")
        } else {
            "Chrust Shield activo".to_string()
        }
    } else {
        "Protección desactivada".to_string()
    };

    let font = semibold_font(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), Color32::WHITE);
    let width = 34.0 + galley.size().x + 13.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 26.0), Sense::click());
    let hovered = response.hovered();

    let (fill, border, fg, shield_color, check) = if enabled {
        if hovered {
            (
                SHIELD_ON_BG_HOVER,
                SHIELD_ON_BORDER_HOVER,
                SHIELD_ON_FG,
                GREEN,
                true,
            )
        } else {
            (SHIELD_ON_BG, SHIELD_ON_BORDER, SHIELD_ON_FG, GREEN, true)
        }
    } else if hovered {
        (
            SURFACE_HOVER,
            Color32::from_rgb(70, 78, 104),
            TEXT,
            MUTED,
            false,
        )
    } else {
        (SURFACE, BORDER, MUTED, MUTED, false)
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(13.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    paint_shield(
        painter,
        egui::pos2(rect.left() + 17.0, rect.center().y + 0.2),
        14.0,
        shield_color,
        check,
    );
    painter.text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hover_text)
        .clicked()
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
        let stroke = Stroke::new((size * 0.15).max(1.4), Color32::from_rgb(12, 24, 19));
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
        let slash = Stroke::new((size * 0.14).max(1.3), PANEL_BG);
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
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(255, 96, 128),
        Color32::from_rgb(124, 108, 246),
        Color32::from_rgb(66, 153, 255),
        Color32::from_rgb(46, 196, 182),
        Color32::from_rgb(250, 176, 70),
        Color32::from_rgb(240, 98, 146),
        Color32::from_rgb(99, 179, 237),
        Color32::from_rgb(152, 195, 121),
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
        return ("C".to_string(), ACCENT);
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
