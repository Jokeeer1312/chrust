//! Avisos (descargas, errores del bloqueador): una franja que solo aparece
//! cuando hay algo que decir.

use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Margin, RichText};
use std::time::{Duration, Instant};

const VISIBLE: Duration = Duration::from_secs(5);

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context) {
    if app.notice.is_none() {
        app.notice = app.shield_notice.take();
    }
    let Some(text) = app.notice.clone() else {
        app.notice_since = None;
        return;
    };
    match &app.notice_since {
        Some((shown, since)) if *shown == text => {
            if since.elapsed() >= VISIBLE {
                app.notice = None;
                app.notice_since = None;
                return;
            }
        }
        _ => app.notice_since = Some((text.clone(), Instant::now())),
    }
    egui::TopBottomPanel::top("notice")
        .frame(
            egui::Frame::none()
                .fill(pal().field)
                .inner_margin(Margin::symmetric(14.0, 4.0)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new(text).size(12.0).color(pal().muted));
        });
}
