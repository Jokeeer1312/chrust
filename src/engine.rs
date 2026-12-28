//! Motor web: WebView2, estado compartido con sus callbacks y enganche del bloqueador.

use crate::app::ChrustApp;
use crate::blocker::{Blocker, ResourceKind};
use crate::urls::is_web_url;
use crate::START_URL;
use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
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
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder, WebViewExtWindows};

/// Estado compartido entre los callbacks del WebView2 y el bucle de la interfaz.
#[derive(Default)]
pub(crate) struct SharedNav {
    pub(crate) url: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) loading: bool,
    pub(crate) queued_url: Option<String>,
}

/// Estado del bloqueador (Chrust Shield) compartido entre la interfaz y los
/// callbacks nativos de WebView2. Todo se protege con atómicos o mutex cortos.
pub(crate) struct ShieldRuntime {
    pub(crate) enabled: AtomicBool,
    pub(crate) blocked: AtomicU64,
    pub(crate) cookies_rejected: AtomicU64,
    /// URL de la página actual (para distinguir first-party de third-party).
    pub(crate) page_url: Mutex<String>,
    /// Identificador del script cosmético registrado en WebView2.
    pub(crate) script_id: Mutex<Option<String>>,
    pub(crate) rules: Blocker,
}

impl ShieldRuntime {
    pub(crate) fn new() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            blocked: AtomicU64::new(0),
            cookies_rejected: AtomicU64::new(0),
            page_url: Mutex::new(String::new()),
            script_id: Mutex::new(None),
            rules: Blocker::with_default_rules(),
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    pub(crate) fn cookies_rejected_count(&self) -> u64 {
        self.cookies_rejected.load(Ordering::Relaxed)
    }

    pub(crate) fn current_page(&self) -> String {
        self.page_url
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl ChrustApp {
    pub(crate) fn create_webview(
        &mut self,
        frame: &eframe::Frame,
        bounds: egui::Rect,
    ) -> Result<(), String> {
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
                if ipc_shield.is_enabled() && request.body().trim() == "chrust-shield:cookie" {
                    ipc_shield.cookies_rejected.fetch_add(1, Ordering::Relaxed);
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
        if self.shield.is_enabled() {
            match register_shield_script(&webview.webview(), &self.shield) {
                Ok(id) => {
                    if let Ok(mut guard) = self.shield.script_id.lock() {
                        *guard = Some(id);
                    }
                }
                Err(err) => shield_problems.push(format!("filtro cosmético: {err}")),
            }
        }
        if !shield_problems.is_empty() {
            self.shield_notice = Some(shield_problems.join(" · "));
        }
        if let Ok(mut page) = self.shield.page_url.lock() {
            *page = start_target.clone();
        }
        let _ = webview.load_url(&start_target);

        self.webview = Some(webview);
        self.applied_bounds = Some((bounds.left(), bounds.top(), bounds.width(), bounds.height()));
        Ok(())
    }

    /// Activa o desactiva Chrust Shield en caliente y recarga la página para
    /// aplicar (o retirar) el filtro cosmético y el auto-rechazo de cookies.
    pub(crate) fn set_shield_enabled(&mut self, enabled: bool) {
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
}

/// Registra en WebView2 el interceptor de peticiones que aplica los filtros de
/// red de Chrust Shield. Las peticiones bloqueadas reciben un 403 vacío.
fn install_network_blocker(webview: &WebView, shield: &Arc<ShieldRuntime>) -> Result<(), String> {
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

pub(crate) fn wry_rect(rect: egui::Rect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.left() as f64, rect.top() as f64).into(),
        size: LogicalSize::new(rect.width() as f64, rect.height() as f64).into(),
    }
}

impl ChrustApp {
    /// Crea el WebView2 la primera vez y lo mantiene ajustado al área de contenido.
    pub(crate) fn sync_webview(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        content_rect: egui::Rect,
    ) {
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
        if self.webview.is_some() && content_rect.width() > 1.0 && content_rect.height() > 1.0 {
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
    }
}
