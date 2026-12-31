//! Motor web: WebView2, estado compartido con sus callbacks y enganche del bloqueador.

use crate::blocker::{is_excepted, script_for, script_with_exceptions, Blocker, ResourceKind};
use crate::profile;
use crate::style::pal;
use crate::shortcuts::{command_for, Command};
use crate::tabs::Tab;
use crate::urls::is_web_url;
use eframe::egui;
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::cell::{Cell, RefCell};
use std::num::NonZeroIsize;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2DownloadOperation, ICoreWebView2WebResourceRequest,
    ICoreWebView2_15, ICoreWebView2_4, ICoreWebView2WebResourceRequestedEventArgs,
    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, DownloadStartingEventHandler,
    FaviconChangedEventHandler, GetFaviconCompletedHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
    WindowCloseRequestedEventHandler, ZoomFactorChangedEventHandler,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_core::{w, Interface, HSTRING, PWSTR};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{
    NewWindowFeatures, NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

/// Estado compartido entre los callbacks del WebView2 y el bucle de la interfaz.
#[derive(Default)]
pub(crate) struct SharedNav {
    pub(crate) url: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) loading: bool,
    pub(crate) committed: bool,
}

/// Estado del bloqueador (Chrust Shield) compartido entre la interfaz y los
/// callbacks nativos de WebView2. Todo se protege con atómicos o mutex cortos.
pub(crate) struct ShieldRuntime {
    pub(crate) enabled: AtomicBool,
    pub(crate) blocked: AtomicU64,
    pub(crate) cookies_rejected: AtomicU64,
    pub(crate) reject_cookies: AtomicBool,
    pub(crate) rules: Blocker,
    /// Sitios en los que no actúa.
    pub(crate) exceptions: Mutex<Vec<String>>,
}

impl ShieldRuntime {
    pub(crate) fn new() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            blocked: AtomicU64::new(0),
            cookies_rejected: AtomicU64::new(0),
            reject_cookies: AtomicBool::new(true),
            rules: Blocker::with_default_rules(),
            exceptions: Mutex::default(),
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub(crate) fn exceptions(&self) -> Vec<String> {
        self.exceptions
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub(crate) fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    pub(crate) fn cookies_rejected_count(&self) -> u64 {
        self.cookies_rejected.load(Ordering::Relaxed)
    }
}

/// Un WebView2 en marcha: el de una pestaña.
pub(crate) struct View {
    pub(crate) webview: WebView,
    /// Identificador del script cosmético registrado en este WebView2.
    script_id: Option<String>,
    pub(crate) bounds: Option<egui::Rect>,
    pub(crate) visible: bool,
}

/// Lo que los callbacks de WebView2 le piden a la aplicación. Se atiende en el
/// siguiente fotograma: desde dentro de un callback no se puede tocar la lista.
pub(crate) enum Event {
    Command(Command),
    /// Ventana emergente o enlace en pestaña nueva, ya con su WebView2.
    Popup(Box<Tab>),
    /// La página ha llamado a `window.close()`.
    Close(u64),
    Problem(String),
    /// Ha empezado una descarga en la pestaña indicada.
    Download(u64, ICoreWebView2DownloadOperation),
    /// Descarga pedida desde una pestaña recién abierta: hay que repetirla en
    /// la de origen. WebView2 guarda el fichero, pero nunca informa del avance.
    Redownload(u64, String),
    /// Icono de una pestaña: dirección de la página y PNG.
    Favicon(u64, String, Vec<u8>),
    /// Lo que se ha pulsado en la página de inicio de Chrust.
    Start(StartRequest),
    /// El zoom de una pestaña ha cambiado.
    Zoom(u64, u32),
    /// WebView2 ha terminado de borrar datos.
    Cleared(bool),
}

/// Peticiones de la página de inicio.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StartRequest {
    /// Quitar el acceso de ese sitio.
    Hide(String),
    /// Volver a poner el último quitado.
    Undo,
    Customize,
}

impl StartRequest {
    /// `None` si el mensaje no se entiende o no viene de la página de inicio:
    /// ninguna otra web puede cambiar nada.
    fn from_message(source: &str, start_url: &str, message: &str) -> Option<Self> {
        let page = source.split(['?', '#']).next()?;
        if !start_url.starts_with("file:///") || !page.eq_ignore_ascii_case(start_url) {
            return None;
        }
        match message.strip_prefix("chrust-inicio:")? {
            "deshacer" => Some(Self::Undo),
            "personalizar" => Some(Self::Customize),
            other => {
                let site = other.strip_prefix("quitar:")?;
                (!site.is_empty() && site.len() < 256).then(|| Self::Hide(site.to_string()))
            }
        }
    }
}

/// Lo necesario para crear pestañas, también desde dentro de un callback.
pub(crate) struct Factory {
    /// Ventana principal (HWND), de la que cuelgan los WebView2.
    pub(crate) parent: Cell<isize>,
    /// Zona de la página, en puntos.
    pub(crate) area: Cell<egui::Rect>,
    pub(crate) events: RefCell<Vec<Event>>,
    pub(crate) shield: Arc<ShieldRuntime>,
    pub(crate) ctx: egui::Context,
    /// Dirección `file://` de la página de inicio.
    start_url: String,
    next_id: Cell<u64>,
    /// Guardar contraseñas y autorrellenar formularios.
    pub(crate) autofill: Cell<(bool, bool)>,
}

impl Factory {
    pub(crate) fn new(shield: Arc<ShieldRuntime>, ctx: egui::Context, start_url: String) -> Self {
        Self {
            parent: Cell::new(0),
            area: Cell::new(egui::Rect::NOTHING),
            events: RefCell::default(),
            shield,
            ctx,
            start_url,
            next_id: Cell::new(1),
            autofill: Cell::new((true, true)),
        }
    }

    pub(crate) fn new_id(&self) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    pub(crate) fn send(&self, event: Event) {
        self.events.borrow_mut().push(event);
        self.ctx.request_repaint();
    }
}

/// La ventana principal como la pide wry.
struct Parent(isize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
        // SAFETY: es la ventana principal, que vive más que sus pestañas.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

/// Crea el WebView2 de una pestaña. Sin `target` queda sin navegar, que es como
/// lo exige WebView2 para entregarlo como ventana emergente.
pub(crate) fn build_view(
    factory: &Rc<Factory>,
    builder: WebViewBuilder<'_>,
    id: u64,
    shared: &Arc<Mutex<SharedNav>>,
    target: Option<&str>,
) -> Result<View, String> {
    let shield = factory.shield.clone();
    // Dirección de esta pestaña, para distinguir first-party de third-party.
    let page = Arc::new(Mutex::new(target.unwrap_or_default().to_string()));

    let nav_shared = shared.clone();
    let title_shared = shared.clone();
    let load_shared = shared.clone();
    let nav_page = page.clone();
    let load_page = page.clone();
    let ipc_shield = shield.clone();
    let popup_factory = factory.clone();
    let area = factory.area.get();

    // Primero se crea en blanco: el bloqueador (red + cosmético + cookies) se
    // instala antes de cargar la primera página para que ya actúe en ella.
    let webview = builder
        .with_bounds(wry_rect(area))
        .with_autoplay(true)
        .with_devtools(true)
        .with_focused(false)
        // Ctrl +, Ctrl - y Ctrl 0. Buscar, imprimir y el menú contextual ya
        // vienen activados en WebView2.
        .with_hotkeys_zoom(true)
        .with_background_color({
            let bg = pal().bg;
            (bg.r(), bg.g(), bg.b(), 255)
        })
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
                if let Ok(mut page) = nav_page.lock() {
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
                            shared.committed = true;
                            shared.url = Some(url.clone());
                        }
                    }
                    PageLoadEvent::Finished => {
                        shared.loading = false;
                    }
                }
            }
            if matches!(event, PageLoadEvent::Started) && is_web_url(&url) {
                if let Ok(mut page) = load_page.lock() {
                    *page = url;
                }
            }
        })
        .with_new_window_req_handler(move |url, features| {
            open_popup(&popup_factory, id, url, features)
        })
        .build_as_child(&Parent(factory.parent.get()))
        .map_err(|err| format!("{err}"))?;

    // Instalar Chrust Shield antes de la primera navegación real.
    let mut problems: Vec<String> = Vec::new();
    if let Err(err) = install_network_blocker(&webview, &shield, page) {
        problems.push(format!("filtro de red: {err}"));
    }
    let mut script_id = None;
    if shield.is_enabled() {
        match register_shield_script(&webview.webview(), &shield) {
            Ok(id) => script_id = Some(id),
            Err(err) => problems.push(format!("filtro cosmético: {err}")),
        }
    }
    if let Err(err) = install_window_events(&webview, factory, id) {
        problems.push(format!("atajos: {err}"));
    }
    if !problems.is_empty() {
        factory.send(Event::Problem(problems.join(" · ")));
    }
    // Sin `target` es una ventana emergente.
    let popup = target.is_none().then(|| shared.clone());
    if let Err(err) = install_downloads(&webview, factory, id, popup) {
        problems_late(factory, format!("descargas: {err}"));
    }
    // Sin iconos se puede navegar: con un WebView2 antiguo no se avisa.
    let _ = install_favicons(&webview, factory, id);
    if let Err(err) = install_start_messages(&webview, factory) {
        problems_late(factory, format!("página de inicio: {err}"));
    }
    let (passwords, forms) = factory.autofill.get();
    if let Err(err) = profile::set_autofill(&webview.webview(), passwords, forms) {
        problems_late(factory, err);
    }
    if let Some(target) = target {
        let _ = webview.load_url(target);
    }

    Ok(View {
        webview,
        script_id,
        bounds: Some(area),
        visible: true,
    })
}

fn problems_late(factory: &Factory, text: String) {
    factory.send(Event::Problem(text));
}

/// Escucha a la página de inicio. No pasa por el `ipc` de wry, que descarta
/// los mensajes de direcciones `file://`.
fn install_start_messages(
    webview: &WebView,
    factory: &Rc<Factory>,
) -> windows_core::Result<()> {
    let factory = factory.clone();
    let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut source = PWSTR::null();
        let mut message = PWSTR::null();
        unsafe {
            args.Source(&mut source)?;
        }
        let source = take_pwstr(source);
        // Falla si no es texto: entonces no es para Chrust.
        if unsafe { args.TryGetWebMessageAsString(&mut message) }.is_ok() {
            let message = take_pwstr(message);
            let request = StartRequest::from_message(&source, &factory.start_url, &message);
            if let Some(request) = request {
                factory.send(Event::Start(request));
            }
        }
        Ok(())
    }));
    let mut token: i64 = 0;
    unsafe {
        webview
            .webview()
            .add_WebMessageReceived(&handler, &mut token)
    }
}

/// Pide el icono de la página, en PNG, cada vez que cambia.
fn install_favicons(
    webview: &WebView,
    factory: &Rc<Factory>,
    id: u64,
) -> windows_core::Result<()> {
    let factory = factory.clone();
    let handler = FaviconChangedEventHandler::create(Box::new(move |core, _| {
        let Some(core) = core else {
            return Ok(());
        };
        let mut url = PWSTR::null();
        unsafe {
            core.Source(&mut url)?;
        }
        let url = take_pwstr(url);
        let factory = factory.clone();
        let done = GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
            if let (Ok(()), Some(stream)) = (result, stream) {
                let png = read_stream(&stream);
                if !png.is_empty() {
                    factory.send(Event::Favicon(id, url, png));
                }
            }
            Ok(())
        }));
        unsafe {
            core.cast::<ICoreWebView2_15>()?
                .GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &done)
        }
    }));
    let mut token: i64 = 0;
    unsafe {
        webview
            .webview()
            .cast::<ICoreWebView2_15>()?
            .add_FaviconChanged(&handler, &mut token)
    }
}

/// Lee el flujo entero, con un tope por si acaso.
fn read_stream(stream: &IStream) -> Vec<u8> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 8192];
    while data.len() < 1024 * 1024 {
        let mut read = 0u32;
        let result = unsafe {
            stream.Read(
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                Some(&mut read),
            )
        };
        if result.is_err() || read == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..read as usize]);
    }
    data
}

/// wry acepta las descargas sin enseñar nada: aquí se recogen para la lista.
fn install_downloads(
    webview: &WebView,
    factory: &Rc<Factory>,
    id: u64,
    popup: Option<Arc<Mutex<SharedNav>>>,
) -> Result<(), String> {
    let factory = factory.clone();
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let operation = unsafe { args.DownloadOperation()? };
            let empty = popup
                .as_ref()
                .is_some_and(|shared| shared.lock().is_ok_and(|shared| !shared.committed));
            let mut uri = PWSTR::null();
            unsafe { operation.Uri(&mut uri)? };
            let uri = take_pwstr(uri);
            // Solo lo que se puede volver a pedir: `blob:` y `data:` no.
            if empty && is_web_url(&uri) {
                unsafe { args.SetCancel(true)? };
                factory.send(Event::Redownload(id, uri));
            } else {
                factory.send(Event::Download(id, operation));
            }
        }
        Ok(())
    }));
    let mut token: i64 = 0;
    let mut install = || -> windows_core::Result<()> {
        unsafe {
            webview
                .webview()
                .cast::<ICoreWebView2_4>()?
                .add_DownloadStarting(&handler, &mut token)
        }
    };
    install().map_err(|err| format!("{err}"))
}

/// Las emergentes se abren en una pestaña nueva, pero siguen ligadas a la
/// página que las pide (`window.opener`): sin eso fallan los inicios de sesión.
fn open_popup(
    factory: &Rc<Factory>,
    opener: u64,
    url: String,
    features: NewWindowFeatures,
) -> NewWindowResponse {
    let mut tab = Tab::new(factory.new_id(), url, "");
    tab.opener = Some(opener);
    tab.loading = true;
    let builder = WebViewBuilder::new().with_environment(features.opener.environment);
    match build_view(factory, builder, tab.id, &tab.shared, None) {
        Ok(view) => {
            let webview = view.webview.webview();
            tab.view = Some(view);
            factory.send(Event::Popup(Box::new(tab)));
            NewWindowResponse::Create { webview }
        }
        Err(err) => {
            factory.send(Event::Problem(format!(
                "No se pudo abrir la pestaña: {err}"
            )));
            NewWindowResponse::Deny
        }
    }
}

/// Atajos pulsados con el teclado en la página y `window.close()`.
fn install_window_events(webview: &WebView, factory: &Rc<Factory>, id: u64) -> Result<(), String> {
    let keys = factory.clone();
    let key_handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
        let mut key = 0u32;
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut key)?;
        }
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
            && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        {
            return Ok(());
        }
        // El bit alto de GetKeyState indica que la tecla está pulsada.
        let down = |vk: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(vk.0)) } < 0;
        if let Some(command) = command_for(key, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)) {
            unsafe {
                args.SetHandled(true)?;
            }
            keys.send(Event::Command(command));
        }
        Ok(())
    }));

    let closer = factory.clone();
    let close_handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
        closer.send(Event::Close(id));
        Ok(())
    }));

    let zoom_factory = factory.clone();
    let zoom_handler = ZoomFactorChangedEventHandler::create(Box::new(move |controller, _| {
        let Some(controller) = controller else {
            return Ok(());
        };
        let mut factor = 1.0;
        unsafe {
            controller.ZoomFactor(&mut factor)?;
        }
        zoom_factory.send(Event::Zoom(id, (factor * 100.0).round() as u32));
        Ok(())
    }));

    let mut token: i64 = 0;
    unsafe {
        webview
            .controller()
            .add_AcceleratorKeyPressed(&key_handler, &mut token)
            .map_err(|err| format!("{err}"))?;
        webview
            .webview()
            .add_WindowCloseRequested(&close_handler, &mut token)
            .map_err(|err| format!("{err}"))?;
        webview
            .controller()
            .add_ZoomFactorChanged(&zoom_handler, &mut token)
            .map_err(|err| format!("{err}"))?;
    }
    Ok(())
}

/// Versión del WebView2 instalado.
pub(crate) fn engine_version(webview: &WebView) -> Option<String> {
    let mut version = PWSTR::null();
    unsafe {
        webview
            .environment()
            .BrowserVersionString(&mut version)
            .ok()?;
    }
    Some(take_pwstr(version)).filter(|text| !text.is_empty())
}

impl View {
    /// Pone o quita el filtro cosmético y el auto-rechazo de cookies.
    pub(crate) fn set_shield_script(
        &mut self,
        shield: &Arc<ShieldRuntime>,
        enabled: bool,
    ) -> Result<(), String> {
        let core = self.webview.webview();
        if let Some(id) = self.script_id.take() {
            let id = HSTRING::from(id);
            unsafe {
                let _ = core.RemoveScriptToExecuteOnDocumentCreated(&id);
            }
        }
        if enabled {
            self.script_id = Some(register_shield_script(&core, shield)?);
        }
        Ok(())
    }
}

/// Registra en WebView2 el interceptor de peticiones que aplica los filtros de
/// red de Chrust Shield. Las peticiones bloqueadas reciben un 403 vacío.
fn install_network_blocker(
    webview: &WebView,
    shield: &Arc<ShieldRuntime>,
    page: Arc<Mutex<String>>,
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
            let top = page.lock().map(|guard| guard.clone()).unwrap_or_default();
            if is_excepted(&top, &shield.exceptions()) {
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
            let document = request_referer(&request).unwrap_or(top);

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
    let rules = script_for(
        &shield.rules.init_script,
        shield.reject_cookies.load(Ordering::Relaxed),
    );
    let script = HSTRING::from(script_with_exceptions(
        &rules,
        &shield.exceptions(),
    ));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_manda_la_pagina_de_inicio() {
        const START: &str = "file:///C:/Users/yo/ChrustBrowser/start.html";
        let hide = "chrust-inicio:quitar:a.example";
        let with_hash = format!("{START}#x");
        let from = |source, message| StartRequest::from_message(source, START, message);
        let expected = Some(StartRequest::Hide("a.example".to_string()));
        assert_eq!(from(START, hide), expected);
        assert_eq!(from(&with_hash, hide), expected);
        assert_eq!(from(START, "chrust-inicio:deshacer"), Some(StartRequest::Undo));
        assert_eq!(from(START, "otra cosa"), None);
        assert_eq!(from(START, "chrust-inicio:quitar:"), None);
        for source in [
            "https://malo.example/",
            "https://malo.example/#file:///C:/Users/yo/ChrustBrowser/start.html",
            "file:///C:/Users/yo/Downloads/start.html",
            "about:blank",
        ] {
            assert_eq!(from(source, hide), None);
        }
        // Si no se pudo escribir, la de inicio es una web: tampoco puede.
        let web = "https://www.google.com/";
        assert_eq!(StartRequest::from_message(web, web, hide), None);
    }
}
