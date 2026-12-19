//! The demo chooser and playback panel: a bottom panel declared after the form panel, so it
//! sits above the author line while the entries stay visible above it. The chooser lists the
//! catalog's demos — each row `Title · N steps` with the description under it, the selected
//! row marked; a click picks the row and starts its demo. The playback panel shows the demo's
//! title, `Step n of N`, the phase, and the current step's explanation (hidden while All
//! runs), with Next, All and Stop buttons that run the same commands as the keys. The
//! widgets' actions are collected while drawing and dispatched after the panels, so the state
//! is not mutated while it borrows it.

use acas_commands::{Action, AppState, CommandId, DemoPhase, DemoStatus};
use eframe::egui;

/// The demo panel's app-side state.
#[derive(Default)]
pub(crate) struct Demo;

impl Demo {
    /// A demo panel with nothing seen yet.
    pub(crate) fn new() -> Self {
        Self
    }

    /// Draws the chooser or the playback panel of `state` into `ui`, when a demo is active,
    /// and returns the actions the widgets collected for the caller to dispatch after drawing.
    pub(crate) fn show(&mut self, state: &AppState, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        match &state.demo {
            DemoStatus::Inactive => {}
            DemoStatus::Choosing(chooser) => {
                for (index, demo) in chooser.demos.iter().enumerate() {
                    let label = format!("{} · {} steps", demo.title, demo.steps.len());
                    // A click picks the row and starts its demo, dispatched in that order.
                    if ui
                        .selectable_label(index == chooser.selected, label)
                        .clicked()
                    {
                        actions.push(Action::DemoPick(index));
                        actions.push(Action::Run(CommandId::new("demo.enter")));
                    }
                    ui.label(egui::RichText::new(&demo.description).weak());
                }
            }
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
                    // Next is disabled while a job runs, as the key is refused then.
                    if ui
                        .add_enabled(
                            playback.phase == DemoPhase::Waiting,
                            egui::Button::new("Next"),
                        )
                        .clicked()
                    {
                        actions.push(Action::Run(CommandId::new("demo.enter")));
                    }
                    if ui.button("All").clicked() {
                        actions.push(Action::Run(CommandId::new("demo.all")));
                    }
                    if ui.button("Stop").clicked() {
                        actions.push(Action::Run(CommandId::new("demo.escape")));
                    }
                });
            }
        }
        actions
    }
}
