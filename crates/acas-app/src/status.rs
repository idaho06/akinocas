//! The status line: the bottom-most panel, below the author line, in
//! three parts — the mode and the settings on the left, the message or the highlighted entry's
//! origin in the middle (in the error colour when it is an error, in the warning colour when it
//! is a warning), and the engine job's time
//! right-aligned on the right. [`JobClock`] is that time part.

use std::time::{Duration, Instant};

use acas_commands::StatusLine;
use acas_i18n::Lang;
use eframe::egui;

/// The gap between the status line's left part (the mode and settings) and its middle part:
/// set apart, so `… · real · rad typed` does not read as one more setting.
const MIDDLE_GAP: f32 = 24.0;

/// The status line's time part, measured in the app with [`Instant`]: the engine host calls
/// [`Self::job_sent`] when it submits a job and [`Self::job_answered`] when it collects the
/// job's reply.
pub(crate) struct JobClock {
    /// When the pending job was sent, if one is pending.
    started: Option<Instant>,
    /// How long the last answered job took, when it was answered with a result or an engine
    /// error; `None` after a cancelled job or an unavailable engine, and before any job.
    last: Option<Duration>,
}

impl JobClock {
    /// A clock with no job sent yet.
    pub(crate) fn new() -> Self {
        Self {
            started: None,
            last: None,
        }
    }

    /// Records that a job was submitted now: the time part counts up from here while the job
    /// runs, and any earlier compute time is forgotten.
    pub(crate) fn job_sent(&mut self) {
        self.started = Some(Instant::now());
        self.last = None;
    }

    /// Records the pending job's answer: `timed` — its elapsed time becomes the compute time —
    /// or `!timed` — no time part.
    pub(crate) fn job_answered(&mut self, timed: bool) {
        self.last = match (self.started.take(), timed) {
            (Some(start), true) => Some(start.elapsed()),
            _ => None,
        };
    }

    /// The time part's text in `lang`, if there is one: `computing… {t:.1} seconds` while a
    /// job runs, else `Compute time: {t:.1} seconds` with the last answered job's time — the
    /// `app-computing` and `app-compute-time` messages, with the seconds passed as text
    /// already formatted to one decimal, so no locale number formatting applies.
    pub(crate) fn text(&self, lang: Lang) -> Option<String> {
        if let Some(start) = self.started {
            let seconds = format!("{:.1}", start.elapsed().as_secs_f64());
            Some(acas_i18n::format_or(
                lang,
                "app-computing",
                &[("seconds", &seconds)],
                &format!("computing… {seconds} seconds"),
            ))
        } else {
            self.last.map(|d| {
                let seconds = format!("{:.1}", d.as_secs_f64());
                acas_i18n::format_or(
                    lang,
                    "app-compute-time",
                    &[("seconds", &seconds)],
                    &format!("Compute time: {seconds} seconds"),
                )
            })
        }
    }
}

/// Draws the status line into `ui`: the mode and settings on the left, `line.text` in the
/// middle (in the error colour when `line.error`, in the warning colour when `line.warning`),
/// and `time` right-aligned on the right, if there is one.
pub(crate) fn show(line: &StatusLine, time: Option<&str>, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        part(ui, &format!("{} · {}", line.mode, line.settings), None);
        ui.add_space(MIDDLE_GAP);
        let color = if line.error {
            Some(ui.visuals().error_fg_color)
        } else if line.warning {
            Some(ui.visuals().warn_fg_color)
        } else {
            None
        };
        part(ui, &line.text, color);
        if let Some(time) = time {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                part(ui, time, None);
            });
        }
    });
}

/// Draws `text` as a label in `ui`, in `color` when given.
fn part(ui: &mut egui::Ui, text: &str, color: Option<egui::Color32>) {
    let mut rich = egui::RichText::new(text);
    if let Some(color) = color {
        rich = rich.color(color);
    }
    ui.label(rich);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_job_counts_its_seconds_in_each_language() {
        let mut clock = JobClock::new();
        clock.job_sent();
        for (lang, start, end) in [
            (Lang::En, "computing… 0.", " seconds"),
            (Lang::Es, "calculando… 0.", " segundos"),
        ] {
            let text = clock.text(lang).expect("a running job");
            assert!(text.starts_with(start) && text.ends_with(end), "{text}");
        }
    }
}
