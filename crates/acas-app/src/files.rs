//! The file dialog: [`FileChooser`] is how the app asks for a file; [`RfdChooser`] shows the
//! native dialog on its own thread, so the frame loop keeps painting, [`FakeChooser`] answers
//! from a queue in tests.
//!
//! The app starts a dialog for each [`acas_commands::Effect::ChooseFile`] and polls the chooser
//! every frame; the answer goes back to `update()` as [`acas_commands::Action::FileChosen`] with
//! the request's purpose. While a dialog is open a second `ChooseFile` is ignored.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use acas_commands::{FilePurpose, FileRequest};
use acas_i18n::Lang;
use eframe::egui;

/// Shows a file dialog and reports its answer.
pub trait FileChooser {
    /// Starts a dialog for `request`, with its filter names in `lang`; `ctx` is woken when the
    /// answer arrives.
    fn start(&mut self, request: &FileRequest, lang: Lang, ctx: &egui::Context);
    /// The answer of the dialog started last, once there is one: `Some(Some(path))` for a
    /// chosen file, `Some(None)` when it was cancelled, `None` while it is still open (or none
    /// was started). Each answer is returned once.
    fn poll(&mut self) -> Option<Option<PathBuf>>;
}

/// The native dialog (`rfd`), run on its own thread. Open and Save dialogs filter `*.acas`;
/// Export LaTeX filters `*.tex`; Export plot filters `*.svg` and `*.png`. The suggested file
/// sets the starting folder and name. The filter names are the `app-filter-` messages of
/// [`crate::text`] in the language the dialog starts with; `LaTeX` stays as it is.
#[derive(Debug, Default)]
pub struct RfdChooser {
    answer: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
}

impl FileChooser for RfdChooser {
    fn start(&mut self, request: &FileRequest, lang: Lang, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.answer = Some(rx);
        let request = request.clone();
        let ctx = ctx.clone();
        // The dialog blocks, so it runs on its own thread: the frame loop keeps
        // painting, and the answer wakes the UI when it arrives.
        std::thread::spawn(move || {
            let answer = run_dialog(&request, lang);
            let _ = tx.send(answer);
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) -> Option<Option<PathBuf>> {
        let answer = match self.answer.as_ref()?.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            // The dialog's thread died without answering: count it as cancelled, so the app's
            // next dialog is not blocked forever.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        self.answer = None;
        Some(answer)
    }
}

/// Runs the native dialog for `request` on the calling thread: the purpose sets the filter and
/// the dialog's kind (Open picks a file, every other purpose saves one), the suggested file the
/// starting folder and name. The filter names are read in `lang`, with the English text as the
/// fallback.
fn run_dialog(request: &FileRequest, lang: Lang) -> Option<PathBuf> {
    let saving = !matches!(request.purpose, FilePurpose::Open);
    let mut dialog = rfd::FileDialog::new();
    dialog = match request.purpose {
        FilePurpose::Open | FilePurpose::Save => dialog.add_filter(
            acas_i18n::text_or(lang, "app-filter-session", "AkinoCAS session"),
            &["acas"],
        ),
        FilePurpose::ExportLatex => dialog.add_filter("LaTeX", &["tex"]),
        FilePurpose::ExportPlot => dialog
            .add_filter(
                acas_i18n::text_or(lang, "app-filter-svg", "SVG image"),
                &["svg"],
            )
            .add_filter(
                acas_i18n::text_or(lang, "app-filter-png", "PNG image"),
                &["png"],
            ),
        FilePurpose::ExportView => dialog.add_filter(
            acas_i18n::text_or(lang, "app-filter-png", "PNG image"),
            &["png"],
        ),
    };
    if let Some(suggested) = &request.suggested {
        if let Some(parent) = suggested.parent() {
            dialog = dialog.set_directory(parent);
        }
        if let Some(name) = suggested.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy().into_owned());
        }
    }
    if saving {
        dialog.save_file()
    } else {
        dialog.pick_file()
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
        self.lock().answers.push_back(path);
    }

    /// The requests of every dialog started, in order.
    pub fn requests(&self) -> Vec<FileRequest> {
        self.lock().requests.clone()
    }

    /// Locks the chooser's shared state, recovering it when a panicking thread poisoned it.
    fn lock(&self) -> std::sync::MutexGuard<'_, FakeInner> {
        crate::app::lock(&self.inner)
    }
}

impl FileChooser for FakeChooser {
    fn start(&mut self, request: &FileRequest, _lang: Lang, _ctx: &egui::Context) {
        let mut inner = self.lock();
        inner.requests.push(request.clone());
        inner.open = true;
    }

    fn poll(&mut self) -> Option<Option<PathBuf>> {
        let mut inner = self.lock();
        if !inner.open {
            return None;
        }
        let answer = inner.answers.pop_front()?;
        inner.open = false;
        Some(answer)
    }
}
