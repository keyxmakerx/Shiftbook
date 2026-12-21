//! Items (round 15, step 1): one record per ticket number.
//!
//! A ticket can be in the Tickets tray on many days and on many entries. Each of those rows
//! is an **occurrence** of one item. The item holds what is true of the ticket itself: whether
//! it's done, its one notepad and the project it was last given. Occurrences keep a copy of
//! the item's done tick and notepad, so every screen that reads them agrees.
//!
//! - Ticking it done finishes every occurrence.
//! - Reopening it on a day reopens the occurrences from that day on ([`reopens`]); earlier
//!   days keep what they were.
//! - Writing the notepad anywhere writes it everywhere.
//! - Pasting a ticket again finds its item: the new occurrence starts open, with the item's
//!   notepad and project.
//! - Data from before items: the newest occurrence decides done and project, and differing
//!   notepads are merged so none is lost ([`seed_item`]).

use time::{Date, OffsetDateTime};

use crate::dates::format_date;
use crate::error::CoreError;
use crate::ids::ProjectId;

/// What an item is. Only tickets exist so far; tasks and chores join in a later step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// Something with a number from another system, e.g. INC0045678.
    Ticket,
    /// A to-do of the owner's own.
    Task,
    /// Recurring work.
    Chore,
}

impl ItemKind {
    /// The stored name.
    pub const fn as_str(self) -> &'static str {
        match self {
            ItemKind::Ticket => "ticket",
            ItemKind::Task => "task",
            ItemKind::Chore => "chore",
        }
    }

    /// Read a stored name.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        match text {
            "ticket" => Ok(ItemKind::Ticket),
            "task" => Ok(ItemKind::Task),
            "chore" => Ok(ItemKind::Chore),
            other => Err(CoreError::NotAChoice {
                value: other.to_string(),
            }),
        }
    }
}

/// One row a ticket appears on, as far as making its item goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence<'a> {
    /// The day it's on (the tray's day, or the entry's).
    pub date: Date,
    /// When the row last changed.
    pub updated_at: OffsetDateTime,
    /// False for a removed row.
    pub live: bool,
    /// Its done tick.
    pub done: bool,
    /// Its notepad.
    pub note: Option<&'a str>,
    /// The project it rolls up under: `Some` for a tray row (which may have none), `None`
    /// for an entry's ticket, whose project is the entry's.
    pub project: Option<Option<ProjectId>>,
}

/// What a new item starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSeed {
    /// Done when its newest occurrence is.
    pub done: bool,
    /// Every different notepad, newest first.
    pub note: Option<String>,
    /// The project of its newest tray row.
    pub project: Option<ProjectId>,
}

/// The state an item takes from rows written before items existed. Removed rows only count
/// when there is nothing else.
pub fn seed_item(occurrences: &[Occurrence<'_>]) -> ItemSeed {
    let live: Vec<&Occurrence<'_>> = occurrences.iter().filter(|o| o.live).collect();
    let mut pool = if live.is_empty() {
        occurrences.iter().collect()
    } else {
        live
    };
    pool.sort_by_key(|o| std::cmp::Reverse((o.date, o.updated_at)));
    let notes: Vec<(Date, &str)> = pool
        .iter()
        .filter_map(|o| o.note.map(|n| (o.date, n)))
        .collect();
    ItemSeed {
        done: pool.first().is_some_and(|o| o.done),
        note: merge_notes(&notes),
        project: pool.iter().find_map(|o| o.project).flatten(),
    }
}

/// Merge notepads, newest first, into one. A note already contained in a newer one (the
/// tray copied notes forward, so most are) is left out; any other older note is kept under
/// an "Earlier note" line with its day.
pub fn merge_notes(newest_first: &[(Date, &str)]) -> Option<String> {
    let mut kept: Vec<(Date, &str)> = Vec::new();
    for &(date, note) in newest_first {
        let note = note.trim();
        if note.is_empty() || kept.iter().any(|(_, k)| k.contains(note)) {
            continue;
        }
        kept.push((date, note));
    }
    let (_, first) = kept.first()?;
    let mut out = (*first).to_string();
    for (date, note) in &kept[1..] {
        out.push_str(&format!(
            "\n\nEarlier note ({}):\n{note}",
            format_date(*date)
        ));
    }
    Some(out)
}

/// True when reopening an item on `from` reopens an occurrence on `date`: that day and later.
pub fn reopens(date: Date, from: Date) -> bool {
    date >= from
}

/// True when work on `date` is back-dated: earlier than the ticket's newest live day
/// (`newest`). Back-dated work takes the ticket as it stands (a done ticket stays done)
/// instead of reopening it, so logging forgotten work never undoes a later tick.
pub fn back_dated(date: Date, newest: Option<Date>) -> bool {
    newest.is_some_and(|n| date < n)
}

/// Whether an item is done, from its live occurrences as (day, done): its newest day decides,
/// open if anything on that day is open. `None` when nothing of it is left, so the item keeps
/// what it was (a removal can be undone).
pub fn done_from(occurrences: &[(Date, bool)]) -> Option<bool> {
    let newest = occurrences.iter().map(|(d, _)| *d).max()?;
    Some(
        occurrences
            .iter()
            .filter(|(d, _)| *d == newest)
            .all(|(_, done)| *done),
    )
}

/// The project a ticket shows under on the Tickets and Projects pages (round 21). The one it
/// was given by hand wins. A ticket filed under a repeating thing has its home already.
/// Otherwise it takes the project of the latest work it was logged on (`worked`: each entry's
/// day and project), so a ticket logged against a project's entries is listed with that
/// project instead of "No project". On the same day the entry listed last wins.
pub fn shown_project(
    own: Option<ProjectId>,
    filed_under_repeating: bool,
    worked: &[(Date, Option<ProjectId>)],
) -> Option<ProjectId> {
    if own.is_some() || filed_under_repeating {
        return own;
    }
    worked
        .iter()
        .filter_map(|(day, project)| project.map(|p| (*day, p)))
        .max_by_key(|(day, _)| *day)
        .map(|(_, project)| project)
}

/// Most earlier numbers a ticket remembers; the oldest are let go first.
pub const MAX_OLD_NUMBERS: usize = 10;

/// A ticket's earlier numbers from their stored form: one per line, oldest first.
pub fn parse_old_numbers(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// The stored form of a ticket's earlier numbers.
pub fn join_old_numbers(numbers: &[String]) -> String {
    numbers.join("\n")
}

/// A ticket's earlier numbers after it goes from `leaving` to `to` (round 22: a change was
/// cancelled and raised again under a new number, and the notepad and MOP go with it).
/// `to` is never one of its own earlier numbers. With `remember`, `leaving` joins the end
/// (once, ignoring case); without, as when a rename is undone, it is only let go of `to`.
/// A change of letter case only remembers nothing.
pub fn old_numbers_after(old: &[String], leaving: &str, to: &str, remember: bool) -> Vec<String> {
    let mut out: Vec<String> = old
        .iter()
        .filter(|n| !n.eq_ignore_ascii_case(to))
        .cloned()
        .collect();
    if remember && !leaving.eq_ignore_ascii_case(to) {
        out.retain(|n| !n.eq_ignore_ascii_case(leaving));
        out.push(leaving.to_string());
    }
    let extra = out.len().saturating_sub(MAX_OLD_NUMBERS);
    out.drain(..extra);
    out
}

/// `text` with every whole `old` ticket number (ignoring case) changed to `new`: for the
/// title and steps of a ticket's MOP when the ticket's number changes. A number inside a
/// longer word or number (`CHG12` in `CHG123`) is left alone.
pub fn swap_number(text: &str, old: &str, new: &str) -> String {
    if old.is_empty() {
        return text.to_string();
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let lower = text.to_lowercase();
    let find = old.to_lowercase();
    // Lower-casing can change byte lengths outside ASCII; then match nothing rather than
    // cut a character in two.
    if lower.len() != text.len() || find.len() != old.len() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = lower[at..].find(&find).map(|i| i + at) {
        let end = i + find.len();
        let before = text[..i].chars().next_back().is_some_and(word);
        let after = text[end..].chars().next().is_some_and(word);
        out.push_str(&text[at..i]);
        out.push_str(if before || after { &text[i..end] } else { new });
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    #[test]
    fn a_ticket_shows_under_the_project_of_its_latest_work() {
        let a = ProjectId::new();
        let b = ProjectId::new();
        let mon = date!(2026 - 11 - 16);
        let tue = date!(2026 - 11 - 17);
        // Nothing set by hand: the latest entry with a project decides.
        assert_eq!(
            shown_project(None, false, &[(mon, Some(a)), (tue, Some(b))]),
            Some(b)
        );
        assert_eq!(
            shown_project(None, false, &[(tue, None), (mon, Some(a))]),
            Some(a)
        );
        assert_eq!(shown_project(None, false, &[(mon, None)]), None);
        assert_eq!(shown_project(None, false, &[]), None);
        // A project given by hand wins, and so does being filed under a repeating thing.
        assert_eq!(shown_project(Some(a), false, &[(tue, Some(b))]), Some(a));
        assert_eq!(shown_project(None, true, &[(tue, Some(b))]), None);
    }

    fn occ<'a>(date: Date, done: bool, note: Option<&'a str>) -> Occurrence<'a> {
        Occurrence {
            date,
            updated_at: datetime!(2026-10-20 12:00 UTC),
            live: true,
            done,
            note,
            project: None,
        }
    }

    #[test]
    fn kinds_round_trip() {
        for k in [ItemKind::Ticket, ItemKind::Task, ItemKind::Chore] {
            assert_eq!(ItemKind::parse(k.as_str()).unwrap(), k);
        }
        assert!(ItemKind::parse("project").is_err());
    }

    #[test]
    fn the_newest_occurrence_decides_done() {
        let rows = [
            occ(date!(2026 - 10 - 12), true, None),
            occ(date!(2026 - 10 - 14), false, None),
        ];
        assert!(!seed_item(&rows).done);
        let rows = [
            occ(date!(2026 - 10 - 12), false, None),
            occ(date!(2026 - 10 - 14), true, None),
        ];
        assert!(seed_item(&rows).done);
        assert!(!seed_item(&[]).done);
    }

    #[test]
    fn same_day_ties_go_to_the_latest_change() {
        let mut older = occ(date!(2026 - 10 - 14), true, None);
        older.updated_at = datetime!(2026-10-14 09:00 UTC);
        let mut newer = occ(date!(2026 - 10 - 14), false, None);
        newer.updated_at = datetime!(2026-10-14 17:00 UTC);
        assert!(!seed_item(&[older.clone(), newer.clone()]).done);
        assert!(!seed_item(&[newer, older]).done);
    }

    #[test]
    fn removed_rows_only_count_when_nothing_else_is_left() {
        let mut gone = occ(date!(2026 - 10 - 15), true, Some("removed"));
        gone.live = false;
        let kept = occ(date!(2026 - 10 - 12), false, Some("kept"));
        let seed = seed_item(&[gone.clone(), kept]);
        assert!(!seed.done);
        assert_eq!(seed.note.as_deref(), Some("kept"));
        let seed = seed_item(&[gone]);
        assert!(seed.done);
        assert_eq!(seed.note.as_deref(), Some("removed"));
    }

    #[test]
    fn project_comes_from_the_newest_tray_row() {
        let p = ProjectId::new();
        let q = ProjectId::new();
        let mut a = occ(date!(2026 - 10 - 12), false, None);
        a.project = Some(Some(p));
        let mut b = occ(date!(2026 - 10 - 13), false, None);
        b.project = Some(Some(q));
        let entry = occ(date!(2026 - 10 - 14), false, None);
        assert_eq!(seed_item(&[a.clone(), b, entry.clone()]).project, Some(q));
        // A newer tray row with no project wins over an older one with a project.
        let mut c = occ(date!(2026 - 10 - 15), false, None);
        c.project = Some(None);
        assert_eq!(seed_item(&[a, c, entry.clone()]).project, None);
        assert_eq!(seed_item(&[entry]).project, None);
    }

    #[test]
    fn notes_copied_forward_merge_into_the_newest() {
        let notes = [
            (
                date!(2026 - 10 - 14),
                "Rang the user.\nWaiting on the vendor.",
            ),
            (date!(2026 - 10 - 13), "Rang the user."),
            (date!(2026 - 10 - 12), "Rang the user."),
        ];
        assert_eq!(
            merge_notes(&notes).as_deref(),
            Some("Rang the user.\nWaiting on the vendor.")
        );
    }

    #[test]
    fn different_notes_are_all_kept_newest_first() {
        let notes = [
            (date!(2026 - 10 - 14), "New PSU ordered"),
            (date!(2026 - 10 - 13), "  "),
            (date!(2026 - 10 - 12), "Switch won't boot"),
        ];
        assert_eq!(
            merge_notes(&notes).as_deref(),
            Some("New PSU ordered\n\nEarlier note (2026-10-12):\nSwitch won't boot")
        );
        assert_eq!(merge_notes(&[]), None);
        assert_eq!(merge_notes(&[(date!(2026 - 10 - 12), " \n ")]), None);
    }

    #[test]
    fn reopening_reaches_that_day_and_later() {
        let from = date!(2026 - 10 - 14);
        assert!(reopens(date!(2026 - 10 - 14), from));
        assert!(reopens(date!(2026 - 10 - 15), from));
        assert!(!reopens(date!(2026 - 10 - 13), from));
    }

    #[test]
    fn back_dated_is_before_the_newest_day() {
        let d = date!(2026 - 10 - 20);
        assert!(!back_dated(d, None));
        assert!(!back_dated(d, Some(d)));
        assert!(!back_dated(date!(2026 - 10 - 21), Some(d)));
        assert!(back_dated(date!(2026 - 10 - 10), Some(d)));
    }

    #[test]
    fn the_newest_day_decides_done() {
        let (a, b) = (date!(2026 - 10 - 20), date!(2026 - 10 - 26));
        assert_eq!(done_from(&[]), None);
        assert_eq!(done_from(&[(a, false), (b, true)]), Some(true));
        assert_eq!(done_from(&[(a, true), (b, false)]), Some(false));
        assert_eq!(done_from(&[(b, true), (b, false), (a, true)]), Some(false));
    }

    #[test]
    fn a_new_number_remembers_the_old_one() {
        let none: Vec<String> = vec![];
        let once = old_numbers_after(&none, "CHG0148775", "CHG0149001", true);
        assert_eq!(once, ["CHG0148775"]);
        // Again: both kept, oldest first.
        let twice = old_numbers_after(&once, "CHG0149001", "CHG0149002", true);
        assert_eq!(twice, ["CHG0148775", "CHG0149001"]);
        // Back to an earlier number: it isn't its own earlier number.
        let back = old_numbers_after(&twice, "CHG0149002", "chg0148775", true);
        assert_eq!(back, ["CHG0149001", "CHG0149002"]);
        // Undo lets go of the number it goes back to, and remembers nothing.
        assert!(old_numbers_after(&once, "CHG0149001", "CHG0148775", false).is_empty());
        // Letter case only: nothing to remember.
        assert!(old_numbers_after(&none, "chg1", "CHG1", true).is_empty());
        // Only the newest few are kept.
        let mut many = none.clone();
        for i in 0..MAX_OLD_NUMBERS + 3 {
            many = old_numbers_after(&many, &format!("N{i}"), &format!("N{}", i + 1), true);
        }
        assert_eq!(many.len(), MAX_OLD_NUMBERS);
        assert_eq!(many.last().map(String::as_str), Some("N12"));
        let stored = join_old_numbers(&once);
        assert_eq!(parse_old_numbers(&stored), once);
        assert!(parse_old_numbers("").is_empty());
    }

    #[test]
    fn the_number_changes_in_a_mop() {
        assert_eq!(
            swap_number(
                "MOP-Renewal-chg0148775\n# CHG0148775 at site",
                "CHG0148775",
                "CHG0149001"
            ),
            "MOP-Renewal-CHG0149001\n# CHG0149001 at site"
        );
        // Part of a longer number or word: left alone.
        assert_eq!(
            swap_number("CHG01487750 xCHG0148775", "CHG0148775", "N"),
            "CHG01487750 xCHG0148775"
        );
        assert_eq!(swap_number("nothing here", "CHG1", "CHG2"), "nothing here");
        assert_eq!(swap_number("é CHG1 é", "CHG1", "CHG2"), "é CHG2 é");
        assert_eq!(swap_number("a", "", "b"), "a");
    }
}
