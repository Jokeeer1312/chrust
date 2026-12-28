//! Avisos (descargas, marcadores, errores): una franja abajo, que no mueve la
//! página de sitio y se quita sola.

use super::column::Column;
use super::widgets::{icon_text, small_icon_at, text_line};
use super::Actions;
use crate::app::ChrustApp;
use crate::pages_internal::Page;
use crate::style::*;
use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, Sense, Stroke};
use std::time::{Duration, Instant};

const VISIBLE: Duration = Duration::from_secs(6);
const HEIGHT: f32 = 38.0;

pub(crate) struct Notice {
    text: String,
    link: Option<Link>,
    since: Instant,
}

/// Lo que se puede hacer desde el aviso.
#[derive(Clone, Copy)]
pub(crate) enum Link {
    Downloads,
    /// Editar el último marcador.
    LastBookmark,
    /// Reiniciar para instalar la actualización.
    Restart,
}

impl Notice {
    pub(crate) fn with_link(text: &str, link: Link) -> Self {
        Self {
            link: Some(link),
            ..text.to_string().into()
        }
    }
}

impl From<String> for Notice {
    fn from(text: String) -> Self {
        Self {
            text,
            link: None,
            since: Instant::now(),
        }
    }
}

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    if app.notice.is_none() {
        app.notice = app.shield_notice.take().map(Notice::from);
    }
    let Some(notice) = &app.notice else {
        return;
    };
    if notice.since.elapsed() >= VISIBLE {
        app.notice = None;
        return;
    }
    let mut close = false;
    egui::TopBottomPanel::bottom("notice")
        .exact_height(HEIGHT)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(pal().top))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().hline(
                rect.x_range(),
                rect.top() + 0.5,
                Stroke::new(1.0_f32, pal().border),
            );
            let icon = match notice.link {
                Some(Link::Downloads) => ICON_DOWNLOAD,
                Some(Link::LastBookmark) => ICON_STAR_FULL,
                Some(Link::Restart) | None => ICON_INFO,
            };
            let center = rect.left_center() + egui::vec2(24.0, 0.0);
            icon_text(ui, center, icon, 14.0, pal().accent);
            let end = text_line(
                ui,
                rect.left_center() + egui::vec2(42.0, 0.0),
                &notice.text,
                FontId::proportional(13.0),
                pal().text,
                rect.width() - 220.0,
            );
            if let Some(link) = notice.link {
                let label = match link {
                    Link::Downloads => "Ver descargas",
                    Link::LastBookmark => "Editar",
                    Link::Restart => "Reiniciar",
                };
                let area = Rect::from_min_size(
                    egui::pos2(end + 8.0, rect.top()),
                    egui::vec2(110.0, HEIGHT),
                );
                let response = ui
                    .interact(area, ui.id().with("enlace"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().text(
                    area.left_center() + egui::vec2(8.0, 0.0),
                    Align2::LEFT_CENTER,
                    label,
                    semibold_font(13.0),
                    pal().accent,
                );
                if response.clicked() {
                    close = true;
                    match link {
                        Link::Restart => actions.restart_to_update = true,
                        Link::Downloads if app.page == Some(Page::Downloads) => {}
                        Link::Downloads => actions.open_page = Some(Page::Downloads),
                        Link::LastBookmark => {
                            let last = app.bookmarks.list.len().saturating_sub(1);
                            actions.toggle_column = Some(Column::Bookmark(last));
                        }
                    }
                }
            }
            let center = rect.right_center() - egui::vec2(24.0, 0.0);
            close |= small_icon_at(ui, ui.id().with("cerrar"), center, ICON_STOP, "").clicked();
        });
    if close {
        app.notice = None;
    }
}
