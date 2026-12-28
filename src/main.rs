// En builds de release para Windows no abrir la ventana de consola.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod blocker;
mod pages;

use blocker::{Blocker, ResourceKind};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Layout, Margin, RichText, Rounding, Sense, Stroke, TextStyle,
};
use std::f32::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2WebResourceRequest, ICoreWebView2WebResourceRequestedEventArgs,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
};
use webview2_com::{
    take_pwstr, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    WebResourceRequestedEventHandler,
};
use windows_core::{w, HSTRING, PWSTR};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewExtWindows,
};

const START_URL: &str = "chrust://inicio";

// ---------------------------------------------------------------------------
// Paleta y tipografías de la interfaz
// ---------------------------------------------------------------------------
const BG: Color32 = Color32::from_rgb(9, 11, 18);
const TAB_BAR: Color32 = Color32::from_rgb(10, 12, 19);
const PANEL_BG: Color32 = Color32::from_rgb(16, 19, 29);
const SURFACE: Color32 = Color32::from_rgb(24, 28, 42);
const SURFACE_HOVER: Color32 = Color32::from_rgb(34, 40, 60);
const BORDER: Color32 = Color32::from_rgb(38, 43, 62);
const ADDRESS_BG: Color32 = Color32::from_rgb(11, 13, 21);
const ACCENT: Color32 = Color32::from_rgb(255, 96, 128);
const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 122, 150);
const ACCENT_PRESSED: Color32 = Color32::from_rgb(230, 76, 106);
const ACCENT_SOFT: Color32 = Color32::from_rgb(255, 158, 182);
const TEXT: Color32 = Color32::from_rgb(236, 239, 247);
const MUTED: Color32 = Color32::from_rgb(140, 146, 170);
const GREEN: Color32 = Color32::from_rgb(116, 228, 168);
const SHIELD_ON_BG: Color32 = Color32::from_rgb(18, 44, 34);
const SHIELD_ON_BG_HOVER: Color32 = Color32::from_rgb(24, 60, 46);
const SHIELD_ON_FG: Color32 = Color32::from_rgb(152, 238, 190);
const SHIELD_ON_BORDER: Color32 = Color32::from_rgb(40, 104, 74);
const SHIELD_ON_BORDER_HOVER: Color32 = Color32::from_rgb(58, 132, 98);
const GREEN_DIM: Color32 = Color32::from_rgb(92, 190, 138);

static ICON_FONT_OK: AtomicBool = AtomicBool::new(false);

// Glifos de Segoe MDL2 Assets (iconos nativos de Windows 10/11)
const ICON_BACK: &str = "\u{E72B}";
const ICON_FORWARD: &str = "\u{E72A}";
const ICON_REFRESH: &str = "\u{E72C}";
const ICON_HOME: &str = "\u{E80F}";
const ICON_LOCK: &str = "\u{E72E}";
const FALLBACK_BACK: &str = "‹";
const FALLBACK_FORWARD: &str = "›";
const FALLBACK_REFRESH: &str = "↻";
const FALLBACK_HOME: &str = "⌂";
const FALLBACK_LOCK: &str = "•";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Chrust Browser")
            .with_icon(Arc::new(app_icon()))
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([860.0, 520.0]),
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Chrust Browser",
        options,
        Box::new(|cc| Ok(Box::new(ChrustApp::new(cc)))),
    )
}

/// Estado compartido entre los callbacks del WebView2 y el bucle de la interfaz.
#[derive(Default)]
struct SharedNav {
    url: Option<String>,
    title: Option<String>,
    loading: bool,
    queued_url: Option<String>,
}

/// Estado del bloqueador (Chrust Shield) compartido entre la interfaz y los
/// callbacks nativos de WebView2. Todo se protege con atómicos o mutex cortos.
struct ShieldRuntime {
    enabled: AtomicBool,
    blocked: AtomicU64,
    cookies_rejected: AtomicU64,
    /// URL de la página actual (para distinguir first-party de third-party).
    page_url: Mutex<String>,
    /// Identificador del script cosmético registrado en WebView2.
    script_id: Mutex<Option<String>>,
    rules: Blocker,
}

impl ShieldRuntime {
    fn new() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            blocked: AtomicU64::new(0),
            cookies_rejected: AtomicU64::new(0),
            page_url: Mutex::new(String::new()),
            script_id: Mutex::new(None),
            rules: Blocker::with_default_rules(),
        }
    }

    fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    fn cookies_rejected_count(&self) -> u64 {
        self.cookies_rejected.load(Ordering::Relaxed)
    }

    fn current_page(&self) -> String {
        self.page_url
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

struct ChrustApp {
    webview: Option<WebView>,
    web_context: WebContext,
    webview_error: Option<String>,
    shared: Arc<Mutex<SharedNav>>,
    shield: Arc<ShieldRuntime>,
    shield_enabled: bool,
    blocked_count: u64,
    cookies_rejected: u64,
    shield_notice: Option<String>,

    initial_target: String,
    home_file_url: String,

    address: String,
    address_dirty: bool,
    address_id: Option<egui::Id>,

    current_url: String,
    last_observed_url: String,
    page_title: String,
    loading: bool,

    suppress_poll_until: Option<Instant>,
    applied_bounds: Option<(f32, f32, f32, f32)>,
}

impl ChrustApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_style(&cc.egui_ctx);

        let data_root = data_root();
        let _ = fs::create_dir_all(&data_root);

        // Página de inicio local servida como file:// para que el WebView la muestre.
        let start_path = data_root.join("start.html");
        let home_file_url = match fs::write(&start_path, pages::START_PAGE_HTML) {
            Ok(()) => path_to_file_url(&start_path),
            Err(_) => "https://www.google.com/".to_string(),
        };

        let initial_target = std::env::args()
            .skip(1)
            .find(|arg| !arg.trim().is_empty())
            .map(|arg| normalize_url(&arg))
            .unwrap_or_else(|| START_URL.to_string());

        let (address, current_url, last_observed_url, page_title) =
            if initial_target == START_URL {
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
            current_url,
            last_observed_url,
            page_title,
            loading: true,
            suppress_poll_until: None,
            applied_bounds: None,
        }
    }

    fn map_observed_url(&self, raw: &str) -> Option<String> {
        if raw.is_empty() || raw == "about:blank" || raw.starts_with("data:") {
            return None;
        }
        if raw == START_URL || raw.starts_with(&self.home_file_url) {
            return Some(START_URL.to_string());
        }
        Some(raw.to_string())
    }

    fn apply_url(&mut self, url: String) {
        self.last_observed_url = url.clone();
        self.current_url = url.clone();
        if !self.address_dirty {
            self.address = url;
        }
    }

    fn enter_navigation_state(&mut self, url: String, title: String) {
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

    fn go_home(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.load_url(&self.home_file_url);
        }
        self.enter_navigation_state(START_URL.to_string(), "Inicio".to_string());
    }

    fn navigate_to_url(&mut self, target: String) {
        if target == START_URL {
            self.go_home();
            return;
        }
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.load_url(&target);
        }
        self.enter_navigation_state(target, "Cargando…".to_string());
    }

    fn go_back(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.go_back();
        }
        self.loading = true;
        self.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1200));
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    fn go_forward(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.go_forward();
        }
        self.loading = true;
        self.suppress_poll_until = Some(Instant::now() + Duration::from_millis(1200));
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    fn reload(&mut self) {
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.reload();
        }
        self.loading = true;
        if let Ok(mut shared) = self.shared.lock() {
            shared.loading = true;
        }
    }

    fn create_webview(&mut self, frame: &eframe::Frame, bounds: egui::Rect) -> Result<(), String> {
        let start_target = if self.initial_target == START_URL {
            self.home_file_url.clone()
        } else {
            self.initial_target.clone()
        };

        let nav_shared = self.shared.clone();
        let title_shared = self.shared.clone();
        let load_shared = self.shared.clone();
        let new_window_shared = self.shared.clone();
        let nav_shield = self.shield.clone();
        let load_shield = self.shield.clone();
        let ipc_shield = self.shield.clone();

        // Primero se crea en blanco: el bloqueador (red + cosmético + cookies) se
        // instala antes de cargar la primera página para que ya actúe en ella.
        let builder = WebViewBuilder::new_with_web_context(&mut self.web_context)
            .with_bounds(wry_rect(bounds))
            .with_url("about:blank")
            .with_autoplay(true)
            .with_devtools(true)
            .with_background_color((9, 11, 18, 255))
            .with_ipc_handler(move |request| {
                if ipc_shield.is_enabled()
                    && request.body().trim() == "chrust-shield:cookie"
                {
                    ipc_shield
                        .cookies_rejected
                        .fetch_add(1, Ordering::Relaxed);
                }
            })
            .with_navigation_handler(move |url| {
                if let Ok(mut shared) = nav_shared.lock() {
                    shared.url = Some(url.clone());
                    shared.loading = true;
                }
                if is_web_url(&url) {
                    if let Ok(mut page) = nav_shield.page_url.lock() {
                        *page = url;
                    }
                }
                true
            })
            .with_document_title_changed_handler(move |title| {
                if let Ok(mut shared) = title_shared.lock() {
                    shared.title = Some(title);
                }
            })
            .with_on_page_load_handler(move |event, url| {
                if let Ok(mut shared) = load_shared.lock() {
                    match event {
                        PageLoadEvent::Started => {
                            shared.loading = true;
                            if !url.is_empty() && url != "about:blank" {
                                shared.url = Some(url.clone());
                            }
                        }
                        PageLoadEvent::Finished => {
                            shared.loading = false;
                        }
                    }
                }
                if matches!(event, PageLoadEvent::Started) && is_web_url(&url) {
                    if let Ok(mut page) = load_shield.page_url.lock() {
                        *page = url;
                    }
                }
            })
            .with_new_window_req_handler(move |url, _features| {
                // Las ventanas emergentes (target="_blank") se abren en la misma vista.
                if let Ok(mut shared) = new_window_shared.lock() {
                    shared.queued_url = Some(url);
                }
                NewWindowResponse::Deny
            });

        let webview = builder
            .build_as_child(frame)
            .map_err(|err| format!("{err}"))?;

        // Instalar Chrust Shield antes de la primera navegación real.
        let mut shield_problems: Vec<String> = Vec::new();
        if let Err(err) = install_network_blocker(&webview, &self.shield) {
            shield_problems.push(format!("filtro de red: {err}"));
        }
        match register_shield_script(&webview.webview(), &self.shield) {
            Ok(id) => {
                if let Ok(mut guard) = self.shield.script_id.lock() {
                    *guard = Some(id);
                }
            }
            Err(err) => shield_problems.push(format!("filtro cosmético: {err}")),
        }
        if !shield_problems.is_empty() {
            self.shield_notice = Some(shield_problems.join(" · "));
        }
        if let Ok(mut page) = self.shield.page_url.lock() {
            *page = start_target.clone();
        }
        let _ = webview.load_url(&start_target);

        self.webview = Some(webview);
        self.applied_bounds = Some((
            bounds.left(),
            bounds.top(),
            bounds.width(),
            bounds.height(),
        ));
        Ok(())
    }

    /// Activa o desactiva Chrust Shield en caliente y recarga la página para
    /// aplicar (o retirar) el filtro cosmético y el auto-rechazo de cookies.
    fn set_shield_enabled(&mut self, enabled: bool) {
        self.shield.enabled.store(enabled, Ordering::Relaxed);
        self.shield_enabled = enabled;

        if let Some(webview) = self.webview.as_ref() {
            let core = webview.webview();
            if enabled {
                match register_shield_script(&core, &self.shield) {
                    Ok(id) => {
                        if let Ok(mut guard) = self.shield.script_id.lock() {
                            *guard = Some(id);
                        }
                        self.shield_notice = None;
                    }
                    Err(err) => self.shield_notice = Some(err),
                }
            } else if let Ok(mut guard) = self.shield.script_id.lock() {
                if let Some(id) = guard.take() {
                    let id = HSTRING::from(id);
                    unsafe {
                        let _ = core.RemoveScriptToExecuteOnDocumentCreated(&id);
                    }
                }
            }
            self.reload();
        }
    }

    fn sync_from_shared(&mut self) {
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
            let webview_url = self
                .webview
                .as_ref()
                .and_then(|webview| webview.url().ok());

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
        self.sync_from_shared();
        self.blocked_count = self.shield.blocked_count();
        self.cookies_rejected = self.shield.cookies_rejected_count();
        self.shield_enabled = self.shield.is_enabled();

        let (can_go_back, can_go_forward) = match self.webview.as_ref() {
            Some(webview) => (
                webview.can_go_back().unwrap_or(false),
                webview.can_go_forward().unwrap_or(false),
            ),
            None => (false, false),
        };

        let mut navigate_to: Option<String> = None;
        let mut go_back = false;
        let mut go_forward = false;
        let mut reload = false;
        let mut go_home = false;
        let mut toggle_shield = false;

        let time = ctx.input(|i| i.time);
        let tab_title = truncate_title(&self.page_title, 46);
        let (favicon_letter, favicon_color) = favicon_tile(&self.current_url);
        let is_https = self.current_url.starts_with("https://");
        let shield_enabled = self.shield_enabled;
        let blocked_count = self.blocked_count;
        let cookies_rejected = self.cookies_rejected;
        let loading = self.loading;
        let shield_hover = match &self.shield_notice {
            Some(err) => format!("Aviso de Chrust Shield: {err}"),
            None => format!(
                "Chrust Shield (estilo uBlock Origin)\n{} reglas de red · {} filtros cosméticos\nAuto-rechazo de cookies y salto de anuncios de YouTube activos.\nHaz clic para {}.",
                self.shield.rules.stats.network_rules,
                self.shield.rules.stats.cosmetic_rules,
                if shield_enabled {
                    "desactivar la protección"
                } else {
                    "activar la protección"
                }
            ),
        };

        // ---------- Fila 1: pestaña + estado de protección ----------
        egui::TopBottomPanel::top("tabstrip")
            .exact_height(36.0)
            .frame(
                egui::Frame::none()
                    .fill(TAB_BAR)
                    .inner_margin(Margin {
                        left: 12.0,
                        right: 12.0,
                        top: 6.0,
                        bottom: 0.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Marca de la aplicación
                    let (logo_rect, _) =
                        ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
                    let lp = ui.painter();
                    lp.rect_filled(logo_rect, Rounding::same(7.0), ACCENT);
                    lp.text(
                        logo_rect.center() + egui::vec2(0.0, -0.5),
                        Align2::CENTER_CENTER,
                        "C",
                        bold_font(13.0),
                        Color32::WHITE,
                    );

                    // Pestaña activa (se funde con la barra de herramientas)
                    egui::Frame::none()
                        .fill(PANEL_BG)
                        .rounding(Rounding {
                            nw: 10.0,
                            ne: 10.0,
                            sw: 0.0,
                            se: 0.0,
                        })
                        .inner_margin(Margin {
                            left: 11.0,
                            right: 18.0,
                            top: 6.0,
                            bottom: 6.0,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                let (tile, _) = ui
                                    .allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                                if loading {
                                    paint_spinner(ui, tile.center(), 5.2, ACCENT_SOFT, time);
                                } else {
                                    let p = ui.painter();
                                    p.rect_filled(tile, Rounding::same(5.0), favicon_color);
                                    p.text(
                                        tile.center(),
                                        Align2::CENTER_CENTER,
                                        favicon_letter,
                                        semibold_font(10.5),
                                        Color32::WHITE,
                                    );
                                }
                                ui.label(
                                    RichText::new(tab_title.clone())
                                        .font(semibold_font(13.0))
                                        .color(TEXT),
                                );
                            });
                        });

                    // Lado derecho: versión + interruptor de Chrust Shield
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new("v0.1")
                                .font(semibold_font(11.0))
                                .color(MUTED.gamma_multiply(0.75)),
                        );
                        if shield_pill(
                            ui,
                            shield_enabled,
                            blocked_count,
                            cookies_rejected,
                            &shield_hover,
                        ) {
                            toggle_shield = true;
                        }
                    });
                });
            });

        // ---------- Fila 2: navegación + barra de direcciones ----------
        let toolbar_resp = egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(PANEL_BG)
                    .inner_margin(Margin {
                        left: 12.0,
                        right: 12.0,
                        top: 4.0,
                        bottom: 8.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if nav_button(ui, ICON_BACK, FALLBACK_BACK, "Atrás", can_go_back) {
                        go_back = true;
                    }
                    if nav_button(
                        ui,
                        ICON_FORWARD,
                        FALLBACK_FORWARD,
                        "Adelante",
                        can_go_forward,
                    ) {
                        go_forward = true;
                    }
                    if nav_button(ui, ICON_REFRESH, FALLBACK_REFRESH, "Recargar", true) {
                        reload = true;
                    }
                    if nav_button(ui, ICON_HOME, FALLBACK_HOME, "Inicio", true) {
                        go_home = true;
                    }

                    ui.add_space(4.0);

                    // Barra de direcciones en forma de píldora
                    let field_w = ui.available_width().max(180.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(field_w, 36.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(13.0), ADDRESS_BG);

                    let enter_pressed;
                    let go_clicked;
                    let address_focused;

                    {
                        let inner = rect.shrink2(egui::vec2(12.0, 5.0));
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(inner)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        child.spacing_mut().item_spacing.x = 7.0;

                        let lock_color = if is_https { GREEN } else { MUTED };
                        child.label(
                            RichText::new(icon_or(ICON_LOCK, FALLBACK_LOCK))
                                .font(icon_font_or(13.0))
                                .color(lock_color),
                        );

                        let edit_w = (child.available_width() - 48.0).max(80.0);
                        let response = child.add_sized(
                            [edit_w, 24.0],
                            egui::TextEdit::singleline(&mut self.address)
                                .font(FontId::proportional(15.0))
                                .text_color(TEXT)
                                .hint_text(
                                    RichText::new("Busca en Google o escribe una dirección…")
                                        .color(MUTED.gamma_multiply(0.75)),
                                )
                                .frame(false),
                        );

                        self.address_id = Some(response.id);
                        if response.changed() {
                            self.address_dirty = true;
                        }
                        address_focused = response.has_focus();
                        enter_pressed = response.lost_focus()
                            && child.input(|i| i.key_pressed(egui::Key::Enter));

                        go_clicked = small_accent_button(&mut child, "Ir", 34.0, 26.0);

                        if enter_pressed || go_clicked {
                            self.address_dirty = false;
                            navigate_to = Some(self.address.trim().to_string());
                        } else if response.lost_focus() && self.address_dirty {
                            // El usuario hizo clic fuera sin navegar: restaurar la URL actual.
                            self.address_dirty = false;
                            self.address = self.current_url.clone();
                        }
                    }

                    // Borde de la píldora (y resplandor si tiene el foco)
                    let painter = ui.painter();
                    if address_focused {
                        painter.rect_stroke(
                            rect.expand(2.5),
                            Rounding::same(15.5),
                            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 96, 128, 42)),
                        );
                    }
                    let stroke_color = if address_focused { ACCENT } else { BORDER };
                    painter.rect_stroke(
                        rect,
                        Rounding::same(13.0),
                        Stroke::new(1.0_f32, stroke_color),
                    );
                });
            });

        // Separador inferior de la barra de herramientas.
        let divider_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("chrome_dividers"),
        ));
        let toolbar_rect = toolbar_resp.response.rect;
        divider_painter.hline(
            toolbar_rect.x_range(),
            toolbar_rect.bottom() - 0.5,
            Stroke::new(1.0_f32, BORDER),
        );

        // ---------- Barra de estado (abajo) ----------
        let status_resp = egui::TopBottomPanel::bottom("status")
            .exact_height(27.0)
            .frame(
                egui::Frame::none()
                    .fill(TAB_BAR)
                    .inner_margin(Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 0.0,
                        bottom: 0.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    // Indicador de estado
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                    if loading {
                        let pulse = 0.55 + 0.45 * ((time * 5.0).sin() * 0.5 + 0.5) as f32;
                        ui.painter().circle_filled(
                            dot_rect.center(),
                            3.5,
                            ACCENT.gamma_multiply(pulse),
                        );
                    } else {
                        ui.painter()
                            .circle_filled(dot_rect.center(), 3.5, GREEN_DIM);
                    }
                    ui.add_space(4.0);

                    let label = if let Some(err) = &self.webview_error {
                        format!("Error del motor web: {err}")
                    } else if let Some(notice) = &self.shield_notice {
                        format!("Chrust Shield: {notice}")
                    } else if loading {
                        format!("Cargando…  {}", truncate_title(&self.current_url, 84))
                    } else {
                        format!("Listo  ·  {}", truncate_title(&self.current_url, 84))
                    };
                    ui.label(
                        RichText::new(label)
                            .font(FontId::proportional(12.0))
                            .color(MUTED),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let stats = if shield_enabled {
                            format!(
                                "{} bloqueados · {} cookies rechazados",
                                blocked_count, cookies_rejected
                            )
                        } else {
                            "Protección desactivada".to_string()
                        };
                        let stats_color = if shield_enabled {
                            Color32::from_rgb(120, 170, 150)
                        } else {
                            MUTED.gamma_multiply(0.85)
                        };
                        ui.label(
                            RichText::new(stats)
                                .font(semibold_font(11.5))
                                .color(stats_color),
                        );
                        // Mini escudo vectorial
                        let (shield_rect, _) =
                            ui.allocate_exact_size(egui::vec2(13.0, 13.0), Sense::hover());
                        paint_shield(
                            ui.painter(),
                            shield_rect.center(),
                            12.5,
                            if shield_enabled { GREEN_DIM } else { MUTED },
                            shield_enabled,
                        );
                    });
                });
            });

        let status_rect = status_resp.response.rect;
        divi_painter_line(&divider_painter, status_rect);

        // ---------- Área de la página (la ocupa el WebView2 nativo) ----------
        let mut content_rect = egui::Rect::NOTHING;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| {
                content_rect = ui.available_rect_before_wrap();

                if let Some(err) = &self.webview_error {
                    ui.add_space(70.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No se pudo iniciar el motor de páginas web")
                                .font(bold_font(24.0))
                                .color(ACCENT_SOFT),
                        );
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(
                                "Chrust necesita Microsoft Edge WebView2 Runtime (incluido en Windows 10/11 actualizados).",
                            )
                            .color(TEXT)
                            .size(15.0),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Instálalo desde: https://developer.microsoft.com/microsoft-edge/webview2/",
                            )
                            .color(ACCENT_SOFT)
                            .size(14.0),
                        );
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new(format!("Detalle técnico: {err}"))
                                .monospace()
                                .color(MUTED)
                                .size(12.5),
                        );
                    });
                } else if self.webview.is_none() {
                    ui.centered_and_justified(|ui| {
                        ui.spinner();
                    });
                }
            });

        // ---------- Crear el WebView2 la primera vez ----------
        if self.webview.is_none() && self.webview_error.is_none() {
            if content_rect.width() > 1.0 && content_rect.height() > 1.0 {
                if let Err(err) = self.create_webview(frame, content_rect) {
                    self.webview_error = Some(err);
                    ctx.request_repaint();
                }
            }
        }

        // ---------- Mantener el WebView ajustado al área de contenido ----------
        if self.webview.is_some()
            && content_rect.width() > 1.0
            && content_rect.height() > 1.0
        {
            let tuple = (
                content_rect.left(),
                content_rect.top(),
                content_rect.width(),
                content_rect.height(),
            );
            if self.applied_bounds != Some(tuple) {
                if let Some(webview) = self.webview.as_ref() {
                    if webview.set_bounds(wry_rect(content_rect)).is_ok() {
                        self.applied_bounds = Some(tuple);
                    }
                }
            }
        }

        // ---------- Acciones de navegación ----------
        if toggle_shield {
            let enabled = !self.shield_enabled;
            self.set_shield_enabled(enabled);
        }
        if go_back {
            self.go_back();
        }
        if go_forward {
            self.go_forward();
        }
        if reload {
            self.reload();
        }
        if go_home {
            self.go_home();
        }
        if let Some(raw) = navigate_to {
            let target = normalize_url(&raw);
            self.navigate_to_url(target);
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

// ---------------------------------------------------------------------------
// Widgets y pintura personalizada
// ---------------------------------------------------------------------------

fn font_family(name: &'static str) -> FontFamily {
    FontFamily::Name(name.into())
}

fn semibold_font(size: f32) -> FontId {
    FontId::new(size, font_family("semibold"))
}

fn bold_font(size: f32) -> FontId {
    FontId::new(size, font_family("bold"))
}

fn icon_font(size: f32) -> FontId {
    FontId::new(size, font_family("icons"))
}

fn icon_font_or(size: f32) -> FontId {
    if ICON_FONT_OK.load(Ordering::Relaxed) {
        icon_font(size)
    } else {
        FontId::proportional(size)
    }
}

fn icon_or(icon: &'static str, fallback: &'static str) -> &'static str {
    if ICON_FONT_OK.load(Ordering::Relaxed) {
        icon
    } else {
        fallback
    }
}

/// Botón circular de navegación con icono vectorial (fuente de iconos MDL2).
fn nav_button(
    ui: &mut egui::Ui,
    icon: &'static str,
    fallback: &'static str,
    tooltip: &str,
    enabled: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(34.0, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();

    if pressed {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), SURFACE_HOVER);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), SURFACE);
    }

    let color = if !enabled {
        MUTED.gamma_multiply(0.4)
    } else if hovered {
        Color32::WHITE
    } else {
        TEXT
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon_or(icon, fallback),
        icon_font_or(17.0),
        color,
    );

    if !enabled {
        return false;
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

/// Botón pequeño de acento ("Ir") dentro de la barra de direcciones.
fn small_accent_button(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        ACCENT_PRESSED
    } else if hovered {
        ACCENT_HOVER
    } else {
        ACCENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(8.0), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold_font(12.0),
        Color32::WHITE,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

/// Píldora de estado de Chrust Shield (escudo vectorial + contadores).
fn shield_pill(
    ui: &mut egui::Ui,
    enabled: bool,
    blocked: u64,
    cookies: u64,
    hover_text: &str,
) -> bool {
    let label = if enabled {
        if cookies > 0 {
            format!("{blocked} bloqueados · {cookies} cookies rechazados")
        } else if blocked > 0 {
            format!("{blocked} bloqueados")
        } else {
            "Chrust Shield activo".to_string()
        }
    } else {
        "Protección desactivada".to_string()
    };

    let font = semibold_font(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), Color32::WHITE);
    let width = 34.0 + galley.size().x + 13.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 26.0), Sense::click());
    let hovered = response.hovered();

    let (fill, border, fg, shield_color, check) = if enabled {
        if hovered {
            (
                SHIELD_ON_BG_HOVER,
                SHIELD_ON_BORDER_HOVER,
                SHIELD_ON_FG,
                GREEN,
                true,
            )
        } else {
            (SHIELD_ON_BG, SHIELD_ON_BORDER, SHIELD_ON_FG, GREEN, true)
        }
    } else if hovered {
        (SURFACE_HOVER, Color32::from_rgb(70, 78, 104), TEXT, MUTED, false)
    } else {
        (SURFACE, BORDER, MUTED, MUTED, false)
    };

    let painter = ui.painter();
    painter.rect(rect, Rounding::same(13.0), fill, Stroke::new(1.0_f32, border));
    paint_shield(
        painter,
        egui::pos2(rect.left() + 17.0, rect.center().y + 0.2),
        14.0,
        shield_color,
        check,
    );
    painter.text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hover_text)
        .clicked()
}

/// Escudo vectorial (con marca de verificación si `check` es true).
fn paint_shield(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    check: bool,
) {
    let s = size * 0.5;
    let points = vec![
        egui::pos2(center.x - s * 0.86, center.y - s * 0.92),
        egui::pos2(center.x + s * 0.86, center.y - s * 0.92),
        egui::pos2(center.x + s * 0.86, center.y - s * 0.08),
        egui::pos2(center.x + s * 0.70, center.y + s * 0.48),
        egui::pos2(center.x + s * 0.30, center.y + s * 0.86),
        egui::pos2(center.x, center.y + s * 1.04),
        egui::pos2(center.x - s * 0.30, center.y + s * 0.86),
        egui::pos2(center.x - s * 0.70, center.y + s * 0.48),
        egui::pos2(center.x - s * 0.86, center.y - s * 0.08),
    ];
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));

    if check {
        let stroke = Stroke::new((size * 0.15).max(1.4), Color32::from_rgb(12, 24, 19));
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.42, center.y + s * 0.02),
                egui::pos2(center.x - s * 0.08, center.y + s * 0.36),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.08, center.y + s * 0.36),
                egui::pos2(center.x + s * 0.50, center.y - s * 0.30),
            ],
            stroke,
        );
    } else {
        // Escudo desactivado: una diagonal lo tacha.
        let slash = Stroke::new((size * 0.14).max(1.3), PANEL_BG);
        painter.line_segment(
            [
                egui::pos2(center.x - s * 0.62, center.y + s * 0.62),
                egui::pos2(center.x + s * 0.62, center.y - s * 0.62),
            ],
            slash,
        );
    }
}

fn paint_spinner(
    ui: &egui::Ui,
    center: egui::Pos2,
    radius: f32,
    color: Color32,
    time: f64,
) {
    let start = (time * 4.2) as f32 % TAU;
    let sweep = 2.3f32;
    let pts: Vec<egui::Pos2> = (0..=18)
        .map(|i| {
            let a = start + sweep * (i as f32 / 18.0);
            egui::pos2(
                center.x + radius * a.cos(),
                center.y + radius * a.sin(),
            )
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(1.9_f32, color)));
}

fn favicon_tile(url: &str) -> (String, Color32) {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(255, 96, 128),
        Color32::from_rgb(124, 108, 246),
        Color32::from_rgb(66, 153, 255),
        Color32::from_rgb(46, 196, 182),
        Color32::from_rgb(250, 176, 70),
        Color32::from_rgb(240, 98, 146),
        Color32::from_rgb(99, 179, 237),
        Color32::from_rgb(152, 195, 121),
    ];
    let host = if url == START_URL || url.starts_with("chrust://") {
        "chrust".to_string()
    } else {
        url.split("://")
            .nth(1)
            .unwrap_or("")
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_string()
    };
    if host == "chrust" {
        return ("C".to_string(), ACCENT);
    }
    let letter = host
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .unwrap_or('W')
        .to_ascii_uppercase()
        .to_string();
    let mut hash: u32 = 0;
    for b in host.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as u32);
    }
    (letter, COLORS[(hash as usize) % COLORS.len()])
}

fn divi_painter_line(painter: &egui::Painter, status_rect: egui::Rect) {
    painter.hline(
        status_rect.x_range(),
        status_rect.top() + 0.5,
        Stroke::new(1.0_f32, BORDER),
    );
}

fn navigate_to_occurred(go_back: &bool, go_forward: &bool, reload: &bool, go_home: &bool) -> bool {
    *go_back || *go_forward || *reload || *go_home
}

fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Registra en WebView2 el interceptor de peticiones que aplica los filtros de
/// red de Chrust Shield. Las peticiones bloqueadas reciben un 403 vacío.
fn install_network_blocker(
    webview: &WebView,
    shield: &Arc<ShieldRuntime>,
) -> Result<(), String> {
    let core = webview.webview();
    let env = webview.environment();
    let shield = shield.clone();

    let handler = WebResourceRequestedEventHandler::create(Box::new(
        move |_webview: Option<ICoreWebView2>,
              args: Option<ICoreWebView2WebResourceRequestedEventArgs>|
              -> windows_core::Result<()> {
            let Some(args) = args else {
                return Ok(());
            };
            if !shield.is_enabled() {
                return Ok(());
            }

            let kind = unsafe {
                let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT(0);
                args.ResourceContext(&mut context)?;
                resource_kind_for(context)
            };

            let request = unsafe { args.Request()? };
            let mut uri = PWSTR::null();
            unsafe {
                request.Uri(&mut uri)?;
            }
            let uri = take_pwstr(uri);

            // El Referer identifica al documento que origina la petición (útil
            // para `$third-party`, `$domain=` y las excepciones de YouTube).
            let document = request_referer(&request).unwrap_or_else(|| shield.current_page());

            if shield.rules.should_block(&uri, &document, kind) {
                shield.blocked.fetch_add(1, Ordering::Relaxed);
                let reason = HSTRING::from("Forbidden");
                let headers = HSTRING::from(
                    "Content-Type: text/plain\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store",
                );
                let response =
                    unsafe { env.CreateWebResourceResponse(None, 403, &reason, &headers) };
                if let Ok(response) = response {
                    unsafe {
                        let _ = args.SetResponse(&response);
                    }
                }
            }
            Ok(())
        },
    ));

    unsafe {
        core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
            .map_err(|err| format!("{err}"))?;
        let mut token: i64 = 0;
        core.add_WebResourceRequested(&handler, &mut token)
            .map_err(|err| format!("{err}"))?;
    }
    Ok(())
}

/// Registra el script de inicialización (CSS cosmético, scriptlet de YouTube y
/// auto-rechazo de cookies) y devuelve el identificador que WebView2 le asigna.
fn register_shield_script(
    core: &ICoreWebView2,
    shield: &Arc<ShieldRuntime>,
) -> Result<String, String> {
    let script = HSTRING::from(shield.rules.init_script.as_str());
    let core_for_op = core.clone();
    let slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let slot_for_cb = slot.clone();

    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            core_for_op
                .AddScriptToExecuteOnDocumentCreated(&script, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |result, id| {
            if result.is_ok() {
                if let Ok(mut guard) = slot_for_cb.lock() {
                    *guard = Some(id);
                }
            }
            Ok(())
        }),
    )
    .map_err(|err| format!("{err:?}"))?;

    let id = slot.lock().ok().and_then(|mut guard| guard.take());
    id.ok_or_else(|| "WebView2 no devolvió el identificador del script del bloqueador".to_string())
}

fn request_referer(request: &ICoreWebView2WebResourceRequest) -> Option<String> {
    let headers = unsafe { request.Headers().ok()? };
    let mut value = PWSTR::null();
    unsafe {
        headers.GetHeader(w!("Referer"), &mut value).ok()?;
    }
    let text = take_pwstr(value);
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

fn resource_kind_for(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> ResourceKind {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        ResourceKind::Document
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        ResourceKind::Stylesheet
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        ResourceKind::Image
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        ResourceKind::Media
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        ResourceKind::Font
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        ResourceKind::Script
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        ResourceKind::Xhr
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET {
        ResourceKind::WebSocket
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING
        || context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT
    {
        ResourceKind::Ping
    } else {
        ResourceKind::Other
    }
}

// ---------------------------------------------------------------------------
// Estilo y tipografías
// ---------------------------------------------------------------------------

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let win_fonts = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    let read = |name: &str| fs::read(win_fonts.join(name)).ok();

    // Texto principal: Segoe UI (si existe); si no, se mantiene la fuente por defecto.
    if let Some(bytes) = read("segoeui.ttf") {
        fonts
            .font_data
            .insert("chrust_sans".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "chrust_sans".to_owned());
    }
    // Monoespaciada: Consolas.
    if let Some(bytes) = read("consola.ttf") {
        fonts
            .font_data
            .insert("chrust_mono".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "chrust_mono".to_owned());
    }

    let proportional_chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Seminegrita (Segoe UI Semibold) para títulos, pestaña y contadores.
    let mut semibold_chain = Vec::new();
    if let Some(bytes) = read("seguisb.ttf").or_else(|| read("segoeuib.ttf")) {
        fonts.font_data.insert(
            "chrust_semibold".to_owned(),
            FontData::from_owned(bytes),
        );
        semibold_chain.push("chrust_semibold".to_owned());
    }
    semibold_chain.extend(proportional_chain.iter().cloned());
    fonts
        .families
        .insert(font_family("semibold"), semibold_chain.clone());

    // Negrita (Segoe UI Bold) para la marca y los títulos grandes.
    let mut bold_chain = Vec::new();
    if let Some(bytes) = read("segoeuib.ttf") {
        fonts
            .font_data
            .insert("chrust_bold".to_owned(), FontData::from_owned(bytes));
        bold_chain.push("chrust_bold".to_owned());
    } else {
        bold_chain.extend(semibold_chain.iter().cloned());
    }
    bold_chain.extend(proportional_chain.iter().cloned());
    fonts.families.insert(font_family("bold"), bold_chain);

    // Iconos: Segoe MDL2 Assets (Windows 10/11).
    let mut icon_chain = Vec::new();
    if let Some(bytes) = read("segmdl2.ttf").or_else(|| read("SegoeIcons.ttf")) {
        fonts
            .font_data
            .insert("chrust_icons".to_owned(), FontData::from_owned(bytes));
        icon_chain.push("chrust_icons".to_owned());
        ICON_FONT_OK.store(true, Ordering::Relaxed);
    }
    if icon_chain.is_empty() {
        icon_chain = proportional_chain;
        ICON_FONT_OK.store(false, Ordering::Relaxed);
    }
    fonts.families.insert(font_family("icons"), icon_chain);

    ctx.set_fonts(fonts);
}

fn configure_style(ctx: &egui::Context) {
    configure_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = ADDRESS_BG;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT_SOFT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 96, 128, 110);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.bg_fill = SURFACE_HOVER;
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.5));
    ctx.set_style(style);
}

/// Icono de la aplicación (escudo blanco con marca oscura sobre degradado rosa).
fn app_icon() -> egui::IconData {
    fn inside_polygon(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            if ((yi > y) != (yj > y))
                && (x < (xj - xi) * (y - yi) / (yj - yi) + xi)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
    fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let len2 = (vx * vx + vy * vy).max(1e-6);
        let t = ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0);
        let dx = px - (ax + vx * t);
        let dy = py - (ay + vy * t);
        (dx * dx + dy * dy).sqrt()
    }

    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let shield: [(f32, f32); 7] = [
        (18.0, 14.0),
        (46.0, 14.0),
        (46.0, 31.0),
        (42.0, 40.0),
        (32.0, 50.0),
        (22.0, 40.0),
        (18.0, 31.0),
    ];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            // Cuadrado redondeado (SDF) de 64x64 con radio 15.
            let half = 32.0f32;
            let r = 15.0f32;
            let qx = (fx - half).abs() - (half - r);
            let qy = (fy - half).abs() - (half - r);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                + qx.max(qy).min(0.0)
                - r;
            let alpha = ((1.0 - outside).clamp(0.0, 1.0) * 255.0) as u8;
            if alpha == 0 {
                continue;
            }

            // Degradado rosa -> melocotón.
            let t = ((fx / 64.0) * 0.62 + (fy / 64.0) * 0.38).clamp(0.0, 1.0);
            let (c1, c2) = ((255.0f32, 96.0f32, 128.0f32), (255.0, 170.0, 120.0));
            let mut rr = c1.0 + (c2.0 - c1.0) * t;
            let mut gg = c1.1 + (c2.1 - c1.1) * t;
            let mut bb = c1.2 + (c2.2 - c1.2) * t;

            if inside_polygon(fx, fy, &shield) {
                rr = 255.0;
                gg = 255.0;
                bb = 255.0;
                let d1 = dist_to_segment(fx, fy, 26.0, 31.5, 30.5, 36.0);
                let d2 = dist_to_segment(fx, fy, 30.5, 36.0, 38.5, 26.5);
                if d1.min(d2) < 2.3 {
                    rr = 34.0;
                    gg = 22.0;
                    bb = 38.0;
                }
            }

            let i = (y * size + x) * 4;
            rgba[i] = rr.round() as u8;
            rgba[i + 1] = gg.round() as u8;
            rgba[i + 2] = bb.round() as u8;
            rgba[i + 3] = alpha;
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("ChrustBrowser")
    } else {
        std::env::temp_dir().join("ChrustBrowser")
    }
}

fn path_to_file_url(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file:///");
    for byte in normalized.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '/' | ':' | '-' | '_' | '.' | '~') {
            url.push(ch);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn wry_rect(rect: egui::Rect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.left() as f64, rect.top() as f64).into(),
        size: LogicalSize::new(rect.width() as f64, rect.height() as f64).into(),
    }
}

fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return START_URL.to_string();
    }

    let lower = trimmed.to_lowercase();
    if lower == START_URL || lower == "chrust://" || lower.starts_with("chrust://") {
        return START_URL.to_string();
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return trimmed.to_string();
    }
    if lower.starts_with("file://") || lower.starts_with("about:") {
        return trimmed.to_string();
    }

    let looks_like_url = !trimmed.contains(char::is_whitespace)
        && (lower.starts_with("localhost")
            || trimmed.contains('.')
            || trimmed.contains("://"));

    if looks_like_url {
        if lower.starts_with("localhost") || lower.starts_with("127.0.0.1") {
            format!("http://{trimmed}")
        } else if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        }
    } else {
        format!(
            "https://www.google.com/search?q={}",
            percent_encode_query(trimmed)
        )
    }
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn truncate_title(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
