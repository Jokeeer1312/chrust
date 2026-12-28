//! Actualizaciones con Velopack, desde las releases de GitHub. La búsqueda y la
//! descarga van en otro hilo para no parar la ventana.

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use velopack::{sources::GithubSource, UpdateCheck, UpdateInfo, UpdateManager};

const REPO: &str = "https://github.com/Jokeeer1312/chrust";

#[derive(Default)]
pub(crate) enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Downloading(String),
    /// Descargada: falta reiniciar para instalarla.
    Ready(Box<UpdateInfo>),
    /// El exe suelto (compilado o del zip) no puede actualizarse.
    NotInstalled,
    Failed(String),
}

#[derive(Default)]
pub(crate) struct Updates {
    pub(crate) status: Status,
    receiver: Option<Receiver<Status>>,
}

impl Updates {
    pub(crate) fn busy(&self) -> bool {
        self.receiver.is_some()
    }

    /// Busca una versión nueva y, si la hay, la descarga.
    pub(crate) fn check(&mut self, ctx: &egui::Context) {
        if self.busy() || matches!(self.status, Status::Ready(_)) {
            return;
        }
        let (sender, receiver) = channel();
        self.receiver = Some(receiver);
        self.status = Status::Checking;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let status = search(&sender, &ctx);
            let _ = sender.send(status);
            ctx.request_repaint();
        });
    }

    /// Recoge lo que haya dicho el otro hilo. Devuelve la versión cuando acaba
    /// de quedar lista para instalar.
    pub(crate) fn poll(&mut self) -> Option<String> {
        let receiver = self.receiver.as_ref()?;
        let mut ready = None;
        let mut finished = false;
        for status in receiver.try_iter() {
            finished = !matches!(status, Status::Downloading(_));
            if let Status::Ready(info) = &status {
                ready = Some(info.TargetFullRelease.Version.clone());
            }
            self.status = status;
        }
        if finished {
            self.receiver = None;
        }
        ready
    }

    /// Deja el instalador esperando a que Chrust se cierre; al terminar lo
    /// vuelve a abrir. Quien llama tiene que cerrar la ventana.
    pub(crate) fn apply_on_exit(&mut self) -> bool {
        let Status::Ready(info) = &self.status else {
            return false;
        };
        let result = manager().and_then(|manager| {
            let no_args: [&str; 0] = [];
            manager.wait_exit_then_apply_updates(&info.TargetFullRelease, false, true, no_args)
        });
        match result {
            Ok(()) => true,
            Err(err) => {
                self.status = Status::Failed(err.to_string());
                false
            }
        }
    }
}

fn manager() -> Result<UpdateManager, velopack::Error> {
    UpdateManager::new(GithubSource::new(REPO, None, false), None, None)
}

fn search(sender: &Sender<Status>, ctx: &egui::Context) -> Status {
    let Ok(manager) = manager() else {
        return Status::NotInstalled;
    };
    let result = manager.check_for_updates().and_then(|check| {
        let UpdateCheck::UpdateAvailable(info) = check else {
            return Ok(Status::UpToDate);
        };
        let version = info.TargetFullRelease.Version.clone();
        let _ = sender.send(Status::Downloading(version));
        ctx.request_repaint();
        manager.download_updates(&info, None)?;
        Ok(Status::Ready(info))
    });
    result.unwrap_or_else(|err| Status::Failed(err.to_string()))
}
