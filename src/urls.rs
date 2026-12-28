//! Direcciones: interpretar lo que se escribe y convertir rutas a URL.

use crate::settings::SearchEngine;
use crate::pages_internal::Page;
use crate::START_URL;
use std::path::Path;

pub(crate) fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Sitio de una web, con el puerto si lo lleva y sin `www.`.
pub(crate) fn host_of(url: &str) -> Option<String> {
    if !is_web_url(url) {
        return None;
    }
    let authority = url.split("://").nth(1)?.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (!host.is_empty()).then(|| host.to_string())
}

/// Una dirección para leerla en una lista: sin `https://www.`, sin la barra
/// final y con las tildes en su sitio en vez de `%C3%B3`.
pub(crate) fn readable_url(url: &str) -> String {
    let short = url
        .trim_start_matches("https://")
        .trim_start_matches("www.")
        .trim_end_matches('/');
    let bytes = short.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = short.get(index + 1..index + 3);
        let code = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            // Solo lo que no es ASCII: un `%2F` o un `%20` cambiarían el sentido.
            Some(code) if bytes[index] == b'%' && code >= 0x80 => {
                out.push(code);
                index += 3;
            }
            _ => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| short.to_string())
}

pub(crate) fn path_to_file_url(path: &Path) -> String {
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

pub(crate) fn normalize_url(raw: &str, engine: SearchEngine) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return START_URL.to_string();
    }

    let lower = trimmed.to_lowercase();
    if let Some(page) = Page::from_url(&lower) {
        return page.url().to_string();
    }
    if lower.starts_with("chrust://") {
        return START_URL.to_string();
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return trimmed.to_string();
    }
    if lower.starts_with("file://") || lower.starts_with("about:") {
        return trimmed.to_string();
    }

    let looks_like_url = !trimmed.contains(char::is_whitespace)
        && (lower.starts_with("localhost") || trimmed.contains('.') || trimmed.contains("://"));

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
            "{}?q={}",
            engine.search_url(),
            percent_encode_query(trimmed)
        )
    }
}

pub(crate) fn percent_encode_query(input: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busca_con_el_buscador_elegido() {
        assert_eq!(
            normalize_url("gatos negros", SearchEngine::DuckDuckGo),
            "https://duckduckgo.com/?q=gatos+negros"
        );
        assert_eq!(
            normalize_url("example.com", SearchEngine::Bing),
            "https://example.com"
        );
    }

    #[test]
    fn direcciones_legibles() {
        assert_eq!(
            readable_url("https://es.wikipedia.org/wiki/Programaci%C3%B3n"),
            "es.wikipedia.org/wiki/Programación"
        );
        assert_eq!(readable_url("https://www.a.example/"), "a.example");
        assert_eq!(readable_url("https://a.example/x%20y%2Fz"), "a.example/x%20y%2Fz");
        // Cortada o inválida: tal cual.
        assert_eq!(readable_url("https://a.example/%C3"), "a.example/%C3");
        assert_eq!(readable_url("https://a.example/ñ%"), "a.example/ñ%");
    }

    #[test]
    fn sitio_de_una_direccion() {
        let host = |url| host_of(url).unwrap_or_default();
        assert_eq!(host("https://www.Example.com/a?b"), "example.com");
        assert_eq!(host("http://localhost:8080"), "localhost:8080");
        assert_eq!(host("https://user:clave@example.com/"), "example.com");
        assert_eq!(host_of("chrust://inicio"), None);
        assert_eq!(host_of("https://"), None);
    }

    #[test]
    fn paginas_internas() {
        assert_eq!(
            normalize_url("chrust://ajustes", SearchEngine::Google),
            "chrust://ajustes"
        );
        assert_eq!(
            normalize_url("chrust://Historial", SearchEngine::Google),
            "chrust://historial"
        );
        assert_eq!(
            normalize_url("chrust://otra", SearchEngine::Google),
            START_URL
        );
    }
}
