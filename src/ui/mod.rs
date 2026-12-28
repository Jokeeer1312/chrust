//! Interfaz (egui). Un fichero por zona de la ventana.

pub(crate) mod content;
pub(crate) mod panels;
pub(crate) mod settings;
pub(crate) mod status;
pub(crate) mod suggestions;
pub(crate) mod tabstrip;
pub(crate) mod toolbar;
pub(crate) mod widgets;
pub(crate) mod window;

use crate::pages_internal::Page;
use crate::settings::Settings;
use crate::style::BORDER;
use eframe::egui::{self, Stroke};

/// Lo que el usuario ha pedido en este fotograma.
#[derive(Default)]
pub(crate) struct Actions {
    pub(crate) navigate_to: Option<String>,
    pub(crate) go_back: bool,
    pub(crate) go_forward: bool,
    pub(crate) reload: bool,
    pub(crate) go_home: bool,
    pub(crate) toggle_shield: bool,
    pub(crate) toggle_bookmark: bool,
    pub(crate) open_page: Option<Page>,
    pub(crate) new_settings: Option<Settings>,
    pub(crate) new_tab: bool,
    pub(crate) select_tab: Option<u64>,
    pub(crate) close_tab: Option<u64>,
}

/// Líneas que separan las barras del área de la página.
pub(crate) fn dividers(ctx: &egui::Context, toolbar_rect: egui::Rect, status_rect: egui::Rect) {
    let divider_painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("chrome_dividers"),
    ));
    divider_painter.hline(
        toolbar_rect.x_range(),
        toolbar_rect.bottom() - 0.5,
        Stroke::new(1.0_f32, BORDER),
    );
    divi_painter_line(&divider_painter, status_rect);
}

fn divi_painter_line(painter: &egui::Painter, status_rect: egui::Rect) {
    painter.hline(
        status_rect.x_range(),
        status_rect.top() + 0.5,
        Stroke::new(1.0_f32, BORDER),
    );
}
