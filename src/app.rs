//! Estado de la aplicación, navegación y bucle de cada fotograma.

use crate::app_data::ActiveDownload;
use crate::blocker::{is_excepted, site_of};
use crate::data::{self, Bookmarks, DownloadList, History, Suggestion};
use crate::pages::Tile;
use crate::pages_internal::Page;
use crate::profile::{self, ClearOptions};
use crate::system;
use crate::favicons::Favicons;
use crate::engine::{
    build_view, engine_version, wry_rect, Event, Factory, ShieldRuntime, StartRequest,
};
use crate::session::{Session, SessionTab};
use crate::settings::{Appearance, Settings};
use crate::shortcuts::{self, Command};
use crate::style::{app_icon, configure_fonts, configure_style, follow_theme};
use crate::tabs::{Tab, Tabs};
use crate::ui::column::Column;
use crate::ui::notice::{Link, Notice};
use crate::ui::settings::Section;
use crate::ui::{self, Actions};
use crate::updates::Updates;
use crate::urls::{host_of, normalize_url, path_to_file_url};
use crate::{pages, REPOSITORY, START_URL};
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

/// Accesos en la página de inicio: dos filas.
const MAX_TILES: usize = 10;

pub(crate) struct ChrustApp {
    pub(crate) tabs: Tabs,
    pub(crate) factory: Rc<Factory>,
    web_context: WebContext,
    pub(crate) webview_error: Option<String>,
    pub(crate) engine_version: Option<String>,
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
    pub(crate) zoom_notice: Option<(u32, Instant)>,
    /// Pestaña cuya dirección está en la barra: al cambiar, se refresca.
    shown_tab: Option<u64>,
    /// Hay que llevar el teclado a la página en cuanto esté a la vista.
    focus_page: bool,

    pub(crate) settings: Settings,
    settings_path: PathBuf,
    /// Página propia a la vista (ajustes, historial…) en lugar de la web.
    pub(crate) page: Option<Page>,
    /// Buscador de la página propia.
    pub(crate) filter: String,
    /// Apartado de ajustes a la vista.
    pub(crate) section: Section,
    /// Nombre y dirección del marcador que se está editando en la columna.
    pub(crate) bookmark_draft: (String, String),
    /// Los marcadores desde este no caben en la barra.
    pub(crate) first_hidden_bookmark: usize,
    pub(crate) settings_error: Option<String>,
    /// Texto del campo "página de inicio" mientras se edita.
    pub(crate) home_draft: String,
    /// Se ha elegido "una dirección concreta", aunque aún no esté escrita.
    pub(crate) home_custom: bool,
    start_path: PathBuf,

    session_path: PathBuf,
    saved_session: Session,

    pub(crate) data_root: PathBuf,
    pub(crate) icons: Favicons,
    pub(crate) history: History,
    pub(crate) history_dirty: bool,
    pub(crate) history_saved: Instant,
    pub(crate) bookmarks: Bookmarks,
    pub(crate) downloads: DownloadList,
    pub(crate) active_downloads: Vec<ActiveDownload>,
    pub(crate) suggestions: Vec<Suggestion>,
    pub(crate) selected_suggestion: Option<usize>,
    pub(crate) suggestions_shown: bool,
    pub(crate) suggestions_rect: egui::Rect,
    pub(crate) address_rect: egui::Rect,
    pub(crate) clear_options: ClearOptions,
    /// Se ha pulsado "Borrar" y falta confirmarlo.
    pub(crate) clear_confirm: bool,
    pub(crate) clear_status: Option<String>,
    pub(crate) folder_picker: Option<Receiver<Option<String>>>,
    /// Aviso en una franja abajo; se quita solo.
    pub(crate) notice: Option<Notice>,
    /// Lo que enseña la columna de la derecha, si está abierta.
    pub(crate) column: Option<Column>,
    pub(crate) updates: Updates,
}

impl ChrustApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // El zoom del teclado lo controla WebView2, no la interfaz de egui.
        cc.egui_ctx
            .options_mut(|options| options.zoom_with_keyboard = false);

        let data_root = data_root();
        let _ = fs::create_dir_all(&data_root);

        // Página de inicio local servida como file:// para que el WebView la muestre.
        let start_path = data_root.join("start.html");
        let settings_path = data_root.join("settings.json");
        let session_path = data_root.join("session.json");
        let settings = Settings::load(&settings_path);
        configure_style(&cc.egui_ctx, settings.ui_font);
        cc.egui_ctx
            .set_zoom_factor(settings.interface_scale.clamp(80, 140) as f32 / 100.0);
        let history = data::load(&data_root.join("history.json"));
        let bookmarks = load_bookmarks(&data_root.join("bookmarks.json"));
        let icons = Favicons::new(data_root.join("favicons"));
        let start_html = start_html(&settings, &history, &bookmarks, &icons);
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
        shield
            .reject_cookies
            .store(settings.reject_cookies, Ordering::Relaxed);
        if let Ok(mut exceptions) = shield.exceptions.lock() {
            exceptions.clone_from(&settings.shield_exceptions);
        }
        let factory = Rc::new(Factory::new(
            shield.clone(),
            cc.egui_ctx.clone(),
            home_file_url.clone(),
        ));

        factory
            .autofill
            .set((settings.save_passwords, settings.autofill));
        let mut downloads: DownloadList = data::load(&data_root.join("downloads.json"));
        downloads.interrupt_running();

        // Las pestañas de la última vez y, si se ha abierto con una dirección,
        // esa en una pestaña más.
        let session = Session::load(&session_path);
        let mut tabs = Tabs::default();
        for saved in &session.tabs {
            let mut tab = Tab::new(factory.new_id(), &saved.url, &saved.title);
            // Recuperar una pestaña no cuenta como otra visita.
            tab.recorded.clone_from(&tab.url);
            tabs.push(tab);
        }
        tabs.active = session.active.min(tabs.list.len().saturating_sub(1));
        let argument = std::env::args()
            .skip(1)
            .find(|arg| !arg.trim().is_empty())
            .map(|arg| normalize_url(&arg, settings.search_engine));
        let start_page = argument.as_deref().and_then(Page::from_url);
        if let Some(url) = argument.filter(|_| start_page.is_none()) {
            tabs.push(Tab::new(factory.new_id(), url, ""));
        }

        let mut app = Self {
            tabs,
            factory,
            web_context,
            webview_error: None,
            engine_version: None,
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
            zoom_notice: None,
            shown_tab: None,
            focus_page: false,
            home_draft: settings.home_page.clone(),
            home_custom: !settings.home_page.is_empty(),
            settings,
            settings_path,
            page: None,
            filter: String::new(),
            section: Section::default(),
            bookmark_draft: Default::default(),
            first_hidden_bookmark: usize::MAX,
            settings_error: None,
            start_path,
            session_path,
            saved_session: session,
            icons,
            data_root,
            history,
            history_dirty: false,
            history_saved: Instant::now(),
            bookmarks,
            downloads,
            active_downloads: Vec::new(),
            suggestions: Vec::new(),
            selected_suggestion: None,
            suggestions_shown: false,
            suggestions_rect: egui::Rect::NOTHING,
            address_rect: egui::Rect::NOTHING,
            clear_options: ClearOptions::default(),
            clear_confirm: false,
            clear_status: None,
            folder_picker: None,
            notice: None,
            column: None,
            updates: Updates::default(),
        };
        app.updates.check(&cc.egui_ctx);
        apply_appearance(&cc.egui_ctx, app.settings.appearance);
        follow_theme(&cc.egui_ctx);
        if app.tabs.list.is_empty() {
            app.push_home_tab();
        }
        if let Some(page) = start_page {
            app.show_active_tab();
            app.open_page(page);
        }
        app
    }

    // ---------- Pestañas ----------

    pub(crate) fn webview(&self) -> Option<&WebView> {
        let view = self.tabs.active()?.view.as_ref()?;
        Some(&view.webview)
    }

    /// El motor de cualquier pestaña viva: el perfil es común a todas.
    pub(crate) fn core(&self) -> Option<ICoreWebView2> {
        let view = self.tabs.list.iter().find_map(|tab| tab.view.as_ref())?;
        Some(view.webview.webview())
    }

    fn push_home_tab(&mut self) {
        self.write_start_page();
        let url = if self.settings.home_page.is_empty() {
            START_URL.to_string()
        } else {
            self.settings.home_page.clone()
        };
        self.tabs.push(Tab::new(self.factory.new_id(), url, ""));
    }

    /// Ctrl+T: pestaña nueva con el teclado en la barra de direcciones.
    fn new_tab(&mut self, ctx: &egui::Context) {
        self.close_page();
        self.push_home_tab();
        self.show_active_tab();
        self.focus_address(ctx);
    }

    fn close_tab(&mut self, id: u64, ctx: &egui::Context) {
        let was_active = self.tabs.active().is_some_and(|tab| tab.id == id);
        if was_active {
            self.close_page();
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
        self.close_page();
        change(&mut self.tabs);
        if before != self.tabs.active {
            self.webview_error = None;
            self.zoom_notice = None;
        }
        self.focus_page = true;
    }

    pub(crate) fn zoom_badge(&self) -> Option<u32> {
        let (percent, until) = self.zoom_notice?;
        let remaining = until.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        self.factory.ctx.request_repaint_after(remaining);
        Some(percent)
    }

    fn reopen_tab(&mut self) {
        let id = self.factory.new_id();
        self.switch_tab(|tabs| {
            tabs.reopen(id);
        });
    }

    /// Abre una dirección en otra pestaña, cargándola ya, sin dejar la actual.
    fn open_behind(&mut self, url: &str) {
        let mut tab = Tab::new(self.factory.new_id(), url, "");
        tab.preload = true;
        tab.loading = true;
        self.tabs.push_behind(tab);
    }

    fn close_other_tabs(&mut self, id: u64, ctx: &egui::Context) {
        self.switch_tab(|tabs| tabs.activate(id));
        let others: Vec<u64> = self.tabs.list.iter().map(|tab| tab.id).collect();
        for other in others.into_iter().filter(|other| *other != id) {
            self.close_tab(other, ctx);
        }
    }

    fn run_command(&mut self, command: Command, ctx: &egui::Context) {
        match command {
            Command::NewTab => self.new_tab(ctx),
            Command::CloseTab => {
                if let Some(id) = self.tabs.active().map(|tab| tab.id) {
                    self.close_tab(id, ctx);
                }
            }
            Command::ReopenTab => self.reopen_tab(),
            Command::FocusAddress => self.focus_address(ctx),
            Command::NextTab => self.switch_tab(|tabs| tabs.cycle(1)),
            Command::PreviousTab => self.switch_tab(|tabs| tabs.cycle(-1)),
            Command::SelectTab(number) => self.switch_tab(|tabs| tabs.select(number)),
            Command::Bookmark => self.toggle_bookmark(),
            Command::BookmarksBar => self.toggle_bookmarks_bar(),
            Command::ClearData => self.open_settings(Section::Clear),
            Command::Open(page) => self.open_page(page),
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
                    self.close_page();
                    self.tabs.push(*tab);
                    self.focus_page = true;
                }
                Event::Close(id) => self.close_tab(id, ctx),
                Event::Problem(text) => self.notice = Some(text.into()),
                Event::Download(id, operation) => {
                    self.add_download(operation);
                    self.notice = Some(Notice::with_link("Descarga iniciada", Link::Downloads));
                    // Una pestaña que solo se abrió para descargar sobra.
                    // Una pestaña que solo se abrió para descargar: se vuelve a
                    // la que la abrió y se cierra cuando termine.
                    let opener = self
                        .tabs
                        .list
                        .iter()
                        .find(|tab| {
                            tab.id == id
                                && !tab.committed
                                && !tab.shared.lock().is_ok_and(|shared| shared.committed)
                        })
                        .and_then(|tab| tab.opener);
                    if let Some(opener) = opener {
                        if let Some(download) = self.active_downloads.last_mut() {
                            download.close_tab = Some(id);
                        }
                        self.switch_tab(|tabs| tabs.activate(opener));
                    }
                }
                Event::Redownload(id, url) => self.redownload(id, &url, ctx),
                Event::Favicon(id, url, png) => {
                    let texture = self.icons.store(ctx, &url, &png);
                    let tab = self.tabs.list.iter_mut().find(|tab| tab.id == id);
                    // Si ya va por otro sitio, el icono llega tarde.
                    if let Some(tab) = tab.filter(|tab| host_of(&tab.url) == host_of(&url)) {
                        tab.icon = texture;
                    }
                }
                Event::Start(request) => self.run_start_request(request),
                Event::Zoom(id, percent) => {
                    if self.tabs.active().is_some_and(|tab| tab.id == id) {
                        self.zoom_notice = Some((percent, Instant::now() + Duration::from_secs(2)));
                    }
                }
                Event::Cleared(ok) => {
                    self.clear_status = Some(if ok {
                        "Datos borrados.".to_string()
                    } else {
                        "WebView2 no pudo borrar los datos.".to_string()
                    });
                }
            }
        }
    }

    /// Cierra la pestaña vacía de una descarga y la pide desde la de origen.
    fn redownload(&mut self, id: u64, url: &str, ctx: &egui::Context) {
        let opener = self.tabs.list.iter().find(|tab| tab.id == id);
        let Some(opener) = opener.and_then(|tab| tab.opener) else {
            return;
        };
        self.switch_tab(|tabs| tabs.activate(opener));
        self.close_tab(id, ctx);
        let source = self.tabs.list.iter().find(|tab| tab.id == opener);
        match source.and_then(|tab| tab.view.as_ref()) {
            Some(view) => {
                let _ = view.webview.load_url(url);
            }
            // La pestaña de origen ya no está: en una nueva.
            None => self.open_behind(url),
        }
    }

    /// Pone en la barra la dirección de la pestaña activa si ha cambiado.
    fn show_active_tab(&mut self) {
        let active = self.tabs.active().map(|tab| tab.id);
        if self.shown_tab != active {
            self.shown_tab = active;
            self.column = None;
            self.close_suggestions();
            self.address_dirty = false;
            self.address = self.address_text();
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
        // Al pulsar en la página se cierran las sugerencias y la columna.
        if lost {
            self.column = None;
            self.close_suggestions();
            if !self.address_dirty {
                if let Some(id) = self.address_id {
                    ctx.memory_mut(|memory| memory.surrender_focus(id));
                }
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
        self.notice = None;
        if let Some(tab) = self.tabs.active_mut() {
            if host_of(&tab.url) != host_of(&url) {
                tab.icon = None;
            }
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
        self.address = self.address_text();
    }

    /// Dirección que se enseña: la de la página propia si hay una abierta.
    pub(crate) fn display_url(&self) -> &str {
        match self.page {
            Some(page) => page.url(),
            None => self.tabs.active().map_or("", |tab| &tab.url),
        }
    }

    /// Lo que se escribe en la barra: vacía en la página de inicio, como en
    /// Chrome, para teclear directamente.
    pub(crate) fn address_text(&self) -> String {
        match self.display_url() {
            START_URL => String::new(),
            url => url.to_string(),
        }
    }

    pub(crate) fn loading(&self) -> bool {
        self.page.is_none() && self.tabs.active().is_some_and(|tab| tab.loading)
    }

    pub(crate) fn open_page(&mut self, page: Page) {
        self.focus_chrome();
        self.close_suggestions();
        self.column = None;
        self.page = Some(page);
        self.focus_page = false;
        self.filter.clear();
        self.clear_confirm = false;
        self.clear_status = None;
        self.address_dirty = false;
        self.address = page.url().to_string();
        self.home_draft = self.settings.home_page.clone();
        self.home_custom = !self.home_draft.is_empty();
    }

    pub(crate) fn open_settings(&mut self, section: Section) {
        self.open_page(Page::Settings);
        self.section = section;
    }

    pub(crate) fn close_page(&mut self) {
        if self.page.take().is_none() {
            return;
        }
        self.clear_confirm = false;
        self.address_dirty = false;
        self.address = self.address_text();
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
            self.home_custom = !self.home_draft.is_empty();
        }
        let start_changed = settings.search_engine != self.settings.search_engine
            || settings.start_tiles != self.settings.start_tiles
            || settings.hidden_tiles != self.settings.hidden_tiles;
        if settings.appearance != self.settings.appearance {
            self.apply_color_scheme(settings.appearance);
        }
        if settings.download_folder != self.settings.download_folder {
            self.apply_download_folder(&settings.download_folder);
        }
        if (settings.save_passwords, settings.autofill) != self.factory.autofill.get() {
            self.factory
                .autofill
                .set((settings.save_passwords, settings.autofill));
            for view in self.tabs.list.iter().filter_map(|tab| tab.view.as_ref()) {
                if let Err(err) = profile::set_autofill(
                    &view.webview.webview(),
                    settings.save_passwords,
                    settings.autofill,
                ) {
                    self.notice = Some(err.into());
                }
            }
        }
        let shield_changed = settings.shield_enabled != self.shield.is_enabled()
            || settings.shield_exceptions != self.settings.shield_exceptions
            || settings.reject_cookies != self.settings.reject_cookies;
        let ui_font_changed = settings.ui_font != self.settings.ui_font;
        let interface_scale_changed = settings.interface_scale != self.settings.interface_scale;
        self.settings = settings;
        if ui_font_changed {
            configure_fonts(&self.factory.ctx, self.settings.ui_font);
        }
        if interface_scale_changed {
            self.factory
                .ctx
                .set_zoom_factor(self.settings.interface_scale.clamp(80, 140) as f32 / 100.0);
        }
        if start_changed {
            self.refresh_start_page();
        }
        if shield_changed {
            self.refresh_shield();
        }
        self.save_settings();
    }

    fn apply_color_scheme(&mut self, appearance: Appearance) {
        if let Some(core) = self.core() {
            if let Err(err) = profile::set_color_scheme(&core, appearance) {
                self.notice = Some(err.into());
            }
        }
    }

    fn apply_download_folder(&mut self, folder: &str) {
        let folder = if folder.is_empty() {
            system::downloads_folder()
        } else {
            Some(folder.to_string())
        };
        if let (Some(core), Some(folder)) = (self.core(), folder) {
            if let Err(err) = profile::set_download_folder(&core, &folder) {
                self.notice = Some(err.into());
            }
        }
    }

    fn save_settings(&mut self) {
        self.settings_error = self
            .settings
            .save(&self.settings_path)
            .err()
            .map(|err| format!("No se pudieron guardar los ajustes: {err}"));
    }

    /// Lleva a todas las pestañas los ajustes del bloqueador y recarga la que
    /// se está viendo.
    fn refresh_shield(&mut self) {
        let enabled = self.settings.shield_enabled;
        self.shield.enabled.store(enabled, Ordering::Relaxed);
        self.shield
            .reject_cookies
            .store(self.settings.reject_cookies, Ordering::Relaxed);
        if let Ok(mut exceptions) = self.shield.exceptions.lock() {
            exceptions.clone_from(&self.settings.shield_exceptions);
        }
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

    /// Sitio de la página a la vista, si es una web.
    pub(crate) fn current_site(&self) -> Option<String> {
        site_of(self.display_url())
    }

    pub(crate) fn site_excepted(&self) -> bool {
        is_excepted(self.display_url(), &self.settings.shield_exceptions)
    }

    /// Enciende o apaga el escudo en todas las webs.
    fn toggle_shield(&mut self) {
        self.settings.shield_enabled = !self.settings.shield_enabled;
        self.refresh_shield();
        self.save_settings();
    }

    /// Enciende o apaga el escudo solo en el sitio que se está viendo.
    fn toggle_site_shield(&mut self) {
        let Some(site) = self.current_site() else {
            return;
        };
        if self.site_excepted() {
            let url = self.display_url().to_string();
            self.settings
                .shield_exceptions
                .retain(|e| !is_excepted(&url, std::slice::from_ref(e)));
        } else {
            self.settings.shield_exceptions.push(site);
        }
        self.refresh_shield();
        self.save_settings();
    }

    fn toggle_bookmarks_bar(&mut self) {
        self.settings.bookmarks_bar = !self.settings.bookmarks_bar;
        self.save_settings();
    }

    /// El botón de inicio lleva a la página elegida en ajustes.
    fn go_start(&mut self) {
        if self.settings.home_page.is_empty() {
            self.go_home();
        } else {
            self.navigate_to_url(self.settings.home_page.clone());
        }
    }

    /// Vuelve a escribir la página de inicio, con los accesos al día.
    pub(crate) fn write_start_page(&mut self) -> bool {
        let html = start_html(&self.settings, &self.history, &self.bookmarks, &self.icons);
        fs::write(&self.start_path, html).is_ok()
    }

    /// Accesos quitados desde la propia página de inicio. Se guarda siempre,
    /// para que no reaparezcan.
    fn run_start_request(&mut self, request: StartRequest) {
        match request {
            StartRequest::Hide(site) => {
                if !self.settings.hidden_tiles.contains(&site) {
                    self.settings.hidden_tiles.push(site);
                }
            }
            StartRequest::Undo => {
                self.settings.hidden_tiles.pop();
            }
            StartRequest::Customize => {
                self.open_settings(Section::Start);
                return;
            }
        }
        self.save_settings();
        self.refresh_start_page();
    }

    /// Escribe la página de inicio y recarga las pestañas que la enseñan.
    pub(crate) fn refresh_start_page(&mut self) {
        if !self.write_start_page() {
            return;
        }
        for tab in self.tabs.list.iter().filter(|tab| tab.url == START_URL) {
            if let Some(view) = &tab.view {
                let _ = view.webview.reload();
            }
        }
    }

    /// Carga la página de inicio propia de Chrust.
    fn go_home(&mut self) {
        self.close_page();
        self.write_start_page();
        if let Some(webview) = self.webview() {
            let _ = webview.load_url(&self.home_file_url);
        }
        self.enter_navigation_state(START_URL.to_string(), "Inicio".to_string());
    }

    fn navigate_to_url(&mut self, target: String) {
        if let Some(page) = Page::from_url(&target) {
            self.open_page(page);
            return;
        }
        self.close_page();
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

    fn stop(&mut self) {
        if let Some(core) = self.webview().map(WebViewExtWindows::webview) {
            let _ = unsafe { core.Stop() };
        }
        if let Some(tab) = self.tabs.active_mut() {
            tab.loading = false;
            if let Ok(mut shared) = tab.shared.lock() {
                shared.loading = false;
            }
        }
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
            let (new_url, new_title, loading, committed) =
                match self.tabs.list[index].shared.lock() {
                    Ok(mut shared) => (
                        shared.url.take(),
                        shared.title.take(),
                        shared.loading,
                        shared.committed,
                    ),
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
                tab.committed = committed;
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
                    if host_of(&tab.url) != host_of(&url) {
                        tab.icon = None;
                    }
                    tab.url = url.clone();
                    if is_active && !self.address_dirty && self.page.is_none() {
                        self.address = if url == START_URL { String::new() } else { url };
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
        // Aunque haya una página propia delante: ajustes necesita el perfil.
        if pending && self.webview_error.is_none() {
            self.create_view(self.tabs.active);
        }
        let waiting = |tab: &Tab| tab.preload && tab.view.is_none();
        if let Some(index) = self.tabs.list.iter().position(waiting) {
            self.tabs.list[index].preload = false;
            self.create_view(index);
        }

        let active = self.tabs.active;
        let covered = self.page.is_some();
        for (index, tab) in self.tabs.list.iter_mut().enumerate() {
            let Some(view) = &mut tab.view else {
                continue;
            };
            let visible = index == active && !covered;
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

        if self.focus_page && !covered {
            if let Some(webview) = self.webview() {
                let _ = webview.focus();
                self.focus_page = false;
            }
        }
    }

    fn create_view(&mut self, index: usize) {
        // Todas las pestañas comparten entorno: mismas cookies y sesiones.
        let environment = self
            .tabs
            .list
            .iter()
            .find_map(|tab| tab.view.as_ref())
            .map(|view| view.webview.environment());
        let first = environment.is_none();
        let active = index == self.tabs.active;
        let Some(tab) = self.tabs.list.get_mut(index) else {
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
            Err(err) if active => self.webview_error = Some(err),
            Err(err) => self.notice = Some(err.into()),
        }
        if first {
            self.engine_version = self.webview().and_then(engine_version);
            let folder = self.settings.download_folder.clone();
            self.apply_download_folder(&folder);
            self.apply_color_scheme(self.settings.appearance);
        }
    }

    /// Recoge la carpeta elegida en el selector de Windows.
    fn poll_folder_picker(&mut self) {
        let Some(receiver) = &self.folder_picker else {
            return;
        };
        let Ok(chosen) = receiver.try_recv() else {
            return;
        };
        self.folder_picker = None;
        if let Some(folder) = chosen {
            let mut settings = self.settings.clone();
            settings.download_folder = folder;
            self.apply_settings(settings);
        }
    }

    // ---------- Actualizaciones ----------

    fn restart_to_update(&mut self, ctx: &egui::Context) {
        if !self.active_downloads.is_empty() {
            let text = "Espera a que terminen las descargas para reiniciar.";
            self.notice = Some(text.to_string().into());
            return;
        }
        self.save_session();
        if self.updates.apply_on_exit() {
            // `on_exit` guarda el historial y las descargas.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    // ---------- Sesión ----------

    fn save_session(&mut self) {
        let mut session = Session::default();
        for (index, tab) in self.tabs.list.iter().enumerate() {
            // Ni ventanas en blanco ni las que solo descargan: al restaurarlas
            // volverían a bajar el fichero.
            let download_only = tab.opener.is_some() && tab.view.is_some() && !tab.committed;
            if tab.url == "about:blank" || download_only {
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
        apply_appearance(ctx, self.settings.appearance);
        if follow_theme(ctx) {
            let icon = Arc::new(app_icon());
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(icon)));
        }
        self.manage_keyboard_focus(ctx);
        for command in shortcuts::take_from_egui(ctx) {
            self.run_command(command, ctx);
        }
        self.run_events(ctx);
        self.sync_from_shared();
        self.record_history();
        for id in self.poll_downloads() {
            self.close_tab(id, ctx);
        }
        self.poll_folder_picker();
        if let Some(version) = self.updates.poll() {
            let text = format!("Chrust {version} está listo para instalar");
            self.notice = Some(Notice::with_link(&text, Link::Restart));
        }
        self.show_active_tab();
        self.blocked_count = self.shield.blocked_count();
        self.cookies_rejected = self.shield.cookies_rejected_count();
        self.shield_enabled = self.shield.is_enabled();

        // Cada zona de la ventana vive en su fichero dentro de `ui/`.
        let mut actions = Actions::default();
        ui::tabstrip::show(self, ctx, &mut actions);
        ui::toolbar::show(self, ctx, &mut actions);
        ui::suggestions::show(self, ctx, &mut actions);
        ui::bookmarks_bar::show(self, ctx, &mut actions);
        ui::notice::show(self, ctx, &mut actions);
        ui::column::show(self, ctx, &mut actions);
        let content_rect = ui::content::show(self, ctx, &mut actions);
        self.sync_webviews(frame, content_rect);
        ui::window::resize_edges(ctx);

        let Actions {
            navigate_to,
            open_behind,
            go_back,
            go_forward,
            reload,
            stop,
            go_home,
            toggle_shield,
            toggle_site_shield,
            toggle_bookmark,
            toggle_bookmarks_bar,
            move_bookmark,
            delete_bookmark,
            open_page,
            open_settings,
            new_settings,
            new_tab,
            reopen_tab,
            toggle_column,
            close_column,
            select_tab,
            close_tab,
            close_other_tabs,
            duplicate_tab,
            move_tab,
            check_updates,
            restart_to_update,
        } = actions;

        // ---------- Actualizaciones ----------
        if check_updates {
            self.updates.check(ctx);
        }
        if restart_to_update {
            self.restart_to_update(ctx);
        }

        // ---------- Columna de la derecha ----------
        let leaving = go_home
            || new_tab
            || reopen_tab
            || open_page.is_some()
            || open_settings.is_some()
            || navigate_to.is_some();
        if let Some(column) = toggle_column {
            self.toggle_column(column);
        } else if close_column || leaving {
            self.column = None;
        }

        if let Some(settings) = new_settings {
            self.apply_settings(settings);
        }

        // ---------- Marcadores ----------
        if let Some((from, slot)) = move_bookmark {
            self.move_bookmark(from, slot);
        }
        if let Some(index) = delete_bookmark {
            self.delete_bookmark(index);
        }
        if toggle_bookmarks_bar {
            self.toggle_bookmarks_bar();
        }

        // ---------- Pestañas ----------
        if let Some(id) = select_tab {
            self.switch_tab(|tabs| tabs.activate(id));
        }
        if let Some(url) = open_behind {
            self.open_behind(&url);
        }
        if let Some(id) = duplicate_tab {
            let url = self.tabs.list.iter().find(|tab| tab.id == id);
            if let Some(url) = url.map(|tab| tab.url.clone()) {
                self.open_behind(&url);
            }
        }
        if let Some((from, slot)) = move_tab {
            self.tabs.move_to(from, slot);
        }
        if let Some(id) = close_other_tabs {
            self.close_other_tabs(id, ctx);
        }
        if let Some(id) = close_tab {
            self.close_tab(id, ctx);
        }
        if new_tab {
            self.new_tab(ctx);
        }
        if reopen_tab {
            self.reopen_tab();
        }

        // ---------- Acciones de navegación ----------
        if toggle_shield {
            self.toggle_shield();
        }
        if toggle_site_shield {
            self.toggle_site_shield();
        }
        if toggle_bookmark {
            self.toggle_bookmark();
        }
        if go_back {
            // Desde una página propia, "atrás" vuelve a la web que había.
            if self.page.is_some() {
                self.close_page();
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
        if stop {
            self.stop();
        }
        if go_home {
            self.go_start();
        }
        let typed = navigate_to.is_some();
        if let Some(raw) = navigate_to {
            self.close_suggestions();
            self.address_dirty = false;
            let target = normalize_url(&raw, self.settings.search_engine);
            self.navigate_to_url(target);
            // Tras Enter el teclado vuelve a la página.
            if self.page.is_none() {
                self.focus_page = true;
            }
        }
        if let Some(page) = open_page {
            // El mismo botón abre y cierra.
            if self.page == Some(page) {
                self.close_page();
            } else {
                self.open_page(page);
            }
        }

        if let Some(section) = open_settings {
            self.open_settings(section);
        }

        if let Some(id) = self.address_id {
            if typed || go_back || go_forward || reload || go_home {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }

        self.show_active_tab();
        self.save_session();
        self.save_history(false);

        // Refresco periódico para sincronizar título/URL/estado de carga.
        let busy = !self.active_downloads.is_empty() || self.folder_picker.is_some();
        let repaint = if self.loading() || self.focus_page || busy {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(350)
        };
        ctx.request_repaint_after(repaint);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_history(true);
        self.save_downloads();
    }
}

/// La primera vez (aún no hay fichero) se deja el repositorio en marcadores.
/// Quien lo quite no lo vuelve a ver.
fn load_bookmarks(path: &Path) -> Bookmarks {
    if path.exists() {
        return data::load(path);
    }
    let mut bookmarks = Bookmarks::default();
    bookmarks.toggle(REPOSITORY, "Chrust en GitHub");
    // Si falla, se intentará de nuevo al siguiente arranque.
    let _ = data::save(&bookmarks, path);
    bookmarks
}

/// La página de inicio con el buscador elegido y, si se quieren, los accesos.
fn start_html(
    settings: &Settings,
    history: &History,
    bookmarks: &Bookmarks,
    icons: &Favicons,
) -> String {
    let sites = if settings.start_tiles {
        data::top_sites(history, bookmarks, &settings.hidden_tiles, MAX_TILES)
    } else {
        Vec::new()
    };
    let tiles: Vec<Tile> = sites
        .into_iter()
        .map(|(url, title)| Tile {
            icon: icons.file_for(&url).map(|name| format!("favicons/{name}")),
            site: host_of(&url).unwrap_or_default(),
            url,
            title,
        })
        .collect();
    pages::start_page_html(settings.search_engine, &tiles)
}

fn apply_appearance(ctx: &egui::Context, appearance: Appearance) {
    ctx.set_theme(match appearance {
        Appearance::System => egui::ThemePreference::System,
        Appearance::Light => egui::ThemePreference::Light,
        Appearance::Dark => egui::ThemePreference::Dark,
    });
}

fn data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("ChrustBrowser")
    } else {
        std::env::temp_dir().join("ChrustBrowser")
    }
}
