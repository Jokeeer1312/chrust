//! Sugerencias bajo la barra de direcciones. Van en su propia franja: el
//! WebView2 es una ventana nativa y taparía una lista dibujada encima.

use super::Actions;
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Align2, Margin, Rounding, Sense};

const ROW_HEIGHT: f32 = 26.0;

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    if app.suggestions.is_empty() {
        return;
    }
    let response = egui::TopBottomPanel::top("suggestions")
        .frame(
            egui::Frame::none()
                .fill(PANEL_BG)
                .inner_margin(Margin::symmetric(12.0, 4.0)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, suggestion) in app.suggestions.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_HEIGHT),
                    Sense::click(),
                );
                if response.hovered() || app.selected_suggestion == Some(index) {
                    ui.painter()
                        .rect_filled(rect, Rounding::same(8.0), SURFACE_HOVER);
                }
                let mark = if suggestion.bookmarked { "★" } else { "" };
                ui.painter().text(
                    rect.left_center() + egui::vec2(10.0, 0.0),
                    Align2::LEFT_CENTER,
                    mark,
                    egui::FontId::proportional(13.0),
                    ACCENT_SOFT,
                );
                let mut text = rect;
                text.min.x += 30.0;
                let painter = ui.painter().with_clip_rect(text);
                let title = painter.text(
                    text.left_center(),
                    Align2::LEFT_CENTER,
                    super::widgets::truncate_title(&suggestion.title, 70),
                    egui::FontId::proportional(14.0),
                    TEXT,
                );
                painter.text(
                    egui::pos2(title.right() + 12.0, text.center().y),
                    Align2::LEFT_CENTER,
                    &suggestion.url,
                    egui::FontId::proportional(12.0),
                    MUTED,
                );
                if response.clicked() {
                    actions.navigate_to = Some(suggestion.url.clone());
                }
            }
        });
    app.suggestions_rect = response.response.rect;
}
