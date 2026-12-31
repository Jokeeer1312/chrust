//! Piezas reutilizables: textos recortados, iconos, botones, interruptores,
//! campos y los avisos al pasar el ratón.

use crate::favicons::Favicons;
use crate::pages_internal::Page;
use crate::style::*;
use crate::urls::host_of;
use crate::START_URL;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Galley, Layout, Rect, Response, Rounding,
    Sense, Stroke, WidgetInfo, WidgetType,
};
use std::f32::consts::TAU;
use std::sync::Arc;

// ---------- Texto ----------

/// Una línea que, si no cabe en `width`, acaba en puntos suspensivos.
pub(crate) fn elided(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = TextWrapping {
        max_width: width.max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|fonts| fonts.layout_job(job))
}

/// Pinta una línea recortada desde `left`, centrada en vertical. Devuelve
/// dónde termina.
pub(crate) fn text_line(
    ui: &egui::Ui,
    left: egui::Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> f32 {
    let galley = elided(ui, text, font, color, width);
    let end = left.x + galley.size().x;
    let top = left.y - galley.size().y / 2.0;
    ui.painter().galley(egui::pos2(left.x, top), galley, color);
    end
}

pub(crate) fn icon_text(ui: &egui::Ui, center: egui::Pos2, icon: &'static str, size: f32, color: Color32) {
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        icon_or(icon, FALLBACK_ICON),
        icon_font_or(size),
        color,
    );
}

// ---------- Avisos al pasar el ratón ----------

fn chrome_bottom_id() -> egui::Id {
    egui::Id::new("fondo_de_la_interfaz")
}

/// Hasta dónde se puede pintar sin que lo tape la página.
pub(crate) fn set_chrome_bottom(ctx: &egui::Context, bottom: f32) {
    ctx.data_mut(|data| data.insert_temp(chrome_bottom_id(), bottom));
}

/// Como `on_hover_text`, pero dentro de la interfaz: debajo si cabe y, si no,
/// encima. Los de egui saldrían sobre la página y el WebView2 los taparía.
pub(crate) fn hint(response: Response, text: &str) -> Response {
    const DELAY: f32 = 0.5;
    if !response.hovered() || text.is_empty() {
        return response;
    }
    let ctx = response.ctx.clone();
    let (still, clicked) = ctx.input(|i| {
        let still = i.pointer.time_since_last_movement();
        (still, i.pointer.any_down() || i.pointer.time_since_last_click() <= still)
    });
    if clicked {
        return response;
    }
    if still < DELAY {
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(DELAY - still));
        return response;
    }
    let bottom = ctx
        .data(|data| data.get_temp::<f32>(chrome_bottom_id()))
        .unwrap_or(f32::INFINITY);
    let screen = ctx.screen_rect();
    let layer = egui::LayerId::new(egui::Order::Tooltip, response.id.with("aviso"));
    let painter = ctx.layer_painter(layer);
    let mut job = LayoutJob::simple_singleline(text.to_string(), FontId::proportional(12.0), pal().bg);
    job.wrap = TextWrapping {
        max_width: 420.0,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ctx.fonts(|fonts| fonts.layout_job(job));
    let size = galley.size() + egui::vec2(16.0, 8.0);
    let anchor = response.rect;
    let x = (anchor.center().x - size.x / 2.0)
        .min(screen.right() - size.x - 6.0)
        .max(screen.left() + 6.0);
    let below = anchor.bottom() + 4.0;
    let y = if below + size.y <= bottom.min(screen.bottom()) {
        below
    } else {
        (anchor.top() - 4.0 - size.y).max(screen.top() + 2.0)
    };
    let rect = Rect::from_min_size(egui::pos2(x, y), size);
    painter.rect_filled(rect, Rounding::same(6.0), pal().text);
    painter.galley(rect.min + egui::vec2(8.0, 4.0), galley, pal().bg);
    response
}

// ---------- Iconos de las webs ----------

pub(crate) fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Settings => ICON_SETTINGS,
        Page::History => ICON_HISTORY,
        Page::Bookmarks => ICON_BOOKMARKS,
        Page::Downloads => ICON_DOWNLOAD,
    }
}

/// Icono de una dirección: el de la web, el de la página propia o, si no se
/// conoce, la inicial del sitio.
pub(crate) fn paint_favicon(ui: &egui::Ui, icons: &Favicons, url: &str, rect: Rect) {
    if let Some(page) = Page::from_url(url) {
        icon_text(ui, rect.center(), page_icon(page), rect.height() - 1.0, pal().text);
        return;
    }
    let texture = if url == START_URL {
        icons.logo(ui.ctx())
    } else {
        icons.get(ui.ctx(), url)
    };
    match texture {
        Some(texture) => paint_texture(ui, &texture, rect),
        None => paint_letter(ui, url, rect),
    }
}

pub(crate) fn paint_texture(ui: &egui::Ui, texture: &egui::TextureHandle, rect: Rect) {
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let size = texture.size_vec2();
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let fitted = Rect::from_center_size(rect.center(), size * scale);
    ui.painter().image(texture.id(), fitted, uv, Color32::WHITE);
}

fn paint_letter(ui: &egui::Ui, url: &str, rect: Rect) {
    // Tonos apagados: que acompañen en claro y en oscuro.
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(166, 104, 84),
        Color32::from_rgb(112, 124, 150),
        Color32::from_rgb(104, 138, 122),
        Color32::from_rgb(150, 120, 80),
        Color32::from_rgb(134, 108, 140),
        Color32::from_rgb(120, 116, 108),
    ];
    let Some(host) = host_of(url) else {
        icon_text(ui, rect.center(), ICON_GLOBE, rect.height() - 1.0, pal().muted);
        return;
    };
    let letter = host
        .chars()
        .find(char::is_ascii_alphanumeric)
        .unwrap_or('w')
        .to_ascii_uppercase();
    let hash = host
        .bytes()
        .fold(0u32, |hash, b| hash.wrapping_mul(31).wrapping_add(b.into()));
    let color = COLORS[hash as usize % COLORS.len()];
    ui.painter().rect_filled(rect, Rounding::same(4.0), color);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        semibold_font(rect.height() * 0.62),
        Color32::WHITE,
    );
}

// ---------- Botones ----------

/// Anillo de foco, para quien se mueve con el tabulador.
fn focus_ring(ui: &egui::Ui, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            Rounding::same(radius + 2.0),
            Stroke::new(1.5_f32, pal().accent),
        );
    }
}

/// Botón redondo con un icono. `active`: lo que abre está abierto.
pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    icon: &'static str,
    fallback: &'static str,
    tooltip: &str,
    enabled: bool,
    active: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, tooltip));
    if enabled && (response.hovered() || active) {
        let fill = if response.is_pointer_button_down_on() || active {
            pal().hover
        } else {
            pal().field
        };
        ui.painter()
            .circle_filled(rect.center(), 17.0, fill);
    }
    focus_ring(ui, &response, rect, 17.0);
    let color = if enabled {
        pal().text
    } else {
        pal().muted.gamma_multiply(0.45)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon_or(icon, fallback),
        icon_font_or(15.0),
        color,
    );
    hint(response, tooltip)
}

/// Botón pequeño de una fila (borrar, editar…), en un sitio ya decidido.
pub(crate) fn small_icon_at(
    ui: &egui::Ui,
    id: egui::Id,
    center: egui::Pos2,
    icon: &'static str,
    tooltip: &str,
) -> Response {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tooltip));
    let hovered = response.hovered();
    if hovered {
        ui.painter().circle_filled(center, 14.0, pal().hover);
    }
    focus_ring(ui, &response, rect, 14.0);
    let color = if hovered { pal().text } else { pal().muted };
    icon_text(ui, center, icon, 13.0, color);
    hint(response, tooltip)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// El habitual, con borde.
    Plain,
    /// La acción principal de la pantalla.
    Primary,
}

pub(crate) fn button(ui: &mut egui::Ui, text: &str, kind: Kind, enabled: bool) -> bool {
    let color = match kind {
        Kind::Plain => pal().text,
        Kind::Primary => Color32::WHITE,
    };
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(text.to_string(), semibold_font(13.0), color)
    });
    let size = egui::vec2(galley.size().x + 32.0, 32.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, text));
    let hovered = enabled && response.hovered();
    let radius = Rounding::same(16.0);
    let fade = if enabled { 1.0 } else { 0.45 };
    match kind {
        Kind::Plain => {
            let fill = if hovered { pal().field } else { Color32::TRANSPARENT };
            let stroke = Stroke::new(1.0_f32, pal().border.gamma_multiply(fade));
            ui.painter().rect(rect, radius, fill, stroke);
        }
        Kind::Primary => {
            let tone = if hovered { 0.88 } else { 1.0 };
            let fill = pal().accent.gamma_multiply(tone * fade);
            ui.painter().rect_filled(rect, radius, fill);
        }
    }
    focus_ring(ui, &response, rect, 16.0);
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter()
        .galley_with_override_text_color(pos, galley, color.gamma_multiply(fade));
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Interruptor: a la derecha y en color, encendido.
pub(crate) fn paint_switch(ui: &egui::Ui, id: egui::Id, center: egui::Pos2, on: bool) {
    let how_on = ui.ctx().animate_bool_responsive(id.with("interruptor"), on);
    let rect = Rect::from_center_size(center, egui::vec2(36.0, 20.0));
    let (fill, knob) = if on {
        (pal().accent, Color32::WHITE)
    } else {
        (pal().hover, pal().muted)
    };
    ui.painter().rect(
        rect,
        Rounding::same(10.0),
        fill,
        Stroke::new(1.0_f32, if on { pal().accent } else { pal().muted }),
    );
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, how_on);
    ui.painter()
        .circle_filled(egui::pos2(x, center.y), 6.5, knob);
}

/// Opciones excluyentes en una sola pieza.
pub(crate) fn segmented<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: impl IntoIterator<Item = (T, &'static str)>,
) {
    let options: Vec<_> = options.into_iter().collect();
    let font = FontId::proportional(13.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, text)| {
            let galley =
                ui.fonts(|f| f.layout_no_wrap((*text).to_string(), font.clone(), pal().text));
            galley.size().x + 28.0
        })
        .collect();
    let size = egui::vec2(widths.iter().sum::<f32>() + 6.0, 34.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(17.0), pal().field);
    let mut x = rect.left() + 3.0;
    for ((option, text), width) in options.into_iter().zip(widths) {
        let part = Rect::from_min_size(
            egui::pos2(x, rect.top() + 3.0),
            egui::vec2(width, rect.height() - 6.0),
        );
        x += width;
        let response = ui.interact(part, ui.id().with(("opcion", text)), Sense::click());
        let selected = *value == option;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, true, selected, text)
        });
        if selected {
            ui.painter().rect(
                part,
                Rounding::same(14.0),
                pal().card,
                Stroke::new(1.0_f32, pal().accent),
            );
        } else if response.hovered() {
            ui.painter()
                .rect_filled(part, Rounding::same(14.0), pal().hover);
        }
        focus_ring(ui, &response, part, 14.0);
        ui.painter().text(
            part.center(),
            Align2::CENTER_CENTER,
            text,
            font.clone(),
            pal().text,
        );
        if response.clicked() {
            *value = option;
        }
    }
}

/// Campo de texto con forma de píldora y, si se quiere, un icono delante.
pub(crate) fn text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    icon: Option<&'static str>,
    width: f32,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 38.0), Sense::hover());
    let slot = ui.painter().add(egui::Shape::Noop);
    let mut inner = rect.shrink2(egui::vec2(14.0, 6.0));
    if let Some(icon) = icon {
        let center = egui::pos2(inner.left() + 7.0, rect.center().y);
        icon_text(ui, center, icon, 13.0, pal().muted);
        inner.min.x += 24.0;
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let response = child.add(
        egui::TextEdit::singleline(text)
            .font(FontId::proportional(14.0))
            .hint_text(egui::RichText::new(hint).color(pal().muted))
            .desired_width(inner.width())
            .frame(false),
    );
    let stroke = if response.has_focus() {
        Stroke::new(1.5_f32, pal().accent)
    } else {
        Stroke::new(1.0_f32, pal().border)
    };
    ui.painter().set(
        slot,
        egui::Shape::Rect(egui::epaint::RectShape::new(
            rect,
            Rounding::same(19.0),
            pal().field,
            stroke,
        )),
    );
    response
}

// ---------- Dibujos ----------

/// El escudo. Encendido: relleno y con la marca. Apagado: solo el contorno,
/// tachado. Se distinguen por la forma, no solo por el color.
pub(crate) fn paint_shield(painter: &egui::Painter, center: egui::Pos2, size: f32, on: bool) {
    let s = size * 0.5;
    let at = |x: f32, y: f32| egui::pos2(center.x + s * x, center.y + s * y);
    let points = vec![
        at(0.0, -1.04),
        at(0.86, -0.72),
        at(0.86, -0.05),
        at(0.70, 0.46),
        at(0.36, 0.82),
        at(0.0, 1.04),
        at(-0.36, 0.82),
        at(-0.70, 0.46),
        at(-0.86, -0.05),
        at(-0.86, -0.72),
    ];
    let line = (size * 0.1).max(1.4);
    if on {
        painter.add(egui::Shape::convex_polygon(points, pal().accent, Stroke::NONE));
        let stroke = Stroke::new(line, Color32::WHITE);
        painter.add(egui::Shape::line(
            vec![at(-0.40, 0.02), at(-0.08, 0.34), at(0.44, -0.28)],
            stroke,
        ));
    } else {
        let stroke = Stroke::new(line, pal().muted);
        painter.add(egui::Shape::closed_line(points, stroke));
        painter.line_segment([at(-1.0, 0.95), at(1.0, -0.95)], stroke);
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
    paint_arc(ui, center, radius, start, 2.3, Stroke::new(1.9_f32, color));
}

/// Arco de `sweep` radianes desde `start`.
pub(crate) fn paint_arc(
    ui: &egui::Ui,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    sweep: f32,
    stroke: Stroke,
) {
    let points = (0..=24)
        .map(|i| center + radius * egui::Vec2::angled(start + sweep * (i as f32 / 24.0)))
        .collect();
    ui.painter().add(egui::Shape::line(points, stroke));
}
