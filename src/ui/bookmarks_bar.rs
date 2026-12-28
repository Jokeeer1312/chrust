//! Barra de marcadores, debajo de la de direcciones. Los que no caben se ven
//! en la columna lateral, con el botón "»".

use super::column::Column;
use super::widgets::{elided, hint, paint_favicon};
use super::{drop_slot, Actions};
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Align2, FontId, Margin, Rect, Rounding, Sense, Stroke};

const HEIGHT: f32 = 32.0;
const ITEM_HEIGHT: f32 = 26.0;
const TEXT_WIDTH: f32 = 140.0;
const MORE_WIDTH: f32 = 28.0;

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    // Con sugerencias abiertas, su lista ocupa este sitio.
    if !app.settings.bookmarks_bar || app.suggestions_open() {
        return;
    }
    let panel = egui::TopBottomPanel::top("bookmarks_bar")
        .exact_height(HEIGHT)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(pal().top).inner_margin(Margin {
            left: 10.0,
            right: 10.0,
            top: 0.0,
            bottom: 6.0,
        }))
        .show(ctx, |ui| items(app, ui, actions));
    let rect = panel.response.rect;
    ctx.layer_painter(egui::LayerId::background()).hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0_f32, pal().border),
    );
}

fn items(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let area = ui.available_rect_before_wrap();
    if app.bookmarks.list.is_empty() {
        ui.painter().text(
            area.left_center() + egui::vec2(6.0, 0.0),
            Align2::LEFT_CENTER,
            "Para tener aquí tus webs, pulsa la estrella de la barra de direcciones.",
            FontId::proportional(12.0),
            pal().muted,
        );
        return;
    }

    let font = FontId::proportional(12.5);
    let mut rects = Vec::new();
    let mut texts = Vec::new();
    let mut x = area.left();
    for mark in &app.bookmarks.list {
        let galley = elided(ui, &mark.title, font.clone(), pal().text, TEXT_WIDTH);
        let gap = if mark.title.is_empty() { 0.0 } else { 7.0 };
        let width = 8.0 + 16.0 + gap + galley.size().x + 9.0;
        rects.push(Rect::from_min_size(
            egui::pos2(x, area.top()),
            egui::vec2(width, ITEM_HEIGHT),
        ));
        texts.push(galley);
        x += width + 2.0;
    }
    // Si no caben todos, se reserva sitio para el botón de los demás.
    let total = rects.len();
    let fit = |limit: f32| rects.iter().take_while(|rect| rect.right() <= limit).count();
    let visible = if fit(area.right()) == total {
        total
    } else {
        fit(area.right() - MORE_WIDTH - 4.0)
    };
    rects.truncate(visible);
    app.first_hidden_bookmark = visible;

    let pointer = ui.input(|i| i.pointer.interact_pos());
    for (index, (rect, galley)) in rects.iter().zip(texts).enumerate() {
        let mark = &app.bookmarks.list[index];
        let id = ui.id().with(("marcador", index));
        let response = ui.interact(*rect, id, Sense::click_and_drag());
        let open = app.column == Some(Column::Bookmark(index));
        if response.hovered() || open {
            let fill = if open { pal().hover } else { pal().field };
            ui.painter().rect_filled(*rect, Rounding::same(13.0), fill);
        }
        let icon = Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            egui::vec2(16.0, 16.0),
        );
        paint_favicon(ui, &app.icons, &mark.url, icon);
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter()
            .galley(egui::pos2(icon.right() + 7.0, top), galley, pal().text);

        let behind = response.middle_clicked()
            || response.clicked() && ui.input(|i| i.modifiers.command);
        if behind {
            actions.open_behind = Some(mark.url.clone());
        } else if response.clicked() {
            actions.navigate_to = Some(mark.url.clone());
        } else if response.secondary_clicked() {
            actions.toggle_column = Some(Column::Bookmark(index));
        }

        let slot = pointer.and_then(|pos| drop_slot(&rects, pos.x));
        if let Some((slot, edge)) = slot {
            if response.dragged_by(egui::PointerButton::Primary) {
                ui.painter().vline(
                    edge - 1.0,
                    rect.y_range().shrink(3.0),
                    Stroke::new(2.0_f32, pal().accent),
                );
            } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                actions.move_bookmark = Some((index, slot));
            }
        }
        hint(response, &format!("{}  ·  {}", mark.title, mark.url));
    }

    if visible < total {
        let rect = Rect::from_min_size(
            egui::pos2(area.right() - MORE_WIDTH, area.top()),
            egui::vec2(MORE_WIDTH, ITEM_HEIGHT),
        );
        let response = ui.interact(rect, ui.id().with("mas"), Sense::click());
        let open = app.column == Some(Column::MoreBookmarks);
        if response.hovered() || open {
            let fill = if open { pal().hover } else { pal().field };
            ui.painter().rect_filled(rect, Rounding::same(13.0), fill);
        }
        ui.painter().text(
            rect.center() - egui::vec2(0.0, 1.0),
            Align2::CENTER_CENTER,
            "»",
            FontId::proportional(17.0),
            pal().text,
        );
        if response.clicked() {
            actions.toggle_column = Some(Column::MoreBookmarks);
        }
        hint(response, &format!("{} marcadores más", total - visible));
    }
}
