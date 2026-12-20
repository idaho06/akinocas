//! A comment as an egui layout job: size factors, bold and italic faces, links in the hyperlink
//! colour with their targets, dimmed `#?`, centering, and the wrap width.

use acas_app::comment_layout::{CommentColors, comment_layout, size_factor};
use acas_app::fonts::bold_family;
use acas_session::{CommentSize, EntryId, Session, parse_comment};
use eframe::egui::{self, Align, Color32, FontFamily, Stroke};

const INK: Color32 = Color32::from_rgb(10, 20, 30);
const LINK: Color32 = Color32::from_rgb(0, 0, 255);
const DIM: Color32 = Color32::from_rgb(120, 120, 120);

fn colors() -> CommentColors {
    CommentColors {
        ink: INK,
        link: LINK,
        dim: DIM,
    }
}

/// A session of `n` comments with the ids 1..=n.
fn session_of(n: usize) -> Session {
    let mut s = Session::new();
    for k in 1..=n {
        s.append_comment(format!("c{k}"));
    }
    s
}

/// The text of each of the job's sections with its format, in order.
fn sections(job: &egui::text::LayoutJob) -> Vec<(String, &egui::TextFormat)> {
    job.sections
        .iter()
        .map(|s| {
            (
                job.text[s.byte_range.start.0..s.byte_range.end.0].to_string(),
                &s.format,
            )
        })
        .collect()
}

#[test]
fn the_size_factors_are_one_five_quarters_and_one_and_a_half() {
    assert_eq!(size_factor(CommentSize::Normal), 1.0);
    assert_eq!(size_factor(CommentSize::Medium), 1.25);
    assert_eq!(size_factor(CommentSize::Large), 1.5);
}

#[test]
fn text_runs_use_the_regular_bold_and_italic_faces() {
    let s = session_of(0);
    let layout = comment_layout(
        &parse_comment("a **b** *c* ***d***"),
        &s,
        10.0,
        colors(),
        300.0,
    );
    assert_eq!(layout.job.text, "a b c d");
    let parts = sections(&layout.job);
    let faces: Vec<(&str, bool, bool)> = parts
        .iter()
        .map(|(text, f)| (text.as_str(), f.font_id.family == bold_family(), f.italics))
        .collect();
    assert_eq!(
        faces,
        [
            ("a ", false, false),
            ("b", true, false),
            (" ", false, false),
            ("c", false, true),
            (" ", false, false),
            ("d", true, true),
        ]
    );
    for (_, format) in &parts {
        assert_eq!(format.color, INK);
        assert_eq!(format.font_id.size, 10.0);
        assert_eq!(format.underline, Stroke::NONE);
    }
    assert_eq!(
        parts[0].1.font_id.family,
        FontFamily::Proportional,
        "plain text is the proportional face"
    );
}

#[test]
fn the_size_scales_the_font() {
    let s = session_of(0);
    for (stored, size) in [("t", 10.0), ("## t", 12.5), ("# t", 15.0)] {
        let layout = comment_layout(&parse_comment(stored), &s, 10.0, colors(), 300.0);
        for (_, format) in sections(&layout.job) {
            assert_eq!(format.font_id.size, size, "{stored}");
        }
    }
}

#[test]
fn a_live_link_is_underlined_in_the_link_colour_and_has_a_target() {
    let s = session_of(3);
    let layout = comment_layout(&parse_comment("see #{2} now"), &s, 10.0, colors(), 300.0);
    assert_eq!(layout.job.text, "see #2 now");
    let parts = sections(&layout.job);
    let link = parts
        .iter()
        .find(|(t, _)| t == "#2")
        .expect("a link section");
    assert_eq!(link.1.color, LINK);
    assert_ne!(link.1.underline, Stroke::NONE);
    assert_eq!(layout.target_at(3), None, "before the link");
    assert_eq!(layout.target_at(4), Some(EntryId(2)));
    assert_eq!(layout.target_at(5), Some(EntryId(2)));
    assert_eq!(layout.target_at(6), None, "after the link");
}

#[test]
fn adjacent_links_keep_their_own_targets() {
    let s = session_of(3);
    let layout = comment_layout(&parse_comment("#{1}#{3}"), &s, 10.0, colors(), 300.0);
    assert_eq!(layout.job.text, "#1#3");
    assert_eq!(layout.target_at(0), Some(EntryId(1)));
    assert_eq!(layout.target_at(1), Some(EntryId(1)));
    assert_eq!(layout.target_at(2), Some(EntryId(3)));
    assert_eq!(layout.target_at(3), Some(EntryId(3)));
}

#[test]
fn a_link_shows_the_current_position() {
    let mut s = session_of(3);
    s.move_to(EntryId(3), 1).expect("moves");
    let layout = comment_layout(&parse_comment("#{3}"), &s, 10.0, colors(), 300.0);
    assert_eq!(layout.job.text, "#1");
}

#[test]
fn a_deleted_target_is_dimmed_not_underlined_and_not_clickable() {
    let mut s = session_of(3);
    s.delete(EntryId(2)).expect("deletes");
    let layout = comment_layout(&parse_comment("a #{2} b"), &s, 10.0, colors(), 300.0);
    assert_eq!(layout.job.text, "a #? b");
    let parts = sections(&layout.job);
    let dead = parts.iter().find(|(t, _)| t == "#?").expect("a section");
    assert_eq!(dead.1.color, DIM);
    assert_eq!(dead.1.underline, Stroke::NONE);
    for index in 0..6 {
        assert_eq!(layout.target_at(index), None, "{index}");
    }
}

#[test]
fn a_center_comment_is_centered_and_the_job_wraps_at_the_width() {
    let s = session_of(0);
    let left = comment_layout(&parse_comment("text"), &s, 10.0, colors(), 321.0);
    assert_eq!(left.job.halign, Align::LEFT);
    assert_eq!(left.job.wrap.max_width, 321.0);
    let centered = comment_layout(&parse_comment("->text<-"), &s, 10.0, colors(), 321.0);
    assert_eq!(centered.job.halign, Align::Center);
    assert_eq!(centered.job.wrap.max_width, 321.0);
}

#[test]
fn an_empty_comment_is_an_empty_job() {
    let s = session_of(0);
    let layout = comment_layout(&parse_comment(""), &s, 10.0, colors(), 100.0);
    assert_eq!(layout.job.text, "");
    assert_eq!(layout.target_at(0), None);
}

#[test]
fn non_ascii_text_indexes_links_by_character() {
    let s = session_of(2);
    let layout = comment_layout(&parse_comment("ángulo #{2}"), &s, 10.0, colors(), 300.0);
    assert_eq!(layout.job.text, "ángulo #2");
    assert_eq!(layout.target_at(5), None);
    assert_eq!(layout.target_at(7), Some(EntryId(2)));
}
