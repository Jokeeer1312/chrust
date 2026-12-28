//! Las páginas propias (`chrust://…`) que pinta la interfaz, no el WebView2.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Settings,
    History,
    Bookmarks,
    Downloads,
}

impl Page {
    const ALL: [Self; 4] = [
        Self::Settings,
        Self::History,
        Self::Bookmarks,
        Self::Downloads,
    ];

    pub(crate) fn url(self) -> &'static str {
        match self {
            Self::Settings => "chrust://ajustes",
            Self::History => "chrust://historial",
            Self::Bookmarks => "chrust://marcadores",
            Self::Downloads => "chrust://descargas",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Settings => "Ajustes",
            Self::History => "Historial",
            Self::Bookmarks => "Marcadores",
            Self::Downloads => "Descargas",
        }
    }

    pub(crate) fn from_url(url: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|page| url.eq_ignore_ascii_case(page.url()))
    }
}
