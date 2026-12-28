//! El perfil de WebView2: descargas, contraseñas y borrado de datos. Todo con
//! las API oficiales; Chrust no guarda ni ve ninguna contraseña.

use crate::settings::Appearance;
use webview2_com::ClearBrowsingDataCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Profile, ICoreWebView2Profile2, ICoreWebView2Settings4,
    ICoreWebView2_13, COREWEBVIEW2_BROWSING_DATA_KINDS,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE,
    COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
    COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
    COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
    COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL,
    COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE,
};
use windows_core::{Interface, HSTRING};

/// Qué se quiere borrar.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClearOptions {
    pub(crate) history: bool,
    pub(crate) cookies: bool,
    pub(crate) cache: bool,
    pub(crate) downloads: bool,
    pub(crate) passwords: bool,
    pub(crate) autofill: bool,
    /// Segundos hacia atrás; `None`: desde siempre.
    pub(crate) range: Option<u64>,
}

impl Default for ClearOptions {
    fn default() -> Self {
        Self {
            history: true,
            cookies: true,
            cache: true,
            downloads: false,
            passwords: false,
            autofill: false,
            range: None,
        }
    }
}

impl ClearOptions {
    pub(crate) fn any(&self) -> bool {
        self.history
            || self.cookies
            || self.cache
            || self.downloads
            || self.passwords
            || self.autofill
    }

    fn kinds(&self) -> COREWEBVIEW2_BROWSING_DATA_KINDS {
        // El historial propio de WebView2 ya va incluido en `history`.
        let chosen = [
            (
                self.history,
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
            ),
            (self.cookies, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES),
            (self.cookies, COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE),
            (self.cache, COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE),
            (self.cache, COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE),
            (self.downloads, COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY),
            (self.passwords, COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE),
            (self.autofill, COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL),
        ];
        let bits = chosen
            .iter()
            .filter(|(wanted, _)| *wanted)
            .fold(0, |bits, (_, kind)| bits | kind.0);
        COREWEBVIEW2_BROWSING_DATA_KINDS(bits)
    }
}

fn profile(core: &ICoreWebView2) -> windows_core::Result<ICoreWebView2Profile> {
    unsafe { core.cast::<ICoreWebView2_13>()?.Profile() }
}

pub(crate) fn set_download_folder(core: &ICoreWebView2, folder: &str) -> Result<(), String> {
    let folder = HSTRING::from(folder);
    profile(core)
        .and_then(|profile| unsafe { profile.SetDefaultDownloadFolderPath(&folder) })
        .map_err(|err| format!("carpeta de descargas: {err}"))
}

/// Las páginas (y la de inicio) siguen el mismo tema que la interfaz.
pub(crate) fn set_color_scheme(core: &ICoreWebView2, appearance: Appearance) -> Result<(), String> {
    let scheme = match appearance {
        Appearance::System => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        Appearance::Light => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
        Appearance::Dark => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    };
    profile(core)
        .and_then(|profile| unsafe { profile.SetPreferredColorScheme(scheme) })
        .map_err(|err| format!("tema de las páginas: {err}"))
}

/// Guardado de contraseñas y autorrelleno de formularios.
pub(crate) fn set_autofill(
    core: &ICoreWebView2,
    passwords: bool,
    forms: bool,
) -> Result<(), String> {
    let apply = || -> windows_core::Result<()> {
        unsafe {
            let settings = core.Settings()?.cast::<ICoreWebView2Settings4>()?;
            settings.SetIsPasswordAutosaveEnabled(passwords)?;
            settings.SetIsGeneralAutofillEnabled(forms)
        }
    };
    apply().map_err(|err| format!("autorrelleno: {err}"))
}

/// Borra los datos del perfil; `done` se llama cuando WebView2 termina.
pub(crate) fn clear(
    core: &ICoreWebView2,
    options: &ClearOptions,
    now: u64,
    done: impl FnOnce(bool) + 'static,
) -> Result<(), String> {
    let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
        done(result.is_ok());
        Ok(())
    }));
    let start = || -> windows_core::Result<()> {
        let profile = profile(core)?.cast::<ICoreWebView2Profile2>()?;
        unsafe {
            match options.range {
                Some(seconds) => profile.ClearBrowsingDataInTimeRange(
                    options.kinds(),
                    now.saturating_sub(seconds) as f64,
                    (now + 60) as f64,
                    &handler,
                ),
                None => profile.ClearBrowsingData(options.kinds(), &handler),
            }
        }
    };
    start().map_err(|err| format!("{err}"))
}
