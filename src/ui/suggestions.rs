//! Sugerencias bajo la barra de direcciones. Van en su propia franja: el
//! WebView2 es una ventana nativa y taparía una lista dibujada encima.

use super::widgets::{icon_text, paint_favicon, text_line};
use super::Actions;
use crate::app::ChrustApp;
use crate::style::*;
use crate::urls::normalize_url;
use eframe::egui::{self, FontId, Margin, Rect, Response, Rounding, Sense, Stroke};

const ROW_HEIGHT: f32 = 34.0;

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    if !app.suggestions_open() {
        app.suggestions_rect = Rect::NOTHING;
        return;
    }
    let panel = egui::TopBottomPanel::top("suggestions")
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(pal().top).inner_margin(Margin {
            left: 0.0,
            right: 0.0,
            top: 0.0,
            bottom: 8.0,
        }))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Alineadas con la barra de direcciones.
            let columns = app.address_rect.x_range();

            // La primera es lo tecleado: ir o buscar.
            let typed = app.address.trim().to_string();
            let engine = app.settings.search_engine;
            let search = normalize_url(&typed, engine).starts_with(engine.search_url());
            let (icon, action) = if search {
                (ICON_SEARCH, format!("Buscar en {}", engine.name()))
            } else {
                (ICON_GLOBE, "Ir a esta dirección".to_string())
            };
            let selected = app.selected_suggestion.is_none();
            let response = row(ui, columns, selected, &typed, &action, |ui, rect| {
                icon_text(ui, rect.center(), icon, 14.0, pal().muted);
            });
            if response.clicked() {
                actions.navigate_to = Some(typed);
            }

            for (index, suggestion) in app.suggestions.iter().enumerate() {
                let selected = app.selected_suggestion == Some(index);
                let url = suggestion
                    .url
                    .trim_start_matches("https://")
                    .trim_start_matches("www.")
                    .trim_end_matches('/');
                let title = if suggestion.title.is_empty() {
                    url
                } else {
                    &suggestion.title
                };
                let response = row(ui, columns, selected, title, url, |ui, rect| {
                    paint_favicon(ui, &app.icons, &suggestion.url, rect);
                });
                if suggestion.bookmarked {
                    let center = response.rect.right_center() - egui::vec2(18.0, 0.0);
                    icon_text(ui, center, ICON_STAR_FULL, 12.0, pal().accent);
                }
                if response.middle_clicked() {
                    actions.open_behind = Some(suggestion.url.clone());
                } else if response.clicked() {
                    actions.navigate_to = Some(suggestion.url.clone());
                }
            }
        });
    let rect = panel.response.rect;
    ctx.layer_painter(egui::LayerId::background()).hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0_f32, pal().border),
    );
    app.suggestions_rect = rect;
}

fn row(
    ui: &mut egui::Ui,
    columns: egui::Rangef,
    selected: bool,
    title: &str,
    detail: &str,
    icon: impl FnOnce(&egui::Ui, Rect),
) -> Response {
    let (line, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT),
        Sense::hover(),
    );
    let rect = Rect::from_x_y_ranges(columns, line.y_range());
    let response = ui.interact(rect, ui.id().with(("fila", line.top() as i32)), Sense::click());
    if selected || response.hovered() {
        let fill = if selected { pal().hover } else { pal().field };
        ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    }
    let center = rect.left_center() + egui::vec2(19.0, 0.0);
    icon(ui, Rect::from_center_size(center, egui::vec2(16.0, 16.0)));
    let left = rect.left_center() + egui::vec2(40.0, 0.0);
    let room = rect.right() - 36.0 - left.x;
    let end = text_line(
        ui,
        left,
        title,
        FontId::proportional(14.0),
        pal().text,
        room * 0.68,
    );
    let detail_left = egui::pos2(end + 10.0, left.y);
    text_line(
        ui,
        detail_left,
        detail,
        FontId::proportional(12.5),
        pal().muted,
        rect.right() - 36.0 - detail_left.x,
    );
    response
}
