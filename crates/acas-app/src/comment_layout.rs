//! A parsed comment as an egui [`LayoutJob`]: the text runs in their faces and colours, the
//! links as the entries' current position labels, and a link map for hit-testing and for the
//! focus outline.
//!
//! The map is kept apart from the job's sections because [`LayoutJob::append`] merges
//! adjacent sections that share a format, so a section is not a span. It instead indexes each
//! link, dead ones included, by its character range into [`LayoutJob::text`], which is the
//! index a galley cursor reports.

use std::ops::Range;

use acas_session::{CommentAlign, CommentDoc, CommentSize, CommentSpan, EntryId, Session};
use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontFamily, FontId, Stroke};

use crate::fonts::bold_family;

/// Colours of a comment's text.
#[derive(Clone, Copy, Debug)]
pub struct CommentColors {
    /// Plain text.
    pub ink: Color32,
    /// A link whose entry exists.
    pub link: Color32,
    /// A link whose entry was deleted, shown as `#?`.
    pub dim: Color32,
}

/// A comment laid out as one egui job, with its links for hit-testing and the focus outline.
pub struct CommentLayout {
    /// The comment's text, in sections of one format each.
    pub job: LayoutJob,
    /// Every link as a character range into [`LayoutJob::text`], in text order, with the entry
    /// it points to — `None` for a dead link, shown as `#?` — so a link's index here is its
    /// index among the comment's link spans. Separate from the sections because
    /// [`LayoutJob::append`] merges adjacent sections with an equal format, so a section
    /// boundary is not a span boundary.
    links: Vec<(Range<usize>, Option<EntryId>)>,
}

impl CommentLayout {
    /// The entry the link under the character `char_index` of [`LayoutJob::text`] points to;
    /// `None` outside a live link or on a dimmed `#?`.
    pub fn target_at(&self, char_index: usize) -> Option<EntryId> {
        self.links
            .iter()
            .find_map(|(range, id)| id.filter(|_| range.contains(&char_index)))
    }

    /// The character range of the `index`-th link of the comment, in text order — dead links
    /// included (a dead link shows `#?`); `None` past the last link.
    pub fn link_range(&self, index: usize) -> Option<Range<usize>> {
        self.links.get(index).map(|(range, _)| range.clone())
    }
}

/// The factor a comment's size scales the base font size by: 1.0 for [`CommentSize::Normal`],
/// 1.25 for [`CommentSize::Medium`], 1.5 for [`CommentSize::Large`].
pub fn size_factor(size: CommentSize) -> f32 {
    match size {
        CommentSize::Normal => 1.0,
        CommentSize::Medium => 1.25,
        CommentSize::Large => 1.5,
    }
}

/// Lays a parsed comment out as one job: every section at `base_size` scaled by
/// [`size_factor`], wrapping at `wrap_width`, centered when [`CommentDoc::align`] is
/// [`CommentAlign::Center`]. A text span is a section in `colors.ink`, in [`bold_family`]
/// when bold and italic as the span says. A link span shows the entry's current position
/// label ([`Session::position_label`]) in the regular face: a live link in `colors.link`
/// with an underline, recorded in the link map; a dead one as a dimmed `#?` in `colors.dim`,
/// not underlined and not in the map. Every link's range is recorded in text order, dead ones
/// included.
pub fn comment_layout(
    doc: &CommentDoc,
    session: &Session,
    base_size: f32,
    colors: CommentColors,
    wrap_width: f32,
) -> CommentLayout {
    let font_size = base_size * size_factor(doc.size);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.halign = match doc.align {
        CommentAlign::Center => Align::Center,
        CommentAlign::Left => Align::LEFT,
    };
    let mut links = Vec::new();
    // The character count of the job's text, the start of the next link's range.
    let mut chars = 0;
    for span in &doc.spans {
        match span {
            CommentSpan::Text { text, bold, italic } => {
                let family = if *bold {
                    bold_family()
                } else {
                    FontFamily::Proportional
                };
                let format = TextFormat {
                    font_id: FontId::new(font_size, family),
                    color: colors.ink,
                    italics: *italic,
                    ..TextFormat::default()
                };
                job.append(text, 0.0, format);
                chars += text.chars().count();
            }
            CommentSpan::Link(id) => {
                let position = session.position_of(*id);
                let live = position.is_some();
                let label = position.map_or_else(|| "#?".to_owned(), |n| format!("#{n}"));
                let range = chars..chars + label.chars().count();
                chars = range.end;
                let format = TextFormat {
                    font_id: FontId::new(font_size, FontFamily::Proportional),
                    color: if live { colors.link } else { colors.dim },
                    underline: if live {
                        Stroke::new(1.0, colors.link)
                    } else {
                        Stroke::NONE
                    },
                    ..TextFormat::default()
                };
                job.append(&label, 0.0, format);
                links.push((range, live.then_some(*id)));
            }
        }
    }
    CommentLayout { job, links }
}
