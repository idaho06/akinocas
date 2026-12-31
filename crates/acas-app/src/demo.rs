//! The demo playback panel: a bottom panel declared after the form panel, so it sits above
//! the author line while the entries stay visible above it. The panel shows the demo's title,
//! the step line, the phase, and the current step's explanation (hidden while All runs), then
//! the three controls — Next, All, Stop — as a choice row like a form's: each label carries
//! its underlined mnemonic letter, the selected one is marked, Tab and Shift+Tab move the
//! selection, Enter activates it, and a click selects and activates a control. The widgets'
//! actions are collected while drawing and dispatched after the panels, so the state is not
//! mutated while it borrows it. The fixed texts are the `app-demo-` messages of
//! [`acas_i18n`], read in the interface language with the English text as the fallback; the
//! controls' keys, mnemonic letters and command ids do not change with the language.

use acas_commands::{Action, CommandId, DemoControl, DemoPhase, DemoPlayback};
use acas_i18n::Lang;
use eframe::egui;

use crate::menu::mnemonic_job;

/// Draws the playback panel of `playback` into `ui` in `lang` and returns the actions the
/// widgets collected for the caller to dispatch after drawing.
pub(crate) fn show(playback: &DemoPlayback, lang: Lang, ui: &mut egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    let step = &playback.demo.steps[playback.step];
    let number = (playback.step + 1).to_string();
    let total = playback.demo.steps.len().to_string();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(&playback.demo.title).strong());
        ui.label(acas_i18n::format_or(
            lang,
            "app-demo-step",
            &[("step", &number), ("total", &total)],
            &format!("Step {number} of {total}"),
        ));
    });
    if playback.phase == DemoPhase::Running {
        ui.label(acas_i18n::text_or(lang, "app-demo-computing", "computing…"));
    } else if playback.all {
        ui.label(acas_i18n::text_or(
            lang,
            "app-demo-running-all",
            "running all",
        ));
    }
    // The explanation hides while All runs.
    if !playback.all {
        ui.add(egui::Label::new(&step.explanation).wrap());
    }
    ui.horizontal(|ui| {
        for (control, id, english, letter, command) in [
            (DemoControl::Next, "app-demo-next", "Next", 'n', "demo.next"),
            (DemoControl::All, "app-demo-all", "All", 'a', "demo.all"),
            (
                DemoControl::Stop,
                "app-demo-stop",
                "Stop",
                's',
                "demo.escape",
            ),
        ] {
            // A choice row like a form's: the mnemonic underlined, the selected control
            // marked; Next is disabled while a job runs, as its activation is refused then. A
            // click runs the control's command, which selects and activates it. The letter is
            // underlined only where the translated label has it, as the menus' labels are.
            let label = acas_i18n::text_or(lang, id, english);
            let text = mnemonic_job(&label, letter, ui);
            let enabled = control != DemoControl::Next || playback.phase == DemoPhase::Waiting;
            let widget = egui::Button::selectable(playback.focus == control, text);
            if ui.add_enabled(enabled, widget).clicked() {
                actions.push(Action::Run(CommandId::new(command)));
            }
        }
    });
    actions
}
