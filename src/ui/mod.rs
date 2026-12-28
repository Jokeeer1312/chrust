//! Interfaz (egui). Un fichero por zona de la ventana.

pub(crate) mod content;
pub(crate) mod menu;
pub(crate) mod notice;
pub(crate) mod panels;
pub(crate) mod settings;
pub(crate) mod suggestions;
pub(crate) mod tabstrip;
pub(crate) mod toolbar;
pub(crate) mod widgets;
pub(crate) mod window;

use crate::pages_internal::Page;
use crate::settings::Settings;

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
    pub(crate) toggle_menu: bool,
    pub(crate) select_tab: Option<u64>,
    pub(crate) close_tab: Option<u64>,
}
