//! Notes: kinds, tags, titles and the auto-archive rule (decided on the r7-notes card).
//!
//! Archived notes leave the lists but Find still finds them. Auto-archive is a setting:
//! a Jot, Daily or Meeting note that hasn't changed for that many days moves to the
//! archive, and for the last [`ARCHIVE_WARN_DAYS`] days before that the note says so,
//! with a Keep button. Pages and MOPs are reference material and never move on their own.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::error::{preview, CoreError};
use crate::validate::MAX_NAME_CHARS;

/// Longest note title.
pub const MAX_TITLE_CHARS: usize = MAX_NAME_CHARS;
/// Longest note body (a long OneNote page fits comfortably).
pub const MAX_BODY_CHARS: usize = 200_000;
/// Most tags on one note.
pub const MAX_TAGS: usize = 20;
/// Longest tag.
pub const MAX_TAG_CHARS: usize = 40;
/// Longest title made from the first line of the body.
const TITLE_FROM_BODY_CHARS: usize = 80;
/// Title for a note with nothing in it yet.
pub const UNTITLED: &str = "Untitled note";

/// Auto-archive choices offered in Settings, in days (0 = off).
pub const AUTO_ARCHIVE_CHOICES: [u32; 6] = [0, 30, 60, 90, 180, 365];
/// Default: notes move after 90 days without a change.
pub const DEFAULT_AUTO_ARCHIVE_DAYS: u32 = 90;
/// How many days before moving a note shows its warning.
pub const ARCHIVE_WARN_DAYS: u32 = 7;

/// What kind of note it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// A quick thought, or a line kept from Capture.
    Jot,
    /// The note for one day.
    Daily,
    /// Meeting notes.
    Meeting,
    /// Anything to keep for reference.
    Page,
    /// A method of procedure.
    Mop,
}

impl NoteKind {
    /// Every kind, in the order the filters show them.
    pub const ALL: [NoteKind; 5] = [
        NoteKind::Jot,
        NoteKind::Daily,
        NoteKind::Meeting,
        NoteKind::Page,
        NoteKind::Mop,
    ];

    /// The text stored in `notes.kind`.
    pub const fn as_str(self) -> &'static str {
        match self {
            NoteKind::Jot => "jot",
            NoteKind::Daily => "daily",
            NoteKind::Meeting => "meeting",
            NoteKind::Page => "page",
            NoteKind::Mop => "mop",
        }
    }

    /// True for the kinds that auto-archive moves (not Pages or MOPs).
    pub const fn auto_archives(self) -> bool {
        matches!(self, NoteKind::Jot | NoteKind::Daily | NoteKind::Meeting)
    }
}

impl FromStr for NoteKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        NoteKind::ALL
            .into_iter()
            .find(|k| k.as_str().eq_ignore_ascii_case(s))
            .ok_or_else(|| CoreError::NotAChoice {
                value: preview(s, 30),
            })
    }
}

/// Read tags typed as `network, #Guest WiFi, network`: split on commas, trim, drop a
/// leading `#`, squeeze inner spaces and drop repeats (ignoring case, first spelling wins).
pub fn parse_tags(text: &str) -> Result<Vec<String>, CoreError> {
    let mut tags: Vec<String> = Vec::new();
    for part in text.split(',') {
        let tag = part
            .trim()
            .trim_start_matches('#')
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if tag.is_empty() || tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            continue;
        }
        if tag.chars().count() > MAX_TAG_CHARS {
            return Err(CoreError::TooLong {
                field: "A tag",
                max: MAX_TAG_CHARS,
            });
        }
        tags.push(tag);
    }
    if tags.len() > MAX_TAGS {
        return Err(CoreError::TooManyItems {
            field: "tags",
            max: MAX_TAGS,
        });
    }
    Ok(tags)
}

/// Tags as stored in `notes.tags`.
pub fn join_tags(tags: &[String]) -> String {
    tags.join(", ")
}

/// The title to save: the typed one, else the body's first line (shortened), else
/// "Untitled note".
pub fn note_title(title: &str, body: &str) -> Result<String, CoreError> {
    let title = title.trim();
    if !title.is_empty() {
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(CoreError::TooLong {
                field: "Title",
                max: MAX_TITLE_CHARS,
            });
        }
        return Ok(title.to_string());
    }
    Ok(body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map_or_else(
            || UNTITLED.to_string(),
            |l| preview(l, TITLE_FROM_BODY_CHARS),
        ))
}

/// Check a note body's length.
pub fn validate_body(body: &str) -> Result<(), CoreError> {
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(CoreError::TooLong {
            field: "The note",
            max: MAX_BODY_CHARS,
        });
    }
    Ok(())
}

/// What auto-archive will do with a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ArchiveOutlook {
    /// Stays where it is (auto-archive off, kept, already archived, or a Page or MOP).
    Stays,
    /// Moves in `days_left` days unless it changes or is kept; show the warning.
    Soon {
        /// Whole days until it moves (1 to [`ARCHIVE_WARN_DAYS`]).
        days_left: u32,
    },
    /// Moves now.
    Due,
}

/// The facts about a note that auto-archive looks at.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveFacts {
    /// Its kind.
    pub kind: NoteKind,
    /// Keep was pressed: never moves on its own.
    pub keep: bool,
    /// Already in the archive.
    pub archived: bool,
    /// When it last changed.
    pub updated_at: OffsetDateTime,
}

/// Daily notes move to the archive after at most this many days without a change (round 8),
/// sooner than other notes unless auto-archive is set shorter or turned off.
pub const DAILY_ARCHIVE_DAYS: u32 = 14;

/// What auto-archive does with a note at `now`, when notes move after `after_days`
/// days without a change (0 = auto-archive is off). Daily notes go after at most
/// [`DAILY_ARCHIVE_DAYS`].
pub fn archive_outlook(note: ArchiveFacts, now: OffsetDateTime, after_days: u32) -> ArchiveOutlook {
    if after_days == 0 || note.keep || note.archived || !note.kind.auto_archives() {
        return ArchiveOutlook::Stays;
    }
    let after_days = if note.kind == NoteKind::Daily {
        after_days.min(DAILY_ARCHIVE_DAYS)
    } else {
        after_days
    };
    let idle = (now - note.updated_at).whole_days().max(0);
    let idle = u32::try_from(idle).unwrap_or(u32::MAX);
    if idle >= after_days {
        return ArchiveOutlook::Due;
    }
    let days_left = after_days - idle;
    if days_left <= ARCHIVE_WARN_DAYS {
        ArchiveOutlook::Soon { days_left }
    } else {
        ArchiveOutlook::Stays
    }
}

/// The text Find matches a note against: title, tags, project name and body.
pub fn search_text(title: &str, tags: &[String], project: Option<&str>, body: &str) -> String {
    let mut text = String::with_capacity(title.len() + body.len() + 64);
    text.push_str(title);
    for tag in tags {
        text.push(' ');
        text.push_str(tag);
    }
    if let Some(p) = project {
        text.push(' ');
        text.push_str(p);
    }
    text.push(' ');
    text.push_str(body);
    text
}

/// The title of a day's Daily note, e.g. "Daily · Mon 19 Oct 2026". The Desk's Today tab
/// finds and writes the day's Daily note by this title.
pub fn daily_note_title(date: time::Date) -> String {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let day = DAYS[usize::from(date.weekday().number_days_from_monday())];
    let month = MONTHS[usize::from(u8::from(date.month()) - 1)];
    format!("Daily · {day} {} {month} {}", date.day(), date.year())
}

/// The heading over the day's meetings in a new Daily note.
pub const DAILY_MEETINGS_HEAD: &str = "Meetings";
/// The heading over what was brought up for the day.
pub const DAILY_BROUGHT_HEAD: &str = "Brought up for today";
/// The heading the writing goes under.
pub const DAILY_NOTES_HEAD: &str = "Notes";
/// The most meetings, and the most brought-up things, a new Daily note lists.
pub const DAILY_START_MAX: usize = 12;

/// One line of a title: no line breaks, no spaces at the ends.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What today's note starts with (round 21, idea approved 26 October): the day's meetings
/// with their times (`(minutes after midnight, name)`, in start order), then what was
/// brought up for today as tick boxes, then a "Notes" heading to write under. With neither
/// meetings nor anything brought up the note starts empty, as it always did.
pub fn daily_start(meetings: &[(u32, &str)], brought: &[&str]) -> String {
    let meetings: Vec<String> = meetings
        .iter()
        .map(|(at, name)| (at, one_line(name)))
        .filter(|(_, name)| !name.is_empty())
        .take(DAILY_START_MAX)
        .map(|(at, name)| format!("{} {name}", crate::bell::clock(*at)))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    for title in brought.iter().map(|t| one_line(t)) {
        if !title.is_empty() && !seen.iter().any(|s| s.eq_ignore_ascii_case(&title)) {
            seen.push(title);
        }
    }
    seen.truncate(DAILY_START_MAX);
    if meetings.is_empty() && seen.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    if !meetings.is_empty() {
        out.push_str(DAILY_MEETINGS_HEAD);
        out.push('\n');
        for m in &meetings {
            out.push_str(m);
            out.push('\n');
        }
        out.push('\n');
    }
    if !seen.is_empty() {
        out.push_str(DAILY_BROUGHT_HEAD);
        out.push('\n');
        for title in &seen {
            out.push(crate::todos::OPEN_BOX);
            out.push(' ');
            out.push_str(title);
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(DAILY_NOTES_HEAD);
    out.push('\n');
    out
}

/// True when `note` is the Daily note for `date`.
pub fn is_daily_note_for(kind: NoteKind, title: &str, date: time::Date) -> bool {
    kind == NoteKind::Daily && title == daily_note_title(date)
}

/// True when a note gets a card of its own on the Desk (the daily-use review, 10 Nov):
/// jots, daily notes, meeting notes and a MOP that isn't on a ticket yet. Wiki pages and
/// templates live in the wiki, and a MOP on a ticket shows as the chip on that ticket's
/// card, so none of those is a second card. The Archive and boards still show them.
pub fn shows_on_desk(kind: NoteKind, template: bool, on_ticket: bool) -> bool {
    !template && kind != NoteKind::Page && !(kind == NoteKind::Mop && on_ticket)
}

/// What logging a jot as an entry makes (round 14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JotEntry {
    /// "What I worked on": the jot's title, on one line.
    pub description: String,
    /// The rest of the jot (the body without a first line that only repeats the title).
    pub notes: Option<String>,
    /// Ticket numbers written in the jot, in order, without repeats.
    pub tickets: Vec<String>,
}

/// Turn a jot into an entry's text: the title says what was done, the rest becomes the
/// entry's notes, and any ticket numbers become its tickets.
pub fn jot_to_entry(title: &str, body: &str) -> JotEntry {
    let description: String = title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(crate::validate::MAX_LINE_CHARS)
        .collect();
    let body = body.trim();
    let rest = match body.split_once('\n') {
        Some((first, rest)) if first.trim() == title.trim() => rest.trim(),
        None if body == title.trim() => "",
        _ => body,
    };
    let notes = (!rest.is_empty()).then(|| {
        rest.chars()
            .take(crate::validate::MAX_NOTES_CHARS)
            .collect()
    });
    let mut tickets: Vec<String> = Vec::new();
    for word in format!("{title} {body}").split(|c: char| c.is_whitespace() || c == ',' || c == ';')
    {
        if let Some(t) = crate::capture::ticket(word) {
            if !tickets.contains(&t) && tickets.len() < crate::tickets::MAX_TICKETS_PER_ENTRY {
                tickets.push(t);
            }
        }
    }
    JotEntry {
        description,
        notes,
        tickets,
    }
}

/// True when a note's words can go into a ticket's notepad ([`note_into_notepad`]): jots, Daily
/// and meeting notes. A wiki page lives in the wiki, and a MOP belongs to its ticket already.
pub fn goes_on_ticket(kind: NoteKind) -> bool {
    matches!(kind, NoteKind::Jot | NoteKind::Daily | NoteKind::Meeting)
}

/// What a ticket's notepad says once a note is put on that ticket (one card per ticket, 18 Nov):
/// the note's words go under what the notepad already says, after a blank line. A note whose
/// body doesn't start with its title keeps the title as its first line, so nothing is lost.
pub fn note_into_notepad(notepad: Option<&str>, title: &str, body: &str) -> String {
    let title = title.trim();
    let body = body.trim();
    let first = body.lines().next().unwrap_or("").trim();
    let words = if body.is_empty() {
        title.to_string()
    } else if title.is_empty() || first == title {
        body.to_string()
    } else {
        format!("{title}\n{body}")
    };
    match notepad.map(str::trim_end).filter(|n| !n.trim().is_empty()) {
        Some(had) => format!("{had}\n\n{words}"),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_note_goes_under_what_the_notepad_says() {
        use super::{goes_on_ticket, note_into_notepad, NoteKind};
        assert!(goes_on_ticket(NoteKind::Jot));
        assert!(goes_on_ticket(NoteKind::Meeting));
        assert!(!goes_on_ticket(NoteKind::Mop));
        assert!(!goes_on_ticket(NoteKind::Page));
        // An empty notepad takes the note as it is.
        assert_eq!(
            note_into_notepad(
                None,
                "Summary of work",
                "Summary of work\nGOAL upgrade the VPN"
            ),
            "Summary of work\nGOAL upgrade the VPN"
        );
        assert_eq!(note_into_notepad(Some("  \n"), "Call Sam", ""), "Call Sam");
        // A body that doesn't start with the title keeps the title on top.
        assert_eq!(
            note_into_notepad(None, "Summary of work", "GOAL upgrade the VPN"),
            "Summary of work\nGOAL upgrade the VPN"
        );
        // Words already in the notepad stay first, then a blank line.
        assert_eq!(
            note_into_notepad(
                Some("Waiting on the window\n"),
                "Call Sam",
                "Call Sam\nabout PSUs"
            ),
            "Waiting on the window\n\nCall Sam\nabout PSUs"
        );
    }

    #[test]
    fn only_work_in_progress_gets_a_desk_card() {
        use super::{shows_on_desk, NoteKind};
        // Jots, daily and meeting notes are cards.
        assert!(shows_on_desk(NoteKind::Jot, false, false));
        assert!(shows_on_desk(NoteKind::Daily, false, false));
        assert!(shows_on_desk(NoteKind::Meeting, false, false));
        // A MOP written before its ticket is a card until it goes on one.
        assert!(shows_on_desk(NoteKind::Mop, false, false));
        assert!(!shows_on_desk(NoteKind::Mop, false, true));
        // Templates and wiki pages live in the wiki.
        assert!(!shows_on_desk(NoteKind::Mop, true, false));
        assert!(!shows_on_desk(NoteKind::Page, false, false));
        assert!(!shows_on_desk(NoteKind::Page, true, false));
    }

    #[test]
    fn jots_become_entries() {
        use super::jot_to_entry;
        let e = jot_to_entry(
            "PSUs for the Meraki switch",
            "PSUs for the Meraki switch\nAsked Sam to ship them, see CHG0012345.",
        );
        assert_eq!(e.description, "PSUs for the Meraki switch");
        assert_eq!(
            e.notes.as_deref(),
            Some("Asked Sam to ship them, see CHG0012345.")
        );
        assert_eq!(e.tickets, ["CHG0012345"]);
        // A one-line jot has no notes; tickets in the title count, once.
        let e = jot_to_entry("reset INC0045678 again", "reset INC0045678 again");
        assert_eq!(e.notes, None);
        assert_eq!(e.tickets, ["INC0045678"]);
        // A titled jot keeps its whole body as notes.
        let e = jot_to_entry("Printer", "3rd floor\nqueue stuck");
        assert_eq!(e.notes.as_deref(), Some("3rd floor\nqueue stuck"));
        assert!(e.tickets.is_empty());
    }

    use super::*;
    use time::macros::datetime;
    use time::Duration;

    #[test]
    fn todays_note_starts_with_meetings_and_what_was_brought_up() {
        let start = daily_start(
            &[(570, "Stand-up"), (840, "Change  board")],
            &["Call the vendor back", "INC0045690 printer roller"],
        );
        assert_eq!(
            start,
            "Meetings\n09:30 Stand-up\n14:00 Change board\n\n\
             Brought up for today\n☐ Call the vendor back\n☐ INC0045690 printer roller\n\n\
             Notes\n"
        );
        // The boxes are real to-dos.
        assert_eq!(crate::todos::open_count(&start), 2);
        // Only the part there is something for.
        assert_eq!(
            daily_start(&[(570, "Stand-up")], &[]),
            "Meetings\n09:30 Stand-up\n\nNotes\n"
        );
        assert_eq!(
            daily_start(&[], &["Call the vendor back"]),
            "Brought up for today\n☐ Call the vendor back\n\nNotes\n"
        );
        // Nothing on: the note starts empty.
        assert_eq!(daily_start(&[], &[]), "");
        assert_eq!(daily_start(&[(570, "  ")], &[" "]), "");
        // The same thing brought up twice is listed once; titles stay on one line.
        assert_eq!(
            daily_start(&[], &["Call back", "call back", "Order\nthe part"]),
            "Brought up for today\n☐ Call back\n☐ Order the part\n\nNotes\n"
        );
        // A long list stops somewhere.
        let many: Vec<String> = (0..30).map(|n| format!("Thing {n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(
            crate::todos::open_count(&daily_start(&[], &many)),
            DAILY_START_MAX as u32
        );
    }

    #[test]
    fn daily_note_titles() {
        use time::macros::date;
        assert_eq!(
            daily_note_title(date!(2026 - 10 - 19)),
            "Daily · Mon 19 Oct 2026"
        );
        assert_eq!(
            daily_note_title(date!(2027 - 01 - 03)),
            "Daily · Sun 3 Jan 2027"
        );
        let d = date!(2026 - 10 - 19);
        assert!(is_daily_note_for(
            NoteKind::Daily,
            "Daily · Mon 19 Oct 2026",
            d
        ));
        assert!(!is_daily_note_for(
            NoteKind::Jot,
            "Daily · Mon 19 Oct 2026",
            d
        ));
        assert!(!is_daily_note_for(
            NoteKind::Daily,
            "Daily · Tue 20 Oct 2026",
            d
        ));
    }

    #[test]
    fn kinds_round_trip_and_reject_unknown() {
        for k in NoteKind::ALL {
            assert_eq!(k.as_str().parse::<NoteKind>().unwrap(), k);
        }
        assert_eq!(" MOP ".parse::<NoteKind>().unwrap(), NoteKind::Mop);
        assert!("notebook".parse::<NoteKind>().is_err());
        assert!(NoteKind::Meeting.auto_archives());
        assert!(!NoteKind::Page.auto_archives());
        assert!(!NoteKind::Mop.auto_archives());
    }

    #[test]
    fn tags_are_cleaned() {
        assert_eq!(
            parse_tags(" network, #Guest   WiFi,,NETWORK ,  ").unwrap(),
            vec!["network", "Guest WiFi"]
        );
        assert!(parse_tags("").unwrap().is_empty());
        assert!(parse_tags(&"x".repeat(MAX_TAG_CHARS + 1)).is_err());
        let many: Vec<String> = (0..=MAX_TAGS).map(|i| format!("t{i}")).collect();
        assert!(parse_tags(&many.join(",")).is_err());
        assert_eq!(join_tags(&["a".into(), "b c".into()]), "a, b c");
        assert_eq!(
            parse_tags(&join_tags(&["a".into(), "b c".into()])).unwrap(),
            ["a", "b c"]
        );
    }

    #[test]
    fn title_falls_back_to_first_line() {
        assert_eq!(note_title("  UPS swap ", "body").unwrap(), "UPS swap");
        assert_eq!(
            note_title("", "\n\n  Docks ordered \nmore").unwrap(),
            "Docks ordered"
        );
        assert_eq!(note_title(" ", "  \n ").unwrap(), UNTITLED);
        let long = "a".repeat(100);
        assert_eq!(note_title("", &long).unwrap().chars().count(), 81);
        assert!(note_title(&"t".repeat(MAX_TITLE_CHARS + 1), "").is_err());
        assert!(validate_body(&"b".repeat(MAX_BODY_CHARS)).is_ok());
        assert!(validate_body(&"b".repeat(MAX_BODY_CHARS + 1)).is_err());
    }

    fn facts(kind: NoteKind, idle_days: i64) -> (ArchiveFacts, OffsetDateTime) {
        let now = datetime!(2026-10-17 12:00 UTC);
        (
            ArchiveFacts {
                kind,
                keep: false,
                archived: false,
                updated_at: now - Duration::days(idle_days) - Duration::hours(1),
            },
            now,
        )
    }

    #[test]
    fn auto_archive_warns_then_moves() {
        let (f, now) = facts(NoteKind::Meeting, 10);
        assert_eq!(archive_outlook(f, now, 90), ArchiveOutlook::Stays);
        let (f, now) = facts(NoteKind::Meeting, 83);
        assert_eq!(
            archive_outlook(f, now, 90),
            ArchiveOutlook::Soon { days_left: 7 }
        );
        let (f, now) = facts(NoteKind::Jot, 89);
        assert_eq!(
            archive_outlook(f, now, 90),
            ArchiveOutlook::Soon { days_left: 1 }
        );
        let (f, now) = facts(NoteKind::Daily, 90);
        assert_eq!(archive_outlook(f, now, 90), ArchiveOutlook::Due);
        let (f, now) = facts(NoteKind::Daily, 400);
        assert_eq!(archive_outlook(f, now, 30), ArchiveOutlook::Due);
    }

    #[test]
    fn daily_notes_go_after_two_weeks() {
        let (f, now) = facts(NoteKind::Daily, 14);
        assert_eq!(archive_outlook(f, now, 90), ArchiveOutlook::Due);
        let (f, now) = facts(NoteKind::Daily, 10);
        assert_eq!(
            archive_outlook(f, now, 90),
            ArchiveOutlook::Soon { days_left: 4 }
        );
        // Off stays off.
        let (f, now) = facts(NoteKind::Daily, 400);
        assert_eq!(archive_outlook(f, now, 0), ArchiveOutlook::Stays);
        // Other notes keep the setting.
        let (f, now) = facts(NoteKind::Jot, 14);
        assert_eq!(archive_outlook(f, now, 90), ArchiveOutlook::Stays);
    }

    #[test]
    fn auto_archive_leaves_some_notes_alone() {
        let (f, now) = facts(NoteKind::Meeting, 400);
        assert_eq!(archive_outlook(f, now, 0), ArchiveOutlook::Stays, "off");
        let kept = ArchiveFacts { keep: true, ..f };
        assert_eq!(archive_outlook(kept, now, 90), ArchiveOutlook::Stays);
        let archived = ArchiveFacts {
            archived: true,
            ..f
        };
        assert_eq!(archive_outlook(archived, now, 90), ArchiveOutlook::Stays);
        for kind in [NoteKind::Page, NoteKind::Mop] {
            let (f, now) = facts(kind, 400);
            assert_eq!(archive_outlook(f, now, 90), ArchiveOutlook::Stays);
        }
        // A clock that went backwards doesn't archive anything.
        let (f, now) = facts(NoteKind::Jot, -5);
        assert_eq!(archive_outlook(f, now, 30), ArchiveOutlook::Stays);
    }

    #[test]
    fn search_text_has_everything() {
        let t = search_text("UPS", &["power".into()], Some("Site A"), "swap the battery");
        assert_eq!(t, "UPS power Site A swap the battery");
        assert_eq!(search_text("T", &[], None, "b"), "T b");
    }
}
