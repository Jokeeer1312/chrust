//! Estado de la aplicación, navegación y bucle de cada fotograma.

use crate::engine::{build_view, wry_rect, Event, Factory, ShieldRuntime};
use crate::session::{Session, SessionTab};
use crate::settings::Settings;
use crate::shortcuts::{self, Command};
use crate::style::configure_style;
use crate::tabs::{Tab, Tabs};
use crate::ui::{self, Actions};
use crate::urls::{normalize_url, path_to_file_url};
use crate::{pages, SETTINGS_URL, START_URL};
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

pub(crate) struct ChrustApp {
    pub(crate) tabs: Tabs,
    pub(crate) factory: Rc<Factory>,
    web_context: WebContext,
    pub(crate) webview_error: Option<String>,
    pub(crate) shield: Arc<ShieldRuntime>,
    pub(crate) shield_enabled: bool,
    pub(crate) blocked_count: u64,
    pub(crate) cookies_rejected: u64,
    pub(crate) shield_notice: Option<String>,

    home_file_url: String,

    pub(crate) address: String,
    pub(crate) address_dirty: bool,
    pub(crate) address_id: Option<egui::Id>,
    pub(crate) select_address: bool,
    /// Pestaña cuya dirección está en la barra: al cambiar, se refresca.
    shown_tab: Option<u64>,
    /// Hay que llevar el teclado a la página en cuanto esté a la vista.
    focus_page: bool,

    pub(crate) settings: Settings,
    settings_path: PathBuf,
    pub(crate) settings_open: bool,
    pub(crate) settings_error: Option<String>,
    /// Texto del campo "página de inicio" mientras se edita.
    pub(crate) home_draft: String,
    start_path: PathBuf,

    session_path: PathBuf,
    saved_session: Session,
}

impl ChrustApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_style(&cc.egui_ctx);
        // El zoom es de la página: ampliar la interfaz descuadraría el WebView2.
        cc.egui_ctx
            .options_mut(|options| options.zoom_with_keyboard = false);

        let data_root = data_root();
        let _ = fs::create_dir_all(&data_root);

        // Página de inicio local servida como file:// para que el WebView la muestre.
        let start_path = data_root.join("start.html");
        let settings_path = data_root.join("settings.json");
        let session_path = data_root.join("session.json");
        let settings = Settings::load(&settings_path);
        let start_html = pages::start_page_html(settings.search_engine);
        let home_file_url = match fs::write(&start_path, start_html) {
            Ok(()) => path_to_file_url(&start_path),
            Err(_) => "https://www.google.com/".to_string(),
        };

        let webview_data_dir = data_root.join("WebView2");
        let _ = fs::create_dir_all(&webview_data_dir);
        let web_context = WebContext::new(Some(webview_data_dir));
        let shield = Arc::new(ShieldRuntime::new());
        shield
            .enabled
            .store(settings.shield_enabled, Ordering::Relaxed);
        let shield_enabled = shield.is_enabled();
        let factory = Rc::new(Factory::new(shield.clone(), cc.egui_ctx.clone()));

        // Las pestañas de la última vez y, si se ha abierto con una dirección,
        // esa en una pestaña más.
        let session = Session::load(&session_path);
        let mut tabs = Tabs::default();
        for saved in &session.tabs {
            tabs.push(Tab::new(factory.new_id(), &saved.url, &saved.title));
        }
        tabs.active = session.active.min(tabs.list.len().saturating_sub(1));
        let argument = std::env::args()
            .skip(1)
            .find(|arg| !arg.trim().is_empty())
            .map(|arg| normalize_url(&arg, settings.search_engine))
            .filter(|url| url != SETTINGS_URL);
        if let Some(url) = argument {
            tabs.push(Tab::new(factory.new_id(), url, ""));
        }

        let mut app = Self {
            tabs,
            factory,
            web_context,
            webview_error: None,
            shield,
            shield_enabled,
            blocked_count: 0,
            cookies_rejected: 0,
            shield_notice: None,
            home_file_url,
            address: String::new(),
            address_dirty: false,
            address_id: None,
            select_address: false,
            shown_tab: None,
            focus_page: false,
            home_draft: settings.home_page.clone(),
            settings,
            settings_path,
            settings_open: false,
            settings_error: None,
            start_path,
            session_path,
            saved_session: session,
        };
        if app.tabs.list.is_empty() {
            app.push_home_tab();
        }
        app
    }

    // ---------- Pestañas ----------

    pub(crate) fn webview(&self) -> Option<&WebView> {
        let view = self.tabs.active()?.view.as_ref()?;
        Some(&view.webview)
    }

    fn push_home_tab(&mut self) {
        let url = if self.settings.home_page.is_empty() {
            START_URL.to_string()
        } else {
            self.settings.home_page.clone()
        };
        self.tabs.push(Tab::new(self.factory.new_id(), url, ""));
    }

    /// Ctrl+T: pestaña nueva con el teclado en la barra de direcciones.
    fn new_tab(&mut self, ctx: &egui::Context) {
        self.close_settings();
        self.push_home_tab();
        self.show_active_tab();
        self.focus_address(ctx);
    }

    fn close_tab(&mut self, id: u64, ctx: &egui::Context) {
        let was_active = self.tabs.active().is_some_and(|tab| tab.id == id);
        if was_active {
            self.close_settings();
            // Antes de destruir su WebView2, que no se lleve el teclado.
            self.focus_chrome();
        }
        self.tabs.close(id);
        if self.tabs.list.is_empty() {
            self.save_session();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if was_active {
            self.focus_page = true;
        }
    }

    fn switch_tab(&mut self, change: impl FnOnce(&mut Tabs)) {
        let before = self.tabs.active;
        self.focus_chrome();
        self.close_settings();
        change(&mut self.tabs);
        if before != self.tabs.active {
            self.webview_error = None;
        }
        self.focus_page = true;
    }

    fn run_command(&mut self, command: Command, ctx: &egui::Context) {
        match command {
            Command::NewTab => self.new_tab(ctx),
            Command::CloseTab => {
                if let Some(id) = self.tabs.active().map(|tab| tab.id) {
                    self.close_tab(id, ctx);
                }
            }
            Command::ReopenTab => {
                let id = self.factory.new_id();
                self.switch_tab(|tabs| {
                    tabs.reopen(id);
                });
            }
            Command::FocusAddress => self.focus_address(ctx),
            Command::NextTab => self.switch_tab(|tabs| tabs.cycle(1)),
            Command::PreviousTab => self.switch_tab(|tabs| tabs.cycle(-1)),
            Command::SelectTab(number) => self.switch_tab(|tabs| tabs.select(number)),
        }
    }

    /// Lo que han pedido las páginas desde el último fotograma.
    fn run_events(&mut self, ctx: &egui::Context) {
        let events = std::mem::take(&mut *self.factory.events.borrow_mut());
        for event in events {
            match event {
                Event::Command(command) => self.run_command(command, ctx),
                Event::Popup(tab) => {
                    self.focus_chrome();
                    self.close_settings();
                    self.tabs.push(*tab);
                    self.focus_page = true;
                }
                Event::Close(id) => self.close_tab(id, ctx),
                Event::Problem(text) => self.shield_notice = Some(text),
            }
        }
    }

    /// Pone en la barra la dirección de la pestaña activa si ha cambiado.
    fn show_active_tab(&mut self) {
        let active = self.tabs.active().map(|tab| tab.id);
        if self.shown_tab != active {
            self.shown_tab = active;
            self.address_dirty = false;
            self.address = self.display_url().to_string();
        }
    }

    // ---------- Teclado ----------

    /// Devuelve el teclado a la interfaz si lo tiene la página.
    fn focus_chrome(&self) {
        if let Some(webview) = self.webview() {
            let _ = webview.focus_parent();
        }
    }

    fn focus_address(&mut self, ctx: &egui::Context) {
        self.focus_chrome();
        self.focus_page = false;
        self.select_address = true;
        if let Some(id) = self.address_id {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
    }

    /// WebView2 es una ventana hija que se queda con el teclado: al pulsar en la
    /// interfaz hay que devolvérselo a la ventana principal para poder escribir.
    fn manage_keyboard_focus(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.focus_chrome();
        }
        // Si el teclado se va a la página, la barra deja de estar activa. Con
        // texto a medias no se toca, para no perderlo al cambiar de ventana.
        let lost = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(false)))
        });
        if lost && !self.address_dirty {
            if let Some(id) = self.address_id {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }
    }

    // ---------- Navegación ----------

    pub(crate) fn map_observed_url(&self, raw: &str) -> Option<String> {
        if raw.is_empty() || raw == "about:blank" || raw.starts_with("data:") {
            return None;
        }
        if raw == START_URL || raw.starts_with(&self.home_file_url) {
            return Some(START_URL.to_string());
        }
        Some(raw.to_string())
    }

    fn enter_navigation_state(&mut self, url: String, title: String) {
        if let Some(tab) = self.tabs.active_mut() {
            tab.url = url.clone();
            tab.last_observed_url = url.clone();
            tab.title = title;
            tab.loading = true;
            tab.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1800));
            if let Ok(mut shared) = tab.shared.lock() {
                shared.loading = true;
                shared.url = None;
                shared.title = None;
            }
        }
        self.address_dirty = false;
        self.address = url;
    }

    /// Dirección y título que se enseñan: los de ajustes si están abiertos.
    pub(crate) fn display_url(&self) -> &str {
        if self.settings_open {
            SETTINGS_URL
        } else {
            self.tabs.active().map_or("", |tab| &tab.url)
        }
    }

    pub(crate) fn loading(&self) -> bool {
        !self.settings_open && self.tabs.active().is_some_and(|tab| tab.loading)
    }

    pub(crate) fn open_settings(&mut self) {
        self.focus_chrome();
        self.settings_open = true;
        self.address_dirty = false;
        self.address = SETTINGS_URL.to_string();
        self.home_draft = self.settings.home_page.clone();
    }

    pub(crate) fn close_settings(&mut self) {
        if !self.settings_open {
            return;
        }
        self.settings_open = false;
        self.address_dirty = false;
        self.address = self.display_url().to_string();
    }

    fn apply_settings(&mut self, mut settings: Settings) {
        if settings.home_page != self.settings.home_page {
            if !settings.home_page.is_empty() {
                let url = normalize_url(&settings.home_page, settings.search_engine);
                settings.home_page = if url.starts_with("chrust://") {
                    String::new()
                } else {
                    url
                };
            }
            self.home_draft = settings.home_page.clone();
        }
        if settings.search_engine != self.settings.search_engine {
            let html = pages::start_page_html(settings.search_engine);
            if fs::write(&self.start_path, html).is_ok() {
                for tab in self.tabs.list.iter().filter(|tab| tab.url == START_URL) {
                    if let Some(view) = &tab.view {
                        let _ = view.webview.reload();
                    }
                }
            }
        }
        if settings.shield_enabled != self.shield.is_enabled() {
            self.set_shield_enabled(settings.shield_enabled);
        }
        self.settings = settings;
        self.save_settings();
    }

    fn save_settings(&mut self) {
        self.settings_error = self
            .settings
            .save(&self.settings_path)
            .err()
            .map(|err| format!("No se pudieron guardar los ajustes: {err}"));
    }

    /// Activa o desactiva Chrust Shield en todas las pestañas y recarga la que
    /// se está viendo.
    fn set_shield_enabled(&mut self, enabled: bool) {
        self.shield.enabled.store(enabled, Ordering::Relaxed);
        self.shield_enabled = enabled;
        self.shield_notice = None;
        for tab in &mut self.tabs.list {
            if let Some(view) = &mut tab.view {
                if let Err(err) = view.set_shield_script(&self.shield, enabled) {
                    self.shield_notice = Some(err);
                }
            }
        }
        self.reload();
    }

    /// El botón de inicio lleva a la página elegida en ajustes.
    fn go_start(&mut self) {
        if self.settings.home_page.is_empty() {
            self.go_home();
        } else {
            self.navigate_to_url(self.settings.home_page.clone());
        }
    }

    /// Carga la página de inicio propia de Chrust.
    fn go_home(&mut self) {
        self.close_settings();
        if let Some(webview) = self.webview() {
            let _ = webview.load_url(&self.home_file_url);
        }
        self.enter_navigation_state(START_URL.to_string(), "Inicio".to_string());
    }

    fn navigate_to_url(&mut self, target: String) {
        if target == SETTINGS_URL {
            self.open_settings();
            return;
        }
        self.close_settings();
        if target == START_URL {
            self.go_home();
            return;
        }
        if let Some(webview) = self.webview() {
            let _ = webview.load_url(&target);
        }
        self.enter_navigation_state(target, "Cargando…".to_string());
    }

    fn mark_loading(&mut self, suppress: Option<Duration>) {
        if let Some(tab) = self.tabs.active_mut() {
            tab.loading = true;
            if let Some(time) = suppress {
                tab.suppress_poll_until = Some(Instant::now() + time);
            }
            if let Ok(mut shared) = tab.shared.lock() {
                shared.loading = true;
            }
        }
    }

    fn go_back(&mut self) {
        if let Some(webview) = self.webview() {
            let _ = webview.go_back();
        }
        self.mark_loading(Some(Duration::from_millis(1200)));
    }

    fn go_forward(&mut self) {
        if let Some(webview) = self.webview() {
            let _ = webview.go_forward();
        }
        self.mark_loading(Some(Duration::from_millis(1200)));
    }

    fn reload(&mut self) {
        if let Some(webview) = self.webview() {
            let _ = webview.reload();
        }
        self.mark_loading(None);
    }

    // ---------- Sincronización ----------

    /// Recoge lo que han contado las páginas, también las de segundo plano.
    fn sync_from_shared(&mut self) {
        for index in 0..self.tabs.list.len() {
            let (new_url, new_title, loading) = match self.tabs.list[index].shared.lock() {
                Ok(mut shared) => (shared.url.take(), shared.title.take(), shared.loading),
                Err(_) => continue,
            };
            let mut url = new_url.and_then(|raw| self.map_observed_url(&raw));

            // Cambios de dirección que no recargan el documento (SPA como YouTube).
            let tab = &self.tabs.list[index];
            let suppressed = tab
                .suppress_poll_until
                .is_some_and(|until| Instant::now() < until);
            if !suppressed {
                let polled = tab
                    .view
                    .as_ref()
                    .and_then(|view| view.webview.url().ok())
                    .and_then(|raw| self.map_observed_url(&raw));
                if let Some(polled) = polled.filter(|u| *u != tab.last_observed_url) {
                    url = Some(polled);
                }
            }

            let is_active = index == self.tabs.active;
            let tab = &mut self.tabs.list[index];
            // Solo las que tienen WebView2: las restauradas aún no cargan nada.
            if tab.view.is_some() {
                tab.loading = loading;
            }
            if let Some(title) = new_title {
                let trimmed = title.trim();
                if !trimmed.is_empty() {
                    tab.title = trimmed.to_string();
                }
            }
            if let Some(url) = url {
                tab.last_observed_url = url.clone();
                if tab.url != url {
                    tab.url = url.clone();
                    if is_active && !self.address_dirty && !self.settings_open {
                        self.address = url;
                    }
                }
            }
        }
    }

    /// Crea el WebView2 de la pestaña activa si no lo tiene, enseña solo ese y
    /// lo mantiene ajustado al área de contenido.
    fn sync_webviews(&mut self, frame: &eframe::Frame, area: egui::Rect) {
        if area.width() <= 1.0 || area.height() <= 1.0 {
            return;
        }
        self.factory.area.set(area);
        if let Ok(handle) = frame.window_handle() {
            if let RawWindowHandle::Win32(window) = handle.as_raw() {
                self.factory.parent.set(window.hwnd.get());
            }
        }

        let pending = self.tabs.active().is_some_and(|tab| tab.view.is_none());
        if pending && self.webview_error.is_none() && !self.settings_open {
            self.create_view();
        }

        let active = self.tabs.active;
        let settings_open = self.settings_open;
        for (index, tab) in self.tabs.list.iter_mut().enumerate() {
            let Some(view) = &mut tab.view else {
                continue;
            };
            let visible = index == active && !settings_open;
            if view.visible != visible && view.webview.set_visible(visible).is_ok() {
                view.visible = visible;
            }
            if visible
                && view.bounds != Some(area)
                && view.webview.set_bounds(wry_rect(area)).is_ok()
            {
                view.bounds = Some(area);
            }
        }

        if self.focus_page && !settings_open {
            if let Some(webview) = self.webview() {
                let _ = webview.focus();
                self.focus_page = false;
            }
        }
    }

    fn create_view(&mut self) {
        // Todas las pestañas comparten entorno: mismas cookies y sesiones.
        let environment = self
            .tabs
            .list
            .iter()
            .find_map(|tab| tab.view.as_ref())
            .map(|view| view.webview.environment());
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        let target = if tab.url == START_URL {
            self.home_file_url.clone()
        } else {
            tab.url.clone()
        };
        let builder = match environment {
            Some(environment) => WebViewBuilder::new().with_environment(environment),
            None => WebViewBuilder::new_with_web_context(&mut self.web_context),
        };
        match build_view(&self.factory, builder, tab.id, &tab.shared, Some(&target)) {
            Ok(view) => {
                tab.view = Some(view);
                tab.loading = true;
                if let Ok(mut shared) = tab.shared.lock() {
                    shared.loading = true;
                }
            }
            Err(err) => self.webview_error = Some(err),
        }
    }

    // ---------- Sesión ----------

    fn save_session(&mut self) {
        let mut session = Session::default();
        for (index, tab) in self.tabs.list.iter().enumerate() {
            if tab.url == "about:blank" {
                continue;
            }
            if index <= self.tabs.active {
                session.active = session.tabs.len();
            }
            session.tabs.push(SessionTab {
                url: tab.url.clone(),
                title: tab.title.clone(),
            });
        }
        // Solo se escribe cuando cambia algo; así sobrevive a un cierre brusco.
        if session != self.saved_session && session.save(&self.session_path).is_ok() {
            self.saved_session = session;
        }
    }
}

impl eframe::App for ChrustApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.manage_keyboard_focus(ctx);
        for command in shortcuts::take_from_egui(ctx) {
            self.run_command(command, ctx);
        }
        self.run_events(ctx);
        self.sync_from_shared();
        self.show_active_tab();
        self.blocked_count = self.shield.blocked_count();
        self.cookies_rejected = self.shield.cookies_rejected_count();
        self.shield_enabled = self.shield.is_enabled();

        // Cada zona de la ventana vive en su fichero dentro de `ui/`.
        let mut actions = Actions::default();
        ui::tabstrip::show(self, ctx, &mut actions);
        let toolbar_rect = ui::toolbar::show(self, ctx, &mut actions);
        let status_rect = ui::status::show(self, ctx);
        ui::dividers(ctx, toolbar_rect, status_rect);
        let content_rect = ui::content::show(self, ctx, &mut actions);
        self.sync_webviews(frame, content_rect);
        ui::window::resize_edges(ctx);

        let Actions {
            navigate_to,
            go_back,
            go_forward,
            reload,
            go_home,
            toggle_shield,
            toggle_settings,
            new_settings,
            new_tab,
            select_tab,
            close_tab,
        } = actions;

        if let Some(settings) = new_settings {
            self.apply_settings(settings);
        }

        // ---------- Pestañas ----------
        if let Some(id) = select_tab {
            self.switch_tab(|tabs| tabs.activate(id));
        }
        if let Some(id) = close_tab {
            self.close_tab(id, ctx);
        }
        if new_tab {
            self.new_tab(ctx);
        }

        // ---------- Acciones de navegación ----------
        if toggle_shield {
            let enabled = !self.shield_enabled;
            self.set_shield_enabled(enabled);
            self.settings.shield_enabled = enabled;
            self.save_settings();
        }
        if go_back {
            // Desde ajustes, "atrás" vuelve a la página que había.
            if self.settings_open {
                self.close_settings();
            } else {
                self.go_back();
            }
        }
        if go_forward {
            self.go_forward();
        }
        if reload {
            self.reload();
        }
        if go_home {
            self.go_start();
        }
        let typed = navigate_to.is_some();
        if let Some(raw) = navigate_to {
            let target = normalize_url(&raw, self.settings.search_engine);
            self.navigate_to_url(target);
            // Tras Enter el teclado vuelve a la página.
            if !self.settings_open {
                self.focus_page = true;
            }
        }
        if toggle_settings {
            if self.settings_open {
                self.close_settings();
            } else {
                self.open_settings();
            }
        }

        if let Some(id) = self.address_id {
            if typed || go_back || go_forward || reload || go_home {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }

        self.show_active_tab();
        self.save_session();

        // Refresco periódico para sincronizar título/URL/estado de carga.
        let repaint = if self.loading() || self.focus_page {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(350)
        };
        ctx.request_repaint_after(repaint);
    }
}

fn data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("ChrustBrowser")
    } else {
        std::env::temp_dir().join("ChrustBrowser")
    }
}
