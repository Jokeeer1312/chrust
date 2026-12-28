//! El armazón de las páginas propias: navegación a la izquierda y, a la
//! derecha, tarjetas con filas.

use super::widgets::{icon_text, paint_switch, small_icon_at, text_line};
use crate::style::*;
use eframe::egui::{
    self, Align, FontId, Layout, Margin, Rect, Response, RichText, Rounding, Sense, Stroke,
    WidgetInfo, WidgetType,
};

const NAV_WIDTH: f32 = 248.0;
const COLUMN_WIDTH: f32 = 700.0;
const PADDING: f32 = 18.0;

pub(crate) fn frame(
    ui: &mut egui::Ui,
    title: &str,
    nav: impl FnOnce(&mut egui::Ui),
    content: impl FnOnce(&mut egui::Ui),
) {
    egui::SidePanel::left("navegacion")
        .exact_width(NAV_WIDTH)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::none().inner_margin(Margin {
            left: 16.0,
            right: 12.0,
            top: 24.0,
            bottom: 12.0,
        }))
        .show_inside(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(title).font(semibold_font(22.0)).color(pal().text));
            });
            ui.add_space(14.0);
            nav(ui);
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show_inside(ui, |ui| {
            let side = ((ui.available_width() - COLUMN_WIDTH) / 2.0).clamp(20.0, 220.0);
            egui::ScrollArea::vertical()
                .id_salt(title)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::none()
                        .inner_margin(Margin {
                            left: side,
                            right: side,
                            top: 26.0,
                            bottom: 36.0,
                        })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().min(COLUMN_WIDTH + 60.0));
                            ui.spacing_mut().item_spacing.y = 0.0;
                            content(ui);
                        });
                });
        });
}

/// Un apartado de la navegación de la izquierda.
pub(crate) fn nav_item(
    ui: &mut egui::Ui,
    icon: &'static str,
    label: &str,
    selected: bool,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label));
    let radius = Rounding::same(19.0);
    let color = if selected {
        let fill = pal().accent.gamma_multiply(0.14);
        ui.painter().rect_filled(rect, radius, fill);
        pal().accent
    } else {
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, radius, pal().field);
        }
        pal().text
    };
    icon_text(ui, rect.left_center() + egui::vec2(22.0, 0.0), icon, 15.0, color);
    let font = if selected {
        semibold_font(13.5)
    } else {
        FontId::proportional(13.5)
    };
    let left = rect.left_center() + egui::vec2(44.0, 0.0);
    text_line(ui, left, label, font, color, rect.width() - 54.0);
    response.clicked()
}

pub(crate) fn nav_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 17.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(12.0),
        rect.center().y,
        Stroke::new(1.0_f32, pal().border),
    );
}

/// Título de un grupo de tarjetas y, si hace falta, su explicación.
pub(crate) fn heading(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.label(RichText::new(title).font(semibold_font(16.0)).color(pal().text));
    if !detail.is_empty() {
        ui.add_space(3.0);
        ui.label(RichText::new(detail).size(13.0).color(pal().muted));
    }
    ui.add_space(10.0);
}

pub(crate) fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal().card)
        .stroke(Stroke::new(1.0_f32, pal().border))
        .rounding(Rounding::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            content(ui);
        });
    ui.add_space(24.0);
}

/// Raya entre dos filas de una tarjeta.
pub(crate) fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(PADDING),
        rect.center().y,
        Stroke::new(1.0_f32, pal().border),
    );
}

/// Fila con título y descripción que deja `right` puntos a la derecha (o a la
/// izquierda, `left`) para el control.
fn text_row(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    left: f32,
    right: f32,
    sense: Sense,
) -> (Rect, Response) {
    let width = ui.available_width();
    let wrap = (width - 2.0 * PADDING - left - right).max(80.0);
    let title = ui.fonts(|f| {
        f.layout(title.to_string(), FontId::proportional(14.0), pal().text, wrap)
    });
    let detail = (!detail.is_empty()).then(|| {
        ui.fonts(|f| f.layout(detail.to_string(), FontId::proportional(12.5), pal().muted, wrap))
    });
    let text_height = title.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 2.0);
    let height = (text_height + 24.0).max(50.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    if sense.click && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(4.0, 3.0)),
            Rounding::same(9.0),
            pal().field,
        );
    }
    let mut pos = egui::pos2(
        rect.left() + PADDING + left,
        rect.center().y - text_height / 2.0,
    );
    let title_height = title.size().y;
    ui.painter().galley(pos, title, pal().text);
    if let Some(detail) = detail {
        pos.y += title_height + 2.0;
        ui.painter().galley(pos, detail, pal().muted);
    }
    (rect, response)
}

/// Fila con un control cualquiera a la derecha.
pub(crate) fn control_row(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    room: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    let (rect, _) = text_row(ui, title, detail, 0.0, room, Sense::hover());
    let mut area = rect.shrink2(egui::vec2(PADDING, 0.0));
    area.min.x = area.right() - room;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(Layout::right_to_left(Align::Center)),
    );
    control(&mut child);
}

/// Fila entera pulsable con un interruptor.
pub(crate) fn switch_row(ui: &mut egui::Ui, title: &str, detail: &str, on: &mut bool) {
    let (rect, response) = text_row(ui, title, detail, 0.0, 60.0, Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, title));
    let center = rect.right_center() - egui::vec2(PADDING + 18.0, 0.0);
    paint_switch(ui, response.id, center, *on);
}

/// Fila de una lista de la que solo se elige una.
pub(crate) fn radio_row(ui: &mut egui::Ui, title: &str, detail: &str, selected: bool) -> bool {
    let (rect, response) = text_row(ui, title, detail, 32.0, 0.0, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, selected, title));
    let center = rect.left_center() + egui::vec2(PADDING + 9.0, 0.0);
    let color = if selected { pal().accent } else { pal().muted };
    ui.painter()
        .circle_stroke(center, 8.0, Stroke::new(1.6_f32, color));
    if selected {
        ui.painter().circle_filled(center, 4.4, color);
    }
    response.clicked()
}

/// Fila con casilla: se pueden elegir varias.
pub(crate) fn check_row(ui: &mut egui::Ui, title: &str, detail: &str, on: &mut bool) {
    let (rect, response) = text_row(ui, title, detail, 32.0, 0.0, Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, title));
    let center = rect.left_center() + egui::vec2(PADDING + 9.0, 0.0);
    let square = Rect::from_center_size(center, egui::vec2(17.0, 17.0));
    if *on {
        ui.painter()
            .rect_filled(square, Rounding::same(4.0), pal().accent);
        icon_text(ui, center, ICON_CHECK, 11.0, egui::Color32::WHITE);
    } else {
        let stroke = Stroke::new(1.5_f32, pal().muted);
        ui.painter().rect_stroke(square, Rounding::same(4.0), stroke);
    }
}

/// Fila de una lista (historial, marcadores…): se pulsa entera y lleva
/// botones pequeños a la derecha. `text` pinta en el hueco que queda.
/// Devuelve la respuesta y el botón pulsado, contando desde la derecha.
pub(crate) fn list_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    height: f32,
    buttons: &[(&'static str, &str)],
    text: impl FnOnce(&egui::Ui, Rect),
) -> (Response, Option<usize>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let id = ui.id().with(id);
    let response = ui.interact(rect, id, Sense::click());
    if ui.rect_contains_pointer(rect) || response.has_focus() {
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(4.0, 1.0)),
            Rounding::same(9.0),
            pal().field,
        );
    }
    let mut pressed = None;
    let mut right = rect.right() - 10.0;
    for (index, (icon, tooltip)) in buttons.iter().enumerate() {
        let center = egui::pos2(right - 14.0, rect.center().y);
        if small_icon_at(ui, id.with(index), center, icon, tooltip).clicked() {
            pressed = Some(index);
        }
        right -= 32.0;
    }
    let area = Rect::from_min_max(
        rect.min + egui::vec2(PADDING, 0.0),
        egui::pos2(right - 4.0, rect.bottom()),
    );
    text(ui, area);
    (response, pressed)
}

/// Lo que se enseña cuando no hay nada.
pub(crate) fn empty(ui: &mut egui::Ui, icon: &'static str, title: &str, detail: &str) {
    ui.add_space(70.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(72.0, 72.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 36.0, pal().field);
        icon_text(ui, rect.center(), icon, 26.0, pal().muted);
        ui.add_space(14.0);
        ui.label(RichText::new(title).font(semibold_font(16.0)).color(pal().text));
        ui.add_space(4.0);
        ui.label(RichText::new(detail).size(13.0).color(pal().muted));
    });
}
