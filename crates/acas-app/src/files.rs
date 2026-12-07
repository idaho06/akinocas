//! The file dialog (implementation-plan P8.1d; ADR 0029 §1, §15): [`FileChooser`] is how the
//! app asks for a file; [`RfdChooser`] shows the native dialog on its own thread (spike S8: the
//! frame loop keeps painting), [`FakeChooser`] answers from a queue in tests.
//!
//! The app starts a dialog for each [`acas_commands::Effect::ChooseFile`] and polls the chooser
//! every frame; the answer goes back to `update()` as [`acas_commands::Action::FileChosen`] with
//! the request's purpose. While a dialog is open a second `ChooseFile` is ignored.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use acas_commands::FileRequest;
use eframe::egui;

/// Shows a file dialog and reports its answer.
pub trait FileChooser {
    /// Starts a dialog for `request`; `ctx` is woken when the answer arrives.
    fn start(&mut self, request: &FileRequest, ctx: &egui::Context);
    /// The answer of the dialog started last, once there is one: `Some(Some(path))` for a
    /// chosen file, `Some(None)` when it was cancelled, `None` while it is still open (or none
    /// was started). Each answer is returned once.
    fn poll(&mut self) -> Option<Option<PathBuf>>;
}

/// The native dialog (`rfd`), run on its own thread. Open and Save dialogs filter `*.acas`;
/// Export LaTeX filters `*.tex`; Export plot filters `*.svg` and `*.png`. The suggested file
/// sets the starting folder and name.
#[derive(Debug, Default)]
pub struct RfdChooser {
    answer: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
}

impl FileChooser for RfdChooser {
    fn start(&mut self, request: &FileRequest, ctx: &egui::Context) {
        let _ = (request, ctx);
        todo!("P8.1d")
    }

    fn poll(&mut self) -> Option<Option<PathBuf>> {
        todo!("P8.1d")
    }
}

/// A chooser for tests: [`FakeChooser::answer`] queues the answers, which are given one per
/// started dialog, in order; the requests are recorded. Clones share the same queue, so a test
/// keeps one clone and gives the other to the app.
#[derive(Clone, Debug, Default)]
pub struct FakeChooser {
    inner: Arc<Mutex<FakeInner>>,
}

#[derive(Debug, Default)]
struct FakeInner {
    answers: VecDeque<Option<PathBuf>>,
    requests: Vec<FileRequest>,
    open: bool,
}

impl FakeChooser {
    /// A chooser with no answers queued.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues the answer of a later dialog: a path, or `None` for a cancelled one.
    pub fn answer(&self, path: Option<PathBuf>) {
        let _ = path;
        todo!("P8.1d")
    }

    /// The requests of every dialog started so far, in order.
    pub fn requests(&self) -> Vec<FileRequest> {
        todo!("P8.1d")
    }
}

impl FileChooser for FakeChooser {
    fn start(&mut self, request: &FileRequest, ctx: &egui::Context) {
        let _ = (request, ctx, &self.inner);
        todo!("P8.1d")
    }

    fn poll(&mut self) -> Option<Option<PathBuf>> {
        todo!("P8.1d")
    }
}
