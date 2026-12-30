//! Formatting helpers for the compact `board` tool.

use std::fmt::Write;

use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::{Stage, shorten};
use owo_git_domain::prompt::limit;
use owo_git_domain::redact::Masked;

use super::super::board::BoardView;
use super::board::Filter;

/// Maximum length of one `board` response, in Unicode characters.
pub(super) const MAX_BOARD_CHARS: usize = 6_000;
const MAX_LIST_TITLE_CHARS: usize = 120;
const CUT_NOTICE_RESERVE: usize = 48;
const STAGES: [Stage; 7] = [
    Stage::Doing,
    Stage::Review,
    Stage::Planned,
    Stage::Idea,
    Stage::Done,
    Stage::Archived,
    Stage::Dropped,
];

pub(super) fn format_list(view: &BoardView, filter: Filter, offset: usize) -> String {
    let mut items: Vec<&Shown> = view
        .cards
        .iter()
        .filter(|s| match filter {
            Filter::Open => s.card.stage.is_open(),
            Filter::Only(stage) => s.card.stage == stage,
        })
        .collect();
    if filter == Filter::Open {
        // Stable sort keeps the user's order inside each column.
        items.sort_by_key(|s| stage_rank(s.card.stage));
    }

    let header = list_header(view, filter, items.len());
    if items.is_empty() {
        return cut_to_chars(
            &format!("{header}\nNo cards in this view."),
            MAX_BOARD_CHARS,
        );
    }
    if offset >= items.len() {
        let msg = format!(
            "{header}\nNo cards at offset {offset} ({} cards in this view).",
            items.len()
        );
        return cut_to_chars(&msg, MAX_BOARD_CHARS);
    }

    let header_chars = header.chars().count();
    let closed: String = counts_text(view.cards.iter().filter(|s| !s.card.stage.is_open()));
    let mut masked = Masked::default();
    let mut lines = Vec::new();
    let mut body_chars = 0usize;
    let mut end = offset;

    while end < items.len() {
        let line = format_list_line(items[end], &mut masked);
        let footer = list_footer(&items[end + 1..], end + 1, view.numbering, filter, &closed);
        let next_body = body_chars + usize::from(!lines.is_empty()) + line.chars().count();
        let footer_chars = if footer.is_empty() {
            0
        } else {
            1 + footer.chars().count()
        };
        if header_chars + 1 + next_body + footer_chars <= MAX_BOARD_CHARS {
            lines.push(line);
            body_chars = next_body;
            end += 1;
            continue;
        }
        if end == offset {
            // Guarantee forward progress even if a single card is unusually wide.
            let room = MAX_BOARD_CHARS.saturating_sub(header_chars + 1 + footer_chars);
            lines.push(shorten(&line, room.saturating_sub(1)));
            end += 1;
        }
        break;
    }

    let footer = list_footer(&items[end..], end, view.numbering, filter, &closed);
    let mut out = format!("{header}\n{}", lines.join("\n"));
    if !footer.is_empty() {
        let _ = write!(out, "\n{footer}");
    }
    out
}

pub(super) fn format_card(shown: &Shown, numbering: u64, masked: &mut Masked) -> String {
    let card = &shown.card;
    let mut out = format!("Board card (numbering {numbering})\n");
    let _ = writeln!(out, "id: {}", one_line(&masked.mask(&card.id)));
    let _ = writeln!(out, "stage: {}", stage_name(card.stage));
    let _ = writeln!(out, "title: {}", one_line(&masked.mask(&card.title)));
    if shown.weight > 0 {
        let _ = writeln!(out, "importance: {}", shown.weight);
    }
    if !card.labels.is_empty() {
        let _ = writeln!(out, "labels: {}", mask_labels(&card.labels, masked));
    }
    if let Some(paper) = &card.file {
        let path = one_line(&masked.mask(&paper.path));
        let place = paper
            .line
            .map_or_else(|| path.clone(), |l| format!("{path}:{l}"));
        let _ = writeln!(out, "file: {place} ({}/{} done)", paper.done, paper.all);
    }
    if card.unsorted {
        out.push_str("unsorted: true\n");
    }
    if !card.open_steps.is_empty() {
        let _ = writeln!(out, "open_steps ({}):", card.open_steps.len());
        for step in &card.open_steps {
            let _ = writeln!(out, "- {}", one_line(&masked.mask(step)));
        }
    }
    let note = masked.mask(&card.note);
    if !note.trim().is_empty() {
        let _ = writeln!(out, "note:\n{}", note.trim_end());
    }
    cut_to_chars(out.trim_end(), MAX_BOARD_CHARS)
}

fn list_header(view: &BoardView, filter: Filter, shown_total: usize) -> String {
    match filter {
        Filter::Only(stage) => format!(
            "Board (numbering {}; stage={}: {shown_total})",
            view.numbering,
            stage_name(stage)
        ),
        Filter::Open => {
            let open = counts_text(view.cards.iter().filter(|s| s.card.stage.is_open()));
            let closed = counts_text(view.cards.iter().filter(|s| !s.card.stage.is_open()));
            let open = if open.is_empty() {
                "open: 0".to_owned()
            } else {
                open
            };
            let tail = if closed.is_empty() {
                String::new()
            } else {
                format!("; closed: {closed}")
            };
            format!("Board (numbering {}; {open}{tail})", view.numbering)
        }
    }
}

fn list_footer(rest: &[&Shown], next: usize, num: u64, filter: Filter, closed: &str) -> String {
    if !rest.is_empty() {
        let left = counts_text(rest.iter().copied());
        return format!("Not shown: {left}. Next page: offset={next} (pass numbering={num}).");
    }
    if filter == Filter::Open && !closed.is_empty() {
        return format!(
            "Closed not shown: {closed}. Use stage=\"done|archived|dropped\" to list them, or card=\"<id>\" for full note and steps."
        );
    }
    "Use card=\"<id>\" for full note and steps.".to_owned()
}

fn format_list_line(shown: &Shown, masked: &mut Masked) -> String {
    let card = &shown.card;
    let mut line = format!(
        "[{}] id={}",
        stage_name(card.stage),
        one_line(&masked.mask(&card.id))
    );
    if shown.weight > 0 {
        let _ = write!(line, " {}", "!".repeat(usize::from(shown.weight)));
    }
    if !card.labels.is_empty() {
        let labels = mask_labels(&card.labels, masked);
        let _ = write!(line, " [{labels}]");
    }
    let steps = card.open_steps.len();
    if steps > 0 {
        let word = if steps == 1 { "step" } else { "steps" };
        let _ = write!(line, " ({steps} {word} left)");
    }
    let title = shorten(&one_line(&masked.mask(&card.title)), MAX_LIST_TITLE_CHARS);
    if !title.is_empty() {
        let _ = write!(line, " {title}");
    }
    line
}

fn mask_labels(labels: &[String], masked: &mut Masked) -> String {
    labels
        .iter()
        .map(|l| one_line(&masked.mask(l)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn cut_to_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let (cut, _) = limit(text, max_chars.saturating_sub(CUT_NOTICE_RESERVE));
    if cut.chars().count() <= max_chars {
        cut
    } else {
        cut.chars().take(max_chars).collect()
    }
}

fn counts_text<'a>(cards: impl Iterator<Item = &'a Shown>) -> String {
    let mut counts = [0usize; 7];
    for card in cards {
        counts[stage_rank(card.card.stage)] += 1;
    }
    STAGES
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| format!("{} {n}", stage_name(*s)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn stage_rank(stage: Stage) -> usize {
    match stage {
        Stage::Doing => 0,
        Stage::Review => 1,
        Stage::Planned => 2,
        Stage::Idea => 3,
        Stage::Done => 4,
        Stage::Archived => 5,
        Stage::Dropped => 6,
    }
}

fn stage_name(stage: Stage) -> &'static str {
    match stage {
        Stage::Idea => "idea",
        Stage::Planned => "planned",
        Stage::Doing => "doing",
        Stage::Review => "review",
        Stage::Done => "done",
        Stage::Archived => "archived",
        Stage::Dropped => "dropped",
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
