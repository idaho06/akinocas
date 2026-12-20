//! The demo playback panel: a bottom panel declared after the form panel, so it sits above
//! the author line while the entries stay visible above it. The panel shows the demo's title,
//! `Step n of N`, the phase, and the current step's explanation (hidden while All runs), then
//! the three controls — Next, All, Stop — as a choice row like a form's: each label carries
//! its underlined mnemonic (N, A, S), the selected one is marked, Tab and Shift+Tab move the
//! selection, Enter activates it, and a click selects and activates a control. The widgets'
//! actions are collected while drawing and dispatched after the panels, so the state is not
//! mutated while it borrows it.

use acas_commands::{Action, AppState, CommandId, DemoControl, DemoPhase, DemoStatus};
use eframe::egui;

use crate::menu::mnemonic_job;

/// The demo panel's app-side state.
#[derive(Default)]
pub(crate) struct Demo;

impl Demo {
    /// A demo panel with nothing seen yet.
    pub(crate) fn new() -> Self {
        Self
    }

    /// Draws the playback panel of `state` into `ui`, when a demo is playing, and returns the
    /// actions the widgets collected for the caller to dispatch after drawing.
    pub(crate) fn show(&mut self, state: &AppState, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        match &state.demo {
            DemoStatus::Inactive => {}
            DemoStatus::Playing(playback) => {
                let step = &playback.demo.steps[playback.step];
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&playback.demo.title).strong());
                    ui.label(format!(
                        "Step {} of {}",
                        playback.step + 1,
                        playback.demo.steps.len()
                    ));
                });
                if playback.phase == DemoPhase::Running {
                    ui.label("computing…");
                } else if playback.all {
                    ui.label("running all");
                }
                // The explanation hides while All runs.
                if !playback.all {
                    ui.add(egui::Label::new(&step.explanation).wrap());
                }
                ui.horizontal(|ui| {
                    for (control, label, letter, command) in [
                        (DemoControl::Next, "Next", 'n', "demo.next"),
                        (DemoControl::All, "All", 'a', "demo.all"),
                        (DemoControl::Stop, "Stop", 's', "demo.escape"),
                    ] {
                        // A choice row like a form's: the mnemonic underlined, the selected
                        // control marked; Next is disabled while a job runs, as its activation
                        // is refused then. A click runs the control's command, which selects
                        // and activates it.
                        let text = mnemonic_job(label, letter, ui);
                        let enabled =
                            control != DemoControl::Next || playback.phase == DemoPhase::Waiting;
                        let widget = egui::Button::selectable(playback.focus == control, text);
                        if ui.add_enabled(enabled, widget).clicked() {
                            actions.push(Action::Run(CommandId::new(command)));
                        }
                    }
                });
            }
        }
        actions
    }
}
