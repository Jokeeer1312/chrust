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

/// Un momento en la hora del equipo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LocalDate {
    pub(crate) year: u16,
    pub(crate) month: u16,
    pub(crate) day: u16,
    /// 0 es domingo.
    pub(crate) weekday: u16,
}

impl LocalDate {
    pub(crate) fn numeric(self) -> String {
        format!("{:02}/{:02}/{}", self.day, self.month, self.year)
    }
}

fn local_system_time(unix: u64) -> SYSTEMTIME {
    // FILETIME cuenta décimas de microsegundo desde 1601.
    let ticks = unix
        .saturating_add(11_644_473_600)
        .saturating_mul(10_000_000);
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        let _ = FileTimeToSystemTime(&file, &mut utc)
            .and_then(|()| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local));
    }
    local
}

pub(crate) fn local_date(unix: u64) -> LocalDate {
    let time = local_system_time(unix);
    LocalDate {
        year: time.wYear,
        month: time.wMonth,
        day: time.wDay,
        weekday: time.wDayOfWeek,
    }
}

/// `hh:mm` en la hora del equipo.
pub(crate) fn local_time(unix: u64) -> String {
    let time = local_system_time(unix);
    format!("{:02}:{:02}", time.wHour, time.wMinute)
}

/// "Hoy, lunes 28 de diciembre de 2026".
pub(crate) fn day_title(date: LocalDate, today: LocalDate, yesterday: LocalDate) -> String {
    const DAYS: [&str; 7] = [
        "domingo",
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábado",
    ];
    const MONTHS: [&str; 12] = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    let weekday = DAYS.get(usize::from(date.weekday)).unwrap_or(&"");
    let month = usize::from(date.month).checked_sub(1);
    let month = month.and_then(|index| MONTHS.get(index)).unwrap_or(&"");
    let full = format!("{weekday} {} de {month} de {}", date.day, date.year);
    if date == today {
        format!("Hoy, {full}")
    } else if date == yesterday {
        format!("Ayer, {full}")
    } else {
        let mut chars = full.chars();
        let first = chars.next().map(|c| c.to_uppercase().to_string());
        first.unwrap_or_default() + chars.as_str()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titulos_de_los_dias() {
        let day = |day, weekday| LocalDate {
            year: 2026,
            month: 12,
            day,
            weekday,
        };
        let title = |date| day_title(date, day(28, 1), day(27, 0));
        assert_eq!(title(day(28, 1)), "Hoy, lunes 28 de diciembre de 2026");
        assert_eq!(title(day(27, 0)), "Ayer, domingo 27 de diciembre de 2026");
        assert_eq!(title(day(26, 6)), "Sábado 26 de diciembre de 2026");
        assert_eq!(day(5, 6).numeric(), "05/12/2026");
        // Una fecha imposible no debe hacer caer la página.
        let _ = local_date(u64::MAX);
    }
}
