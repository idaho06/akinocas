//! The help pane: while [`AppState::help`] is `Some`, a side panel placed like the plot pane —
//! `Panel::right` when the session's pane is Beside or Hidden, `Panel::bottom` when Under —
//! declared before the CentralPanel by the caller, so the entry list takes what is left, and
//! taking the plot pane's place while it is open ([`crate::app::AkinoApp::show`]). It draws
//! the page [`acas_keys::help::page`] builds from the registry and the effective key map —
//! cached by the page's kind and the registry's language. The page is the title, then per
//! section a heading, its description if it has one, and one row per binding —
//! the keys in monospace in a fixed-width column (wider on the syntax, functions and library
//! pages, whose keys are typed examples and signatures), then the command's name with its description under it in the
//! weak text colour, wrapping at words. The scroll area fills the panel, so the panel keeps
//! the width its edge is dragged to. The arrows and PgUp/PgDn scroll it: the
//! `Effect::ScrollHelp` steps are collected in [`HelpPane::pending`] and applied to the scroll
//! offset on the next draw.

use acas_commands::{AppState, HelpKind, HelpPage, HelpScroll, Lang, Registry};
use acas_commands::{library_page_in, localize};
use acas_keys::KeyMap;
use acas_session::PanePlace;
use eframe::egui;

use crate::plot::PANE_FRACTION;

/// The visible height of the scroll area assumed before the first frame drew it, in points
/// The page step of a step applied before the first draw.
const DEFAULT_VISIBLE: f32 = 300.0;

/// The help pane's app-side state: the panel's rect
/// and the scroll offset as last drawn (for [`crate::app::AkinoApp::help_rect`] and
/// [`crate::app::AkinoApp::help_offset`]), the scroll steps asked for since the last draw, the
/// scroll area's measurements of the last frame (which the next frame's page step and clamp
/// use), and the page of the kind and language last drawn.
pub(crate) struct HelpPane {
    /// The panel's rect in screen points, as last drawn; `None` while the pane is closed.
    rect: Option<egui::Rect>,
    /// The vertical scroll offset in points, as last drawn; 0 while closed. Kept in f64 so that
    /// opposite steps cancel exactly: a page up after a page down lands on the offset the page
    /// down started from.
    offset: f64,
    /// The scroll steps asked for through `Effect::ScrollHelp` since the last draw, applied on
    /// the next draw.
    pending: Vec<HelpScroll>,
    /// The scroll area's content height as last drawn, for the next frame's clamp.
    content: f32,
    /// The scroll area's visible height as last drawn, for the next frame's page step.
    visible: f32,
    /// The page of the kind and language last drawn, rebuilt only when either changes: the key
    /// pages read the commands' titles and summaries and the mode names in the registry's
    /// language.
    page: Option<(HelpKind, Lang, HelpPage)>,
}

impl HelpPane {
    /// A pane with nothing drawn yet.
    pub(crate) fn new() -> Self {
        Self {
            rect: None,
            offset: 0.0,
            pending: Vec::new(),
            content: 0.0,
            visible: DEFAULT_VISIBLE,
            page: None,
        }
    }

    /// The panel's rect in screen points, as last drawn; `None` while the pane is closed.
    pub(crate) fn rect(&self) -> Option<egui::Rect> {
        self.rect
    }

    /// The vertical scroll offset in points, as last drawn; 0 while closed.
    pub(crate) fn offset(&self) -> f32 {
        self.offset as f32
    }

    /// Records a scroll step asked for through `Effect::ScrollHelp`, applied on the next draw.
    pub(crate) fn scroll(&mut self, step: HelpScroll) {
        self.pending.push(step);
    }
}

/// Draws the help pane into `ui` — right of the entry list when the session's pane is Beside or
/// Hidden, below it when Under, nothing while the help is closed — and records the panel's
/// rect on `pane`. The pane is declared before the CentralPanel by the caller, so the entry
/// list takes what is left.
pub(crate) fn show(
    state: &AppState,
    registry: &Registry,
    keymap: &KeyMap,
    pane: &mut HelpPane,
    ui: &mut egui::Ui,
) {
    let Some(kind) = state.help else {
        pane.rect = None;
        pane.offset = 0.0;
        pane.pending.clear();
        return;
    };
    let screen = ui.ctx().content_rect();
    // Distinct ids for the two placements, so each keeps its own persisted size (egui keys a
    // panel's persisted size by its id alone, whatever its side) — as the plot pane's are.
    let panel = match state.session.pane() {
        PanePlace::Under => {
            egui::Panel::bottom("help_under").default_size(screen.height() * PANE_FRACTION)
        }
        PanePlace::Beside | PanePlace::Hidden => {
            egui::Panel::right("help_beside").default_size(screen.width() * PANE_FRACTION)
        }
    };
    let output = panel.show(ui, |ui| draw(kind, registry, keymap, pane, ui));
    pane.rect = Some(output.response.rect);
}

/// Draws the page of `kind` into the pane's `ui`: the scroll steps asked for since the last
/// draw become the new offset first — one line, or one of the scroll area's visible height
/// from the last frame, per step, clamped to the content — then the cached page in a vertical
/// scroll area, the title followed by each section's heading and grid of rows. Records the
/// scroll offset and the scroll area's measurements on `pane` for the next frame.
fn draw(
    kind: HelpKind,
    registry: &Registry,
    keymap: &KeyMap,
    pane: &mut HelpPane,
    ui: &mut egui::Ui,
) {
    let line =
        f64::from(ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y);
    let page_height = f64::from(pane.visible);
    let max = f64::from((pane.content - pane.visible).max(0.0));
    // The offset is passed to the scroll area only when a step was applied this frame, so a
    // mouse-wheel scroll of any other frame is kept.
    let mut passed = None;
    if !pane.pending.is_empty() {
        let mut offset = pane.offset;
        for step in pane.pending.drain(..) {
            match step {
                HelpScroll::LineUp => offset -= line,
                HelpScroll::LineDown => offset += line,
                HelpScroll::PageUp => offset -= page_height,
                HelpScroll::PageDown => offset += page_height,
            }
        }
        pane.offset = offset.clamp(0.0, max);
        passed = Some(pane.offset as f32);
        ui.ctx().request_repaint();
    }
    let lang = registry.lang();
    if pane
        .page
        .as_ref()
        .is_none_or(|(cached_kind, cached_lang, _)| *cached_kind != kind || *cached_lang != lang)
    {
        // The library page is built in the language; the others are translated once built.
        let built = match kind {
            HelpKind::Library => library_page_in(lang),
            _ => {
                let mut page = acas_keys::help::page(kind, registry, keymap);
                // The syntax page's details are rule ids, which mean nothing in the window.
                if kind == HelpKind::Syntax {
                    for row in page.sections.iter_mut().flat_map(|s| &mut s.rows) {
                        row.detail.clear();
                    }
                }
                localize::page(page, lang)
            }
        };
        pane.page = Some((kind, lang, built));
    }
    let Some((_, _, page)) = pane.page.as_ref() else {
        return;
    };
    // The scroll area fills the panel and does not shrink to its content, so the panel keeps
    // the width its edge is dragged to.
    // A floating bar takes no room of its own and widens over the text on hover: reserve its
    // full width.
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = scroll.bar_width;
    let mut area = egui::ScrollArea::vertical()
        .id_salt("help")
        .auto_shrink([false, false]);
    if let Some(offset) = passed {
        area = area.vertical_scroll_offset(offset);
    }
    let keys_width = match kind {
        HelpKind::Syntax | HelpKind::Functions | HelpKind::Library => SIGNATURE_WIDTH,
        _ => KEYS_WIDTH,
    };
    let output = area.show(ui, |ui| {
        ui.label(egui::RichText::new(&page.title).heading());
        for section in &page.sections {
            ui.add_space(ui.spacing().item_spacing.y);
            ui.label(egui::RichText::new(&section.heading).strong());
            if !section.description.is_empty() {
                let description =
                    egui::RichText::new(&section.description).color(ui.visuals().weak_text_color());
                ui.add(egui::Label::new(description).wrap());
            }
            for row in &section.rows {
                draw_row(row, keys_width, ui);
            }
        }
    });
    // A step applied this frame keeps its exact offset unless egui clamped it; without a step
    // the offset egui reports — a mouse-wheel scroll included — is the new base.
    let reported = output.state.unclamped_offset().y;
    if passed != Some(reported) {
        pane.offset = f64::from(reported);
    }
    pane.content = output.content_size.y;
    pane.visible = output.inner_rect.height();
}

/// The width of a row's keys column, in points: room for `Shift+Right` or `F9, +` in the
/// monospace font; a longer key sequence wraps inside it.
const KEYS_WIDTH: f32 = 110.0;

/// The width of the keys column on the syntax, functions and library pages, in points: room for
/// a signature such as `distance_line(p, a, b, c)` in the monospace font; a longer one, or a
/// longer typed example, wraps inside it.
const SIGNATURE_WIDTH: f32 = 210.0;

/// One row of a help page: the keys in monospace in a fixed-width column, then the command's
/// name with its description under it in the weak text colour, wrapping at words to the
/// pane's width.
fn draw_row(row: &acas_commands::HelpRow, keys_width: f32, ui: &mut egui::Ui) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(keys_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(keys_width);
                ui.add(egui::Label::new(egui::RichText::new(&row.keys).monospace()).wrap());
            },
        );
        ui.vertical(|ui| {
            ui.add(egui::Label::new(row.label.as_str()).wrap());
            if !row.detail.is_empty() {
                let detail = egui::RichText::new(&row.detail).color(ui.visuals().weak_text_color());
                ui.add(egui::Label::new(detail).wrap());
            }
        });
    });
}
