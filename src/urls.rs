//! Direcciones: interpretar lo que se escribe y convertir rutas a URL.

use crate::START_URL;
use std::path::Path;

pub(crate) fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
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

pub(crate) fn normalize_url(raw: &str) -> String {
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
            "https://www.google.com/search?q={}",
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
