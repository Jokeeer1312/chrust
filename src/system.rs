//! Lo que se le pide a Windows: hora local, carpetas y el Explorador.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{FILETIME, HWND, SYSTEMTIME};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FileOpenDialog, IFileOpenDialog, SHGetKnownFolderPath, FOS_PICKFOLDERS,
    KF_FLAG_DEFAULT, SIGDN_FILESYSPATH,
};

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// `dd/mm/aaaa hh:mm` en la hora del equipo.
pub(crate) fn local_time(unix: u64) -> String {
    // FILETIME cuenta décimas de microsegundo desde 1601.
    let ticks = (unix + 11_644_473_600) * 10_000_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let converted = unsafe {
        FileTimeToSystemTime(&file, &mut utc)
            .and_then(|()| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local))
    };
    if converted.is_err() {
        return String::new();
    }
    format!(
        "{:02}/{:02}/{} {:02}:{:02}",
        local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute
    )
}

/// La carpeta "Descargas" del usuario.
pub(crate) fn downloads_folder() -> Option<String> {
    unsafe {
        let path =
            SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const _));
        text
    }
}

/// Selector de carpetas de Windows, en otro hilo para no parar la ventana.
/// Devuelve `None` si se cancela.
pub(crate) fn pick_folder(owner: isize) -> Receiver<Option<String>> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let choose = || -> windows::core::Result<String> {
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS)?;
                dialog.Show(Some(HWND(owner as *mut _)))?;
                let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let text = path.to_string().unwrap_or_default();
                CoTaskMemFree(Some(path.0 as *const _));
                Ok(text)
            }
        };
        let _ = sender.send(choose().ok().filter(|path| !path.is_empty()));
    });
    receiver
}

pub(crate) fn open_file(path: &str) {
    let _ = Command::new("explorer")
        .raw_arg(format!("\"{path}\""))
        .spawn();
}

pub(crate) fn show_in_folder(path: &str) {
    let _ = Command::new("explorer")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn();
}
