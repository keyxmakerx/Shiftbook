//! The bell (round 12): what's coming up, in the panel that slides in from the right of the
//! bottom bar. **Now** holds meetings about to start or just started; **Today** holds the
//! rest of today's meetings, the things to follow up and the tickets still open.
//! **Follow up** (round 15, card r15-things): a thing brought up for a day and a pin's chase
//! day are the same idea, so each card shows once, from the earlier of the two, and a ticket
//! shown there is left out of "still open".
//! The badge counts everything in the panel. Repeating things that are overdue, due soon or
//! need their expiry date moved join them (round 15), and after a day or more away the
//! things that came due meanwhile open the panel as "While you were away".

use serde::Serialize;
use time::Date;

use crate::dates::{format_date, parse_date};
use crate::meetings::{meeting_finished, meeting_today, MeetingToday};
use crate::model::{MeetingSeries, NextUpItem};
use crate::recurring::{came_due_since, due_words, RecurringState};

/// Which part of the panel an item is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BellWhen {
    /// Needs you now.
    Now,
    /// Later today.
    Today,
}

/// What an item is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum BellAbout {
    /// A meeting of a series today.
    Meeting {
        /// The series.
        series: String,
        /// Its start, minutes after local midnight.
        at: u32,
        /// Where it stands.
        state: MeetingToday,
    },
    /// A meeting that just finished: log its usual length, other time, or skip (round 15).
    MeetingDone {
        /// The series.
        series: String,
        /// Its name, what the entry is called.
        name: String,
        /// How long it usually lasts, the time "Log" offers.
        minutes: u32,
        /// The project its time goes to, if set.
        project: Option<String>,
        /// It ended within the last [`JUST_FINISHED_MINUTES`]. After that it is still
        /// offered, under Today, as not logged yet (round 21: a 09:15 stand-up read "Just
        /// finished" under Now at half past five).
        just: bool,
    },
    /// This week's timesheet isn't entered yet (round 15, see `crate::reminder`).
    #[serde(rename_all = "camelCase")]
    Timesheet {
        /// The week's first day.
        week_start: String,
        /// Logged in the week, as decimal hours.
        hours: String,
        /// Entries with no timesheet code yet.
        uncoded: usize,
    },
    /// A thing to follow up today or since an earlier day: brought up ("Follow up"), or a
    /// pin whose chase day has come (see `crate::pins`), once per card.
    #[serde(rename_all = "camelCase")]
    FollowUp {
        /// The card, `kind:id` like a Desk card's key, if it came from one.
        card: Option<String>,
        /// The brought-up list item, if there is one (Done ticks it off).
        next_up: Option<String>,
        /// The ticket, when it is a still-open ticket that comes back (round 25).
        ticket: Option<String>,
        /// The day it was due to come back.
        on: String,
    },
    /// A repeating thing that needs attention (round 15). Its fields go out in camelCase like
    /// the others (`nextDue`; it was `next_due`, so the bell showed no due day).
    #[serde(rename_all = "camelCase")]
    Due {
        /// The repeating thing's id.
        id: String,
        /// Overdue, due soon or renewed.
        state: RecurringState,
        /// When it is due, `YYYY-MM-DD`.
        next_due: String,
        /// Its warning window in days.
        warn: u32,
    },
    /// A MOP's change window today (round 18, see `crate::change`).
    ChangeWindow {
        /// The MOP's note id.
        mop: String,
        /// The ticket it's on.
        ticket: String,
        /// The window's day, `YYYY-MM-DD`.
        on: String,
        /// Its start, minutes after local midnight.
        at: u32,
        /// Where the MOP stands.
        status: crate::change::MopStatus,
    },
    /// A card with to-dos in its notepad that aren't ticked (round 21, see `crate::todos`).
    Todos {
        /// The card, `kind:id` like a Desk card's key.
        card: String,
        /// How many are open.
        count: u32,
        /// The first one, and how many more ("Update the port map, and 2 more").
        words: String,
    },
    /// The last automatic backup didn't work.
    BackupFailed {
        /// Because part of the data file can't be read, so a restore is needed.
        damaged: bool,
    },
    /// Tickets worked on but not finished.
    StillOpen {
        /// Their numbers, oldest first.
        tickets: Vec<String>,
    },
}

/// One thing in the bell's panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct BellItem {
    /// Now or later today.
    pub when: BellWhen,
    /// The line to show.
    pub title: String,
    /// What it is about.
    pub about: BellAbout,
}

/// A card with a notepad, for [`todo_items`]: its `kind:id`, its title and the notepad text
/// (several notepads joined with a line break count as one).
pub type Notepad = (String, String, String);

/// The bell's lines for open to-dos, one per card that has any, in the order given.
pub fn todo_items(cards: &[Notepad]) -> Vec<BellItem> {
    cards
        .iter()
        .filter_map(|(card, title, text)| {
            let open = crate::todos::open_todos(text);
            (!open.is_empty()).then(|| BellItem {
                when: BellWhen::Today,
                title: title.clone(),
                about: BellAbout::Todos {
                    card: card.clone(),
                    count: u32::try_from(open.len()).unwrap_or(u32::MAX),
                    words: crate::todos::open_words(&open),
                },
            })
        })
        .collect()
}

/// Put the to-do lines in: after the things to follow up, before the still-open tickets.
pub fn with_todos(mut items: Vec<BellItem>, cards: &[Notepad]) -> Vec<BellItem> {
    let at = items
        .iter()
        .position(|i| matches!(i.about, BellAbout::StillOpen { .. }))
        .unwrap_or(items.len());
    items.splice(at..at, todo_items(cards));
    items
}

/// Put the line about a failed automatic backup first: nothing else in the bell matters as
/// much as losing data.
pub fn with_backup_failed(mut items: Vec<BellItem>, damaged: bool) -> Vec<BellItem> {
    let title = if damaged {
        "Part of your data file is damaged"
    } else {
        "Your automatic backup didn't save"
    };
    items.insert(
        0,
        BellItem {
            when: BellWhen::Now,
            title: title.to_owned(),
            about: BellAbout::BackupFailed { damaged },
        },
    );
    items
}

/// How long after it ends a meeting still counts as "just finished" and sits under Now.
pub const JUST_FINISHED_MINUTES: u32 = 30;

/// A pin to chase: its title, `kind:id` and chase date.
pub type ChasePin = (String, String, Date);

/// One thing whose day to come back has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroughtUp {
    /// The day it was due.
    pub on: Date,
    /// Its title.
    pub title: String,
    /// Its card (`kind:id`), if it came from one.
    pub card: Option<String>,
    /// Its next-up id, when it came from a next-up line.
    pub next_up: Option<String>,
    /// The ticket, when it is a still-open ticket that comes back.
    pub ticket: Option<String>,
}

/// What is brought up by `today`: next-up lines whose day has come, and pins due to chase,
/// merged by card (the earlier day wins), longest waiting first. A ticket stays apart from
/// the entry it is on.
pub fn brought_up(next_up: &[NextUpItem], pins: &[ChasePin], today: Date) -> Vec<BroughtUp> {
    let mut follow: Vec<BroughtUp> = Vec::new();
    let mut brought: Vec<&NextUpItem> = next_up
        .iter()
        .filter(|i| i.done_at.is_none() && i.deleted_at.is_none())
        .filter(|i| i.show_from.is_some_and(|d| d <= today))
        .collect();
    brought.sort_by_key(|i| (i.show_from, i.created_at));
    for i in brought {
        let card = i.about.map(|(k, id)| format!("{}:{id}", k.as_str()));
        let on = i.show_from.unwrap_or(today);
        match follow
            .iter_mut()
            .find(|f| card.is_some() && f.card == card && f.ticket == i.ticket)
        {
            Some(f) => f.on = f.on.min(on),
            None => follow.push(BroughtUp {
                on,
                title: i.text.clone(),
                card,
                next_up: Some(i.id.to_string()),
                ticket: i.ticket.clone(),
            }),
        }
    }
    for (title, card, on) in pins.iter().filter(|(_, _, on)| *on <= today) {
        match follow
            .iter_mut()
            .find(|f| f.ticket.is_none() && f.card.as_deref() == Some(card.as_str()))
        {
            Some(f) => f.on = f.on.min(*on),
            None => follow.push(BroughtUp {
                on: *on,
                title: title.clone(),
                card: Some(card.clone()),
                next_up: None,
                ticket: None,
            }),
        }
    }
    follow.sort_by_key(|f| f.on);
    follow
}

/// Everything for the bell at `now` (minutes after local midnight on `today`): meetings in
/// start order (one that just finished offers to log its time instead), then things brought up (oldest first), then pins due to chase (longest
/// waiting first), then still-open tickets as one item.
pub fn bell_items(
    meetings: &[MeetingSeries],
    next_up: &[NextUpItem],
    pins: &[ChasePin],
    open_tickets: &[String],
    today: Date,
    now: u32,
) -> Vec<BellItem> {
    let mut items: Vec<BellItem> = Vec::new();
    let live = meetings.iter().filter(|m| m.deleted_at.is_none());
    let mut finished: Vec<&MeetingSeries> = live
        .clone()
        .filter(|m| meeting_finished(&m.days, m.at, m.length_minutes, m.handled_on, today, now))
        .collect();
    finished.sort_by_key(|m| (m.at, m.name.to_lowercase()));
    for m in &finished {
        let just = now < m.at + m.length_minutes + JUST_FINISHED_MINUTES;
        items.push(BellItem {
            when: if just { BellWhen::Now } else { BellWhen::Today },
            title: format!(
                "{}, {} to {}",
                m.name,
                clock(m.at),
                clock(m.at + m.length_minutes)
            ),
            about: BellAbout::MeetingDone {
                series: m.id.to_string(),
                name: m.name.clone(),
                minutes: m.length_minutes,
                project: m.project_id.map(|p| p.to_string()),
                just,
            },
        });
    }
    let mut todays: Vec<(&MeetingSeries, MeetingToday)> = live
        .filter(|m| now < m.at + m.length_minutes)
        .filter_map(|m| meeting_today(&m.days, m.at, m.remind_minutes, today, now).map(|s| (m, s)))
        .collect();
    todays.sort_by_key(|(m, _)| (m.at, m.name.to_lowercase()));
    for (m, state) in todays {
        let (when, title) = match state {
            MeetingToday::Later => (BellWhen::Today, format!("{} at {}", m.name, clock(m.at))),
            MeetingToday::Soon(n) => (
                BellWhen::Now,
                format!("{} in {n} minute{}", m.name, if n == 1 { "" } else { "s" }),
            ),
            MeetingToday::Started(_) => (BellWhen::Now, format!("{} has started", m.name)),
        };
        items.push(BellItem {
            when,
            title,
            about: BellAbout::Meeting {
                series: m.id.to_string(),
                at: m.at,
                state,
            },
        });
    }
    let follow = brought_up(next_up, pins, today);
    for f in &follow {
        items.push(BellItem {
            when: BellWhen::Today,
            title: f.title.clone(),
            about: BellAbout::FollowUp {
                card: f.card.clone(),
                next_up: f.next_up.clone(),
                ticket: f.ticket.clone(),
                on: format_date(f.on),
            },
        });
    }
    // A ticket already shown as back isn't counted again as still open.
    let open_tickets: Vec<String> = open_tickets
        .iter()
        .filter(|t| {
            !follow.iter().any(|f| {
                f.ticket
                    .as_deref()
                    .unwrap_or(f.title.trim())
                    .eq_ignore_ascii_case(t)
            })
        })
        .cloned()
        .collect();
    if !open_tickets.is_empty() {
        let n = open_tickets.len();
        items.push(BellItem {
            when: BellWhen::Today,
            title: format!("{n} ticket{} still open", if n == 1 { "" } else { "s" }),
            about: BellAbout::StillOpen {
                tickets: open_tickets.to_vec(),
            },
        });
    }
    items.sort_by_key(|i| i.when);
    items
}

/// A repeating thing for the bell: its name, id, state, next due date and warning days.
pub type DueThing = (String, String, RecurringState, Date, u32);

/// The bell's line for a repeating thing, or `None` when it needs nothing yet.
fn due_item(thing: &DueThing, today: Date) -> Option<BellItem> {
    let (name, id, state, next, warn) = thing;
    let left = crate::dates::days_between(today, *next);
    let title = match state {
        RecurringState::Overdue => format!("{name}: {}", due_words(left)),
        RecurringState::DueSoon => format!("{name}: due {}", due_words(left)),
        RecurringState::Renewed => format!("{name}: put in the new expiry date"),
        _ => return None,
    };
    Some(BellItem {
        when: BellWhen::Today,
        title,
        about: BellAbout::Due {
            id: id.clone(),
            state: *state,
            next_due: format_date(*next),
            warn: *warn,
        },
    })
}

/// `items` with the repeating things that need attention added, most urgent first, just
/// before the still-open tickets.
pub fn with_due(mut items: Vec<BellItem>, due: &[DueThing], today: Date) -> Vec<BellItem> {
    let mut sorted: Vec<&DueThing> = due.iter().collect();
    sorted.sort_by_key(|(name, _, state, next, _)| {
        (
            crate::recurring::attention_order(*state),
            *next,
            name.to_lowercase(),
        )
    });
    let lines: Vec<BellItem> = sorted
        .into_iter()
        .filter_map(|t| due_item(t, today))
        .collect();
    let at = items
        .iter()
        .position(|i| matches!(i.about, BellAbout::StillOpen { .. }))
        .unwrap_or(items.len());
    items.splice(at..at, lines);
    items
}

/// "While you were away" (round 15): the bell's items that came due after `last_open` and
/// by `today`: repeating things whose warning window opened or that went overdue, pins
/// whose chase day came and things brought up for a day in between. Meetings and open
/// tickets are left out. Empty when Shiftbook was last open today (or never).
pub fn while_away(items: &[BellItem], last_open: Option<Date>, today: Date) -> Vec<BellItem> {
    let Some(last) = last_open.filter(|d| *d < today) else {
        return Vec::new();
    };
    let new_day = |text: &str| parse_date(text).is_ok_and(|d| d > last && d <= today);
    items
        .iter()
        .filter(|i| match &i.about {
            BellAbout::Due { next_due, warn, .. } => {
                parse_date(next_due).is_ok_and(|d| came_due_since(d, *warn, last, today))
            }
            BellAbout::FollowUp { on, .. } => new_day(on),
            BellAbout::Meeting { .. }
            | BellAbout::BackupFailed { .. }
            | BellAbout::ChangeWindow { .. }
            | BellAbout::StillOpen { .. }
            | BellAbout::Todos { .. }
            | BellAbout::MeetingDone { .. }
            | BellAbout::Timesheet { .. } => false,
        })
        .cloned()
        .collect()
}

/// The timesheet reminder, shown first under Now.
pub fn timesheet_item(week_start: Date, hours: &str, uncoded: usize) -> BellItem {
    BellItem {
        when: BellWhen::Now,
        title: "This week's timesheet isn't entered yet".into(),
        about: BellAbout::Timesheet {
            week_start: crate::dates::format_date(week_start),
            hours: hours.into(),
            uncoded,
        },
    }
}

/// `HH:MM` for minutes after midnight.
pub fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::CardKind;
    use crate::ids::{MeetingSeriesId, NextUpItemId, OwnerId};
    use time::macros::{date, datetime};
    use uuid::Uuid;

    const MON: Date = date!(2026 - 10 - 19);

    fn series(name: &str, at: u32) -> MeetingSeries {
        MeetingSeries {
            id: MeetingSeriesId::new(),
            owner_id: OwnerId::new(),
            name: name.into(),
            days: [true, false, true, false, false, false, false],
            at,
            remind_minutes: 15,
            length_minutes: 30,
            project_id: None,
            handled_on: None,
            created_at: datetime!(2026-10-01 09:00 UTC),
            updated_at: datetime!(2026-10-01 09:00 UTC),
            deleted_at: None,
        }
    }

    #[test]
    fn the_days_meetings_in_start_order() {
        // `series` meets on Mondays and Wednesdays.
        let mut gone = series("Old sync", 480);
        gone.deleted_at = Some(datetime!(2026-10-02 09:00 UTC));
        let all = [series("Change board", 840), series("Stand-up", 570), gone];
        let monday = time::macros::date!(2026 - 10 - 19);
        assert_eq!(
            crate::meetings::meetings_on(&all, monday),
            [(570, "Stand-up"), (840, "Change board")]
        );
        assert!(crate::meetings::meetings_on(&all, crate::dates::add_days(monday, 1)).is_empty());
    }

    fn brought(text: &str, from: Date) -> NextUpItem {
        NextUpItem {
            id: NextUpItemId::new(),
            owner_id: OwnerId::new(),
            position: 0,
            text: text.into(),
            show_from: Some(from),
            about: None,
            ticket: None,
            done_at: None,
            created_at: datetime!(2026-10-16 17:00 UTC),
            updated_at: datetime!(2026-10-16 17:00 UTC),
            deleted_at: None,
        }
    }

    #[test]
    fn now_first_then_today() {
        let meetings = [series("All-hands", 14 * 60), series("Weekly ops", 10 * 60)];
        let next_up = [
            brought("call vendor about the PSU", date!(2026 - 10 - 16)),
            brought("not yet", date!(2026 - 10 - 20)),
        ];
        let open = vec!["RITM0034567".to_string(), "INC0045711".to_string()];
        let items = bell_items(&meetings, &next_up, &[], &open, MON, 9 * 60 + 50);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Weekly ops in 10 minutes",
                "All-hands at 14:00",
                "call vendor about the PSU",
                "2 tickets still open"
            ]
        );
        assert_eq!(items[0].when, BellWhen::Now);
        assert!(items[1..].iter().all(|i| i.when == BellWhen::Today));
    }

    #[test]
    fn a_finished_meeting_offers_to_log_its_time_until_handled() {
        let mut ops = series("Weekly ops", 10 * 60);
        let items = bell_items(std::slice::from_ref(&ops), &[], &[], &[], MON, 10 * 60 + 31);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].when, BellWhen::Now);
        assert_eq!(items[0].title, "Weekly ops, 10:00 to 10:30");
        assert_eq!(
            items[0].about,
            BellAbout::MeetingDone {
                series: ops.id.to_string(),
                name: "Weekly ops".into(),
                minutes: 30,
                project: None,
                just: true
            }
        );
        // Half an hour on it is still offered, but no longer as "now" or "just finished".
        let items = bell_items(std::slice::from_ref(&ops), &[], &[], &[], MON, 11 * 60);
        assert_eq!(items[0].when, BellWhen::Today);
        assert!(matches!(
            items[0].about,
            BellAbout::MeetingDone { just: false, .. }
        ));
        let items = bell_items(std::slice::from_ref(&ops), &[], &[], &[], MON, 10 * 60 + 59);
        assert_eq!(items[0].when, BellWhen::Now);
        // A short meeting shows as finished rather than started.
        ops.length_minutes = 10;
        let items = bell_items(std::slice::from_ref(&ops), &[], &[], &[], MON, 10 * 60 + 12);
        assert!(matches!(
            items[0].about,
            BellAbout::MeetingDone { minutes: 10, .. }
        ));
        ops.handled_on = Some(MON);
        assert!(bell_items(&[ops], &[], &[], &[], MON, 10 * 60 + 12).is_empty());
    }

    #[test]
    fn quiet_when_nothing_is_due() {
        let mut gone = series("Old", 10 * 60);
        gone.deleted_at = Some(datetime!(2026-10-10 09:00 UTC));
        let mut done = brought("done already", MON);
        done.done_at = Some(datetime!(2026-10-19 08:00 UTC));
        assert!(bell_items(&[gone], &[done], &[], &[], MON, 9 * 60).is_empty());
        // Tuesday: neither series meets, and one open ticket reads in the singular.
        let items = bell_items(
            &[series("Weekly ops", 600)],
            &[],
            &[],
            &["INC1".into()],
            date!(2026 - 10 - 20),
            590,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "1 ticket still open");
        assert_eq!(clock(9 * 60 + 5), "09:05");
    }

    fn thing(name: &str, state: RecurringState, next: Date, warn: u32) -> DueThing {
        (name.into(), format!("id-{name}"), state, next, warn)
    }

    #[test]
    fn a_failed_backup_comes_first() {
        let cards = [(
            "note:1".to_owned(),
            "Core swap".to_owned(),
            "[ ] a".to_owned(),
        )];
        for damaged in [true, false] {
            let items = with_backup_failed(todo_items(&cards), damaged);
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].when, BellWhen::Now);
            assert_eq!(items[0].about, BellAbout::BackupFailed { damaged });
            assert_eq!(items[0].title.contains("damaged"), damaged);
        }
    }

    #[test]
    fn repeating_things_go_before_open_tickets() {
        let open = vec!["INC1".to_string()];
        let base = bell_items(&[], &[], &[], &open, MON, 600);
        let due = [
            thing(
                "Bins out",
                RecurringState::DueSoon,
                date!(2026 - 10 - 20),
                1,
            ),
            thing(
                "Boiler filter",
                RecurringState::Overdue,
                date!(2026 - 10 - 16),
                7,
            ),
            thing("Passport", RecurringState::Ok, date!(2029 - 08 - 12), 180),
            thing(
                "Car insurance",
                RecurringState::Renewed,
                date!(2027 - 11 - 06),
                30,
            ),
        ];
        let items = with_due(base, &due, MON);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Boiler filter: 3 days late",
                "Car insurance: put in the new expiry date",
                "Bins out: due tomorrow",
                "1 ticket still open"
            ]
        );
    }

    #[test]
    fn while_away_keeps_only_what_came_due_meanwhile() {
        let last = date!(2026 - 10 - 16);
        let next_up = [
            brought("old news", date!(2026 - 10 - 15)),
            brought("ring the garage", date!(2026 - 10 - 18)),
        ];
        let pins = [(
            "Claim 77812".to_string(),
            "tray:c".to_string(),
            date!(2026 - 10 - 17),
        )];
        let base = bell_items(
            &[series("Weekly ops", 600)],
            &next_up,
            &pins,
            &["INC1".into()],
            MON,
            590,
        );
        let due = [
            thing(
                "Bins out",
                RecurringState::Overdue,
                date!(2026 - 10 - 17),
                1,
            ),
            thing(
                "Seen before",
                RecurringState::DueSoon,
                date!(2026 - 10 - 25),
                20,
            ),
        ];
        let items = with_due(base, &due, MON);
        let away = while_away(&items, Some(last), MON);
        let titles: Vec<&str> = away.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Claim 77812", "ring the garage", "Bins out: 2 days late"]
        );
        assert!(while_away(&items, Some(MON), MON).is_empty());
        assert!(while_away(&items, None, MON).is_empty());
    }

    #[test]
    fn pins_show_from_their_chase_date() {
        let pins = [
            ("PSUs for the switch".to_string(), "note:a".to_string(), MON),
            (
                "later".to_string(),
                "note:b".to_string(),
                date!(2026 - 10 - 26),
            ),
            (
                "waiting longest".to_string(),
                "tray:c".to_string(),
                date!(2026 - 10 - 14),
            ),
        ];
        let items = bell_items(&[], &[], &pins, &[], MON, 600);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["waiting longest", "PSUs for the switch"]);
        assert_eq!(
            items[1].about,
            BellAbout::FollowUp {
                card: Some("note:a".into()),
                next_up: None,
                ticket: None,
                on: "2026-10-19".into()
            }
        );
    }

    #[test]
    fn each_thing_to_follow_up_shows_once() {
        let card = Uuid::now_v7();
        let mut up = brought("INC0045678", MON);
        up.about = Some((CardKind::Tray, card));
        let pins = [(
            "INC0045678".to_string(),
            format!("tray:{card}"),
            date!(2026 - 10 - 15),
        )];
        let open = vec!["INC0045678".to_string(), "RITM0012345".to_string()];
        let items = bell_items(&[], std::slice::from_ref(&up), &pins, &open, MON, 600);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["INC0045678", "1 ticket still open"]);
        assert_eq!(
            items[0].about,
            BellAbout::FollowUp {
                card: Some(format!("tray:{card}")),
                next_up: Some(up.id.to_string()),
                ticket: None,
                on: "2026-10-15".into()
            }
        );
    }

    #[test]
    fn a_ticket_that_comes_back_shows_apart_from_its_entry() {
        let entry = Uuid::now_v7();
        let mut ticket = brought("INC0045678 · asked Sam", MON);
        ticket.about = Some((CardKind::Entry, entry));
        ticket.ticket = Some("INC0045678".into());
        let mut own = brought("Switch replacement", MON);
        own.about = Some((CardKind::Entry, entry));
        let open = vec!["inc0045678".to_string()];
        let items = bell_items(&[], &[ticket, own], &[], &open, MON, 600);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles.len(), 2);
        assert!(titles.contains(&"INC0045678 · asked Sam"));
        assert!(titles.contains(&"Switch replacement"));
    }

    #[test]
    fn a_due_thing_goes_out_in_camel_case() {
        let about = BellAbout::Due {
            id: "r1".into(),
            state: RecurringState::Overdue,
            next_due: "2026-10-27".into(),
            warn: 3,
        };
        let v = serde_json::to_value(about).unwrap();
        assert_eq!(v["kind"], "due");
        assert_eq!(v["nextDue"], "2026-10-27");
    }
    #[test]
    fn open_to_dos_get_a_line_per_card() {
        let cards = vec![
            (
                "entry:1".to_string(),
                "Switch replacement".to_string(),
                "racked\n☑ labels\n☐ Update the port map\n☐ Tell floor 2".to_string(),
            ),
            (
                "tray:2".to_string(),
                "INC0045690".to_string(),
                "waiting on the part".to_string(),
            ),
        ];
        let items = todo_items(&cards);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Switch replacement");
        assert_eq!(items[0].when, BellWhen::Today);
        assert_eq!(
            items[0].about,
            BellAbout::Todos {
                card: "entry:1".into(),
                count: 2,
                words: "Update the port map, and 1 more".into()
            }
        );
        let v = serde_json::to_value(&items[0].about).unwrap();
        assert_eq!(v["kind"], "todos");
    }
}
