//! Estado de la aplicación, navegación y bucle de cada fotograma.

use crate::engine::{SharedNav, ShieldRuntime};
use crate::settings::Settings;
use crate::style::configure_style;
use crate::ui::{self, Actions};
use crate::urls::{normalize_url, path_to_file_url};
use crate::{pages, SETTINGS_URL, START_URL};
use eframe::egui;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wry::{WebContext, WebView};

pub(crate) struct ChrustApp {
    pub(crate) webview: Option<WebView>,
    pub(crate) web_context: WebContext,
    pub(crate) webview_error: Option<String>,
    pub(crate) shared: Arc<Mutex<SharedNav>>,
    pub(crate) shield: Arc<ShieldRuntime>,
    pub(crate) shield_enabled: bool,
    pub(crate) blocked_count: u64,
    pub(crate) cookies_rejected: u64,
    pub(crate) shield_notice: Option<String>,

    pub(crate) initial_target: String,
    pub(crate) home_file_url: String,

    pub(crate) address: String,
    pub(crate) address_dirty: bool,
    pub(crate) address_id: Option<egui::Id>,
    pub(crate) select_address: bool,

    pub(crate) settings: Settings,
    pub(crate) settings_path: PathBuf,
    pub(crate) settings_open: bool,
    pub(crate) settings_error: Option<String>,
    /// Texto del campo "página de inicio" mientras se edita.
    pub(crate) home_draft: String,
    pub(crate) start_path: PathBuf,

    pub(crate) current_url: String,
    pub(crate) last_observed_url: String,
    pub(crate) page_title: String,
    pub(crate) loading: bool,

    pub(crate) suppress_poll_until: Option<Instant>,
    pub(crate) applied_bounds: Option<(f32, f32, f32, f32)>,
}

impl ChrustApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_style(&cc.egui_ctx);

        let data_root = data_root();
        let _ = fs::create_dir_all(&data_root);

        // Página de inicio local servida como file:// para que el WebView la muestre.
        let start_path = data_root.join("start.html");
        let settings_path = data_root.join("settings.json");
        let settings = Settings::load(&settings_path);
        let start_html = pages::start_page_html(settings.search_engine);
        let home_file_url = match fs::write(&start_path, start_html) {
            Ok(()) => path_to_file_url(&start_path),
            Err(_) => "https://www.google.com/".to_string(),
        };

        let initial_target = std::env::args()
            .skip(1)
            .find(|arg| !arg.trim().is_empty())
            .map(|arg| normalize_url(&arg, settings.search_engine))
            .filter(|url| url != SETTINGS_URL)
            .unwrap_or_else(|| {
                if settings.home_page.is_empty() {
                    START_URL.to_string()
                } else {
                    settings.home_page.clone()
                }
            });

        let (address, current_url, last_observed_url, page_title) = if initial_target == START_URL {
            (
                START_URL.to_string(),
                START_URL.to_string(),
                START_URL.to_string(),
                "Inicio".to_string(),
            )
        } else {
            (
                initial_target.clone(),
                initial_target.clone(),
                initial_target.clone(),
                "Cargando…".to_string(),
            )
        };

        let webview_data_dir = data_root.join("WebView2");
        let _ = fs::create_dir_all(&webview_data_dir);
        let web_context = WebContext::new(Some(webview_data_dir));
        let shield = Arc::new(ShieldRuntime::new());
        shield
            .enabled
            .store(settings.shield_enabled, Ordering::Relaxed);
        let shield_enabled = shield.is_enabled();

        Self {
            webview: None,
            web_context,
            webview_error: None,
            shared: Arc::new(Mutex::new(SharedNav {
                loading: true,
                ..Default::default()
            })),
            shield,
            shield_enabled,
            blocked_count: 0,
            cookies_rejected: 0,
            shield_notice: None,
            initial_target,
            home_file_url,
            address,
            address_dirty: false,
            address_id: None,
            select_address: false,
            home_draft: settings.home_page.clone(),
            settings,
            settings_path,
            settings_open: false,
            settings_error: None,
            start_path,
            current_url,
            last_observed_url,
            page_title,
            loading: true,
            suppress_poll_until: None,
            applied_bounds: None,
        }
    }

    /// WebView2 es una ventana hija que se queda con el teclado: al pulsar en la
    /// interfaz hay que devolvérselo a la ventana principal para poder escribir.
    fn manage_keyboard_focus(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(webview) = self.webview.as_ref() {
                let _ = webview.focus_parent();
            }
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

    pub(crate) fn map_observed_url(&self, raw: &str) -> Option<String> {
        if raw.is_empty() || raw == "about:blank" || raw.starts_with("data:") {
            return None;
        }
        if raw == START_URL || raw.starts_with(&self.home_file_url) {
            return Some(START_URL.to_string());
        }
        Some(raw.to_string())
    }

    pub(crate) fn apply_url(&mut self, url: String) {
        self.last_observed_url = url.clone();
        self.current_url = url.clone();
        if !self.address_dirty && !self.settings_open {
            self.address = url;
        }
    }

    pub(crate) fn enter_navigation_state(&mut self, url: String, title: String) {
        self.apply_url(url);
        self.address_dirty = false;
        self.page_title = title;
        self.loading = true;
        self.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1800));
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
            shared.url = None;
            shared.title = None;
        }
    }

    /// Dirección y título que se enseñan: los de ajustes si están abiertos.
    pub(crate) fn display_url(&self) -> &str {
        if self.settings_open {
            SETTINGS_URL
        } else {
            &self.current_url
        }
    }

    pub(crate) fn display_title(&self) -> &str {
        if self.settings_open {
            "Ajustes"
        } else {
            &self.page_title
        }
    }

    pub(crate) fn open_settings(&mut self) {
        self.settings_open = true;
        self.address_dirty = false;
        self.address = SETTINGS_URL.to_string();
        self.home_draft = self.settings.home_page.clone();
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.set_visible(false);
            let _ = webview.focus_parent();
        }
    }

    pub(crate) fn close_settings(&mut self) {
        if !self.settings_open {
            return;
        }
        self.settings_open = false;
        self.address_dirty = false;
        self.address = self.current_url.clone();
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.set_visible(true);
        }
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
            if fs::write(&self.start_path, html).is_ok() && self.current_url == START_URL {
                self.reload();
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

    /// El botón de inicio lleva a la página elegida en ajustes.
    fn go_start(&mut self) {
        if self.settings.home_page.is_empty() {
            self.go_home();
        } else {
            self.navigate_to_url(self.settings.home_page.clone());
        }
    }

    /// Carga la página de inicio propia de Chrust.
    pub(crate) fn go_home(&mut self) {
        self.close_settings();
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.load_url(&self.home_file_url);
        }
        self.enter_navigation_state(START_URL.to_string(), "Inicio".to_string());
    }

    pub(crate) fn navigate_to_url(&mut self, target: String) {
        if target == SETTINGS_URL {
            self.open_settings();
            return;
        }
        self.close_settings();
        if target == START_URL {
            self.go_home();
            return;
        }
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.load_url(&target);
        }
        self.enter_navigation_state(target, "Cargando…".to_string());
    }

    pub(crate) fn go_back(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.go_back();
        }
        self.loading = true;
        self.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1200));
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    pub(crate) fn go_forward(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.go_forward();
        }
        self.loading = true;
        self.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1200));
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    pub(crate) fn reload(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.reload();
        }
        self.loading = true;
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    pub(crate) fn sync_from_shared(&mut self) {
        let mut new_url = None;
        let mut new_title = None;
        let mut queued_url = None;

        if let Ok(mut shared) = self.shared.lock() {
            new_url = shared.url.take();
            new_title = shared.title.take();
            self.loading = shared.loading;
            queued_url = shared.queued_url.take();
        }

        if let Some(raw) = new_url {
            if let Some(url) = self.map_observed_url(&raw) {
                if url != self.current_url || url != self.last_observed_url {
                    self.apply_url(url);
                }
            }
        }

        if let Some(title) = new_title {
            let trimmed = title.trim();
            if !trimmed.is_empty() {
                self.page_title = trimmed.to_string();
            }
        }

        if let Some(url) = queued_url {
            if url.starts_with("http://") || url.starts_with("https://") {
                self.navigate_to_url(url);
            }
        }

        // Sincroniza cambios de URL que no recargan el documento (SPA como YouTube).
        let now = Instant::now();
        let suppressed = self
            .suppress_poll_until
            .map(|until| now < until)
            .unwrap_or(false);

        if !suppressed {
            self.suppress_poll_until = None;
            let webview_url = self.webview.as_ref().and_then(|webview| webview.url().ok());

            if let Some(raw) = webview_url {
                if let Some(url) = self.map_observed_url(&raw) {
                    if url != self.last_observed_url {
                        self.apply_url(url);
                    }
                }
            }
        }
    }
}

impl eframe::App for ChrustApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.manage_keyboard_focus(ctx);
        self.sync_from_shared();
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
        self.sync_webview(ctx, frame, content_rect);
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
        } = actions;

        if let Some(settings) = new_settings {
            self.apply_settings(settings);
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
        if let Some(raw) = navigate_to {
            let target = normalize_url(&raw, self.settings.search_engine);
            self.navigate_to_url(target);
            // Tras Enter el teclado vuelve a la página.
            if !self.settings_open {
                if let Some(webview) = self.webview.as_ref() {
                    let _ = webview.focus();
                }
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
            if navigate_to_occurred(&go_back, &go_forward, &reload, &go_home) {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }

        // Refresco periódico para sincronizar título/URL/estado de carga.
        let repaint = if self.loading {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(350)
        };
        ctx.request_repaint_after(repaint);
    }
}

fn navigate_to_occurred(go_back: &bool, go_forward: &bool, reload: &bool, go_home: &bool) -> bool {
    *go_back || *go_forward || *reload || *go_home
}

fn data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("ChrustBrowser")
    } else {
        std::env::temp_dir().join("ChrustBrowser")
    }
}
