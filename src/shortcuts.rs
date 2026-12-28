//! Atajos de teclado. Llegan por dos caminos: desde la página (WebView2) y
//! desde la interfaz (egui), según dónde esté el teclado.

use crate::pages_internal::Page;
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    NewTab,
    CloseTab,
    ReopenTab,
    FocusAddress,
    NextTab,
    PreviousTab,
    SelectTab(u8),
    Bookmark,
    BookmarksBar,
    ClearData,
    Open(Page),
}

/// `key` es el código virtual de Windows. Con Alt no se hace nada: en el
/// teclado español AltGr llega como Ctrl+Alt y sirve para escribir símbolos.
pub(crate) fn command_for(key: u32, ctrl: bool, shift: bool, alt: bool) -> Option<Command> {
    if !ctrl || alt {
        return None;
    }
    const TAB: u32 = 0x09;
    const F4: u32 = 0x73;
    const DELETE: u32 = 0x2E;
    match (key, shift) {
        (TAB, false) => Some(Command::NextTab),
        (TAB, true) => Some(Command::PreviousTab),
        (F4, false) => Some(Command::CloseTab),
        (DELETE, true) => Some(Command::ClearData),
        (k, false) if k == u32::from(b'D') => Some(Command::Bookmark),
        (k, true) if k == u32::from(b'B') => Some(Command::BookmarksBar),
        (k, false) if k == u32::from(b'H') => Some(Command::Open(Page::History)),
        (k, false) if k == u32::from(b'J') => Some(Command::Open(Page::Downloads)),
        (k, true) if k == u32::from(b'O') => Some(Command::Open(Page::Bookmarks)),
        (k, false) if k == u32::from(b'T') => Some(Command::NewTab),
        (k, true) if k == u32::from(b'T') => Some(Command::ReopenTab),
        (k, false) if k == u32::from(b'W') => Some(Command::CloseTab),
        (k, false) if k == u32::from(b'L') => Some(Command::FocusAddress),
        (0x31..=0x39, false) => Some(Command::SelectTab((key - 0x30) as u8)),
        _ => None,
    }
}

fn virtual_key(key: egui::Key) -> Option<u32> {
    use egui::Key;
    let code = match key {
        Key::Tab => 0x09,
        Key::F4 => 0x73,
        Key::Delete => 0x2E,
        Key::B => u32::from(b'B'),
        Key::D => u32::from(b'D'),
        Key::H => u32::from(b'H'),
        Key::J => u32::from(b'J'),
        Key::O => u32::from(b'O'),
        Key::T => u32::from(b'T'),
        Key::W => u32::from(b'W'),
        Key::L => u32::from(b'L'),
        Key::Num1 => 0x31,
        Key::Num2 => 0x32,
        Key::Num3 => 0x33,
        Key::Num4 => 0x34,
        Key::Num5 => 0x35,
        Key::Num6 => 0x36,
        Key::Num7 => 0x37,
        Key::Num8 => 0x38,
        Key::Num9 => 0x39,
        _ => return None,
    };
    Some(code)
}

/// Retira de egui los atajos propios, para que Ctrl+W no borre además una
/// palabra del campo de texto.
pub(crate) fn take_from_egui(ctx: &egui::Context) -> Vec<Command> {
    let mut commands = Vec::new();
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let command = virtual_key(*key)
                .and_then(|code| command_for(code, modifiers.ctrl, modifiers.shift, modifiers.alt));
            commands.extend(command);
            command.is_none()
        });
    });
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atajos() {
        let t = u32::from(b'T');
        assert_eq!(command_for(t, true, false, false), Some(Command::NewTab));
        assert_eq!(command_for(t, true, true, false), Some(Command::ReopenTab));
        assert_eq!(command_for(t, false, false, false), None);
        let b = u32::from(b'B');
        assert_eq!(command_for(b, true, true, false), Some(Command::BookmarksBar));
        assert_eq!(command_for(b, true, false, false), None);
        // AltGr
        assert_eq!(command_for(0x32, true, false, true), None);
        assert_eq!(
            command_for(0x32, true, false, false),
            Some(Command::SelectTab(2))
        );
        // Buscar, imprimir y zoom se quedan para WebView2.
        for key in [u32::from(b'F'), u32::from(b'P'), 0xBB, 0xBD, 0x30] {
            assert_eq!(command_for(key, true, false, false), None);
        }
    }
}
