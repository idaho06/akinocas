//! A parsed comment as an egui [`LayoutJob`]: the text runs in their faces and colours, the
//! links as the entries' current position labels, and a link map for hit-testing.
//!
//! The link map is kept apart from the job's sections because [`LayoutJob::append`] merges
//! adjacent sections that share a format, so a section is not a span. The map instead indexes
//! each live link by its character range into [`LayoutJob::text`], which is the index a galley
//! cursor reports.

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
    /// A link whose entry no longer exists, shown as `#?`.
    pub dim: Color32,
}

/// A comment laid out as one egui job, with its live links for hit-testing.
pub struct CommentLayout {
    /// The comment's text, in sections of one format each.
    pub job: LayoutJob,
    /// The live links as character ranges into [`LayoutJob::text`] with the entry each points
    /// to. Separate from the sections because [`LayoutJob::append`] merges adjacent sections
    /// with an equal format, so a section boundary is not a span boundary.
    links: Vec<(Range<usize>, EntryId)>,
}

impl CommentLayout {
    /// The entry the link under the character `char_index` of [`LayoutJob::text`] points to;
    /// `None` outside a live link or on a dimmed `#?`.
    pub fn target_at(&self, char_index: usize) -> Option<EntryId> {
        self.links
            .iter()
            .find_map(|(range, id)| range.contains(&char_index).then_some(*id))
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
/// not underlined and not in the map.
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
            }
            CommentSpan::Link(id) => {
                let label = session.position_label(*id);
                let live = session.position_of(*id).is_some();
                // The label's character range starts where the job's text ends so far.
                let start = job.text.chars().count();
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
                if live {
                    links.push((start..start + label.chars().count(), *id));
                }
            }
        }
    }
    CommentLayout { job, links }
}
