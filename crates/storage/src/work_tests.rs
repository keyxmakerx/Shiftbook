//! Tests for the alpha repositories (projects, entries, tickets, tray, Log work,
//! timesheet codes, tick-offs, custom fields, preferences) against a real
//! encrypted database.

use shiftbook_core::capture::{parse_capture, CaptureProject};
use shiftbook_core::fields::{AppliesTo, FieldKind};
use shiftbook_core::ids::{OwnerId, ProjectId, TimeEntryId, TimesheetCodeId};
use shiftbook_core::minutes::Minutes;
use shiftbook_core::model::EntryTarget;
use shiftbook_core::prefs::{
    Motion, Theme, KEY_COMMENT_SEPARATOR, KEY_MOTION, KEY_THEME, KEY_TICKETS_CODE,
};
use shiftbook_core::responses::ResponseDraft;
use shiftbook_core::week::WeekStart;
use shiftbook_core::CoreError;
use time::macros::date;
use time::Date;

use crate::db::{database_path, open_encrypted, test_dek};
use crate::extras::{CodeInput, FieldInput};
use crate::fsutil::test_dir::TestDir;
use crate::test_rt::block_on;
use crate::work::{EntryChanges, EntryInput, ProjectInput};
use crate::{SqliteStore, StorageError};

const DAY: Date = date!(2026 - 10 - 15);

async fn setup(dir: &TestDir) -> (SqliteStore, OwnerId, OwnerId) {
    let s = SqliteStore::new(
        open_encrypted(&database_path(dir.path()), &test_dek(5))
            .await
            .unwrap(),
    );
    let me = s.initialize_local_owner("Me").await.unwrap().id;
    let other = OwnerId::new();
    sqlx::query(
        "INSERT INTO users (id, display_name, created_at, updated_at) \
         VALUES ($1, 'Other', '2026-10-01T00:00:00Z', '2026-10-01T00:00:00Z')",
    )
    .bind(other.to_string())
    .execute(s.pool())
    .await
    .unwrap();
    (s, me, other)
}

fn input(date: Date, minutes: u32, description: &str) -> EntryInput {
    EntryInput {
        date,
        minutes: Minutes(minutes),
        description: description.into(),
        project: None,
        recurring: None,
        category: None,
        next_step: None,
        timesheet_code_id: None,
    }
}

fn numbers(rec: &crate::work::EntryRecord) -> Vec<String> {
    rec.tickets
        .iter()
        .map(|t| t.ticket_number.clone())
        .collect()
}

#[test]
fn projects_colours_names_and_archive() {
    let dir = TestDir::new("projects");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let a = s.create_project(me, " Network ", None).await.unwrap();
        assert_eq!(a.name, "Network");
        assert_eq!(a.color.as_deref(), Some("#3d5bb0"));
        let b = s.create_project(me, "Data centre", None).await.unwrap();
        assert_eq!(b.color.as_deref(), Some("#148c79"), "next unused colour");
        let c = s
            .create_project(me, "Admin", Some("#ABCDEF"))
            .await
            .unwrap();
        assert_eq!(c.color.as_deref(), Some("#abcdef"));
        assert!(matches!(
            s.create_project(me, "network", None).await,
            Err(StorageError::Duplicate(_))
        ));
        assert!(matches!(
            s.create_project(me, "  ", None).await,
            Err(StorageError::Invalid(CoreError::Required { .. }))
        ));
        assert!(s.create_project(me, "X", Some("red")).await.is_err());

        let code = s
            .add_timesheet_code(
                me,
                &CodeInput {
                    area: "Ops".into(),
                    phase_label: String::new(),
                    code: "1 - Support".into(),
                    sort_order: 0,
                    hidden: false,
                },
            )
            .await
            .unwrap();
        let edited = s
            .update_project(
                me,
                a.id,
                &ProjectInput {
                    name: "Network refresh".into(),
                    color: Some("#112233".into()),
                    default_timesheet_code_id: Some(code.id),
                    archived: true,
                },
            )
            .await
            .unwrap();
        assert_eq!(edited.name, "Network refresh");
        assert_eq!(edited.color.as_deref(), Some("#112233"));
        assert_eq!(edited.default_timesheet_code_id, Some(code.id));
        assert!(edited.archived);
        let names: Vec<String> = s
            .list_projects(me)
            .await
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(
            names,
            ["Admin", "Data centre", "Network refresh"],
            "archived last"
        );

        // Another owner sees and changes nothing of mine.
        assert!(s.list_projects(other).await.unwrap().is_empty());
        let mut edit = ProjectInput {
            name: "Mine now".into(),
            color: None,
            default_timesheet_code_id: None,
            archived: false,
        };
        assert!(matches!(
            s.update_project(other, b.id, &edit).await,
            Err(StorageError::NotFound)
        ));
        // ...nor use my codes.
        let theirs = s.create_project(other, "Theirs", None).await.unwrap();
        edit.default_timesheet_code_id = Some(code.id);
        assert!(matches!(
            s.update_project(other, theirs.id, &edit).await,
            Err(StorageError::NotFound)
        ));
    });
}

#[test]
fn entries_and_tickets() {
    let dir = TestDir::new("entries");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let mut first = input(DAY, 90, " Firewall cleanup ");
        first.project = Some(p.id);
        first.next_step = Some("Remove the old rule Friday".into());
        assert_eq!(s.first_entry_date(me).await.unwrap(), None);
        let rec = s
            .create_entry(me, &first, "CHG0012345\nINC1, inc1; INC2")
            .await
            .unwrap();
        assert_eq!(s.first_entry_date(me).await.unwrap(), Some(DAY));
        assert_eq!(s.first_entry_date(other).await.unwrap(), None);
        assert_eq!(rec.entry.description, "Firewall cleanup");
        assert_eq!(rec.entry.target, EntryTarget::Project(p.id));
        assert_eq!(numbers(&rec), ["CHG0012345", "INC1", "INC2"]);
        assert!(!rec.is_tray);
        let yesterday = s
            .create_entry(me, &input(date!(2026 - 10 - 14), 30, "Yesterday"), "")
            .await
            .unwrap();
        // The earliest entry that is still there counts.
        let earliest = date!(2026 - 10 - 14);
        assert_eq!(s.first_entry_date(me).await.unwrap(), Some(earliest));
        s.delete_entry(me, yesterday.entry.id).await.unwrap();
        assert_eq!(s.first_entry_date(me).await.unwrap(), Some(DAY));
        s.restore_entry(me, yesterday.entry.id).await.unwrap();
        s.create_entry(me, &input(date!(2026 - 10 - 20), 30, "Later"), "")
            .await
            .unwrap();

        let week = s
            .list_entries(me, date!(2026 - 10 - 12), date!(2026 - 10 - 18))
            .await
            .unwrap();
        let titles: Vec<&str> = week.iter().map(|r| r.entry.description.as_str()).collect();
        assert_eq!(titles, ["Yesterday", "Firewall cleanup"]);
        assert_eq!(week[1].tickets.len(), 3);
        assert!(s.list_entries(other, DAY, DAY).await.unwrap().is_empty());

        // Minutes: add, take away (never below 0), refuse over 24 h.
        let id = rec.entry.id;
        assert_eq!(
            s.add_entry_minutes(me, id, 15).await.unwrap().entry.minutes,
            Minutes(105)
        );
        assert_eq!(
            s.add_entry_minutes(me, id, -500)
                .await
                .unwrap()
                .entry
                .minutes,
            Minutes(0)
        );
        assert!(matches!(
            s.add_entry_minutes(me, id, 1441).await,
            Err(StorageError::Invalid(CoreError::HoursTooLarge))
        ));
        assert!(matches!(
            s.add_entry_minutes(other, id, 15).await,
            Err(StorageError::NotFound)
        ));

        // Update.
        let mut edit = input(DAY, 60, "Firewall rules");
        edit.category = Some(" Meetings ".into());
        let updated = s.update_entry(me, id, &edit).await.unwrap();
        assert_eq!(updated.entry.minutes, Minutes(60));
        assert_eq!(updated.entry.target, EntryTarget::None);
        assert_eq!(updated.entry.category.as_deref(), Some("Meetings"));
        assert_eq!(updated.entry.next_step, None);
        let mut bad = edit.clone();
        bad.project = Some(shiftbook_core::ids::ProjectId::new());
        assert!(matches!(
            s.update_entry(me, id, &bad).await,
            Err(StorageError::NotFound)
        ));
        assert!(matches!(
            s.update_entry(other, id, &edit).await,
            Err(StorageError::NotFound)
        ));

        // Tickets.
        let more = s.add_entry_tickets(me, id, "INC2 INC3,INC4").await.unwrap();
        assert_eq!(
            numbers(&more),
            ["CHG0012345", "INC1", "INC2", "INC3", "INC4"]
        );
        let less = s.remove_ticket(me, more.tickets[0].id).await.unwrap();
        assert_eq!(numbers(&less), ["INC1", "INC2", "INC3", "INC4"]);
        assert!(matches!(
            s.remove_ticket(other, more.tickets[1].id).await,
            Err(StorageError::NotFound)
        ));

        // Delete and restore.
        s.delete_entry(me, id).await.unwrap();
        assert!(matches!(
            s.get_entry(me, id).await,
            Err(StorageError::NotFound)
        ));
        assert_eq!(s.list_entries(me, DAY, DAY).await.unwrap().len(), 0);
        let back = s.restore_entry(me, id).await.unwrap();
        assert_eq!(back.tickets.len(), 4);
        assert!(matches!(
            s.restore_entry(me, id).await,
            Err(StorageError::NotFound)
        ));
        assert!(matches!(
            s.delete_entry(other, id).await,
            Err(StorageError::NotFound)
        ));
    });
}

#[test]
fn tray_rolls_up_into_one_entry_per_day() {
    let dir = TestDir::new("tray");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let day = s
            .tray_add(me, DAY, "INC0045601\nINC0045602, INC0045601")
            .await
            .unwrap();
        assert_eq!(day.items.len(), 2);
        assert_eq!(day.minutes, Minutes(30));
        let entry_id = day.entry_id.unwrap();
        let rec = s.get_entry(me, entry_id).await.unwrap();
        assert!(rec.is_tray);
        assert_eq!(rec.entry.description, "Tickets");
        assert_eq!(numbers(&rec), ["INC0045601", "INC0045602"]);

        let day = s
            .tray_add(me, DAY, "inc0045602 INC0045603 - printer")
            .await
            .unwrap();
        assert_eq!(day.items.len(), 3, "repeat skipped, words ignored");
        assert_eq!(day.entry_id, Some(entry_id), "same roll-up entry");
        let day = s.tray_set_minutes(me, day.items[0].id, 45).await.unwrap();
        assert_eq!(day.minutes, Minutes(75));
        assert!(s.tray_set_minutes(me, day.items[0].id, 481).await.is_err());
        assert!(matches!(
            s.tray_set_minutes(other, day.items[0].id, 5).await,
            Err(StorageError::NotFound)
        ));

        // A few words on a ticket; blank clears them; minutes are untouched.
        let day = s
            .tray_set_note(me, day.items[1].id, "  reset the printer ", None)
            .await
            .unwrap();
        assert_eq!(day.items[1].note.as_deref(), Some("reset the printer"));
        assert_eq!(day.minutes, Minutes(75));
        let day = s
            .tray_set_note(me, day.items[1].id, " ", None)
            .await
            .unwrap();
        assert_eq!(day.items[1].note, None);
        assert!(s
            .tray_set_note(
                me,
                day.items[1].id,
                &"x".repeat(shiftbook_core::tray::MAX_TRAY_NOTE_CHARS + 1),
                None,
            )
            .await
            .is_err());
        assert!(matches!(
            s.tray_set_note(other, day.items[1].id, "hi", None).await,
            Err(StorageError::NotFound)
        ));

        // The roll-up keeps the user's title but not their minutes.
        let mut edit = input(DAY, 999, "Ticket queue");
        edit.date = date!(2026 - 10 - 01);
        let renamed = s.update_entry(me, entry_id, &edit).await.unwrap();
        assert_eq!(renamed.entry.description, "Ticket queue");
        assert_eq!(renamed.entry.minutes, Minutes(75));
        assert_eq!(renamed.entry.date, DAY);
        assert!(matches!(
            s.add_entry_minutes(me, entry_id, 15).await,
            Err(StorageError::TrayManaged)
        ));
        assert!(matches!(
            s.add_entry_tickets(me, entry_id, "X1").await,
            Err(StorageError::TrayManaged)
        ));

        let removed = s.tray_remove(me, day.items[1].id).await.unwrap();
        assert_eq!(removed.items.len(), 2);
        assert_eq!(removed.minutes, Minutes(60));
        let rec = s.get_entry(me, entry_id).await.unwrap();
        assert_eq!(numbers(&rec), ["INC0045601", "INC0045603"]);
        assert_eq!(rec.entry.description, "Ticket queue");
        let restored = s.tray_restore(me, day.items[1].id).await.unwrap();
        assert_eq!(restored.minutes, Minutes(75));

        // Empty tray: the roll-up goes away.
        for item in &restored.items {
            s.tray_remove(me, item.id).await.unwrap();
        }
        let empty = s.tray_day(me, DAY).await.unwrap();
        assert!(empty.items.is_empty());
        assert_eq!(empty.entry_id, None);
        assert!(matches!(
            s.get_entry(me, entry_id).await,
            Err(StorageError::NotFound)
        ));

        // Deleting the roll-up empties the tray; restoring brings both back.
        let day = s.tray_add(me, DAY, "INC1111 INC2222").await.unwrap();
        let entry_id = day.entry_id.unwrap();
        s.delete_entry(me, entry_id).await.unwrap();
        assert!(s.tray_day(me, DAY).await.unwrap().items.is_empty());
        let back = s.restore_entry(me, entry_id).await.unwrap();
        assert_eq!(back.entry.minutes, Minutes(30));
        assert_eq!(s.tray_day(me, DAY).await.unwrap().items.len(), 2);

        // Other days and owners are separate.
        assert!(s
            .tray_day(me, date!(2026 - 10 - 14))
            .await
            .unwrap()
            .items
            .is_empty());
        assert!(s.tray_day(other, DAY).await.unwrap().items.is_empty());
        assert_eq!(s.list_entries(me, DAY, DAY).await.unwrap().len(), 1);
    });
}

#[test]
fn entry_tickets_have_a_state_and_a_notepad() {
    let dir = TestDir::new("entrytickets");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let rec = s
            .create_entry(me, &input(DAY, 60, "VPN issue"), "INC1001 INC1002")
            .await
            .unwrap();
        // New tickets start still open, and the bell can list them.
        assert!(rec.tickets.iter().all(|t| !t.done));
        assert_eq!(
            s.open_entry_tickets(me).await.unwrap(),
            ["INC1001", "INC1002"]
        );
        let first = rec.tickets[0].id;
        let rec = s.set_ticket_done(me, first, true).await.unwrap();
        assert!(rec.tickets[0].done && !rec.tickets[1].done);
        assert_eq!(s.open_entry_tickets(me).await.unwrap(), ["INC1002"]);
        let rec = s
            .set_ticket_note(me, first, "user can't reach the VPN from home", None)
            .await
            .unwrap();
        assert_eq!(
            rec.tickets[0].note.as_deref(),
            Some("user can't reach the VPN from home")
        );
        let rec = s.set_ticket_note(me, first, "  ", None).await.unwrap();
        assert_eq!(rec.tickets[0].note, None);
        // The entry's time is untouched.
        assert_eq!(rec.entry.minutes, Minutes(60));
        // Tray roll-up tickets aren't counted: their state is in the tray.
        s.tray_add(me, DAY, "INC2001").await.unwrap();
        assert_eq!(s.open_entry_tickets(me).await.unwrap(), ["INC1002"]);
    });
}

#[test]
fn ticking_an_entry_ticket_closes_it_in_the_tray() {
    let dir = TestDir::new("entrytickclosestray");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let next = date!(2026 - 10 - 16);
        // In the tray on two days and on an entry: one item.
        s.tray_add(me, DAY, "INC5001").await.unwrap();
        s.tray_add(me, next, "INC5001").await.unwrap();
        let rec = s
            .create_entry(me, &input(DAY, 30, "Printer"), "INC5001")
            .await
            .unwrap();
        s.set_ticket_done(me, rec.tickets[0].id, true)
            .await
            .unwrap();
        assert!(s.tray_day(me, DAY).await.unwrap().items[0].done);
        assert!(s.tray_day(me, next).await.unwrap().items[0].done);
        assert!(s
            .tray_carried(me, date!(2026 - 10 - 17))
            .await
            .unwrap()
            .is_empty());
    });
}

#[test]
fn open_entry_tickets_come_back_in_the_tray() {
    let dir = TestDir::new("entrycarried");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let next = date!(2026 - 10 - 16);
        // Two tickets pasted in the tray, then all three attached to the entry: the one
        // only on the entry comes back too (it used to be left out).
        s.tray_add(me, DAY, "TASK1601562 TASK1601563")
            .await
            .unwrap();
        let rec = s
            .create_entry(
                me,
                &input(DAY, 90, "VPN request"),
                "TASK1601562 TASK1601563 TASK1601564",
            )
            .await
            .unwrap();
        let back = s.tray_carried(me, next).await.unwrap();
        let numbers: Vec<&str> = back.iter().map(|c| c.item.ticket_number.as_str()).collect();
        assert_eq!(numbers, ["TASK1601562", "TASK1601563", "TASK1601564"]);
        // The ones in the tray show as tray rows; the other says which entry it is on.
        assert!(back[0].entry.is_none() && back[1].entry.is_none());
        let only = &back[2];
        assert_eq!(only.entry, Some((rec.entry.id, "VPN request".into())));
        assert_eq!(only.item.id.to_string(), rec.tickets[2].id.to_string());
        assert_eq!(only.item.date, DAY);
        // Not on its own day, and not for anyone else.
        assert!(s.tray_carried(me, DAY).await.unwrap().is_empty());
        assert!(s.tray_carried(other, next).await.unwrap().is_empty());

        // Snoozed on the 16th until the 19th: it still comes back, marked with its day, until
        // then; nobody else's is touched, and waking it clears the mark.
        let until = date!(2026 - 10 - 19);
        s.snooze_ticket(me, "task1601563", next, Some(until))
            .await
            .unwrap();
        let marks = |list: Vec<crate::work::CarriedTicket>| -> Vec<Option<Date>> {
            list.into_iter().map(|c| c.snoozed_until).collect()
        };
        assert_eq!(
            marks(s.tray_carried(me, next).await.unwrap()),
            [None, Some(until), None]
        );
        assert_eq!(
            marks(s.tray_carried(me, until).await.unwrap()),
            [None, None, None]
        );
        assert!(s
            .snooze_ticket(me, "TASK1601563", next, Some(DAY))
            .await
            .is_err());
        // A new snooze replaces the old one.
        s.snooze_ticket(me, "TASK1601563", next, Some(date!(2026 - 10 - 17)))
            .await
            .unwrap();
        assert_eq!(
            marks(s.tray_carried(me, next).await.unwrap())[1],
            Some(date!(2026 - 10 - 17))
        );
        s.snooze_ticket(me, "TASK1601563", next, None)
            .await
            .unwrap();
        assert_eq!(marks(s.tray_carried(me, next).await.unwrap())[1], None);

        // Working on it again puts it in that day's tray, and it stops showing as carried.
        s.tray_add(me, next, "TASK1601564").await.unwrap();
        // Each open day is listed (for how long a ticket has been open), up to the day asked.
        let days = s.open_ticket_days(me, next).await.unwrap();
        let of = |n: &str| -> Vec<Date> {
            days.iter()
                .filter(|(t, _)| t == n)
                .map(|(_, d)| *d)
                .collect()
        };
        assert_eq!(of("TASK1601564"), [next, DAY]);
        // In the tray and on the entry the same day: both rows, the same day.
        assert_eq!(of("TASK1601562"), [DAY, DAY]);
        assert_eq!(s.open_ticket_days(me, DAY).await.unwrap().len(), 5);
        assert!(s.open_ticket_days(other, next).await.unwrap().is_empty());
        let later = date!(2026 - 10 - 17);
        assert_eq!(s.tray_carried(me, next).await.unwrap().len(), 2);
        // Ticking it on the entry finishes it everywhere.
        s.set_ticket_done(me, rec.tickets[2].id, true)
            .await
            .unwrap();
        let numbers: Vec<String> = s
            .tray_carried(me, later)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.item.ticket_number)
            .collect();
        assert_eq!(numbers, ["TASK1601562", "TASK1601563"]);
    });
}

#[test]
fn a_jot_is_logged_as_an_entry() {
    use crate::notes::NoteInput;
    use shiftbook_core::notes::NoteKind;
    let dir = TestDir::new("logjot");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let jot = s
            .create_note(
                me,
                &NoteInput {
                    kind: NoteKind::Jot,
                    title: String::new(),
                    body: "PSUs for the Meraki switch\nasked Sam, CHG0012345".into(),
                    project: Some(p.id),
                    tags: String::new(),
                    template: false,
                },
            )
            .await
            .unwrap();
        let rec = s.log_note(me, jot.id, DAY, 30).await.unwrap();
        assert_eq!(rec.entry.description, "PSUs for the Meraki switch");
        assert_eq!(rec.entry.date, DAY);
        assert_eq!(rec.entry.minutes, Minutes(30));
        assert_eq!(
            rec.entry.next_step.as_deref(),
            Some("asked Sam, CHG0012345")
        );
        assert_eq!(rec.entry.target, EntryTarget::Project(p.id));
        assert_eq!(numbers(&rec), ["CHG0012345"]);
        // The jot moves to the archive.
        assert!(s.get_note(me, jot.id).await.unwrap().archived_at.is_some());
    });
}

#[test]
fn a_logged_jot_keeps_its_spot_on_the_desk() {
    use crate::notes::NoteInput;
    use shiftbook_core::canvas::CardKind;
    use shiftbook_core::notes::NoteKind;
    let dir = TestDir::new("logjotspot");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let jot = |body: &str| NoteInput {
            kind: NoteKind::Jot,
            title: String::new(),
            body: body.into(),
            project: None,
            tags: String::new(),
            template: false,
        };
        let moved = s.create_note(me, &jot("Swap the fan")).await.unwrap();
        s.move_card(me, CardKind::Note, *moved.id.as_uuid(), 420, -80)
            .await
            .unwrap();
        let rec = s.log_note(me, moved.id, DAY, 15).await.unwrap();
        let spots = s.canvas_spots(me).await.unwrap();
        let at = |kind: CardKind, id: uuid::Uuid| {
            spots
                .iter()
                .find(|p| p.kind == kind && p.record_id == id)
                .map(|p| (p.x, p.y))
        };
        // The entry sits where the jot was, and the jot keeps its spot for Undo.
        assert_eq!(
            at(CardKind::Entry, *rec.entry.id.as_uuid()),
            Some((420, -80))
        );
        assert_eq!(at(CardKind::Note, *moved.id.as_uuid()), Some((420, -80)));

        // A jot that was never moved has no spot to pass on: the entry is placed as usual.
        let loose = s.create_note(me, &jot("Label the rack")).await.unwrap();
        let rec = s.log_note(me, loose.id, DAY, 15).await.unwrap();
        let spots = s.canvas_spots(me).await.unwrap();
        assert!(!spots
            .iter()
            .any(|p| p.kind == CardKind::Entry && p.record_id == *rec.entry.id.as_uuid()));
    });
}

#[test]
fn added_time_lands_on_the_day_worked() {
    let dir = TestDir::new("addtime");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let mut old = input(date!(2026 - 10 - 13), 60, "Closet cleanup");
        old.project = Some(p.id);
        let old = s.create_entry(me, &old, "CHG0012345").await.unwrap();

        // +15m on last week's entry makes a copy today; the old day is untouched.
        let (copy, made) = s.add_time_on(me, old.entry.id, DAY, 15).await.unwrap();
        assert!(made);
        assert_ne!(copy.entry.id, old.entry.id);
        assert_eq!(copy.entry.date, DAY);
        assert_eq!(copy.entry.minutes, Minutes(15));
        assert_eq!(copy.entry.target, EntryTarget::Project(p.id));
        assert_eq!(numbers(&copy), ["CHG0012345"]);
        let again = s.get_entry(me, old.entry.id).await.unwrap();
        assert_eq!(again.entry.minutes, Minutes(60));

        // Again: it adds to today's copy; on the copy itself, it adds to it.
        let (more, made) = s.add_time_on(me, old.entry.id, DAY, 30).await.unwrap();
        assert!(!made);
        assert_eq!(more.entry.id, copy.entry.id);
        assert_eq!(more.entry.minutes, Minutes(45));
        let (same, _) = s.add_time_on(me, copy.entry.id, DAY, 15).await.unwrap();
        assert_eq!(same.entry.minutes, Minutes(60));

        // Back-filling the old day (Day open on it) adds to the old entry.
        let (back, made) = s
            .add_time_on(me, old.entry.id, date!(2026 - 10 - 13), 15)
            .await
            .unwrap();
        assert!(!made);
        assert_eq!(back.entry.minutes, Minutes(75));
    });
}

#[test]
fn log_work_reuses_or_creates() {
    let dir = TestDir::new("quicklog");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let list = [CaptureProject {
            id: EntryTarget::Project(p.id),
            name: "Network",
        }];
        let cap = |t: &str| parse_capture(t, DAY, WeekStart::default(), &list);

        // An earlier day: CHG0012345 on "Switch upgrade" in Network.
        let mut earlier = input(date!(2026 - 10 - 13), 60, "Switch upgrade");
        earlier.project = Some(p.id);
        s.create_entry(me, &earlier, "CHG0012345").await.unwrap();

        let a = s
            .quick_log(me, DAY, &cap("CHG0012345"), Minutes(30), None)
            .await
            .unwrap();
        assert_eq!(a.entry.entry.description, "Switch upgrade");
        assert_eq!(a.entry.entry.target, EntryTarget::Project(p.id));
        assert_eq!(a.entry.entry.date, DAY);
        let b = s
            .quick_log(me, DAY, &cap("chg0012345 INC0045678"), Minutes(15), None)
            .await
            .unwrap();
        assert_eq!(b.entry.entry.id, a.entry.entry.id, "same ticket, same day");
        assert_eq!(b.entry.entry.minutes, Minutes(45));
        assert_eq!(numbers(&b.entry), ["CHG0012345", "INC0045678"]);

        let c = s
            .quick_log(me, DAY, &cap("printer on 2nd floor"), Minutes(60), None)
            .await
            .unwrap();
        assert_ne!(c.entry.entry.id, a.entry.entry.id);
        assert_eq!(c.entry.entry.target, EntryTarget::None);
        assert!(matches!(
            s.quick_log(me, DAY, &cap("  "), Minutes(15), None).await,
            Err(StorageError::Invalid(CoreError::NothingToLog))
        ));
        assert_eq!(s.list_entries(me, DAY, DAY).await.unwrap().len(), 2);

        // "Add to …?": the same title as earlier work goes where it went only when asked to.
        let same = s
            .same_work(me, DAY, " switch UPGRADE")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(same.target, EntryTarget::Project(p.id));
        assert!(same.on_day, "logged today by CHG0012345 already");
        let next = date!(2026 - 10 - 21);
        let same = s
            .same_work(me, next, "Switch upgrade")
            .await
            .unwrap()
            .unwrap();
        assert!(!same.on_day);
        let new = s
            .quick_log(me, next, &cap("Switch upgrade"), Minutes(15), Some(false))
            .await
            .unwrap();
        assert_eq!(new.entry.entry.target, EntryTarget::None);
        let joined = s
            .quick_log(me, next, &cap("Switch upgrade"), Minutes(15), Some(true))
            .await
            .unwrap();
        assert_eq!(joined.entry.entry.target, EntryTarget::Project(p.id));
    });
}

#[test]
fn tickets_alone_become_one_line_a_day() {
    let dir = TestDir::new("quicklog-lines");
    block_on(async {
        let (s, me, _other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let list = [CaptureProject {
            id: EntryTarget::Project(p.id),
            name: "Network",
        }];
        let cap = |t: &str| parse_capture(t, DAY, WeekStart::default(), &list);
        let log = async |t: &str, m: u32| {
            s.quick_log(me, DAY, &cap(t), Minutes(m), None)
                .await
                .unwrap()
        };

        let a = log("INC0045678", 30).await;
        assert!(a.entry.is_tray);
        assert_eq!(a.entry.entry.minutes, Minutes(30));
        assert_eq!((a.lines[0].before, a.lines[0].minutes), (None, Minutes(30)));
        // Again the same day: the same line, not a second record.
        let b = log("inc0045678", 15).await;
        assert_eq!(b.lines[0].id, a.lines[0].id);
        assert_eq!(b.lines[0].before, Some(Minutes(30)));
        assert_eq!(b.lines[0].minutes, Minutes(45));
        // With a project, and sharing the time.
        let c = log("INC0045679 INC0045680 #network", 45).await;
        assert_eq!(c.entry.entry.target, EntryTarget::Project(p.id));
        assert_eq!(c.entry.entry.minutes, Minutes(45));
        let day = s.tray_day(me, DAY).await.unwrap();
        let got: Vec<(&str, u32, bool)> = day
            .items
            .iter()
            .map(|i| (i.ticket_number.as_str(), i.minutes.0, i.done))
            .collect();
        assert_eq!(
            got,
            [
                ("INC0045678", 45, false),
                ("INC0045679", 23, false),
                ("INC0045680", 22, false)
            ]
        );
        assert_eq!(day.minutes, Minutes(90));
        // Words as well make an entry of its own, as before.
        let d = log("INC0045678 follow-up call", 15).await;
        assert!(d.lines.is_empty() && !d.entry.is_tray);
        // Now the ticket is on that entry today, so its time goes there.
        let e = log("INC0045678", 15).await;
        assert_eq!(e.entry.entry.id, d.entry.entry.id);
    });
}

#[test]
fn timesheet_codes_mappings_and_ticks() {
    let dir = TestDir::new("codes");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let code = |c: &str| CodeInput {
            area: "Operations".into(),
            phase_label: "Phase".into(),
            code: c.into(),
            sort_order: 0,
            hidden: false,
        };
        let a = s
            .add_timesheet_code(me, &code("1 - Support"))
            .await
            .unwrap();
        let b = s
            .add_timesheet_code(me, &code("2 - Maintenance"))
            .await
            .unwrap();
        assert!(b.sort_order > a.sort_order);
        assert!(s.add_timesheet_code(me, &code(" ")).await.is_err());
        let mut edit = code("2 - Maint");
        edit.sort_order = -1;
        edit.hidden = true;
        let b2 = s.update_timesheet_code(me, b.id, &edit).await.unwrap();
        assert!(b2.hidden);
        let order: Vec<String> = s
            .list_timesheet_codes(me)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.code)
            .collect();
        assert_eq!(order, ["2 - Maint", "1 - Support"]);
        assert!(matches!(
            s.update_timesheet_code(other, b.id, &edit).await,
            Err(StorageError::NotFound)
        ));

        s.set_category_code(me, "Meetings", Some(a.id))
            .await
            .unwrap();
        s.set_category_code(me, "meetings", Some(b.id))
            .await
            .unwrap();
        let maps = s.list_category_codes(me).await.unwrap();
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].timesheet_code_id, b.id);
        s.set_category_code(me, "Meetings", None).await.unwrap();
        assert!(s.list_category_codes(me).await.unwrap().is_empty());
        assert!(matches!(
            s.set_category_code(other, "Meetings", Some(a.id)).await,
            Err(StorageError::NotFound)
        ));

        let week = date!(2026 - 10 - 12);
        s.set_tick(me, week, DAY, "unassigned", true).await.unwrap();
        s.set_tick(me, week, DAY, &a.id.to_string(), true)
            .await
            .unwrap();
        s.set_tick(me, week, DAY, "unassigned", false)
            .await
            .unwrap();
        let ticks = s.list_ticks(me, week).await.unwrap();
        assert_eq!(ticks.len(), 2);
        assert_eq!(ticks.iter().filter(|t| t.done).count(), 1);
        assert!(s.list_ticks(other, week).await.unwrap().is_empty());
        assert!(s
            .list_ticks(me, date!(2026 - 10 - 19))
            .await
            .unwrap()
            .is_empty());
    });
}

#[test]
fn custom_fields_and_values() {
    let dir = TestDir::new("fields");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let jira = FieldInput {
            applies_to: AppliesTo::Ticket,
            name: "Jira".into(),
            kind: FieldKind::Link,
            options: String::new(),
            link_template: "https://example.atlassian.net/browse/{ticket}".into(),
            ticket_prefix: "PROJ-".into(),
            hidden: false,
        };
        let f = s.add_custom_field(me, &jira).await.unwrap();
        assert_eq!(f.ticket_prefix.as_deref(), Some("PROJ-"));
        assert!(matches!(
            s.add_custom_field(me, &jira).await,
            Err(StorageError::Duplicate(_))
        ));
        let mut bad = jira.clone();
        bad.name = "Bad".into();
        bad.link_template = "javascript:{ticket}".into();
        assert!(s.add_custom_field(me, &bad).await.is_err());

        let size = s
            .add_custom_field(
                me,
                &FieldInput {
                    applies_to: AppliesTo::Entry,
                    name: "Size".into(),
                    kind: FieldKind::Choice,
                    options: "Small\nLarge".into(),
                    link_template: String::new(),
                    ticket_prefix: String::new(),
                    hidden: false,
                },
            )
            .await
            .unwrap();
        assert_eq!(size.options, ["Small", "Large"]);
        let record = *TimeEntryId::new().as_uuid();
        assert_eq!(
            s.set_custom_value(me, size.id, record, "large")
                .await
                .unwrap(),
            "Large"
        );
        assert!(s
            .set_custom_value(me, size.id, record, "Huge")
            .await
            .is_err());
        let values = s.list_custom_values(me, record).await.unwrap();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].value, "Large");
        s.set_custom_value(me, size.id, record, "Small")
            .await
            .unwrap();
        assert_eq!(
            s.list_custom_values(me, record).await.unwrap()[0].value,
            "Small"
        );
        s.set_custom_value(me, size.id, record, " ").await.unwrap();
        assert!(s.list_custom_values(me, record).await.unwrap().is_empty());
        assert!(matches!(
            s.set_custom_value(other, size.id, record, "Small").await,
            Err(StorageError::NotFound)
        ));

        let mut renamed = jira.clone();
        renamed.name = "Jira link".into();
        renamed.hidden = true;
        let f2 = s.update_custom_field(me, f.id, &renamed).await.unwrap();
        assert!(f2.hidden);
        assert_eq!(s.list_custom_fields(me).await.unwrap().len(), 2);
        s.delete_custom_field(me, f.id).await.unwrap();
        assert_eq!(s.list_custom_fields(me).await.unwrap().len(), 1);
        assert!(s.list_custom_fields(other).await.unwrap().is_empty());
    });
}

#[test]
fn prefs_are_kept_per_owner() {
    let dir = TestDir::new("prefs-kept");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let p = s.prefs(me).await.unwrap();
        assert_eq!(p.theme, Theme::System);
        s.set_pref(me, KEY_THEME, "dark").await.unwrap();
        s.set_pref(me, KEY_MOTION, "still").await.unwrap();
        s.set_pref(me, KEY_COMMENT_SEPARATOR, " / ").await.unwrap();
        assert!(s.set_pref(me, KEY_THEME, "neon").await.is_err());
        assert!(s.set_pref(me, "seed.version", "2").await.is_err());
        let p = s.prefs(me).await.unwrap();
        assert_eq!(p.theme, Theme::Dark);
        assert_eq!(p.motion, Motion::Still);
        assert_eq!(p.comment.separator, " / ");
        assert_eq!(s.prefs(other).await.unwrap().theme, Theme::System);
    });
}

#[test]
fn next_up_list() {
    let dir = TestDir::new("nextup");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        assert!(s.next_up(me).await.unwrap().is_empty());
        let lines = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let list = s
            .set_next_up(me, &lines(&[" Call the vendor ", "", "Renew certs"]))
            .await
            .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].text, "Call the vendor");
        assert_eq!(list[1].position, 1);

        s.tick_next_up(me, list[1].id, true).await.unwrap();
        assert!(s.next_up(me).await.unwrap()[1].done_at.is_some());
        s.tick_next_up(me, list[1].id, false).await.unwrap();
        assert!(s.next_up(me).await.unwrap()[1].done_at.is_none());
        assert!(matches!(
            s.tick_next_up(other, list[0].id, true).await,
            Err(StorageError::NotFound)
        ));
        assert!(s.next_up(other).await.unwrap().is_empty());

        // A new list replaces the old one; an empty list clears it.
        let list = s
            .set_next_up(me, &lines(&["Write the report"]))
            .await
            .unwrap();
        assert_eq!(list.len(), 1);
        assert!(matches!(
            s.tick_next_up(me, s.next_up(me).await.unwrap()[0].id, true)
                .await,
            Ok(())
        ));
        assert!(s.set_next_up(me, &lines(&["a"; 8])).await.is_err());
        assert_eq!(
            s.next_up(me).await.unwrap().len(),
            1,
            "a bad list changes nothing"
        );
        assert!(s.set_next_up(me, &[]).await.unwrap().is_empty());
    });
}

#[test]
fn saved_responses() {
    let dir = TestDir::new("responses");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        assert!(s.responses(me).await.unwrap().is_empty());
        let d = |name: &str, text: &str| ResponseDraft {
            name: name.into(),
            text: text.into(),
        };
        let list = s
            .set_responses(
                me,
                &[
                    d("No reply", "No reply after 3 tries.\nClosing."),
                    d("Empty", "  "),
                    d("", "Fixed and confirmed with the user."),
                ],
            )
            .await
            .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].text, "No reply after 3 tries.\nClosing.");
        assert_eq!(list[1].name, "Fixed and confirmed with the user.");
        assert_eq!(list[1].position, 1);
        assert!(s.responses(other).await.unwrap().is_empty());

        // A bad list changes nothing; an empty list clears it.
        let long = "x".repeat(61);
        assert!(s.set_responses(me, &[d(&long, "ok")]).await.is_err());
        assert_eq!(s.responses(me).await.unwrap().len(), 2);
        assert!(s.set_responses(me, &[]).await.unwrap().is_empty());
    });
}

#[test]
fn open_tickets_come_back_until_ticked() {
    let dir = TestDir::new("open");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let fri = date!(2026 - 10 - 16);
        let mon = date!(2026 - 10 - 19);
        let tue = date!(2026 - 10 - 20);
        // Pasted tickets start still open; ticking INC0045678 finishes it.
        let day = s.tray_add(me, fri, "RITM0034567 INC0045678").await.unwrap();
        assert!(day.items.iter().all(|i| !i.done));
        let ritm = day.items[0].id;
        s.tray_set_done(me, day.items[1].id, true).await.unwrap();
        s.tray_set_note(me, ritm, "waiting on the user", None)
            .await
            .unwrap();
        let day = s.tray_day(me, fri).await.unwrap();
        assert!(!day.items[0].done);
        // Its time still counts on Friday.
        assert_eq!(day.minutes, Minutes(30));

        // Monday: it comes back, once.
        let back = s.tray_carried(me, mon).await.unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].item.ticket_number, "RITM0034567");
        assert!(s.tray_carried(me, fri).await.unwrap().is_empty());

        // Working on it Monday carries its notepad; it shows in Monday's tray, not twice.
        let day = s.tray_carry(me, ritm, mon).await.unwrap();
        assert_eq!(day.items.len(), 1);
        assert!(!day.items[0].done);
        assert_eq!(day.items[0].note.as_deref(), Some("waiting on the user"));
        assert!(s.tray_carried(me, mon).await.unwrap().is_empty());
        assert_eq!(s.tray_carried(me, tue).await.unwrap().len(), 1);

        // Ticking Monday's row finishes it everywhere.
        let monday_row = day.items[0].id;
        s.tray_set_done(me, monday_row, true).await.unwrap();
        assert!(s.tray_carried(me, tue).await.unwrap().is_empty());
        assert!(s.tray_day(me, fri).await.unwrap().items[0].done);

        // Pasting a ticket that is still open from before brings it into that day, still
        // open, and it no longer shows as carried there; ticking it finishes it everywhere.
        s.tray_add(me, fri, "INC0045700").await.unwrap();
        assert_eq!(s.tray_carried(me, mon).await.unwrap().len(), 1);
        let day = s.tray_add(me, mon, "inc0045700").await.unwrap();
        let again = day
            .items
            .iter()
            .find(|i| i.ticket_number.eq_ignore_ascii_case("INC0045700"))
            .unwrap();
        assert!(!again.done);
        assert!(s.tray_carried(me, mon).await.unwrap().is_empty());
        s.tray_set_done(me, again.id, true).await.unwrap();
        assert!(s.tray_carried(me, tue).await.unwrap().is_empty());

        // Ticking it on an older day (Friday's tray) also finishes the copy already
        // carried into Monday, so it doesn't keep coming back.
        let day = s.tray_add(me, fri, "INC0045800").await.unwrap();
        let older = day
            .items
            .iter()
            .find(|i| i.ticket_number == "INC0045800")
            .unwrap()
            .id;
        s.tray_carry(me, older, mon).await.unwrap();
        s.tray_set_done(me, older, true).await.unwrap();
        assert!(s.tray_carried(me, tue).await.unwrap().is_empty());
        assert!(s
            .tray_day(me, mon)
            .await
            .unwrap()
            .items
            .iter()
            .all(|i| i.done));
    });
}

#[test]
fn ticking_done_gives_up_the_desk_spot() {
    use shiftbook_core::canvas::CardKind;
    let dir = TestDir::new("done-spot");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let day = s
            .tray_add(me, date!(2026 - 10 - 20), "INC0045678 INC0045690")
            .await
            .unwrap();
        let (a, b) = (day.items[0].id, day.items[1].id);
        for id in [a, b] {
            s.tray_set_done(me, id, false).await.unwrap();
            s.move_card(me, CardKind::Tray, *id.as_uuid(), 100, 100)
                .await
                .unwrap();
        }
        // A ticket in the Archive stays there.
        s.archive_cards(me, &[(CardKind::Tray, *b.as_uuid())])
            .await
            .unwrap();
        s.tray_set_done(me, a, true).await.unwrap();
        s.tray_set_done(me, b, true).await.unwrap();
        let spots = s.canvas_spots(me).await.unwrap();
        assert_eq!(spots.len(), 1);
        assert_eq!(spots[0].record_id, *b.as_uuid());
    });
}

#[test]
fn tray_tickets_with_a_project_roll_up_under_it() {
    let dir = TestDir::new("trayproject");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let net = s
            .create_project(me, "Network refresh", None)
            .await
            .unwrap()
            .id;
        let day = s
            .tray_add(me, DAY, "INC1001 INC1002 INC1003")
            .await
            .unwrap();
        let plain = day.entry_id.unwrap();
        let (a, b) = (day.items[0].id, day.items[1].id);
        s.tray_set_project(me, a, Some(net)).await.unwrap();
        let day = s.tray_set_project(me, b, Some(net)).await.unwrap();
        assert_eq!(day.entry_id, Some(plain));
        assert_eq!(day.minutes, Minutes(45));

        let entries = s.list_entries(me, DAY, DAY).await.unwrap();
        assert_eq!(entries.len(), 2);
        let rollup = entries
            .iter()
            .find(|r| r.entry.target == EntryTarget::Project(net))
            .unwrap();
        assert!(rollup.is_tray);
        assert_eq!(rollup.entry.minutes, Minutes(30));
        assert_eq!(numbers(rollup), ["INC1001", "INC1002"]);
        let plain_rec = entries.iter().find(|r| r.entry.id == plain).unwrap();
        assert_eq!(numbers(plain_rec), ["INC1003"]);

        // The project roll-up keeps its project whatever the details panel sends.
        let mut edit = input(DAY, 0, "Tickets");
        edit.project = None;
        let kept = s.update_entry(me, rollup.entry.id, &edit).await.unwrap();
        assert_eq!(kept.entry.target, EntryTarget::Project(net));

        // Deleting the project's roll-up takes only its tickets; restoring brings them back.
        s.delete_entry(me, rollup.entry.id).await.unwrap();
        assert_eq!(s.tray_day(me, DAY).await.unwrap().items.len(), 1);
        s.restore_entry(me, rollup.entry.id).await.unwrap();
        assert_eq!(s.tray_day(me, DAY).await.unwrap().items.len(), 3);

        // Back to no project: the project's roll-up goes away.
        s.tray_set_project(me, a, None).await.unwrap();
        let day = s.tray_set_project(me, b, None).await.unwrap();
        assert_eq!(s.list_entries(me, DAY, DAY).await.unwrap().len(), 1);
        assert_eq!(day.minutes, Minutes(45));
        assert!(matches!(
            s.tray_set_project(other, a, Some(net)).await,
            Err(StorageError::NotFound)
        ));
    });
}

#[test]
fn brought_up_things_stay_apart_from_the_wrapup_list() {
    let dir = TestDir::new("bringup");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let card = uuid::Uuid::now_v7();
        let item = s
            .bring_up(
                me,
                "Firewall rule cleanup",
                date!(2026 - 10 - 20),
                Some((shiftbook_core::canvas::CardKind::Entry, card)),
            )
            .await
            .unwrap();
        assert_eq!(item.show_from, Some(date!(2026 - 10 - 20)));
        assert!(s.next_up(me).await.unwrap().is_empty());
        s.set_next_up(me, &["Call the vendor".to_string()])
            .await
            .unwrap();
        assert_eq!(s.next_up_all(me).await.unwrap().len(), 2);
        // Bringing the same card up again moves it.
        s.bring_up(
            me,
            "Firewall rule cleanup",
            date!(2026 - 10 - 21),
            Some((shiftbook_core::canvas::CardKind::Entry, card)),
        )
        .await
        .unwrap();
        let all = s.next_up_all(me).await.unwrap();
        assert_eq!(all.len(), 2);
        assert!(all
            .iter()
            .any(|i| i.show_from == Some(date!(2026 - 10 - 21))));
        // Saving the wrap-up list doesn't touch it.
        s.set_next_up(me, &[]).await.unwrap();
        assert_eq!(s.next_up_all(me).await.unwrap().len(), 1);
    });
}

#[test]
fn meeting_series_are_kept_and_checked() {
    let dir = TestDir::new("meetings");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let mon_thu = [true, false, false, true, false, false, false];
        let input = crate::meetings::SeriesInput {
            name: " Weekly ops ".into(),
            days: mon_thu,
            at: 600,
            remind_minutes: 15,
            length_minutes: 30,
            project_id: None,
        };
        let ops = s.create_meeting_series(me, &input).await.unwrap();
        assert_eq!(ops.length_minutes, 30);
        assert_eq!(ops.handled_on, None);
        assert_eq!(ops.name, "Weekly ops");
        assert_eq!(ops.days, mon_thu);
        let early = crate::meetings::SeriesInput {
            name: "All-hands".into(),
            at: 540,
            ..input.clone()
        };
        s.create_meeting_series(me, &early).await.unwrap();
        let names: Vec<String> = s
            .meeting_series(me)
            .await
            .unwrap()
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(names, ["All-hands", "Weekly ops"]);
        assert!(s.meeting_series(other).await.unwrap().is_empty());

        let moved = crate::meetings::SeriesInput {
            at: 630,
            ..input.clone()
        };
        assert_eq!(
            s.update_meeting_series(me, ops.id, &moved)
                .await
                .unwrap()
                .at,
            630
        );
        assert!(matches!(
            s.update_meeting_series(other, ops.id, &moved).await,
            Err(StorageError::NotFound)
        ));
        let no_days = crate::meetings::SeriesInput {
            days: [false; 7],
            ..input.clone()
        };
        assert!(s.create_meeting_series(me, &no_days).await.is_err());
        let too_short = crate::meetings::SeriesInput {
            length_minutes: 2,
            ..input.clone()
        };
        assert!(s.create_meeting_series(me, &too_short).await.is_err());
        let not_mine = crate::meetings::SeriesInput {
            project_id: Some(ProjectId::new()),
            ..input.clone()
        };
        assert!(s.create_meeting_series(me, &not_mine).await.is_err());

        let day = date!(2026 - 10 - 19);
        s.set_meeting_handled(me, ops.id, Some(day)).await.unwrap();
        let handled = s.meeting_series(me).await.unwrap();
        assert_eq!(
            handled.iter().find(|m| m.id == ops.id).unwrap().handled_on,
            Some(day)
        );
        assert!(s.set_meeting_handled(other, ops.id, None).await.is_err());

        s.set_meeting_series_deleted(me, ops.id, true)
            .await
            .unwrap();
        assert_eq!(s.meeting_series(me).await.unwrap().len(), 1);
        s.set_meeting_series_deleted(me, ops.id, false)
            .await
            .unwrap();
        assert_eq!(s.meeting_series(me).await.unwrap().len(), 2);
    });
}

async fn item_count(s: &SqliteStore, me: OwnerId) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM items WHERE owner_id = $1")
        .bind(me.to_string())
        .fetch_one(s.pool())
        .await
        .unwrap()
}

#[test]
fn one_item_per_ticket_number() {
    let dir = TestDir::new("items");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let mon = date!(2026 - 10 - 19);
        let tue = date!(2026 - 10 - 20);
        let wed = date!(2026 - 10 - 21);
        let net = s
            .create_project(me, "Network refresh", None)
            .await
            .unwrap()
            .id;
        // Monday on an entry, Tuesday in the tray (any case): one item.
        let rec = s
            .create_entry(me, &input(mon, 60, "Switch swap"), "INC0045678")
            .await
            .unwrap();
        let on_entry = rec.tickets[0].id;
        let day = s.tray_add(me, tue, "inc0045678").await.unwrap();
        let tray_row = day.items[0].id;
        assert_eq!(item_count(&s, me).await, 1);

        // One notepad: written on the entry, it shows in the tray, and back again.
        s.set_ticket_note(me, on_entry, "Waiting on the PSU", None)
            .await
            .unwrap();
        let day = s.tray_day(me, tue).await.unwrap();
        assert_eq!(day.items[0].note.as_deref(), Some("Waiting on the PSU"));
        s.tray_set_note(me, tray_row, "PSU arrived", None)
            .await
            .unwrap();
        let rec = s.get_entry(me, rec.entry.id).await.unwrap();
        assert_eq!(rec.tickets[0].note.as_deref(), Some("PSU arrived"));

        // One tick: done in the tray, done on the entry.
        s.tray_set_done(me, tray_row, true).await.unwrap();
        assert!(s.get_entry(me, rec.entry.id).await.unwrap().tickets[0].done);
        assert!(s.open_entry_tickets(me).await.unwrap().is_empty());

        // Reopened on Tuesday: Tuesday on is open again, Monday keeps its tick.
        s.tray_set_done(me, tray_row, false).await.unwrap();
        assert!(!s.tray_day(me, tue).await.unwrap().items[0].done);
        assert!(s.get_entry(me, rec.entry.id).await.unwrap().tickets[0].done);

        // Ticked on the entry: the tray row finishes too.
        s.set_ticket_done(me, on_entry, true).await.unwrap();
        assert!(s.tray_day(me, tue).await.unwrap().items[0].done);

        // Pasted again on Wednesday: still one item, open again, with its notepad and the
        // project it was last given. Tuesday is left as it was.
        s.tray_set_project(me, tray_row, Some(net)).await.unwrap();
        let day = s.tray_add(me, wed, "INC0045678").await.unwrap();
        assert_eq!(item_count(&s, me).await, 1);
        assert!(!day.items[0].done);
        assert_eq!(day.items[0].note.as_deref(), Some("PSU arrived"));
        assert_eq!(day.items[0].project_id, Some(net));
        assert!(s.tray_day(me, tue).await.unwrap().items[0].done);

        // Another owner's ticket with the same number is theirs alone.
        s.tray_add(other, wed, "INC0045678").await.unwrap();
        assert_eq!(item_count(&s, me).await, 1);
        assert_eq!(item_count(&s, other).await, 1);
        assert!(s.tray_day(other, wed).await.unwrap().items[0]
            .note
            .is_none());

        // A day's "Tickets" roll-up only mirrors the tray: its tickets have no item.
        let rollup_tickets: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE e.source = 'tray' AND t.item_id IS NOT NULL",
        )
        .fetch_one(s.pool())
        .await
        .unwrap();
        assert_eq!(rollup_tickets, 0);
    });
}

#[test]
fn tickets_from_before_items_join_them_on_unlock() {
    let dir = TestDir::new("items-link");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let mon = date!(2026 - 10 - 19);
        let tue = date!(2026 - 10 - 20);
        let rec = s
            .create_entry(me, &input(mon, 60, "Laptop"), "RITM0012345")
            .await
            .unwrap();
        s.tray_add(me, mon, "INC0045678").await.unwrap();
        s.tray_add(me, tue, "INC0045678 INC0045690").await.unwrap();
        // Make it look like data from before items: no links, per-row states and notes.
        for sql in [
            "UPDATE ticket_tray SET item_id = NULL",
            "UPDATE tickets SET item_id = NULL",
            "DELETE FROM items",
            "UPDATE ticket_tray SET note = 'Rang the user' WHERE date = '2026-10-19'",
            "UPDATE ticket_tray SET note = 'Rang the user. Fixed.', done = TRUE \
             WHERE date = '2026-10-20' AND ticket_number = 'INC0045678'",
            "UPDATE tickets SET note = 'Old laptop', done = FALSE",
            // The unlock links the first user's tickets; setup's second user came first.
            "DELETE FROM users WHERE display_name = 'Other'",
        ] {
            sqlx::query(sql).execute(s.pool()).await.unwrap();
        }
        s.initialize_local_owner("Me").await.unwrap();
        assert_eq!(item_count(&s, me).await, 3);
        let unlinked: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM ticket_tray WHERE item_id IS NULL) + \
             (SELECT count(*) FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
              WHERE t.item_id IS NULL AND e.source IS NULL)",
        )
        .fetch_one(s.pool())
        .await
        .unwrap();
        assert_eq!(unlinked, 0);
        // Done on its newest day, so Monday's open row is finished too; the copied-forward
        // note merged into the newest.
        let monday = s.tray_day(me, mon).await.unwrap();
        assert!(monday.items[0].done);
        assert_eq!(
            monday.items[0].note.as_deref(),
            Some("Rang the user. Fixed.")
        );
        // The entry's ticket keeps its state and note.
        let rec = s.get_entry(me, rec.entry.id).await.unwrap();
        assert!(!rec.tickets[0].done);
        assert_eq!(rec.tickets[0].note.as_deref(), Some("Old laptop"));
        // Running it again changes nothing.
        s.initialize_local_owner("Me").await.unwrap();
        assert_eq!(item_count(&s, me).await, 3);
    });
}

#[test]
fn tickets_code_and_entry_codes() {
    let dir = TestDir::new("entrycodes");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let code = s
            .add_timesheet_code(
                me,
                &CodeInput {
                    area: "Operations".into(),
                    phase_label: "Phase".into(),
                    code: "1 - Support".into(),
                    sort_order: 0,
                    hidden: false,
                },
            )
            .await
            .unwrap();
        // The tickets code must be one of yours.
        s.set_pref(me, KEY_TICKETS_CODE, &code.id.to_string())
            .await
            .unwrap();
        assert_eq!(s.prefs(me).await.unwrap().tickets_code, Some(code.id));
        assert!(matches!(
            s.set_pref(other, KEY_TICKETS_CODE, &code.id.to_string())
                .await,
            Err(StorageError::NotFound)
        ));
        s.set_pref(me, KEY_TICKETS_CODE, "").await.unwrap();
        assert_eq!(s.prefs(me).await.unwrap().tickets_code, None);

        // Several entries at once, the tray roll-up included.
        let day = s.tray_add(me, DAY, "INC0045601").await.unwrap();
        let rollup = day.entry_id.unwrap();
        let plain = s
            .create_entry(me, &input(DAY, 30, "Misc"), "")
            .await
            .unwrap()
            .entry
            .id;
        s.set_entry_codes(me, &[rollup, plain], Some(code.id))
            .await
            .unwrap();
        for id in [rollup, plain] {
            let rec = s.get_entry(me, id).await.unwrap();
            assert_eq!(rec.entry.timesheet_code_id, Some(code.id));
        }
        // The roll-up keeps its code when the tray changes.
        s.tray_add(me, DAY, "INC0045602").await.unwrap();
        let rec = s.get_entry(me, rollup).await.unwrap();
        assert_eq!(rec.entry.timesheet_code_id, Some(code.id));
        assert_eq!(numbers(&rec), ["INC0045601", "INC0045602"]);
        // Someone else's entry, or a code that isn't there: nothing changes.
        assert!(s.set_entry_codes(other, &[plain], None).await.is_err());
        assert!(s
            .set_entry_codes(me, &[plain], Some(TimesheetCodeId::new()))
            .await
            .is_err());
        assert!(s
            .set_entry_codes(me, &[plain, TimeEntryId::new()], None)
            .await
            .is_err());
        let rec = s.get_entry(me, plain).await.unwrap();
        assert_eq!(rec.entry.timesheet_code_id, Some(code.id));
        s.set_entry_codes(me, &[plain], None).await.unwrap();
        let rec = s.get_entry(me, plain).await.unwrap();
        assert_eq!(rec.entry.timesheet_code_id, None);
    });
}

#[test]
fn one_follow_up_per_card() {
    use shiftbook_core::canvas::CardKind;
    let dir = TestDir::new("followup");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let rec = s
            .create_entry(
                me,
                &EntryInput {
                    date: DAY,
                    minutes: Minutes(30),
                    description: "Switch replacement".into(),
                    project: None,
                    recurring: None,
                    category: None,
                    next_step: None,
                    timesheet_code_id: None,
                },
                "",
            )
            .await
            .unwrap();
        let card = *rec.entry.id.as_uuid();
        s.pin(me, CardKind::Entry, card, Some(date!(2026 - 10 - 22)))
            .await
            .unwrap();
        assert_eq!(
            s.follow_ups(me).await.unwrap(),
            vec![(CardKind::Entry, card, date!(2026 - 10 - 22))]
        );
        // Following it up on a day takes the place of the pin's chase day.
        s.bring_up(
            me,
            "Switch replacement",
            date!(2026 - 10 - 27),
            Some((CardKind::Entry, card)),
        )
        .await
        .unwrap();
        assert_eq!(
            s.follow_ups(me).await.unwrap(),
            vec![(CardKind::Entry, card, date!(2026 - 10 - 27))]
        );
        assert_eq!(s.pins(me).await.unwrap()[0].chase_on, None);
        // No follow-up clears it, and the pin stays.
        s.clear_follow_up(me, CardKind::Entry, card).await.unwrap();
        assert!(s.follow_ups(me).await.unwrap().is_empty());
        assert_eq!(s.pins(me).await.unwrap().len(), 1);
    });
}

#[test]
fn known_tickets_carry_their_time_so_far() {
    let dir = TestDir::new("knowntickets");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        s.tray_add(me, date!(2026 - 10 - 19), "INC0045678")
            .await
            .unwrap();
        s.create_entry(
            me,
            &EntryInput {
                date: DAY,
                minutes: Minutes(90),
                description: "Switch replacement".into(),
                project: None,
                recurring: None,
                category: None,
                next_step: None,
                timesheet_code_id: None,
            },
            "inc0045678",
        )
        .await
        .unwrap();
        let wanted = ["INC0045678".to_string(), "INC9999999".to_string()];
        let found = s.item_summaries(me, Some(&wanted)).await.unwrap();
        assert_eq!(found.len(), 1);
        let item = &found[0];
        assert_eq!(item.title, "Switch replacement");
        let so_far = item.so_far.unwrap();
        assert_eq!(so_far.first, DAY);
        assert_eq!(so_far.last, date!(2026 - 10 - 19));
        assert_eq!(so_far.minutes, Minutes(15 + 90));
        assert_eq!(item.cards.len(), 2);
        assert!(item.cards[0].starts_with("tray:"), "latest first");
        assert!(s.item_summaries(other, None).await.unwrap().is_empty());
        // Ticked done from the Items view: done everywhere.
        assert!(matches!(
            s.item_set_done(other, item.id, true, DAY).await,
            Err(StorageError::NotFound)
        ));
        s.item_set_done(me, item.id, true, DAY).await.unwrap();
        let tray = s.tray_day(me, date!(2026 - 10 - 19)).await.unwrap();
        assert!(tray.items[0].done);
        assert!(s.item_summaries(me, None).await.unwrap()[0].done);
    });
}

#[test]
fn an_entry_splits_in_two_and_two_merge_into_one() {
    let dir = TestDir::new("reshape");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let p = s.create_project(me, "Network", None).await.unwrap();
        let mut first = input(DAY, 90, "Firewall cleanup and vendor call");
        first.project = Some(p.id);
        first.next_step = Some("rules 12 to 40 gone".into());
        let rec = s.create_entry(me, &first, "CHG0012345").await.unwrap();

        // Split: the first keeps its tickets and notepad, the second takes the rest.
        let second = crate::work::SplitSecond {
            description: "Vendor call".into(),
            home: crate::work::SplitHome::Project(None),
        };
        let (a, b) = s
            .split_entry(me, rec.entry.id, Minutes(60), "Firewall cleanup", &second)
            .await
            .unwrap();
        assert_eq!(
            (a.entry.minutes, b.entry.minutes),
            (Minutes(60), Minutes(30))
        );
        assert_eq!(a.entry.description, "Firewall cleanup");
        assert_eq!(numbers(&a), ["CHG0012345"]);
        assert_eq!(a.entry.next_step.as_deref(), Some("rules 12 to 40 gone"));
        assert_eq!(b.entry.description, "Vendor call");
        assert_eq!(b.entry.target, EntryTarget::None);
        assert_eq!(b.entry.date, DAY);
        assert!(b.tickets.is_empty() && b.entry.next_step.is_none());
        // Both parts need time, and it has to be mine.
        assert!(s
            .split_entry(me, a.entry.id, Minutes(60), "x", &second)
            .await
            .is_err());
        assert!(s
            .split_entry(other, a.entry.id, Minutes(10), "x", &second)
            .await
            .is_err());

        // Merge the second back in, with a ticket and a note of its own.
        let b = s
            .add_entry_tickets(me, b.entry.id, "INC7 chg0012345")
            .await
            .unwrap();
        s.set_entry_notes(me, b.entry.id, "they call back Friday", None)
            .await
            .unwrap();
        let done = s.merge_entries(me, a.entry.id, b.entry.id).await.unwrap();
        assert_eq!(done.entry.entry.minutes, Minutes(90));
        assert_eq!(
            done.entry.entry.next_step.as_deref(),
            Some("rules 12 to 40 gone\n\nthey call back Friday")
        );
        assert_eq!(numbers(&done.entry), ["CHG0012345", "INC7"]);
        assert_eq!(done.moved.len(), 1);
        assert_eq!(done.minutes_before, Minutes(60));
        assert!(s.get_entry(me, b.entry.id).await.is_err());
        assert_eq!(s.list_entries(me, DAY, DAY).await.unwrap().len(), 1);
        assert!(s.merge_entries(me, a.entry.id, a.entry.id).await.is_err());

        // Undo puts both back as they were.
        let back = s
            .unmerge_entries(
                me,
                a.entry.id,
                b.entry.id,
                done.minutes_before,
                done.notes_before.as_deref(),
                done.entry.entry.next_step.as_deref(),
                &done.moved,
            )
            .await
            .unwrap();
        assert_eq!(back.entry.minutes, Minutes(60));
        assert_eq!(back.entry.next_step.as_deref(), Some("rules 12 to 40 gone"));
        assert_eq!(numbers(&back), ["CHG0012345"]);
        let again = s.get_entry(me, b.entry.id).await.unwrap();
        assert_eq!(again.entry.minutes, Minutes(30));
        assert_eq!(numbers(&again), ["INC7", "chg0012345"]);

        // Words written after a merge stay when the merge is undone.
        let done = s.merge_entries(me, a.entry.id, b.entry.id).await.unwrap();
        let merged = done.entry.entry.next_step.as_deref();
        s.set_entry_notes(me, a.entry.id, "written after", merged)
            .await
            .unwrap();
        let back = s
            .unmerge_entries(
                me,
                a.entry.id,
                b.entry.id,
                done.minutes_before,
                done.notes_before.as_deref(),
                merged,
                &done.moved,
            )
            .await
            .unwrap();
        assert_eq!(back.entry.minutes, Minutes(60));
        assert_eq!(back.entry.next_step.as_deref(), Some("written after"));

        // Another day's entry doesn't merge.
        let late = s
            .create_entry(me, &input(date!(2026 - 10 - 16), 30, "Later"), "")
            .await
            .unwrap();
        assert!(s
            .merge_entries(me, a.entry.id, late.entry.id)
            .await
            .is_err());
    });
}

#[test]
fn days_off_are_booked_together_and_follow_their_entries() {
    let dir = TestDir::new("daysoff");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let (mon, tue, wed) = (
            date!(2026 - 11 - 02),
            date!(2026 - 11 - 03),
            date!(2026 - 11 - 04),
        );
        s.create_entry(me, &input(tue, 60, "Patching"), "")
            .await
            .unwrap();
        assert_eq!(s.logged_days(me, mon, wed).await.unwrap(), [tue]);
        assert!(s.logged_days(other, mon, wed).await.unwrap().is_empty());

        // The time-off code has to be one of yours; once set, days off are booked on it.
        let code = s
            .add_timesheet_code(
                me,
                &CodeInput {
                    area: "Leave".into(),
                    phase_label: "Phase".into(),
                    code: "Annual leave".into(),
                    sort_order: 0,
                    hidden: false,
                },
            )
            .await
            .unwrap();
        assert!(s
            .set_pref(
                other,
                shiftbook_core::prefs::KEY_TIME_OFF_CODE,
                &code.id.to_string()
            )
            .await
            .is_err());
        s.set_pref(
            me,
            shiftbook_core::prefs::KEY_TIME_OFF_CODE,
            &code.id.to_string(),
        )
        .await
        .unwrap();

        let ids = s
            .book_days_off(me, &[(mon, Minutes(480)), (wed, Minutes(240))])
            .await
            .unwrap();
        assert_eq!(ids.len(), 2);
        let day = s.list_entries(me, mon, mon).await.unwrap();
        assert_eq!(day.len(), 1);
        assert_eq!(day[0].entry.id, ids[0]);
        assert_eq!(day[0].entry.description, "Holiday");
        assert_eq!(day[0].entry.minutes, Minutes(480));
        assert_eq!(day[0].entry.timesheet_code_id, Some(code.id));
        assert!(!day[0].is_tray);
        assert_eq!(s.days_off(me, mon, wed).await.unwrap(), [mon, wed]);
        assert_eq!(s.days_off(me, tue, tue).await.unwrap(), []);
        assert!(s.days_off(other, mon, wed).await.unwrap().is_empty());

        assert_eq!(s.day_off_entries(me, wed).await.unwrap(), [ids[1]]);
        assert!(s.day_off_entries(me, tue).await.unwrap().is_empty());
        assert!(s.day_off_entries(other, wed).await.unwrap().is_empty());
        // Deleting the entry takes the day off away; putting it back brings it back.
        s.delete_entry(me, ids[1]).await.unwrap();
        assert_eq!(s.days_off(me, mon, wed).await.unwrap(), [mon]);
        s.restore_entry(me, ids[1]).await.unwrap();
        assert_eq!(s.days_off(me, mon, wed).await.unwrap(), [mon, wed]);

        // One bad day and nothing is booked.
        let thu = date!(2026 - 11 - 05);
        assert!(s
            .book_days_off(me, &[(thu, Minutes(480)), (thu, Minutes(100_000))])
            .await
            .is_err());
        assert!(s.list_entries(me, thu, thu).await.unwrap().is_empty());
    });
}

#[test]
fn a_note_put_on_a_ticket_goes_into_its_notepad() {
    use crate::notes::NoteInput;
    use shiftbook_core::notes::NoteKind;
    let dir = TestDir::new("notetoticket");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let day = s.tray_add(me, DAY, "CHG0012345").await.unwrap();
        let t = day.items[0].id;
        s.tray_set_note(me, t, "Window is Friday", None)
            .await
            .unwrap();
        let jot = s
            .create_note(
                me,
                &NoteInput {
                    kind: NoteKind::Jot,
                    title: String::new(),
                    body: "Summary of work\nUpgrade the VPN client".into(),
                    project: None,
                    tags: String::new(),
                    template: false,
                },
            )
            .await
            .unwrap();
        // Someone else can't put it on their ticket, and nothing changes.
        assert!(s.note_to_ticket(other, jot.id, t).await.is_err());
        let day = s.note_to_ticket(me, jot.id, t).await.unwrap();
        assert_eq!(
            day.items[0].note.as_deref(),
            Some("Window is Friday\n\nSummary of work\nUpgrade the VPN client")
        );
        // The note moves to the archive, off the Desk.
        assert!(s.get_note(me, jot.id).await.unwrap().archived_at.is_some());
        // A MOP stays a MOP: it isn't folded into a notepad.
        let mop = s
            .create_note(
                me,
                &NoteInput {
                    kind: NoteKind::Mop,
                    title: "Upgrade steps".into(),
                    body: "1. Back up".into(),
                    project: None,
                    tags: String::new(),
                    template: false,
                },
            )
            .await
            .unwrap();
        assert!(s.note_to_ticket(me, mop.id, t).await.is_err());
        assert!(s.get_note(me, mop.id).await.unwrap().archived_at.is_none());
    });
}

/// The one day a ticket comes back (round 25): kept by number, for every day's card of it.
#[test]
fn a_ticket_comes_back_once_on_its_day() {
    use shiftbook_core::canvas::CardKind;
    let dir = TestDir::new("comeback");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let next = date!(2026 - 10 - 16);
        let back = date!(2026 - 10 - 20);
        s.tray_add(me, DAY, "INC0045678").await.unwrap();
        let first = *s.tray_day(me, DAY).await.unwrap().items[0].id.as_uuid();
        assert_eq!(
            s.open_ticket_of(me, first).await.unwrap().as_deref(),
            Some("INC0045678")
        );
        assert_eq!(s.open_ticket_of(other, first).await.unwrap(), None);
        s.snooze_ticket(me, "inc0045678", DAY, Some(back))
            .await
            .unwrap();

        // It is on the list of things brought up, as the ticket, and only for its owner.
        let all = s.next_up_all(me).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].ticket.as_deref(), Some("INC0045678"));
        assert_eq!(all[0].show_from, Some(back));
        assert_eq!(all[0].about, Some((CardKind::Tray, first)));
        assert!(s.next_up_all(other).await.unwrap().is_empty());
        assert!(s.next_up(me).await.unwrap().is_empty());

        // Worked on before its day: back in the list early, and the day still stands, for
        // both days' cards.
        s.tray_add(me, next, "INC0045678").await.unwrap();
        let days = s.follow_ups(me).await.unwrap();
        assert_eq!(days.len(), 2);
        assert!(days.iter().all(|(_, _, on)| *on == back));
        let carried = s.tray_carried(me, date!(2026 - 10 - 17)).await.unwrap();
        assert_eq!(carried[0].snoozed_until, None);

        // Done hides it, and undoing that brings it back.
        s.tray_set_done(me, shiftbook_core::ids::TrayItemId::from_uuid(first), true)
            .await
            .unwrap();
        assert!(s.ticket_days(me).await.unwrap().is_empty());
        s.tray_set_done(me, shiftbook_core::ids::TrayItemId::from_uuid(first), false)
            .await
            .unwrap();
        assert_eq!(s.ticket_days(me).await.unwrap().len(), 1);

        // Ticked off, and unticked.
        let id = all[0].id;
        s.tick_next_up(other, id, true).await.unwrap_err();
        s.tick_next_up(me, id, true).await.unwrap();
        assert!(s.next_up_all(me).await.unwrap().is_empty());
        s.tick_next_up(me, id, false).await.unwrap();
        assert_eq!(s.next_up_all(me).await.unwrap().len(), 1);

        // Worked on once it is back: dealt with.
        s.tray_add(me, back, "INC0045678").await.unwrap();
        assert!(s.next_up_all(me).await.unwrap().is_empty());
        assert!(s.follow_ups(me).await.unwrap().is_empty());
    });
}

/// Follow-up days that tickets had on their cards and pins (before round 25, or from an older
/// backup) become the ticket's one day; a done ticket's stays on its card.
#[test]
fn old_follow_up_days_join_their_tickets() {
    use shiftbook_core::canvas::CardKind;
    let dir = TestDir::new("comeback-join");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        s.tray_add(me, DAY, "INC0045678 RITM0012345 TASK1601563")
            .await
            .unwrap();
        let items = s.tray_day(me, DAY).await.unwrap().items;
        let id = |n: &str| {
            let item = items.iter().find(|i| i.ticket_number == n).unwrap();
            *item.id.as_uuid()
        };
        let far = time::OffsetDateTime::now_utc().date() + time::Duration::days(30);
        let near = far - time::Duration::days(10);
        let (inc, ritm, task) = (id("INC0045678"), id("RITM0012345"), id("TASK1601563"));
        // Snoozed, followed up and pinned with a day: the earliest of the three is kept.
        s.snooze_ticket(me, "INC0045678", DAY, Some(far))
            .await
            .unwrap();
        s.bring_up(me, "INC0045678", near, Some((CardKind::Tray, inc)))
            .await
            .unwrap();
        s.pin(me, CardKind::Tray, ritm, Some(near)).await.unwrap();
        s.bring_up(me, "TASK1601563", far, Some((CardKind::Tray, task)))
            .await
            .unwrap();
        s.tray_set_done(me, shiftbook_core::ids::TrayItemId::from_uuid(task), true)
            .await
            .unwrap();

        // Twice, as after each unlock: the second time there is nothing left to do.
        for _ in 0..2 {
            let mut conn = s.pool.acquire().await.unwrap();
            crate::comeback::join_ticket_days(&mut conn, me)
                .await
                .unwrap();
            drop(conn);
            let days: Vec<(String, Date)> = s
                .ticket_days(me)
                .await
                .unwrap()
                .into_iter()
                .map(|d| (d.ticket, d.day.until))
                .collect();
            assert_eq!(days.len(), 2);
            assert!(days.contains(&("INC0045678".into(), near)));
            assert!(days.contains(&("RITM0012345".into(), near)));
        }
        // The pin stays, without a day of its own; the done ticket keeps its card's day.
        assert_eq!(s.pins(me).await.unwrap()[0].chase_on, None);
        let all = s.next_up_all(me).await.unwrap();
        assert_eq!(all.len(), 3);
        assert!(all
            .iter()
            .any(|i| i.about == Some((CardKind::Tray, task)) && i.ticket.is_none()));
    });
}

#[test]
fn a_change_keeps_everything_else_and_newer_words_are_safe() {
    let dir = TestDir::new("work-changes");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let p = s.create_project(me, "Site A", None).await.unwrap();
        let e = s
            .create_entry(me, &input(DAY, 30, "Printer"), "INC1")
            .await
            .unwrap();
        let id = e.entry.id;
        let to = |project| EntryChanges {
            project: Some(project),
            recurring: Some(None),
            ..EntryChanges::default()
        };
        // Move it, write in its notepad, then undo the move: the words stay.
        s.change_entry(me, id, &to(Some(p.id))).await.unwrap();
        s.set_entry_notes(me, id, "called them", Some(""))
            .await
            .unwrap();
        let back = s.change_entry(me, id, &to(None)).await.unwrap();
        assert_eq!(back.entry.target, EntryTarget::None);
        assert_eq!(back.entry.next_step.as_deref(), Some("called them"));
        assert_eq!(back.entry.description, "Printer");
        assert_eq!(back.entry.minutes, Minutes(30));

        // A screen that still shows the empty notepad can't write over them.
        let refused = s.set_entry_notes(me, id, "old screen", Some("")).await;
        assert!(matches!(refused, Err(StorageError::TextChanged)));
        let now = s.get_entry(me, id).await.unwrap();
        assert_eq!(now.entry.next_step.as_deref(), Some("called them"));

        // The same for a ticket on the entry and one in the tray.
        let t = now.tickets[0].id;
        s.set_ticket_note(me, t, "one", Some("")).await.unwrap();
        let refused = s.set_ticket_note(me, t, "two", Some("")).await;
        assert!(matches!(refused, Err(StorageError::TextChanged)));
        let tray = s.tray_add(me, DAY, "INC2").await.unwrap().items[0].id;
        s.tray_set_note(me, tray, "one", Some("")).await.unwrap();
        let refused = s.tray_set_note(me, tray, "two", Some("")).await;
        assert!(matches!(refused, Err(StorageError::TextChanged)));
        s.tray_set_note(me, tray, "one two", Some("one"))
            .await
            .unwrap();
    });
}
